use super::*;

pub struct Interpreter<H: Host> {
    host: H,
    steps: usize,
}

impl<H: Host> Interpreter<H> {
    pub fn new(host: H) -> Self {
        Self { host, steps: 0 }
    }

    pub fn run(&mut self, program: &Program) -> Result<Execution, RuntimeError> {
        self.steps = 0;
        let mut variables = program
            .declarations
            .iter()
            .map(|(name, ty)| {
                (
                    name.clone(),
                    match ty {
                        Type::Integer => Value::Integer(0),
                        Type::Real => Value::Real(0.0),
                    },
                )
            })
            .collect::<BTreeMap<_, _>>();
        self.execute_block(&program.body, program, &mut variables)?;
        Ok(Execution {
            variables,
            steps: self.steps,
        })
    }

    pub fn into_host(self) -> H {
        self.host
    }

    fn execute_block(
        &mut self,
        statements: &[Stmt],
        program: &Program,
        variables: &mut BTreeMap<String, Value>,
    ) -> Result<(), RuntimeError> {
        for statement in statements {
            self.tick(statement_span(statement))?;
            match statement {
                Stmt::Assign { name, value, span } => {
                    let result = self.evaluate(value, variables, *span)?;
                    let declared = program.declarations.get(name).ok_or_else(|| {
                        runtime_error(*span, format!("undefined variable `{name}`"))
                    })?;
                    let result = coerce_for_assignment(result, *declared, *span)?;
                    variables.insert(name.clone(), result);
                }
                Stmt::Input { names, span } => {
                    for name in names {
                        let raw = self
                            .host
                            .input()
                            .map_err(|message| runtime_error(*span, message))?;
                        let declared = program.declarations.get(name).ok_or_else(|| {
                            runtime_error(*span, format!("undefined variable `{name}`"))
                        })?;
                        let value = match declared {
                            Type::Integer => Value::Integer(raw.trim().parse().map_err(|_| {
                                runtime_error(
                                    *span,
                                    format!("input for `{name}` is not an integer"),
                                )
                            })?),
                            Type::Real => Value::Real(raw.trim().parse().map_err(|_| {
                                runtime_error(
                                    *span,
                                    format!("input for `{name}` is not a real number"),
                                )
                            })?),
                        };
                        variables.insert(name.clone(), value);
                    }
                }
                Stmt::Output { values, span } => {
                    let mut rendered = Vec::with_capacity(values.len());
                    for expr in values {
                        rendered.push(self.evaluate(expr, variables, *span)?.to_string());
                    }
                    self.host
                        .output(&rendered.join(" "))
                        .map_err(|message| runtime_error(*span, message))?;
                }
                Stmt::If {
                    condition,
                    then_body,
                    else_body,
                    span,
                } => {
                    let branch = match self.evaluate(condition, variables, *span)? {
                        Value::Boolean(true) => then_body,
                        Value::Boolean(false) => else_body,
                        _ => return Err(runtime_error(*span, "condition must be a comparison")),
                    };
                    self.execute_block(branch, program, variables)?;
                }
                Stmt::While {
                    condition,
                    body,
                    span,
                } => loop {
                    self.tick(*span)?;
                    match self.evaluate(condition, variables, *span)? {
                        Value::Boolean(true) => self.execute_block(body, program, variables)?,
                        Value::Boolean(false) => break,
                        _ => {
                            return Err(runtime_error(
                                *span,
                                "loop condition must be a comparison",
                            ));
                        }
                    }
                },
                Stmt::For {
                    name,
                    start,
                    end,
                    step,
                    body,
                    span,
                } => {
                    if program.declarations.get(name) != Some(&Type::Integer) {
                        return Err(runtime_error(
                            *span,
                            "counted-loop variable must be declared with `цел`",
                        ));
                    }
                    let start = integer_value(self.evaluate(start, variables, *span)?, *span)?;
                    let end = integer_value(self.evaluate(end, variables, *span)?, *span)?;
                    let step = integer_value(self.evaluate(step, variables, *span)?, *span)?;
                    if step == 0 {
                        return Err(runtime_error(*span, "counted-loop step cannot be zero"));
                    }
                    let mut value = start;
                    while if step > 0 { value <= end } else { value >= end } {
                        self.tick(*span)?;
                        variables.insert(name.clone(), Value::Integer(value));
                        self.execute_block(body, program, variables)?;
                        let Some(next) = value.checked_add(step) else {
                            return Err(runtime_error(*span, "counted-loop value overflowed"));
                        };
                        value = next;
                    }
                }
                Stmt::Executor { command, span } => {
                    let executor_kind = program.executor.ok_or_else(|| {
                        runtime_error(*span, "executor command requires `использовать`")
                    })?;
                    let command = match command {
                        ExecutorCommandExpr::PaintCell => ExecutorCommand::PaintCell,
                        ExecutorCommandExpr::MoveUp => ExecutorCommand::MoveUp,
                        ExecutorCommandExpr::PenDown => ExecutorCommand::PenDown,
                        ExecutorCommandExpr::PenUp => ExecutorCommand::PenUp,
                        ExecutorCommandExpr::MoveVector(x, y) => ExecutorCommand::MoveVector {
                            x: number_value(self.evaluate(x, variables, *span)?, *span)?,
                            y: number_value(self.evaluate(y, variables, *span)?, *span)?,
                        },
                    };
                    let executor = self.host.executor_host().ok_or_else(|| {
                        runtime_error(
                            *span,
                            "this program requires a configured Kumir executor host",
                        )
                    })?;
                    executor
                        .execute(executor_kind, command)
                        .map_err(|message| runtime_error(*span, message))?;
                }
            }
        }
        Ok(())
    }

