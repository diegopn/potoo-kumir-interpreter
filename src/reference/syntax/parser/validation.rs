use super::*;

impl Parser {
    pub(super) fn validate_block(
        &self,
        body: &[Stmt],
        algorithms: &BTreeMap<String, Algorithm>,
        declarations: &BTreeMap<String, Declaration>,
    ) -> Result<(), Diagnostic> {
        let mut visible = declarations.clone();
        for statement in body {
            match statement {
                Stmt::Call {
                    name,
                    arguments,
                    span,
                } => {
                    if !algorithms.contains_key(&normalize(name))
                        && !is_builtin(name, self.profile, &self.modules)
                        && !(self.modules.contains(&Module::Files) && is_file_builtin(name))
                    {
                        return Err(error(
                            *span,
                            format!("unknown algorithm or procedure `{name}`"),
                        ));
                    }
                    if is_string_output_procedure(name) {
                        let (expected, result_index) = match normalize(name).as_str() {
                            "вставить" => (3, 1),
                            "заменить" => (4, 0),
                            "удалить" => (3, 0),
                            _ => unreachable!(),
                        };
                        if arguments.len() != expected {
                            return Err(error(
                                *span,
                                format!("`{name}` expects {expected} argument(s)"),
                            ));
                        }
                        for (index, argument) in arguments.iter().enumerate() {
                            if index == result_index {
                                validate_lvalue(argument, &visible, algorithms)?;
                                if let Expr::Variable(name, _) = argument {
                                    if visible.get(name).is_some_and(|symbol| symbol.constant) {
                                        return Err(error(
                                            *span,
                                            format!("cannot pass read-only `{name}` as an output"),
                                        ));
                                    }
                                }
                            } else {
                                validate_expr(argument, &visible, algorithms)?;
                            }
                        }
                    } else if let Some(callee) = algorithms.get(&normalize(name)) {
                        if arguments.len() != callee.parameters.len() {
                            return Err(error(
                                *span,
                                format!(
                                    "algorithm `{name}` expects {} argument(s)",
                                    callee.parameters.len()
                                ),
                            ));
                        }
                        for (parameter, argument) in callee.parameters.iter().zip(arguments) {
                            if parameter.mode == ParameterMode::Argument {
                                validate_expr(argument, &visible, algorithms)?;
                            } else {
                                validate_lvalue(argument, &visible, algorithms)?;
                            }
                        }
                    } else {
                        for arg in arguments {
                            validate_expr(arg, &visible, algorithms)?;
                        }
                    }
                }
                Stmt::Declare {
                    declarations: declared,
                    ..
                } => {
                    for (name, declaration) in declared {
                        if visible.contains_key(name) {
                            return Err(error(
                                statement_span(statement),
                                format!("duplicate declaration `{name}`"),
                            ));
                        }
                        if let Some(initial) = &declaration.initial {
                            validate_expr(initial, &visible, algorithms)?;
                        }
                        visible.insert(name.clone(), declaration.clone());
                    }
                }
                Stmt::Assign { target, value, .. } => {
                    validate_lvalue(target, &visible, algorithms)?;
                    validate_expr(value, &visible, algorithms)?;
                }
                Stmt::Input { targets, .. } => {
                    for target in targets {
                        if let InputPart::Target(target) = target {
                            validate_lvalue(target, &visible, algorithms)?;
                        }
                    }
                }
                Stmt::Output { values, .. } => {
                    for value in values {
                        if let OutputPart::Value(expr) = value {
                            validate_expr(expr, &visible, algorithms)?;
                        }
                    }
                }
                Stmt::If {
                    condition, yes, no, ..
                } => {
                    validate_expr(condition, &visible, algorithms)?;
                    self.validate_block(yes, algorithms, &visible)?;
                    self.validate_block(no, algorithms, &visible)?;
                }
                Stmt::Choose {
                    value,
                    branches,
                    otherwise,
                    ..
                } => {
                    if let Some(value) = value {
                        validate_expr(value, &visible, algorithms)?;
                    }
                    for (labels, body) in branches {
                        for label in labels {
                            validate_expr(label, &visible, algorithms)?;
                        }
                        self.validate_block(body, algorithms, &visible)?;
                    }
                    self.validate_block(otherwise, algorithms, &visible)?;
                }
                Stmt::While {
                    condition,
                    body,
                    until,
                    ..
                } => {
                    validate_expr(condition, &visible, algorithms)?;
                    if let Some(until) = until {
                        validate_expr(until, &visible, algorithms)?;
                    }
                    self.validate_block(body, algorithms, &visible)?;
                }
                Stmt::RepeatUntil {
                    body, condition, ..
                } => {
                    validate_expr(condition, &visible, algorithms)?;
                    self.validate_block(body, algorithms, &visible)?;
                }
                Stmt::For {
                    name,
                    start,
                    end,
                    step,
                    body,
                    until,
                    span,
                } => {
                    let Some(declaration) = visible.get(name) else {
                        return Err(error(*span, format!("undefined loop variable `{name}`")));
                    };
                    if declaration.ty != Type::Integer {
                        return Err(error(*span, "counted-loop variable must have integer type"));
                    }
                    if declaration.constant {
                        return Err(error(*span, "counted-loop variable is read-only"));
                    }
                    validate_expr(start, &visible, algorithms)?;
                    validate_expr(end, &visible, algorithms)?;
                    validate_expr(step, &visible, algorithms)?;
                    if let Some(until) = until {
                        validate_expr(until, &visible, algorithms)?;
                    }
                    self.validate_block(body, algorithms, &visible)?;
                }
                Stmt::Repeat {
                    count, body, until, ..
                } => {
                    validate_expr(count, &visible, algorithms)?;
                    if let Some(until) = until {
                        validate_expr(until, &visible, algorithms)?;
                    }
                    self.validate_block(body, algorithms, &visible)?;
                }
                Stmt::Loop { body, .. } => self.validate_block(body, algorithms, &visible)?,
                Stmt::ModuleCall {
                    module,
                    name,
                    arguments,
                    span,
                    ..
                } => {
                    if !self.modules.contains(module) {
                        return Err(error(
                            *span,
                            format!(
                                "module `{}` must be enabled with `использовать`",
                                module.canonical_name()
                            ),
                        ));
                    }
                    if let Some(expected) = module_expected_arity(*module, name) {
                        if arguments.len() != expected {
                            return Err(error(
                                *span,
                                format!("`{name}` expects {expected} argument(s)"),
                            ));
                        }
                    }
                    for (arg, mode) in
                        arguments
                            .iter()
                            .zip(module_argument_modes(*module, name, arguments.len()))
                    {
                        if mode == ModuleArgumentMode::Argument {
                            validate_expr(arg, &visible, algorithms)?;
                        } else {
                            validate_lvalue(arg, &visible, algorithms)?;
                        }
                    }
                }
                Stmt::File { request, span } => {
                    if !self.modules.contains(&Module::Files) {
                        return Err(error(
                            *span,
                            "file commands require the Файлы module or high-grade profile",
                        ));
                    }
                    for arg in file_exprs(request) {
                        validate_expr(arg, &visible, algorithms)?;
                    }
                }
                Stmt::Assert { condition, .. } => validate_expr(condition, &visible, algorithms)?,
                Stmt::Newline { .. }
                | Stmt::Exit { .. }
                | Stmt::Stop { .. }
                | Stmt::Pause { .. } => {}
            }
        }
        Ok(())
    }

