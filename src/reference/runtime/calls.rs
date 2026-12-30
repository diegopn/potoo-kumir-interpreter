use super::*;

impl<H: Host> Interpreter<H> {
    pub(super) fn call_module(
        &mut self,
        module: Module,
        name: &str,
        arguments: Vec<Value>,
        program: &Program,
        span: Span,
    ) -> Result<Value, RuntimeError> {
        self.ensure_module_context(module, name, span)?;
        if !program.modules.contains(&module) {
            return Err(runtime_error(
                span,
                format!("module `{}` is not enabled", module.canonical_name()),
            ));
        }
        let signature = module_signature(module, name).ok_or_else(|| {
            runtime_error(
                span,
                format!(
                    "unknown or unavailable command `{name}` in module `{}`",
                    module.canonical_name()
                ),
            )
        })?;
        if arguments.len() != signature.arguments.len() {
            return Err(runtime_error(
                span,
                format!("`{name}` expects {} argument(s)", signature.arguments.len()),
            ));
        }
        if module_argument_modes(module, name, arguments.len())
            .iter()
            .any(|mode| *mode != ModuleArgumentMode::Argument)
        {
            return Err(runtime_error(
                span,
                "module output arguments cannot be used in an expression call",
            ));
        }
        if matches!(&signature.result, ModuleResultType::Procedure) {
            return Err(runtime_error(
                span,
                format!("`{name}` is a procedure and cannot be used as a value"),
            ));
        }
        for (argument, expected) in arguments.iter().zip(&signature.arguments) {
            if let Some(expected) = expected {
                if !runtime_value_matches(expected, argument) {
                    return Err(runtime_error(
                        span,
                        format!(
                            "argument to module function `{name}` has an incompatible type; expected `{}`",
                            type_name(expected)
                        ),
                    ));
                }
            }
        }
        let call = ModuleCall {
            module,
            name: normalize(name),
            arguments: arguments
                .into_iter()
                .map(|value| ModuleArgument {
                    value,
                    mode: ModuleArgumentMode::Argument,
                })
                .collect(),
        };
        let result = self
            .host
            .module_host()
            .ok_or_else(|| {
                runtime_error(
                    span,
                    format!(
                        "module `{}` needs a configured host",
                        module.canonical_name()
                    ),
                )
            })?
            .call(call)
            .map_err(|message| runtime_error(span, message))?;
        if !result.arguments.is_empty() {
            return Err(runtime_error(
                span,
                "module function returned output arguments for an expression call",
            ));
        }
        if matches!(&result.value, Value::Void) {
            return Err(runtime_error(
                span,
                format!("module function `{name}` did not return a value"),
            ));
        }
        validate_module_result_value(&signature, name, &result.value, span)?;
        Ok(result.value)
    }

    pub(super) fn call_module_statement(
        &mut self,
        module: Module,
        name: &str,
        arguments: &[Expr],
        algorithm: &Algorithm,
        variables: &mut BTreeMap<String, Value>,
        program: &Program,
        span: Span,
    ) -> Result<(), RuntimeError> {
        self.ensure_module_context(module, name, span)?;
        if !program.modules.contains(&module) {
            return Err(runtime_error(
                span,
                format!("module `{}` is not enabled", module.canonical_name()),
            ));
        }
        let signature = module_signature(module, name).ok_or_else(|| {
            runtime_error(
                span,
                format!(
                    "unknown or unavailable command `{name}` in module `{}`",
                    module.canonical_name()
                ),
            )
        })?;
        if arguments.len() != signature.arguments.len() {
            return Err(runtime_error(
                span,
                format!("`{name}` expects {} argument(s)", signature.arguments.len()),
            ));
        }
        let modes = module_argument_modes(module, name, arguments.len());
        let mut call_arguments = Vec::with_capacity(arguments.len());
        for ((argument, expected), mode) in arguments.iter().zip(&signature.arguments).zip(&modes) {
            let value = match mode {
                ModuleArgumentMode::Argument | ModuleArgumentMode::ArgumentResult => {
                    self.evaluate(argument, variables, program, span)?
                }
                ModuleArgumentMode::Result => match argument {
                    Expr::Variable(_, _) | Expr::Index(_, _) => Value::Void,
                    _ => {
                        return Err(runtime_error(
                            span,
                            "module result argument must be an assignable variable",
                        ));
                    }
                },
            };
            if *mode != ModuleArgumentMode::Result
                && expected
                    .as_ref()
                    .is_some_and(|expected| !runtime_value_matches(expected, &value))
            {
                return Err(runtime_error(
                    span,
                    format!("argument to module command `{name}` has an incompatible type"),
                ));
            }
            if *mode != ModuleArgumentMode::Argument
                && !matches!(argument, Expr::Variable(_, _) | Expr::Index(_, _))
            {
                return Err(runtime_error(
                    span,
                    "module result argument must be an assignable variable",
                ));
            }
            call_arguments.push(ModuleArgument { value, mode: *mode });
        }
        let result = self
            .host
            .module_host()
            .ok_or_else(|| {
                runtime_error(
                    span,
                    format!(
                        "module `{}` needs a configured host",
                        module.canonical_name()
                    ),
                )
            })?
            .call(ModuleCall {
                module,
                name: normalize(name),
                arguments: call_arguments,
            })
            .map_err(|message| runtime_error(span, message))?;
        validate_module_result_value(&signature, name, &result.value, span)?;
        if result.arguments.is_empty()
            && modes
                .iter()
                .any(|mode| *mode != ModuleArgumentMode::Argument)
        {
            return Err(runtime_error(span, "module host omitted result arguments"));
        }
        if !result.arguments.is_empty() && result.arguments.len() != arguments.len() {
            return Err(runtime_error(
                span,
                "module host returned the wrong number of arguments",
            ));
        }
        if !result.arguments.is_empty() {
            for (index, (mode, output)) in modes.iter().zip(result.arguments).enumerate() {
                if *mode == ModuleArgumentMode::Argument && output.is_some() {
                    return Err(runtime_error(
                        span,
                        "module host changed an input-only argument",
                    ));
                }
                if *mode != ModuleArgumentMode::Argument {
                    let output = output.ok_or_else(|| {
                        runtime_error(span, "module host omitted a result argument value")
                    })?;
                    if signature.arguments[index]
                        .as_ref()
                        .is_some_and(|expected| !runtime_value_matches(expected, &output))
                    {
                        return Err(runtime_error(
                            span,
                            format!(
                                "module output argument {} has an incompatible type",
                                index + 1
                            ),
                        ));
                    }
                    self.assign_target(
                        &arguments[index],
                        output,
                        algorithm,
                        variables,
                        program,
                        span,
                    )?;
                }
            }
        }
        Ok(())
    }

