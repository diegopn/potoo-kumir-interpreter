use super::*;

pub(in crate::reference) fn eval_binary(
    left: Value,
    op: BinaryOp,
    right: Value,
    span: Span,
) -> Result<Value, RuntimeError> {
    use BinaryOp::*;
    if let (Value::File(a), Value::File(b)) = (&left, &right) {
        if matches!(op, Equal | NotEqual) {
            return Ok(Value::Boolean(if op == Equal { a == b } else { a != b }));
        }
    }
    if matches!(
        op,
        Equal | NotEqual | Less | LessEqual | Greater | GreaterEqual
    ) {
        let ordering = compare_values(&left, &right)
            .ok_or_else(|| runtime_error(span, "values cannot be compared"))?;
        return Ok(Value::Boolean(match op {
            Equal => ordering.is_eq(),
            NotEqual => !ordering.is_eq(),
            Less => ordering.is_lt(),
            LessEqual => !ordering.is_gt(),
            Greater => ordering.is_gt(),
            GreaterEqual => !ordering.is_lt(),
            _ => false,
        }));
    }
    match (left, right) {
        (Value::Boolean(a), Value::Boolean(b)) => match op {
            And => Ok(Value::Boolean(a && b)),
            Or => Ok(Value::Boolean(a || b)),
            _ => Err(runtime_error(
                span,
                "logical values support only `и` and `или`",
            )),
        },
        (Value::String(a), Value::String(b)) if op == Add => Ok(Value::String(a + &b)),
        (Value::Character(a), Value::Character(b)) if op == Add => {
            Ok(Value::String(format!("{a}{b}")))
        }
        (Value::Complex(a), Value::Complex(b)) => match op {
            Add => Ok(Value::Complex(Complex {
                real: a.real + b.real,
                imaginary: a.imaginary + b.imaginary,
            })),
            Subtract => Ok(Value::Complex(Complex {
                real: a.real - b.real,
                imaginary: a.imaginary - b.imaginary,
            })),
            Multiply => Ok(Value::Complex(Complex {
                real: a.real * b.real - a.imaginary * b.imaginary,
                imaginary: a.real * b.imaginary + a.imaginary * b.real,
            })),
            Divide if b.real != 0.0 || b.imaginary != 0.0 => {
                let d = b.real * b.real + b.imaginary * b.imaginary;
                Ok(Value::Complex(Complex {
                    real: (a.real * b.real + a.imaginary * b.imaginary) / d,
                    imaginary: (a.imaginary * b.real - a.real * b.imaginary) / d,
                }))
            }
            Divide => Err(runtime_error(span, "division by zero")),
            _ => Err(runtime_error(span, "unsupported complex operation")),
        },
        (Value::Complex(a), b) if is_numeric(&b) => complex_binary(
            a,
            Complex {
                real: number_f64(b, span)?,
                imaginary: 0.0,
            },
            op,
            span,
        ),
        (a, Value::Complex(b)) if is_numeric(&a) => complex_binary(
            Complex {
                real: number_f64(a, span)?,
                imaginary: 0.0,
            },
            b,
            op,
            span,
        ),
        (a, b) if is_numeric(&a) && is_numeric(&b) => numeric_binary(a, b, op, span),
        _ => Err(runtime_error(
            span,
            "incompatible values for this operation",
        )),
    }
}

pub(in crate::reference) fn complex_binary(
    a: Complex,
    b: Complex,
    op: BinaryOp,
    span: Span,
) -> Result<Value, RuntimeError> {
    use BinaryOp::*;
    match op {
        Add => Ok(Value::Complex(Complex {
            real: a.real + b.real,
            imaginary: a.imaginary + b.imaginary,
        })),
        Subtract => Ok(Value::Complex(Complex {
            real: a.real - b.real,
            imaginary: a.imaginary - b.imaginary,
        })),
        Multiply => Ok(Value::Complex(Complex {
            real: a.real * b.real - a.imaginary * b.imaginary,
            imaginary: a.real * b.imaginary + a.imaginary * b.real,
        })),
        Divide if b.real != 0.0 || b.imaginary != 0.0 => {
            let d = b.real * b.real + b.imaginary * b.imaginary;
            Ok(Value::Complex(Complex {
                real: (a.real * b.real + a.imaginary * b.imaginary) / d,
                imaginary: (a.imaginary * b.real - a.real * b.imaginary) / d,
            }))
        }
        Divide => Err(runtime_error(span, "division by zero")),
        _ => Err(runtime_error(span, "unsupported complex operation")),
    }
}

