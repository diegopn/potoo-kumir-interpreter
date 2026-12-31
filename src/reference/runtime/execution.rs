use super::*;

const MAX_RECURSION: usize = 1024;

impl<H: Host> Interpreter<H> {
    pub(super) fn update_globals_from_frame(
        &mut self,
        variables: &BTreeMap<String, Value>,
        program: &Program,
    ) {
        for name in program.global_declarations.keys() {
            if self.shadowed_globals.contains(name) {
                continue;
            }
            if let Some(value) = variables.get(name) {
                self.globals.insert(name.clone(), value.clone());
            }
        }
    }

    pub(super) fn copy_globals_to_frame(
        &self,
        variables: &mut BTreeMap<String, Value>,
        program: &Program,
    ) {
        for name in program.global_declarations.keys() {
            if self.shadowed_globals.contains(name) {
                continue;
            }
            if let Some(value) = self.globals.get(name) {
                variables.insert(name.clone(), value.clone());
            }
        }
    }

    pub(super) fn run_algorithm(
        &mut self,
        name: &str,
        arguments: Vec<Value>,
        program: &Program,
        call_span: Span,
    ) -> Result<AlgorithmInvocation, RuntimeError> {
        if self.stack_cost + FRAME_STACK_COST > self.stack_budget {
            return self.on_fresh_stack(|interpreter| {
                interpreter.run_algorithm(name, arguments, program, call_span)
            })?;
        }
        self.stack_cost += FRAME_STACK_COST;
        let result = self.run_algorithm_inner(name, arguments, program, call_span);
        self.stack_cost -= FRAME_STACK_COST;
        result
    }

    fn run_algorithm_inner(
        &mut self,
        name: &str,
        arguments: Vec<Value>,
        program: &Program,
        call_span: Span,
    ) -> Result<AlgorithmInvocation, RuntimeError> {
        if self.recursion >= MAX_RECURSION {
            return Err(runtime_error(
                call_span,
                "algorithm recursion limit exceeded",
            ));
        }
        let algorithm = program
            .algorithms
            .get(name)
            .or_else(|| program.algorithms.get(&normalize(name)))
            .ok_or_else(|| runtime_error(call_span, format!("unknown algorithm `{name}`")))?;
        if arguments.len() != algorithm.parameters.len() {
            return Err(runtime_error(
                call_span,
                format!(
                    "algorithm `{name}` expects {} argument(s), got {}",
                    algorithm.parameters.len(),
                    arguments.len()
                ),
            ));
        }
        let outermost = self.recursion == 0;
        self.recursion += 1;
        let previous_shadowed = std::mem::take(&mut self.shadowed_globals);
        self.shadowed_globals.extend(
            algorithm
                .declarations
                .keys()
                .filter(|name| {
                    !algorithm.body_declarations.contains(*name)
                        && program.global_declarations.contains_key(*name)
                })
                .cloned(),
        );
        let result = (|| {
            let mut variables = self.globals.clone();
            for (parameter, value) in algorithm.parameters.iter().zip(arguments) {
                let value =
                    if parameter.mode == ParameterMode::Result && matches!(value, Value::Void) {
                        Value::Void
                    } else {
                        assign_value(value, &parameter.ty, call_span)?
                    };
                variables.insert(parameter.name.clone(), value);
            }
            for (key, declaration) in &algorithm.declarations {
                if algorithm.body_declarations.contains(key) {
                    continue;
                }
                if algorithm
                    .parameters
                    .iter()
                    .any(|parameter| parameter.name == *key)
                {
                    continue;
                }
                variables.insert(
                    key.clone(),
                    if key == "знач" && algorithm.result.is_some() {
                        Value::Void
                    } else {
                        undefined_value(&declaration.ty)
                    },
                );
            }
            for (key, declaration) in &algorithm.initializers {
                if let Some(initial) = &declaration.initial {
                    let value = self.evaluate(initial, &mut variables, program, call_span)?;
                    let value = assign_value(value, &declaration.ty, call_span)?;
                    variables.insert(key.clone(), value);
                }
            }
            for condition in &algorithm.preconditions {
                if !truthy(
                    self.evaluate(condition, &mut variables, program, call_span)?,
                    call_span,
                )? {
                    return Err(runtime_error(call_span, "algorithm precondition failed"));
                }
            }
            let executed = self.execute_block(&algorithm.body, &algorithm, program, &mut variables);
            self.update_globals_from_frame(&variables, program);
            if outermost {
                self.last_variables = variables.clone();
            }
            let flow = executed?;
            if matches!(flow, Flow::Stop) {
                return Ok(AlgorithmInvocation {
                    value: Value::Void,
                    outputs: Vec::new(),
                });
            }
            if !matches!(flow, Flow::Stop) {
                for condition in &algorithm.postconditions {
                    if !truthy(
                        self.evaluate(condition, &mut variables, program, call_span)?,
                        call_span,
                    )? {
                        return Err(runtime_error(call_span, "algorithm postcondition failed"));
                    }
                }
            }
            let value = if let Some(result_type) = &algorithm.result {
                let value = variables.get("знач").cloned().unwrap_or(Value::Void);
                assign_value(value, result_type, call_span)?
            } else {
                Value::Void
            };
            let outputs = algorithm
                .parameters
                .iter()
                .map(|parameter| match parameter.mode {
                    ParameterMode::Argument => None,
                    ParameterMode::Result | ParameterMode::ArgumentResult => {
                        variables.get(&parameter.name).cloned()
                    }
                })
                .collect();
            Ok(AlgorithmInvocation { value, outputs })
        })();
        self.recursion -= 1;
        self.shadowed_globals = previous_shadowed;
        result
    }