    pub(super) fn validate_types_block(
        &self,
        body: &[Stmt],
        algorithms: &BTreeMap<String, Algorithm>,
        declarations: &BTreeMap<String, Declaration>,
    ) -> Result<(), Diagnostic> {
        let mut visible = declarations.clone();
        for statement in body {
            let span = statement_span(statement);
            match statement {
                Stmt::Declare {
                    declarations: declared,
                    ..
                } => {
                    for (name, declaration) in declared {
                        if let Some(initial) = &declaration.initial {
                            validate_assignment_type(
                                &declaration.ty,
                                initial,
                                &visible,
                                algorithms,
                                self.profile,
                                &self.modules,
                                span,
                            )?;
                        }
                        visible.insert(name.clone(), declaration.clone());
                    }
                }
                Stmt::Assign { target, value, .. } => {
                    validate_mutable_target(target, &visible, span)?;
                    let target_type = infer_target_type(
                        target,
                        &visible,
                        algorithms,
                        self.profile,
                        &self.modules,
                        span,
                    )?;
                    let value_type = infer_expression_type(
                        value,
                        &visible,
                        algorithms,
                        self.profile,
                        &self.modules,
                        span,
                    )?;
                    if let (Some(expected), Some(actual)) = (target_type, value_type) {
                        require_expression_assignable(&expected, &actual, value, span)?;
                    }
                }
                Stmt::Input { targets, .. } => {
                    for target in targets {
                        if let InputPart::Target(target) = target {
                            validate_mutable_target(target, &visible, span)?;
                            infer_target_type(
                                target,
                                &visible,
                                algorithms,
                                self.profile,
                                &self.modules,
                                span,
                            )?;
                        }
                    }
                }
                Stmt::Output { values, .. } => {
                    for value in values {
                        if let OutputPart::Value(expression) = value {
                            infer_expression_type(
                                expression,
                                &visible,
                                algorithms,
                                self.profile,
                                &self.modules,
                                span,
                            )?;
                        }
                    }
                }
                Stmt::If {
                    condition, yes, no, ..
                } => {
                    validate_expression_expected(
                        condition,
                        &Type::Boolean,
                        &visible,
                        algorithms,
                        self.profile,
                        &self.modules,
                        span,
                    )?;
                    self.validate_types_block(yes, algorithms, &visible)?;
                    self.validate_types_block(no, algorithms, &visible)?;
                }
                Stmt::Choose {
                    branches,
                    otherwise,
                    ..
                } => {
                    for (conditions, branch) in branches {
                        for condition in conditions {
                            validate_expression_expected(
                                condition,
                                &Type::Boolean,
                                &visible,
                                algorithms,
                                self.profile,
                                &self.modules,
                                span,
                            )?;
                        }
                        self.validate_types_block(branch, algorithms, &visible)?;
                    }
                    self.validate_types_block(otherwise, algorithms, &visible)?;
                }
                Stmt::While {
                    condition,
                    body,
                    until,
                    ..
                } => {
                    for condition in std::iter::once(condition).chain(until.iter()) {
                        validate_expression_expected(
                            condition,
                            &Type::Boolean,
                            &visible,
                            algorithms,
                            self.profile,
                            &self.modules,
                            span,
                        )?;
                    }
                    self.validate_types_block(body, algorithms, &visible)?;
                }
                Stmt::RepeatUntil {
                    body, condition, ..
                } => {
                    validate_expression_expected(
                        condition,
                        &Type::Boolean,
                        &visible,
                        algorithms,
                        self.profile,
                        &self.modules,
                        span,
                    )?;
                    self.validate_types_block(body, algorithms, &visible)?;
                }
                Stmt::For {
                    start,
                    end,
                    step,
                    body,
                    until,
                    ..
                } => {
                    for expression in [start, end, step] {
                        validate_expression_expected(
                            expression,
                            &Type::Integer,
                            &visible,
                            algorithms,
                            self.profile,
                            &self.modules,
                            span,
                        )?;
                    }
                    if let Some(until) = until {
                        validate_expression_expected(
                            until,
                            &Type::Boolean,
                            &visible,
                            algorithms,
                            self.profile,
                            &self.modules,
                            span,
                        )?;
                    }
                    self.validate_types_block(body, algorithms, &visible)?;
                }
                Stmt::Repeat {
                    count, body, until, ..
                } => {
                    validate_expression_expected(
                        count,
                        &Type::Integer,
                        &visible,
                        algorithms,
                        self.profile,
                        &self.modules,
                        span,
                    )?;
                    if let Some(until) = until {
                        validate_expression_expected(
                            until,
                            &Type::Boolean,
                            &visible,
                            algorithms,
                            self.profile,
                            &self.modules,
                            span,
                        )?;
                    }
                    self.validate_types_block(body, algorithms, &visible)?;
                }
                Stmt::Loop { body, .. } => {
                    self.validate_types_block(body, algorithms, &visible)?;
                }
                Stmt::Call {
                    name, arguments, ..
                } => {
                    validate_call_types(
                        name,
                        arguments,
                        &visible,
                        algorithms,
                        self.profile,
                        &self.modules,
                        span,
                        false,
                    )?;
                }
                Stmt::ModuleCall {
                    module,
                    name,
                    arguments,
                    span: module_span,
                } => {
                    validate_module_call_types(
                        *module,
                        name,
                        arguments,
                        &visible,
                        algorithms,
                        self.profile,
                        &self.modules,
                        *module_span,
                        false,
                    )?;
                }
                Stmt::File { request, .. } => {
                    let FileExpr::Call(name, arguments) = request;
                    validate_builtin_call_types(
                        name,
                        arguments,
                        &visible,
                        algorithms,
                        self.profile,
                        &self.modules,
                        span,
                        false,
                    )?;
                }
                Stmt::Assert { condition, .. } => validate_expression_expected(
                    condition,
                    &Type::Boolean,
                    &visible,
                    algorithms,
                    self.profile,
                    &self.modules,
                    span,
                )?,
                Stmt::Newline { .. }
                | Stmt::Exit { .. }
                | Stmt::Stop { .. }
                | Stmt::Pause { .. } => {}
            }
        }
        Ok(())
    }
}