    pub(super) fn call_builtin(
        &mut self,
        name: &str,
        args: Vec<Value>,
        program: &Program,
        span: Span,
    ) -> Result<Value, RuntimeError> {
        match normalize(name).as_str() {
            "время" if args.is_empty() => self
                .host
                .time_millis()
                .map(Value::Integer)
                .map_err(|message| runtime_error(span, message)),
            "ждать" if args.len() == 1 => self
                .host
                .wait_millis(integer(args[0].clone(), span)?)
                .map(|()| Value::Void)
                .map_err(|message| runtime_error(span, message)),
            "rnd" if args.len() == 1 => {
                let upper = number_f64(args[0].clone(), span)?;
                self.host
                    .random_number(0.0, upper)
                    .map(Value::Real)
                    .map_err(|message| runtime_error(span, message))
            }
            "rand" if args.len() == 2 => {
                let low = number_f64(args[0].clone(), span)?;
                let high = number_f64(args[1].clone(), span)?;
                self.host
                    .random_number(low, high)
                    .map(Value::Real)
                    .map_err(|message| runtime_error(span, message))
            }
            "irnd" if args.len() == 1 => {
                let upper = integer(args[0].clone(), span)?;
                let value = self
                    .host
                    .random_number(0.0, upper as f64 + 1.0)
                    .map_err(|message| runtime_error(span, message))?
                    .floor();
                checked_real_integer(value, span)
            }
            "irand" if args.len() == 2 => {
                let low = integer(args[0].clone(), span)?;
                let high = integer(args[1].clone(), span)?;
                let value = self
                    .host
                    .random_number(low as f64, high as f64 + 1.0)
                    .map_err(|message| runtime_error(span, message))?
                    .floor();
                checked_real_integer(value, span)
            }
            _ if is_string_module_builtin(name) && !program.modules.contains(&Module::Strings) => {
                Err(runtime_error(
                    span,
                    "string utility requires the Строки module in this profile",
                ))
            }
            _ => builtin(name, args, program.profile, span),
        }
    }

    pub(super) fn call_file(
        &mut self,
        name: &str,
        arguments: Vec<Value>,
        span: Span,
    ) -> Result<Value, RuntimeError> {
        let normalized = normalize(name);
        let route_target = if matches!(normalized.as_str(), "назначить ввод" | "назначить вывод")
        {
            arguments
                .first()
                .cloned()
                .filter(|value| !value.to_string().is_empty())
        } else {
            None
        };
        let result = self
            .host
            .file_host()
            .ok_or_else(|| runtime_error(span, "file operation needs a configured file host"))?
            .file_request(FileRequest::Call {
                name: normalized.clone(),
                arguments,
            })
            .map_err(|message| runtime_error(span, message))?;
        let result = if let Some(expected) = builtin_result_type(&normalized) {
            assign_value(result, &expected, span)?
        } else if matches!(result, Value::Void) {
            result
        } else {
            return Err(runtime_error(
                span,
                format!("file host returned an unexpected value for `{normalized}`"),
            ));
        };
        if matches!(normalized.as_str(), "назначить ввод" | "назначить вывод")
        {
            if normalized == "назначить ввод" {
                self.routed_input = route_target;
            } else {
                self.routed_output = route_target;
            }
        }
        Ok(result)
    }