    fn invoke_algorithm(
        &mut self,
        name: &str,
        arguments: &[Expr],
        caller_algorithm: &Algorithm,
        variables: &mut BTreeMap<String, Value>,
        program: &Program,
        span: Span,
    ) -> Result<Value, RuntimeError> {
        let callee = program
            .algorithms
            .get(name)
            .or_else(|| program.algorithms.get(&normalize(name)))
            .ok_or_else(|| runtime_error(span, format!("unknown algorithm `{name}`")))?;
        if arguments.len() != callee.parameters.len() {
            return Err(runtime_error(
                span,
                format!(
                    "algorithm `{name}` expects {} argument(s), got {}",
                    callee.parameters.len(),
                    arguments.len()
                ),
            ));
        }
        let mut values = Vec::with_capacity(arguments.len());
        self.update_globals_from_frame(variables, program);
        for (parameter, argument) in callee.parameters.iter().zip(arguments) {
            let value = match parameter.mode {
                ParameterMode::Argument => self.evaluate(argument, variables, program, span)?,
                ParameterMode::ArgumentResult => {
                    self.evaluate(argument, variables, program, span)?
                }
                ParameterMode::Result => match argument {
                    Expr::Variable(_, _) | Expr::Index(_, _) => Value::Void,
                    _ => {
                        return Err(runtime_error(
                            span,
                            "result argument must be an assignable variable",
                        ));
                    }
                },
            };
            if matches!(
                parameter.mode,
                ParameterMode::Result | ParameterMode::ArgumentResult
            ) && !matches!(argument, Expr::Variable(_, _) | Expr::Index(_, _))
            {
                return Err(runtime_error(
                    span,
                    "result argument must be an assignable variable",
                ));
            }
            values.push(
                if parameter.mode == ParameterMode::Result && matches!(value, Value::Void) {
                    Value::Void
                } else {
                    assign_value(value, &parameter.ty, span)?
                },
            );
        }
        let invocation = self.run_algorithm(name, values, program, span)?;
        if self.stopped {
            return Ok(Value::Void);
        }
        self.copy_globals_to_frame(variables, program);
        for ((parameter, argument), output) in callee
            .parameters
            .iter()
            .zip(arguments)
            .zip(invocation.outputs)
        {
            if let Some(output) = output {
                self.assign_target(argument, output, caller_algorithm, variables, program, span)?;
            }
            let _ = parameter;
        }
        Ok(invocation.value)
    }

