#[derive(Clone, Debug)]
pub struct Interpreter<H: Host> {
    host: H,
    execution_context: ExecutionContext,
    steps: usize,
    recursion: usize,
    globals: BTreeMap<String, Value>,
    last_variables: BTreeMap<String, Value>,
    stopped: bool,
    routed_input: Option<Value>,
    routed_output: Option<Value>,
}

#[derive(Clone, Debug)]
enum Flow {
    Continue,
    Exit,
    Stop,
}

struct AlgorithmInvocation {
    value: Value,
    outputs: Vec<Option<Value>>,
}

impl<H: Host> Interpreter<H> {
    pub fn new(host: H) -> Self {
        Self {
            host,
            execution_context: ExecutionContext::Student,
            steps: 0,
            recursion: 0,
            globals: BTreeMap::new(),
            last_variables: BTreeMap::new(),
            stopped: false,
            routed_input: None,
            routed_output: None,
        }
    }

    /// Sets the source section allowed to call context-restricted executor
    /// algorithms. The default is [`ExecutionContext::Student`].
    pub fn with_execution_context(mut self, context: ExecutionContext) -> Self {
        self.execution_context = context;
        self
    }

    pub fn run(&mut self, program: &Program) -> Result<Execution, RuntimeError> {
        self.steps = 0;
        self.recursion = 0;
        self.globals.clear();
        self.last_variables.clear();
        self.stopped = false;
        self.routed_input = None;
        self.routed_output = None;
        for (name, declaration) in &program.global_declarations {
            self.globals
                .insert(name.clone(), undefined_value(&declaration.ty));
        }
        let mut globals = self.globals.clone();
        for (name, declaration) in &program.global_initializers {
            if let Some(initial) = &declaration.initial {
                let value = self.evaluate(initial, &mut globals, program, Span::default())?;
                globals.insert(
                    name.clone(),
                    assign_value(value, &declaration.ty, Span::default())?,
                );
            }
        }
        self.globals = globals;
        let preamble = Algorithm {
            name: "".to_owned(),
            parameters: Vec::new(),
            result: None,
            preconditions: Vec::new(),
            postconditions: Vec::new(),
            declarations: program.global_declarations.clone(),
            body_declarations: BTreeSet::new(),
            body: program.preamble.clone(),
            span: Span::default(),
        };
        let mut globals = self.globals.clone();
        let _ = self.execute_block(&program.preamble, &preamble, program, &mut globals)?;
        self.globals = globals;
        let _result = self.run_algorithm(
            &program.main,
            Vec::new(),
            program,
            Span { line: 1, column: 1 },
        )?;
        if let Some(host) = self.host.file_host() {
            host.finish()
                .map_err(|message| runtime_error(Span { line: 1, column: 1 }, message))?;
        }
        let variables = self.last_variables.clone();
        Ok(Execution {
            variables,
            steps: self.steps,
        })
    }

    pub fn into_host(self) -> H {
        self.host
    }

    fn update_globals_from_frame(
        &mut self,
        variables: &BTreeMap<String, Value>,
        program: &Program,
    ) {
        for name in program.global_declarations.keys() {
            if let Some(value) = variables.get(name) {
                self.globals.insert(name.clone(), value.clone());
            }
        }
    }

    fn copy_globals_to_frame(&self, variables: &mut BTreeMap<String, Value>, program: &Program) {
        for name in program.global_declarations.keys() {
            if let Some(value) = self.globals.get(name) {
                variables.insert(name.clone(), value.clone());
            }
        }
    }