    fn evaluate(
        &self,
        expr: &Expr,
        variables: &BTreeMap<String, Value>,
        span: Span,
    ) -> Result<Value, RuntimeError> {
        match expr {
            Expr::Integer(value) => Ok(Value::Integer(*value)),
            Expr::Real(value) => Ok(Value::Real(*value)),
            Expr::Variable(name, location) => variables.get(name).cloned().ok_or_else(|| {
                runtime_error(
                    Span {
                        column: location.column,
                        ..span
                    },
                    format!("undefined variable `{name}`"),
                )
            }),
            Expr::UnaryMinus(value) => match self.evaluate(value, variables, span)? {
                Value::Integer(value) => value
                    .checked_neg()
                    .map(Value::Integer)
                    .ok_or_else(|| runtime_error(span, "integer negation overflowed")),
                Value::Real(value) => Ok(Value::Real(-value)),
                Value::Boolean(_) => Err(runtime_error(span, "cannot negate a logical value")),
            },
            Expr::Binary(left, op, right) => {
                let left = self.evaluate(left, variables, span)?;
                let right = self.evaluate(right, variables, span)?;
                evaluate_binary(left, *op, right, span)
            }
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
}

fn evaluate_binary(
    left: Value,
    op: BinaryOp,
    right: Value,
    span: Span,
) -> Result<Value, RuntimeError> {
    if matches!(
        op,
        BinaryOp::Equal
            | BinaryOp::NotEqual
            | BinaryOp::Less
            | BinaryOp::LessEqual
            | BinaryOp::Greater
            | BinaryOp::GreaterEqual
    ) {
        let (left, right) = (number_value(left, span)?, number_value(right, span)?);
        let result = match op {
            BinaryOp::Equal => left == right,
            BinaryOp::NotEqual => left != right,
            BinaryOp::Less => left < right,
            BinaryOp::LessEqual => left <= right,
            BinaryOp::Greater => left > right,
            BinaryOp::GreaterEqual => left >= right,
            _ => unreachable!(),
        };
        return Ok(Value::Boolean(result));
    }

    match (left, right) {
        (Value::Integer(a), Value::Integer(b)) => match op {
            BinaryOp::Add => a.checked_add(b).map(Value::Integer),
            BinaryOp::Subtract => a.checked_sub(b).map(Value::Integer),
            BinaryOp::Multiply => a.checked_mul(b).map(Value::Integer),
            BinaryOp::Divide => {
                if b == 0 {
                    return Err(runtime_error(span, "division by zero"));
                }
                Some(Value::Real(a as f64 / b as f64))
            }
            _ => None,
        }
        .ok_or_else(|| runtime_error(span, "integer arithmetic overflowed")),
        (a, b) if is_number(&a) && is_number(&b) => {
            let (a, b) = (number_value(a, span)?, number_value(b, span)?);
            match op {
                BinaryOp::Add => Ok(Value::Real(a + b)),
                BinaryOp::Subtract => Ok(Value::Real(a - b)),
                BinaryOp::Multiply => Ok(Value::Real(a * b)),
                BinaryOp::Divide if b != 0.0 => Ok(Value::Real(a / b)),
                BinaryOp::Divide => Err(runtime_error(span, "division by zero")),
                _ => Err(runtime_error(span, "invalid arithmetic operation")),
            }
        }
        _ => Err(runtime_error(span, "arithmetic requires numeric values")),
    }
}

fn coerce_for_assignment(value: Value, ty: Type, span: Span) -> Result<Value, RuntimeError> {
    match (ty, value) {
        (Type::Integer, value @ Value::Integer(_)) => Ok(value),
        (Type::Real, Value::Integer(value)) => Ok(Value::Real(value as f64)),
        (Type::Real, value @ Value::Real(_)) => Ok(value),
        (Type::Integer, Value::Real(_)) => Err(runtime_error(
            span,
            "real value cannot be assigned to `цел`",
        )),
        (_, Value::Boolean(_)) => Err(runtime_error(
            span,
            "logical value cannot be assigned to a numeric variable",
        )),
    }
}

fn number_value(value: Value, span: Span) -> Result<f64, RuntimeError> {
    match value {
        Value::Integer(value) => Ok(value as f64),
        Value::Real(value) => Ok(value),
        Value::Boolean(_) => Err(runtime_error(span, "expected a numeric value")),
    }
}

fn integer_value(value: Value, span: Span) -> Result<i64, RuntimeError> {
    match value {
        Value::Integer(value) => Ok(value),
        _ => Err(runtime_error(
            span,
            "counted-loop bounds and step must be integers",
        )),
    }
}

fn is_number(value: &Value) -> bool {
    matches!(value, Value::Integer(_) | Value::Real(_))
}

fn statement_span(statement: &Stmt) -> Span {
    match statement {
        Stmt::Assign { span, .. }
        | Stmt::Input { span, .. }
        | Stmt::Output { span, .. }
        | Stmt::If { span, .. }
        | Stmt::While { span, .. }
        | Stmt::For { span, .. }
        | Stmt::Executor { span, .. } => *span,
    }
}