    fn read_input_line(
        &mut self,
        file_handle: Option<&Value>,
        span: Span,
    ) -> Result<String, RuntimeError> {
        let value = if let Some(handle) = file_handle {
            self.host
                .file_host()
                .ok_or_else(|| runtime_error(span, "file input needs a configured file host"))?
                .file_request(FileRequest::Read {
                    handle: handle.clone(),
                })
                .map_err(|message| runtime_error(span, message))?
        } else {
            Value::String(
                self.host
                    .input()
                    .map_err(|message| runtime_error(span, message))?,
            )
        };
        let Value::String(line) = value else {
            return Err(runtime_error(span, "file input must return text"));
        };
        Ok(line.trim_end_matches(['\r', '\n']).to_owned())
    }

    pub(super) fn execute_block(
        &mut self,
        body: &[Stmt],
        algorithm: &Algorithm,
        program: &Program,
        variables: &mut BTreeMap<String, Value>,
    ) -> Result<Flow, RuntimeError> {
        if self.stack_cost + FRAME_STACK_COST > self.stack_budget {
            return self.on_fresh_stack(|interpreter| {
                interpreter.execute_block(body, algorithm, program, variables)
            })?;
        }
        self.stack_cost += FRAME_STACK_COST;
        let result = self.execute_block_inner(body, algorithm, program, variables);
        self.stack_cost -= FRAME_STACK_COST;
        result
    }