    pub(super) fn call_by_reference_builtin(
        &mut self,
        name: &str,
        arguments: &[Expr],
        algorithm: Option<&Algorithm>,
        variables: &mut BTreeMap<String, Value>,
        program: &Program,
        span: Span,
    ) -> Result<Option<Value>, RuntimeError> {
        let name = normalize(name);
        if is_string_module_builtin(&name) && !program.modules.contains(&Module::Strings) {
            return Err(runtime_error(
                span,
                "string utility requires the Строки module in this profile",
            ));
        }
        if matches!(name.as_str(), "лит_в_цел" | "лит_в_вещ") && arguments.len() == 2
        {
            let source = self
                .evaluate(&arguments[0], variables, program, span)?
                .to_string();
            let (value, success) = if name == "лит_в_цел" {
                match source.trim().parse::<i32>() {
                    Ok(v) => (Value::Integer(v), true),
                    Err(_) => (Value::Integer(0), false),
                }
            } else {
                match source.trim().parse::<f64>() {
                    Ok(v) => (Value::Real(v), true),
                    Err(_) => (Value::Real(0.0), false),
                }
            };
            let Expr::Variable(target, location) = &arguments[1] else {
                return Err(runtime_error(span, "result parameter must be a variable"));
            };
            let Some(old) = variables.get(target) else {
                return Err(runtime_error(
                    *location,
                    format!("undefined variable `{target}`"),
                ));
            };
            // The type and mutability of the destination were checked during analysis.
            if !matches!(old, Value::Boolean(_) | Value::Void) {
                return Err(runtime_error(
                    *location,
                    "conversion result parameter must have logical type",
                ));
            }
            variables.insert(target.clone(), Value::Boolean(success));
            return Ok(Some(value));
        }
        if name == "вставить" && arguments.len() == 3 {
            let fragment = self
                .evaluate(&arguments[0], variables, program, span)?
                .to_string();
            let target = &arguments[1];
            let current = match self.evaluate(target, variables, program, span)? {
                Value::String(value) => value,
                _ => return Err(runtime_error(span, "string procedure output must be text")),
            };
            let position = integer(
                self.evaluate(&arguments[2], variables, program, span)?,
                span,
            )?;
            let updated = builtin(
                "вставить",
                vec![
                    Value::String(fragment),
                    Value::String(current),
                    Value::Integer(position),
                ],
                program.profile,
                span,
            )?;
            let algorithm = algorithm
                .ok_or_else(|| runtime_error(span, "string mutation requires a statement call"))?;
            self.assign_target(target, updated, algorithm, variables, program, span)?;
            return Ok(Some(Value::Void));
        }
        if name == "заменить" && arguments.len() == 4 {
            let target = &arguments[0];
            let current = match self.evaluate(target, variables, program, span)? {
                Value::String(value) => value,
                _ => return Err(runtime_error(span, "string procedure output must be text")),
            };
            let old = self
                .evaluate(&arguments[1], variables, program, span)?
                .to_string();
            let new = self
                .evaluate(&arguments[2], variables, program, span)?
                .to_string();
            let every = truthy(
                self.evaluate(&arguments[3], variables, program, span)?,
                span,
            )?;
            let updated = Value::String(if every {
                current.replace(&old, &new)
            } else {
                current.replacen(&old, &new, 1)
            });
            let algorithm = algorithm
                .ok_or_else(|| runtime_error(span, "string mutation requires a statement call"))?;
            self.assign_target(target, updated, algorithm, variables, program, span)?;
            return Ok(Some(Value::Void));
        }
        if name == "удалить" && arguments.len() == 3 {
            let target = &arguments[0];
            let current = match self.evaluate(target, variables, program, span)? {
                Value::String(value) => value,
                _ => return Err(runtime_error(span, "string procedure output must be text")),
            };
            let start = self.evaluate(&arguments[1], variables, program, span)?;
            let count = self.evaluate(&arguments[2], variables, program, span)?;
            let updated = builtin(
                "удалить",
                vec![Value::String(current), start, count],
                program.profile,
                span,
            )?;
            let algorithm = algorithm
                .ok_or_else(|| runtime_error(span, "string mutation requires a statement call"))?;
            self.assign_target(target, updated, algorithm, variables, program, span)?;
            return Ok(Some(Value::Void));
        }
        Ok(None)
    }
}
