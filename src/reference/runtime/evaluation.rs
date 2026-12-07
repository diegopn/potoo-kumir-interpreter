use super::*;

impl<H: Host> Interpreter<H> {
    pub(super) fn evaluate(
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
}