    fn execute_block_inner(
        &mut self,
        body: &[Stmt],
        algorithm: &Algorithm,
        program: &Program,
        variables: &mut BTreeMap<String, Value>,
    ) -> Result<Flow, RuntimeError> {
        for stmt in body {
            if self.stopped {
                return Ok(Flow::Stop);
            }
            self.tick(statement_span(stmt))?;
            let flow = match stmt {
                Stmt::Declare { declarations, span } => {
                    self.execute_declaration(declarations, *span, program, variables)?;
                    Flow::Continue
                }
                Stmt::Assign {
                    target,
                    value,
                    span,
                } => {
                    self.execute_assignment(target, value, *span, algorithm, program, variables)?;
                    Flow::Continue
                }
                Stmt::Input { targets, span } => {
                    let explicit_file = match targets.first() {
                        Some(InputPart::Target(target))
                            if self
                                .target_type(target, algorithm, variables, program, *span)?
                                == Type::File =>
                        {
                            match self.evaluate(target, variables, program, *span)? {
                                Value::File(handle) => Some(Value::File(handle)),
                                _ => {
                                    return Err(runtime_error(
                                        *span,
                                        "file input target does not contain an open file",
                                    ));
                                }
                            }
                        }
                        _ => None,
                    };
                    let file_handle = explicit_file.clone().or_else(|| self.routed_input.clone());
                    let input_parts = if explicit_file.is_some() {
                        &targets[1..]
                    } else {
                        targets.as_slice()
                    };
                    let mut input_groups = Vec::new();
                    let mut current_group = Vec::new();
                    for part in input_parts {
                        match part {
                            InputPart::Target(target) => current_group.push(target.clone()),
                            InputPart::Newline if !current_group.is_empty() => {
                                input_groups.push(std::mem::take(&mut current_group));
                            }
                            InputPart::Newline => {}
                        }
                    }
                    if !current_group.is_empty() {
                        input_groups.push(current_group);
                    }
                    for group in input_groups {
                        let mut line = self.read_input_line(file_handle.as_ref(), *span)?;
                        let mut remaining = line.as_str();
                        for (index, target) in group.into_iter().enumerate() {
                            if index > 0 && remaining.is_empty() {
                                line = self.read_input_line(file_handle.as_ref(), *span)?;
                                remaining = line.as_str();
                            }
                            let ty =
                                self.target_type(&target, algorithm, variables, program, *span)?;
                            let raw = take_input_value(&mut remaining, &ty).ok_or_else(|| {
                                runtime_error(*span, "input line has too few values")
                            })?;
                            let value = parse_input(raw, &ty, *span)?;
                            self.assign_target(
                                &target, value, algorithm, variables, program, *span,
                            )?;
                        }
                    }
                    Flow::Continue
                }
                Stmt::Output { .. } | Stmt::Newline { .. } => {
                    self.execute_output(stmt, program, variables)?;
                    Flow::Continue
                }
                Stmt::If { .. }
                | Stmt::Choose { .. }
                | Stmt::While { .. }
                | Stmt::For { .. }
                | Stmt::Repeat { .. }
                | Stmt::RepeatUntil { .. }
                | Stmt::Loop { .. }
                | Stmt::Exit { .. }
                | Stmt::Assert { .. }
                | Stmt::Stop { .. }
                | Stmt::Pause { .. } => {
                    self.execute_control(stmt, algorithm, program, variables)?
                }
                Stmt::Call {
                    name,
                    arguments,
                    span,
                } => {
                    if self
                        .call_by_reference_builtin(
                            name,
                            arguments,
                            Some(algorithm),
                            variables,
                            program,
                            *span,
                        )?
                        .is_some()
                    {
                        Flow::Continue
                    } else if program.algorithms.contains_key(name)
                        || program.algorithms.contains_key(&normalize(name))
                    {
                        let _ = self.invoke_algorithm(
                            name, arguments, algorithm, variables, program, *span,
                        )?;
                        Flow::Continue
                    } else {
                        let values = arguments
                            .iter()
                            .map(|arg| self.evaluate(arg, variables, program, *span))
                            .collect::<Result<Vec<_>, _>>()?;
                        if program.modules.contains(&Module::Files) && is_file_builtin(name) {
                            let _ = self.call_file(name, values, *span)?;
                        } else {
                            let _ = self.call_builtin(name, values, program, *span)?;
                        }
                        Flow::Continue
                    }
                }
                Stmt::ModuleCall {
                    module,
                    name,
                    arguments,
                    span,
                } => {
                    self.call_module_statement(
                        *module, name, arguments, algorithm, variables, program, *span,
                    )?;
                    Flow::Continue
                }
                Stmt::File { request, span } => {
                    let _ = self.file_request(request, variables, program, *span)?;
                    Flow::Continue
                }
            };
            match flow {
                Flow::Continue => {}
                other => return Ok(other),
            }
        }
        Ok(Flow::Continue)
    }

    fn execute_declaration(
        &mut self,
        declarations: &[(String, Declaration)],
        span: Span,
        program: &Program,
        variables: &mut BTreeMap<String, Value>,
    ) -> Result<(), RuntimeError> {
        for (name, declaration) in declarations {
            if program.global_declarations.contains_key(name) {
                self.shadowed_globals.insert(name.clone());
            }
            variables.insert(name.clone(), undefined_value(&declaration.ty));
            if let Some(initial) = &declaration.initial {
                let value = self.evaluate(initial, variables, program, span)?;
                variables.insert(name.clone(), assign_value(value, &declaration.ty, span)?);
            }
        }
        Ok(())
    }