    fn run_algorithm(
        &mut self,
        name: &str,
        arguments: Vec<Value>,
        program: &Program,
        call_span: Span,
    ) -> Result<AlgorithmInvocation, RuntimeError> {
        if self.recursion >= 1024 {
            return Err(runtime_error(
                call_span,
                "algorithm recursion limit exceeded",
            ));
        }
        let algorithm = program
            .algorithms
            .get(&normalize(name))
            .ok_or_else(|| runtime_error(call_span, format!("unknown algorithm `{name}`")))?
            .clone();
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
        let result = (|| {
            let mut variables = self.globals.clone();
            for (parameter, value) in algorithm.parameters.iter().zip(arguments) {
                let value =
                    if parameter.mode == ParameterMode::Result && matches!(value, Value::Void) {
                        Value::Void
                    } else {
                        assign_value(value, &parameter.ty, call_span)?
                    };
                variables.insert(normalize(&parameter.name), value);
            }
            for (key, declaration) in &algorithm.declarations {
                if algorithm.body_declarations.contains(key) {
                    continue;
                }
                if variables.contains_key(key) {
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
            if !matches!(flow, Flow::Stop | Flow::Exit) {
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
                        variables.get(&normalize(&parameter.name)).cloned()
                    }
                })
                .collect();
            Ok(AlgorithmInvocation { value, outputs })
        })();
        self.recursion -= 1;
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
            .get(&normalize(name))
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

    fn execute_block(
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
                    for (name, declaration) in declarations {
                        variables.insert(name.clone(), undefined_value(&declaration.ty));
                        if let Some(initial) = &declaration.initial {
                            let value = self.evaluate(initial, variables, program, *span)?;
                            variables
                                .insert(name.clone(), assign_value(value, &declaration.ty, *span)?);
                        }
                    }
                    Flow::Continue
                }
                Stmt::Assign {
                    target,
                    value,
                    span,
                } => {
                    let result = self.evaluate(value, variables, program, *span)?;
                    if let Expr::Variable(name, _) = target {
                        if normalize(name) == algorithm.name {
                            if let Some(ty) = &algorithm.result {
                                variables
                                    .insert("знач".to_owned(), assign_value(result, ty, *span)?);
                                continue;
                            }
                        }
                        if algorithm
                            .declarations
                            .get(name)
                            .or_else(|| program.global_declarations.get(name))
                            .is_some_and(|declaration| declaration.constant)
                        {
                            return Err(runtime_error(
                                *span,
                                format!("cannot assign to constant `{name}`"),
                            ));
                        }
                    }
                    self.assign_target(target, result, algorithm, variables, program, *span)?;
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
                        let raw_value = if let Some(handle) = &file_handle {
                            self.host
                                .file_host()
                                .ok_or_else(|| {
                                    runtime_error(*span, "file input needs a configured file host")
                                })?
                                .file_request(FileRequest::Read {
                                    handle: handle.clone(),
                                })
                                .map_err(|message| runtime_error(*span, message))?
                        } else {
                            Value::String(
                                self.host
                                    .input()
                                    .map_err(|message| runtime_error(*span, message))?,
                            )
                        };
                        let values = split_input_values(&raw_value.to_string())
                            .map_err(|message| runtime_error(*span, message))?;
                        if values.len() < group.len() {
                            return Err(runtime_error(*span, "input line has too few values"));
                        }
                        for (target, raw) in group.into_iter().zip(values) {
                            let ty =
                                self.target_type(&target, algorithm, variables, program, *span)?;
                            let value = parse_input(&raw, &ty, *span)?;
                            self.assign_target(
                                &target, value, algorithm, variables, program, *span,
                            )?;
                        }
                    }
                    Flow::Continue
                }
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
                    Flow::Continue
                }
                Stmt::Newline { span } => {
                    self.host
                        .output("\n")
                        .map_err(|message| runtime_error(*span, message))?;
                    Flow::Continue
                }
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
                    )?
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
                    self.execute_block(
                        selected.unwrap_or(otherwise),
                        algorithm,
                        program,
                        variables,
                    )?
                }
                Stmt::While {
                    condition,
                    body,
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
                    }
                    Flow::Continue
                }
                Stmt::For {
                    name,
                    start,
                    end,
                    step,
                    body,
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
                        variables.insert(name.clone(), Value::Integer(value));
                        match self.execute_block(body, algorithm, program, variables)? {
                            Flow::Exit => break,
                            Flow::Continue => {}
                            flow => return Ok(flow),
                        }
                        let Some(next) = value.checked_add(step) else {
                            return Err(runtime_error(*span, "counted-loop value overflowed"));
                        };
                        if !(i32::MIN..=i32::MAX).contains(&next) {
                            return Err(runtime_error(
                                *span,
                                "counted-loop value is outside the Kumir integer range",
                            ));
                        }
                        value = next;
                    }
                    Flow::Continue
                }
                Stmt::Repeat { count, body, span } => {
                    let count = integer(self.evaluate(count, variables, program, *span)?, *span)?;
                    for _ in 0..count.max(0) {
                        self.tick(*span)?;
                        match self.execute_block(body, algorithm, program, variables)? {
                            Flow::Exit => break,
                            Flow::Continue => {}
                            flow => return Ok(flow),
                        }
                    }
                    Flow::Continue
                }
                Stmt::RepeatUntil {
                    body,
                    condition,
                    span,
                } => loop {
                    self.tick(*span)?;
                    match self.execute_block(body, algorithm, program, variables)? {
                        Flow::Exit => break Flow::Continue,
                        Flow::Continue => {}
                        flow => return Ok(flow),
                    }
                    if truthy(self.evaluate(condition, variables, program, *span)?, *span)? {
                        break Flow::Continue;
                    }
                },
                Stmt::Loop { body, span } => loop {
                    self.tick(*span)?;
                    match self.execute_block(body, algorithm, program, variables)? {
                        Flow::Exit => break Flow::Continue,
                        Flow::Continue => {}
                        flow => return Ok(flow),
                    }
                },
                Stmt::Exit { .. } => return Ok(Flow::Exit),
                Stmt::Assert { condition, span } => {
                    if !truthy(self.evaluate(condition, variables, program, *span)?, *span)? {
                        return Err(runtime_error(*span, "assertion failed"));
                    }
                    Flow::Continue
                }
                Stmt::Stop { .. } => {
                    self.stopped = true;
                    return Ok(Flow::Stop);
                }
                Stmt::Pause { span } => {
                    self.host
                        .pause()
                        .map_err(|message| runtime_error(*span, message))?;
                    Flow::Continue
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
                    } else if program.algorithms.contains_key(&normalize(name)) {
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

    fn evaluate(
        &mut self,
        expr: &Expr,
        variables: &mut BTreeMap<String, Value>,
        program: &Program,
        span: Span,
    ) -> Result<Value, RuntimeError> {
        match expr {
            Expr::Literal(value) => Ok(value.clone()),
            Expr::Variable(name, location) => {
                if let Some(value) = variables.get(name) {
                    if matches!(value, Value::Void) {
                        return Err(runtime_error(
                            *location,
                            format!("`{name}` has not been assigned a value"),
                        ));
                    }
                    return Ok(value.clone());
                }
                if let Some(base) = negated_logical_name(name) {
                    if let Some(Value::Boolean(value)) = variables.get(&base) {
                        return Ok(Value::Boolean(!value));
                    }
                    return Err(runtime_error(
                        *location,
                        format!("`{name}` does not negate a logical variable"),
                    ));
                }
                Err(runtime_error(
                    *location,
                    format!("undefined variable `{name}`"),
                ))
            }
            Expr::Index(target, indices) => {
                let array = self.evaluate(target, variables, program, span)?;
                let indices = indices
                    .iter()
                    .map(|i| {
                        self.evaluate(i, variables, program, span)
                            .and_then(|v| integer(v, span))
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                let value = get_index(array, &indices, span)?;
                if matches!(value, Value::Void) {
                    return Err(runtime_error(
                        span,
                        "table element has not been assigned a value",
                    ));
                }
                Ok(value)
            }
            Expr::Slice(target, start, end) => {
                let target = self.evaluate(target, variables, program, span)?;
                let start = integer(self.evaluate(start, variables, program, span)?, span)?;
                let end = integer(self.evaluate(end, variables, program, span)?, span)?;
                let Value::String(text) = target else {
                    return Err(runtime_error(span, "string slice requires a text value"));
                };
                if start < 1 || end < start {
                    return Err(runtime_error(span, "string slice is outside its bounds"));
                }
                let start = usize::try_from(start - 1)
                    .map_err(|_| runtime_error(span, "string slice is outside its bounds"))?;
                let end = usize::try_from(end)
                    .map_err(|_| runtime_error(span, "string slice is outside its bounds"))?;
                let (byte_start, byte_end) = string_byte_range(&text, start, end)
                    .ok_or_else(|| runtime_error(span, "string slice is outside its bounds"))?;
                Ok(Value::String(text[byte_start..byte_end].to_owned()))
            }
            Expr::Call(name, arguments) => {
                if let Some(value) =
                    self.call_by_reference_builtin(name, arguments, None, variables, program, span)?
                {
                    return Ok(value);
                }
                let values = arguments
                    .iter()
                    .map(|arg| self.evaluate(arg, variables, program, span))
                    .collect::<Result<Vec<_>, _>>()?;
                if program.algorithms.contains_key(&normalize(name)) {
                    let callee = &program.algorithms[&normalize(name)];
                    if callee
                        .parameters
                        .iter()
                        .any(|parameter| parameter.mode != ParameterMode::Argument)
                    {
                        return Err(runtime_error(
                            span,
                            "result parameters of user algorithms require a statement call",
                        ));
                    }
                    self.update_globals_from_frame(variables, program);
                    let invocation = self.run_algorithm(name, values, program, span)?;
                    self.copy_globals_to_frame(variables, program);
                    Ok(invocation.value)
                } else if program.modules.contains(&Module::Files) && is_file_builtin(name) {
                    self.call_file(name, values, span)
                } else {
                    self.call_builtin(name, values, program, span)
                }
            }
            Expr::ModuleCall(module, name, arguments) => {
                let values = arguments
                    .iter()
                    .map(|arg| self.evaluate(arg, variables, program, span))
                    .collect::<Result<Vec<_>, _>>()?;
                self.call_module(*module, name, values, program, span)
            }
            Expr::Unary(op, value) => {
                let value = self.evaluate(value, variables, program, span)?;
                match (op, value) {
                    (UnaryOp::Negate, Value::Integer(value)) => value
                        .checked_neg()
                        .map(Value::Integer)
                        .ok_or_else(|| runtime_error(span, "integer negation overflowed")),
                    (UnaryOp::Negate, Value::Real(value)) => Ok(Value::Real(-value)),
                    (UnaryOp::Negate, Value::Complex(value)) => Ok(Value::Complex(Complex {
                        real: -value.real,
                        imaginary: -value.imaginary,
                    })),
                    (UnaryOp::Positive, value @ (Value::Integer(_) | Value::Real(_))) => Ok(value),
                    (UnaryOp::Positive, value @ Value::Complex(_)) => Ok(value),
                    (UnaryOp::Not, Value::Boolean(value)) => Ok(Value::Boolean(!value)),
                    (UnaryOp::Not, _) => Err(runtime_error(span, "`не` requires a logical value")),
                    _ => Err(runtime_error(span, "unary sign requires a numeric value")),
                }
            }
            Expr::Binary(left, op, right) => {
                let left = self.evaluate(left, variables, program, span)?;
                let right = self.evaluate(right, variables, program, span)?;
                eval_binary(left, *op, right, span)
            }
        }
    }

    fn call_module(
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

    fn call_module_statement(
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

    fn call_builtin(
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

    fn call_file(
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

    fn call_by_reference_builtin(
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
            if !matches!(old, Value::Boolean(_)) {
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

    fn file_request(
        &mut self,
        request: &FileExpr,
        variables: &mut BTreeMap<String, Value>,
        program: &Program,
        span: Span,
    ) -> Result<Value, RuntimeError> {
        let evaluated = |expr: &Expr, variables: &mut BTreeMap<String, Value>, this: &mut Self| {
            this.evaluate(expr, variables, program, span)
        };
        let FileExpr::Call(name, arguments) = request;
        let values = arguments
            .iter()
            .map(|arg| evaluated(arg, variables, self))
            .collect::<Result<Vec<_>, _>>()?;
        self.call_file(name, values, span)
    }

    fn target_type(
        &self,
        target: &Expr,
        algorithm: &Algorithm,
        _variables: &BTreeMap<String, Value>,
        program: &Program,
        span: Span,
    ) -> Result<Type, RuntimeError> {
        match target {
            Expr::Variable(name, _) => algorithm
                .declarations
                .get(name)
                .or_else(|| program.global_declarations.get(name))
                .map(|d| d.ty.clone())
                .ok_or_else(|| runtime_error(span, format!("undefined variable `{name}`"))),
            Expr::Index(array, indices) => {
                let Expr::Variable(name, _) = array.as_ref() else {
                    return Err(runtime_error(
                        span,
                        "indexed target must be a table variable",
                    ));
                };
                let declaration = algorithm
                    .declarations
                    .get(name)
                    .or_else(|| program.global_declarations.get(name))
                    .ok_or_else(|| runtime_error(span, format!("undefined variable `{name}`")))?;
                let Type::Table { element, bounds } = &declaration.ty else {
                    return Err(runtime_error(span, "indexed target is not a table"));
                };
                if indices.len() > bounds.len() {
                    return Err(runtime_error(span, "too many table indices"));
                }
                if indices.len() == bounds.len() {
                    Ok((**element).clone())
                } else {
                    Ok(Type::Table {
                        element: element.clone(),
                        bounds: bounds[indices.len()..].to_vec(),
                    })
                }
            }
            _ => Err(runtime_error(
                span,
                "input target must be a variable or table element",
            )),
        }
    }

    fn assign_target(
        &mut self,
        target: &Expr,
        value: Value,
        algorithm: &Algorithm,
        variables: &mut BTreeMap<String, Value>,
        program: &Program,
        span: Span,
    ) -> Result<(), RuntimeError> {
        match target {
            Expr::Variable(name, _) => {
                let declaration = algorithm
                    .declarations
                    .get(name)
                    .or_else(|| program.global_declarations.get(name))
                    .ok_or_else(|| runtime_error(span, format!("undefined variable `{name}`")))?;
                if declaration.constant {
                    return Err(runtime_error(
                        span,
                        format!("cannot assign to constant `{name}`"),
                    ));
                }
                variables.insert(name.clone(), assign_value(value, &declaration.ty, span)?);
                Ok(())
            }
            Expr::Index(array_expr, index_exprs) => {
                let Expr::Variable(name, _) = array_expr.as_ref() else {
                    return Err(runtime_error(
                        span,
                        "table assignment target must be a table variable",
                    ));
                };
                let declaration = algorithm
                    .declarations
                    .get(name)
                    .or_else(|| program.global_declarations.get(name))
                    .ok_or_else(|| runtime_error(span, format!("undefined variable `{name}`")))?;
                if declaration.constant {
                    return Err(runtime_error(
                        span,
                        format!("cannot assign to constant `{name}`"),
                    ));
                }
                let mut indices = Vec::new();
                for index in index_exprs {
                    indices.push(integer(
                        self.evaluate(index, variables, program, span)?,
                        span,
                    )?);
                }
                let Some(Value::Table(mut table)) = variables.remove(name) else {
                    return Err(runtime_error(span, format!("`{name}` is not a table")));
                };
                let result = set_index(&mut table, &indices, value, span);
                variables.insert(name.clone(), Value::Table(table));
                result
            }
            _ => Err(runtime_error(
                span,
                "assignment target must be a variable or table element",
            )),
        }
    }

    fn tick(&mut self, span: Span) -> Result<(), RuntimeError> {
        self.steps += 1;
        if self.steps > MAX_STEPS {
            Err(runtime_error(span, "execution step limit exceeded"))
        } else {
            Ok(())
        }
    }

    fn ensure_module_context(
        &self,
        module: Module,
        name: &str,
        span: Span,
    ) -> Result<(), RuntimeError> {
        let name = normalize(name);
        let teacher_only = match module {
            Module::Robot | Module::IsometricRobot => name.starts_with("@@"),
            Module::Draftsman => name == "@есть отрезок в области",
            _ => false,
        };
        if teacher_only && self.execution_context != ExecutionContext::HiddenTeacherCode {
            return Err(runtime_error(
                span,
                format!(
                    "`{name}` is available only in hidden teacher code for module `{}`",
                    module.canonical_name()
                ),
            ));
        }
        Ok(())
    }
}