pub(in crate::reference) fn numeric_binary(
    a: Value,
    b: Value,
    op: BinaryOp,
    span: Span,
) -> Result<Value, RuntimeError> {
    let ai = matches!(&a, Value::Integer(_));
    let bi = matches!(&b, Value::Integer(_));
    let x = number_f64(a.clone(), span)?;
    let y = number_f64(b.clone(), span)?;
    use BinaryOp::*;
    if ai && bi && matches!(op, Add | Subtract | Multiply | IntegerDivide | Modulo) {
        let (a, b) = (integer(a, span)?, integer(b, span)?);
        let result = match op {
            Add => a.checked_add(b),
            Subtract => a.checked_sub(b),
            Multiply => a.checked_mul(b),
            IntegerDivide if b > 0 => Some(a.div_euclid(b)),
            Modulo if b > 0 => Some(a.rem_euclid(b)),
            IntegerDivide | Modulo => {
                return Err(runtime_error(span, "integer divisor must be positive"));
            }
            _ => None,
        };
        return result
            .filter(|v| (i32::MIN..=i32::MAX).contains(v))
            .map(Value::Integer)
            .ok_or_else(|| {
                runtime_error(span, "integer arithmetic is outside the Kumir 32-bit range")
            });
    }
    match op {
        Add => Ok(Value::Real(x + y)),
        Subtract => Ok(Value::Real(x - y)),
        Multiply => Ok(Value::Real(x * y)),
        Divide if y != 0.0 => Ok(Value::Real(x / y)),
        Divide => Err(runtime_error(span, "division by zero")),
        IntegerDivide | Modulo => Err(runtime_error(span, "integer division requires integers")),
        Power => Ok(Value::Real(x.powf(y))),
        _ => Err(runtime_error(span, "invalid numeric operator")),
    }
}

pub(in crate::reference) fn compare_values(a: &Value, b: &Value) -> Option<std::cmp::Ordering> {
    match (a, b) {
        (Value::Integer(a), Value::Integer(b))
        | (Value::KeyCode(a), Value::KeyCode(b))
        | (Value::Integer(a), Value::KeyCode(b))
        | (Value::KeyCode(a), Value::Integer(b)) => Some(a.cmp(b)),
        (Value::Real(a), Value::Real(b)) => a.partial_cmp(b),
        (Value::Integer(a), Value::Real(b)) => (*a as f64).partial_cmp(b),
        (Value::Real(a), Value::Integer(b)) => a.partial_cmp(&(*b as f64)),
        (Value::Boolean(a), Value::Boolean(b)) => Some(a.cmp(b)),
        (Value::Character(a), Value::Character(b)) => Some(a.cmp(b)),
        (Value::String(a), Value::String(b)) | (Value::Color(a), Value::Color(b)) => Some(a.cmp(b)),
        _ => None,
    }
}

pub(in crate::reference) fn values_equal(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Integer(a), Value::Integer(b)) | (Value::KeyCode(a), Value::KeyCode(b)) => a == b,
        (Value::Integer(a), Value::KeyCode(b)) | (Value::KeyCode(a), Value::Integer(b)) => a == b,
        (Value::Real(a), Value::Real(b)) => a == b,
        (Value::Boolean(a), Value::Boolean(b)) => a == b,
        (Value::Character(a), Value::Character(b)) => a == b,
        (Value::String(a), Value::String(b))
        | (Value::Color(a), Value::Color(b))
        | (Value::File(a), Value::File(b)) => a == b,
        (Value::Complex(a), Value::Complex(b)) => a.real == b.real && a.imaginary == b.imaginary,
        (Value::Table(a), Value::Table(b)) => a == b,
        (Value::Void, Value::Void) => true,
        (Value::Integer(a), Value::Real(b)) => *a as f64 == *b,
        (Value::Real(a), Value::Integer(b)) => *a == *b as f64,
        _ => false,
    }
}
pub(in crate::reference) fn is_numeric(v: &Value) -> bool {
    matches!(v, Value::Integer(_) | Value::Real(_))
}
pub(in crate::reference) fn number_f64(v: Value, span: Span) -> Result<f64, RuntimeError> {
    match v {
        Value::Integer(v) => Ok(v as f64),
        Value::Real(v) => Ok(v),
        _ => Err(runtime_error(span, "expected a numeric value")),
    }
}
pub(in crate::reference) fn integer(v: Value, span: Span) -> Result<i32, RuntimeError> {
    match v {
        Value::Integer(v) => Ok(v),
        _ => Err(runtime_error(span, "expected an integer value")),
    }
}
pub(in crate::reference) fn checked_real_integer(
    v: f64,
    span: Span,
) -> Result<Value, RuntimeError> {
    if !v.is_finite() || v < i32::MIN as f64 || v > i32::MAX as f64 {
        Err(runtime_error(
            span,
            "integer result is outside the Kumir 32-bit range",
        ))
    } else {
        Ok(Value::Integer(v as i32))
    }
}
pub(in crate::reference) fn truthy(v: Value, span: Span) -> Result<bool, RuntimeError> {
    match v {
        Value::Boolean(v) => Ok(v),
        _ => Err(runtime_error(span, "condition must have logical type")),
    }
}