    fn execute_assignment(
        &mut self,
        target: &Expr,
        value: &Expr,
        span: Span,
        algorithm: &Algorithm,
        program: &Program,
        variables: &mut BTreeMap<String, Value>,
    ) -> Result<(), RuntimeError> {
        let result = self.evaluate(value, variables, program, span)?;
        if self.stopped {
            return Ok(());
        }
        if let Expr::Variable(name, _) = target {
            if *name == algorithm.name {
                if let Some(ty) = &algorithm.result {
                    variables.insert("знач".to_owned(), assign_value(result, ty, span)?);
                    return Ok(());
                }
            }
            if algorithm
                .declarations
                .get(name)
                .or_else(|| program.global_declarations.get(name))
                .is_some_and(|declaration| declaration.constant)
            {
                return Err(runtime_error(
                    span,
                    format!("cannot assign to constant `{name}`"),
                ));
            }
        }
        self.assign_target(target, result, algorithm, variables, program, span)
    }

    fn execute_output(
        &mut self,
        stmt: &Stmt,
        program: &Program,
        variables: &mut BTreeMap<String, Value>,
    ) -> Result<(), RuntimeError> {
        match stmt {
            Stmt::Output { values, span } => {
                let rendered = values
                    .iter()
                    .map(|part| match part {
                        OutputPart::Value(expr) => {
                            self.evaluate(expr, variables, program, *span).map(Some)
                        }
                        OutputPart::Newline => Ok(None),
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                if self.stopped {
                    return Ok(());
                }
                let explicit_file = rendered.first().and_then(|value| match value {
                    Some(Value::File(handle)) => Some(Value::File(handle.clone())),
                    _ => None,
                });
                let routed_file = explicit_file.clone().or_else(|| self.routed_output.clone());
                if let Some(handle) = routed_file {
                    let start = usize::from(explicit_file.is_some());
                    let text = render_output(&rendered[start..]);
                    self.host
                        .file_host()
                        .ok_or_else(|| {
                            runtime_error(*span, "file output needs a configured file host")
                        })?
                        .file_request(FileRequest::Write { handle, text })
                        .map_err(|message| runtime_error(*span, message))?;
                } else {
                    let text = render_output(&rendered);
                    self.host
                        .output(&text)
                        .map_err(|message| runtime_error(*span, message))?;
                }
                Ok(())
            }
            Stmt::Newline { span } => {
                if let Some(handle) = self.routed_output.clone() {
                    self.host
                        .file_host()
                        .ok_or_else(|| {
                            runtime_error(*span, "file output needs a configured file host")
                        })?
                        .file_request(FileRequest::Write {
                            handle,
                            text: "\n".to_owned(),
                        })
                        .map_err(|message| runtime_error(*span, message))?;
                    Ok(())
                } else {
                    self.host
                        .output("\n")
                        .map_err(|message| runtime_error(*span, message))
                }
            }
            _ => unreachable!("non-output statement passed to execute_output"),
        }
    }

    fn loop_until(
        &mut self,
        condition: Option<&Expr>,
        variables: &mut BTreeMap<String, Value>,
        program: &Program,
        span: Span,
    ) -> Result<bool, RuntimeError> {
        match condition {
            Some(condition) => truthy(self.evaluate(condition, variables, program, span)?, span),
            None => Ok(false),
        }
    }

    fn execute_control(
        &mut self,
        stmt: &Stmt,
        algorithm: &Algorithm,
        program: &Program,
        variables: &mut BTreeMap<String, Value>,
    ) -> Result<Flow, RuntimeError> {
        match stmt {
            Stmt::If {
                condition,
                yes,
                no,
                span,
            } => {
                let condition =
                    truthy(self.evaluate(condition, variables, program, *span)?, *span)?;
                self.execute_block(
                    if condition { yes } else { no },
                    algorithm,
                    program,
                    variables,
                )
            }
            Stmt::Choose {
                value,
                branches,
                otherwise,
                span,
            } => {
                let value = value
                    .as_ref()
                    .map(|value| self.evaluate(value, variables, program, *span))
                    .transpose()?;
                let mut selected = None;
                for (labels, body) in branches {
                    for label in labels {
                        let label = self.evaluate(label, variables, program, *span)?;
                        let matches = if let Some(value) = &value {
                            values_equal(value, &label)
                        } else {
                            truthy(label, *span)?
                        };
                        if matches {
                            selected = Some(body);
                            break;
                        }
                    }
                    if selected.is_some() {
                        break;
                    }
                }
                self.execute_block(selected.unwrap_or(otherwise), algorithm, program, variables)
            }
            Stmt::While {
                condition,
                body,
                until,
                span,
            } => {
                loop {
                    self.tick(*span)?;
                    if !truthy(self.evaluate(condition, variables, program, *span)?, *span)? {
                        break;
                    }
                    match self.execute_block(body, algorithm, program, variables)? {
                        Flow::Exit => break,
                        Flow::Continue => {}
                        flow => return Ok(flow),
                    }
                    if self.loop_until(until.as_ref(), variables, program, *span)? {
                        break;
                    }
                }
                Ok(Flow::Continue)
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
                let start = integer(self.evaluate(start, variables, program, *span)?, *span)?;
                let end = integer(self.evaluate(end, variables, program, *span)?, *span)?;
                let step = integer(self.evaluate(step, variables, program, *span)?, *span)?;
                if step == 0 {
                    return Err(runtime_error(*span, "counted-loop step cannot be zero"));
                }
                let mut value = start;
                while if step > 0 { value <= end } else { value >= end } {
                    self.tick(*span)?;
                    if let Some(slot) = variables.get_mut(name) {
                        *slot = Value::Integer(value);
                    } else {
                        variables.insert(name.clone(), Value::Integer(value));
                    }
                    match self.execute_block(body, algorithm, program, variables)? {
                        Flow::Exit => break,
                        Flow::Continue => {}
                        flow => return Ok(flow),
                    }
                    if self.loop_until(until.as_ref(), variables, program, *span)? {
                        break;
                    }
                    let Some(next) = value.checked_add(step) else {
                        break;
                    };
                    if !(i32::MIN..=i32::MAX).contains(&next) {
                        break;
                    }
                    value = next;
                }
                Ok(Flow::Continue)
            }
            Stmt::Repeat {
                count,
                body,
                until,
                span,
            } => {
                let count = integer(self.evaluate(count, variables, program, *span)?, *span)?;
                for _ in 0..count.max(0) {
                    self.tick(*span)?;
                    match self.execute_block(body, algorithm, program, variables)? {
                        Flow::Exit => break,
                        Flow::Continue => {}
                        flow => return Ok(flow),
                    }
                    if self.loop_until(until.as_ref(), variables, program, *span)? {
                        break;
                    }
                }
                Ok(Flow::Continue)
            }
            Stmt::RepeatUntil {
                body,
                condition,
                span,
            } => loop {
                self.tick(*span)?;
                match self.execute_block(body, algorithm, program, variables)? {
                    Flow::Exit => break Ok(Flow::Continue),
                    Flow::Continue => {}
                    flow => return Ok(flow),
                }
                if truthy(self.evaluate(condition, variables, program, *span)?, *span)? {
                    break Ok(Flow::Continue);
                }
            },
            Stmt::Loop { body, span } => loop {
                self.tick(*span)?;
                match self.execute_block(body, algorithm, program, variables)? {
                    Flow::Exit => break Ok(Flow::Continue),
                    Flow::Continue => {}
                    flow => return Ok(flow),
                }
            },
            Stmt::Exit { .. } => Ok(Flow::Exit),
            Stmt::Assert { condition, span } => {
                if !truthy(self.evaluate(condition, variables, program, *span)?, *span)? {
                    return Err(runtime_error(*span, "assertion failed"));
                }
                Ok(Flow::Continue)
            }
            Stmt::Stop { .. } => {
                self.stopped = true;
                Ok(Flow::Stop)
            }
            Stmt::Pause { span } => {
                self.host
                    .pause()
                    .map_err(|message| runtime_error(*span, message))?;
                Ok(Flow::Continue)
            }
            _ => unreachable!("non-control statement passed to execute_control"),
        }
    }
}
