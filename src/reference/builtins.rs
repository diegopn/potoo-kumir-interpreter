fn is_builtin(name: &str, profile: Profile, modules: &[Module]) -> bool {
    let name = normalize(name);
    let common = [
        "цел",
        "вещ",
        "лог",
        "abs",
        "iabs",
        "sign",
        "sqrt",
        "sin",
        "cos",
        "tg",
        "ctg",
        "arcsin",
        "arccos",
        "arctg",
        "arcctg",
        "ln",
        "lg",
        "exp",
        "min",
        "max",
        "imin",
        "imax",
        "div",
        "mod",
        "int",
        "rnd",
        "rand",
        "irnd",
        "irand",
        "максцел",
        "максвещ",
        "длин",
        "код",
        "юникод",
        "символ",
        "юнисимвол",
        "цел_в_лит",
        "вещ_в_лит",
        "лит_в_вещ",
        "лит_в_цел",
        "время",
        "ждать",
    ];
    common.contains(&name.as_str())
        || (modules.contains(&Module::ComplexNumbers) && matches!(name.as_str(), "re" | "im"))
        || (modules.contains(&Module::Strings) && is_string_module_builtin(&name))
        || (profile == Profile::HighGrade && is_string_module_builtin(&name))
}

fn is_string_module_builtin(name: &str) -> bool {
    [
        "верний регистр",
        "нижний регистр",
        "позиция",
        "поз",
        "позиция после",
        "поз после",
        "вставить",
        "заменить",
        "удалить",
    ]
    .contains(&normalize(name).as_str())
}

fn builtin(
    name: &str,
    args: Vec<Value>,
    _profile: Profile,
    span: Span,
) -> Result<Value, RuntimeError> {
    let name = normalize(name);
    let arity = |expected: usize| {
        if args.len() == expected {
            Ok(())
        } else {
            Err(runtime_error(
                span,
                format!(
                    "`{name}` expects {expected} argument(s), got {}",
                    args.len()
                ),
            ))
        }
    };
    let numeric = |index: usize| -> Result<f64, RuntimeError> {
        args.get(index)
            .cloned()
            .ok_or_else(|| runtime_error(span, "missing argument"))
            .and_then(|v| number_f64(v, span))
    };
    match name.as_str() {
        "цел" => {
            if args.len() == 2 {
                return fallback_integer(args[0].clone(), args[1].clone(), span);
            }
            arity(1)?;
            checked_real_integer(numeric(0)?.trunc(), span)
        }
        "вещ" => {
            if args.len() == 2 {
                return fallback_real(args[0].clone(), args[1].clone(), span);
            }
            arity(1)?;
            Ok(Value::Real(numeric(0)?))
        }
        "лог" => {
            arity(2)?;
            match normalize(&args[0].to_string()).as_str() {
                "да" | "1" | "истина" => Ok(Value::Boolean(true)),
                "нет" | "0" | "ложь" => Ok(Value::Boolean(false)),
                _ => assign_value(args[1].clone(), &Type::Boolean, span),
            }
        }
        "abs" => {
            arity(1)?;
            Ok(Value::Real(numeric(0)?.abs()))
        }
        "iabs" => {
            arity(1)?;
            integer(args[0].clone(), span)?
                .checked_abs()
                .map(Value::Integer)
                .ok_or_else(|| runtime_error(span, "integer absolute value overflowed"))
        }
        "sign" => {
            arity(1)?;
            let v = numeric(0)?;
            Ok(Value::Integer(if v < 0.0 {
                -1
            } else if v > 0.0 {
                1
            } else {
                0
            }))
        }
        "min" | "max" => {
            arity(2)?;
            Ok(Value::Real(if name == "min" {
                numeric(0)?.min(numeric(1)?)
            } else {
                numeric(0)?.max(numeric(1)?)
            }))
        }
        "imin" | "imax" => {
            arity(2)?;
            let (a, b) = (
                integer(args[0].clone(), span)?,
                integer(args[1].clone(), span)?,
            );
            Ok(Value::Integer(if name == "imin" {
                a.min(b)
            } else {
                a.max(b)
            }))
        }
        "div" | "mod" => {
            arity(2)?;
            let (a, b) = (
                integer(args[0].clone(), span)?,
                integer(args[1].clone(), span)?,
            );
            if b == 0 {
                return Err(runtime_error(span, "division by zero"));
            };
            let result = if name == "div" {
                a.checked_div(b)
            } else {
                a.checked_rem(b)
            };
            result
                .map(Value::Integer)
                .ok_or_else(|| runtime_error(span, "integer division is outside the Kumir range"))
        }
        "int" => {
            arity(1)?;
            checked_real_integer(numeric(0)?.floor(), span)
        }
        "sqrt" => {
            arity(1)?;
            let v = numeric(0)?;
            if v < 0.0 {
                Err(runtime_error(span, "square root of a negative value"))
            } else {
                Ok(Value::Real(v.sqrt()))
            }
        }
        "sin" => {
            arity(1)?;
            Ok(Value::Real(numeric(0)?.sin()))
        }
        "cos" => {
            arity(1)?;
            Ok(Value::Real(numeric(0)?.cos()))
        }
        "tg" => {
            arity(1)?;
            Ok(Value::Real(numeric(0)?.tan()))
        }
        "ctg" => {
            arity(1)?;
            let v = numeric(0)?.tan();
            if v == 0.0 {
                Err(runtime_error(
                    span,
                    "cotangent is undefined at this argument",
                ))
            } else {
                Ok(Value::Real(1.0 / v))
            }
        }
        "arcsin" => {
            arity(1)?;
            Ok(Value::Real(numeric(0)?.asin()))
        }
        "arccos" => {
            arity(1)?;
            Ok(Value::Real(numeric(0)?.acos()))
        }
        "arctg" => {
            arity(1)?;
            Ok(Value::Real(numeric(0)?.atan()))
        }
        "arcctg" => {
            arity(1)?;
            Ok(Value::Real(
                std::f64::consts::FRAC_PI_2 - numeric(0)?.atan(),
            ))
        }
        "ln" => {
            arity(1)?;
            Ok(Value::Real(numeric(0)?.ln()))
        }
        "lg" => {
            arity(1)?;
            Ok(Value::Real(numeric(0)?.log10()))
        }
        "exp" => {
            arity(1)?;
            Ok(Value::Real(numeric(0)?.exp()))
        }
        "длин" => {
            arity(1)?;
            match &args[0] {
                Value::String(v) => Ok(Value::Integer(v.chars().count() as i32)),
                Value::Table(v) => Ok(Value::Integer(v.values.len() as i32)),
                _ => Err(runtime_error(span, "`длин` expects text or a table")),
            }
        }
        "код" => {
            arity(1)?;
            let c = as_char(&args[0], span)?;
            cp1251_code(c)
                .map(Value::Integer)
                .ok_or_else(|| runtime_error(span, "character is not representable in CP-1251"))
        }
        "юникод" => {
            arity(1)?;
            Ok(Value::Integer(as_char(&args[0], span)? as i32))
        }
        "символ" => {
            arity(1)?;
            let value = integer(args[0].clone(), span)?;
            cp1251_char(value)
                .map(Value::Character)
                .ok_or_else(|| runtime_error(span, "invalid CP-1251 character code"))
        }
        "юнисимвол" => {
            arity(1)?;
            let value = integer(args[0].clone(), span)?;
            char::from_u32(value as u32)
                .map(Value::Character)
                .ok_or_else(|| runtime_error(span, "invalid Unicode character code"))
        }
        "цел_в_лит" => {
            arity(1)?;
            Ok(Value::String(integer(args[0].clone(), span)?.to_string()))
        }
        "вещ_в_лит" => {
            arity(1)?;
            Ok(Value::String(
                number_f64(args[0].clone(), span)?.to_string(),
            ))
        }
        "лит_в_цел" => {
            if args.len() == 2 {
                let s = args[0].to_string();
                return Ok(Value::Integer(
                    s.trim()
                        .parse::<i32>()
                        .unwrap_or(integer(args[1].clone(), span)?),
                ));
            }
            arity(1)?;
            args[0]
                .to_string()
                .trim()
                .parse::<i32>()
                .map(Value::Integer)
                .map_err(|_| runtime_error(span, "text is not an integer"))
        }
        "лит_в_вещ" => {
            if args.len() == 2 {
                let s = args[0].to_string();
                return Ok(Value::Real(
                    s.trim()
                        .parse::<f64>()
                        .unwrap_or(number_f64(args[1].clone(), span)?),
                ));
            }
            arity(1)?;
            args[0]
                .to_string()
                .trim()
                .parse::<f64>()
                .map(Value::Real)
                .map_err(|_| runtime_error(span, "text is not a real number"))
        }
        "позиция" | "поз" => {
            arity(2)?;
            Ok(Value::Integer(find_position(
                &args[0].to_string(),
                &args[1].to_string(),
                1,
            )))
        }
        "позиция после" | "поз после" => {
            arity(3)?;
            Ok(Value::Integer(find_position(
                &args[1].to_string(),
                &args[2].to_string(),
                integer(args[0].clone(), span)?.max(1) as usize,
            )))
        }
        "верний регистр" => {
            arity(1)?;
            Ok(Value::String(args[0].to_string().to_uppercase()))
        }
        "нижний регистр" => {
            arity(1)?;
            Ok(Value::String(args[0].to_string().to_lowercase()))
        }
        "удалить" => {
            arity(3)?;
            let text = args[0].to_string();
            let start = integer(args[1].clone(), span)?;
            let count = integer(args[2].clone(), span)?;
            if start < 1 {
                return Err(runtime_error(
                    span,
                    "deletion position is outside the string",
                ));
            }
            let start = usize::try_from(start - 1)
                .map_err(|_| runtime_error(span, "deletion position is outside the string"))?;
            let (byte_start, _) = string_byte_range(&text, start, start)
                .ok_or_else(|| runtime_error(span, "deletion position is outside the string"))?;
            if count < 0 {
                return Err(runtime_error(span, "deletion length cannot be negative"));
            }
            let count = usize::try_from(count)
                .map_err(|_| runtime_error(span, "deletion length cannot be negative"))?;
            let suffix = &text[byte_start..];
            let byte_end = suffix
                .char_indices()
                .nth(count)
                .map(|(byte_index, _)| byte_start + byte_index)
                .unwrap_or(text.len());
            let mut updated = String::with_capacity(text.len() - (byte_end - byte_start));
            updated.push_str(&text[..byte_start]);
            updated.push_str(&text[byte_end..]);
            Ok(Value::String(updated))
        }
        "вставить" => {
            arity(3)?;
            let mut s = args[1].to_string();
            let position = integer(args[2].clone(), span)?;
            if position < 1 || position as usize > s.chars().count() + 1 {
                return Err(runtime_error(
                    span,
                    "insertion position is outside the string",
                ));
            };
            let index = s
                .char_indices()
                .nth(position as usize - 1)
                .map_or(s.len(), |(i, _)| i);
            s.insert_str(index, &args[0].to_string());
            Ok(Value::String(s))
        }
        "re" => {
            arity(1)?;
            match &args[0] {
                Value::Complex(v) => Ok(Value::Real(v.real)),
                _ => Err(runtime_error(span, "`Re` expects a complex number")),
            }
        }
        "im" => {
            arity(1)?;
            match &args[0] {
                Value::Complex(v) => Ok(Value::Real(v.imaginary)),
                _ => Err(runtime_error(span, "`Im` expects a complex number")),
            }
        }
        "rnd" | "rand" => Err(runtime_error(span, "random-number service is unavailable")),
        "время" | "ждать" => Err(runtime_error(span, "clock service is unavailable")),
        _ => Err(runtime_error(
            span,
            format!("unknown standard-library function `{name}`"),
        )),
    }
}

fn eval_binary(left: Value, op: BinaryOp, right: Value, span: Span) -> Result<Value, RuntimeError> {
    use BinaryOp::*;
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

fn complex_binary(a: Complex, b: Complex, op: BinaryOp, span: Span) -> Result<Value, RuntimeError> {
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

fn numeric_binary(a: Value, b: Value, op: BinaryOp, span: Span) -> Result<Value, RuntimeError> {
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
            IntegerDivide if b != 0 => a.checked_div(b),
            Modulo if b != 0 => a.checked_rem(b),
            IntegerDivide | Modulo => return Err(runtime_error(span, "division by zero")),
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
        IntegerDivide if y != 0.0 => checked_real_integer((x / y).trunc(), span),
        IntegerDivide => Err(runtime_error(span, "division by zero")),
        Modulo if y != 0.0 => Ok(Value::Real(x % y)),
        Modulo => Err(runtime_error(span, "division by zero")),
        Power => Ok(Value::Real(x.powf(y))),
        _ => Err(runtime_error(span, "invalid numeric operator")),
    }
}

fn compare_values(a: &Value, b: &Value) -> Option<std::cmp::Ordering> {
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

fn values_equal(a: &Value, b: &Value) -> bool {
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
fn is_numeric(v: &Value) -> bool {
    matches!(v, Value::Integer(_) | Value::Real(_))
}
fn number_f64(v: Value, span: Span) -> Result<f64, RuntimeError> {
    match v {
        Value::Integer(v) => Ok(v as f64),
        Value::Real(v) => Ok(v),
        _ => Err(runtime_error(span, "expected a numeric value")),
    }
}
fn integer(v: Value, span: Span) -> Result<i32, RuntimeError> {
    match v {
        Value::Integer(v) => Ok(v),
        _ => Err(runtime_error(span, "expected an integer value")),
    }
}
fn checked_real_integer(v: f64, span: Span) -> Result<Value, RuntimeError> {
    if !v.is_finite() || v < i32::MIN as f64 || v > i32::MAX as f64 {
        Err(runtime_error(
            span,
            "integer result is outside the Kumir 32-bit range",
        ))
    } else {
        Ok(Value::Integer(v as i32))
    }
}
fn truthy(v: Value, span: Span) -> Result<bool, RuntimeError> {
    match v {
        Value::Boolean(v) => Ok(v),
        _ => Err(runtime_error(span, "condition must have logical type")),
    }
}

fn undefined_value(ty: &Type) -> Value {
    match ty {
        Type::Integer
        | Type::KeyCode
        | Type::File
        | Type::Real
        | Type::Boolean
        | Type::Character
        | Type::String
        | Type::Complex
        | Type::Color => Value::Void,
        Type::Table { element, bounds } => {
            let len = table_element_count(bounds).unwrap_or(0);
            Value::Table(ArrayValue {
                bounds: bounds.clone(),
                values: vec![undefined_value(element); len],
            })
        }
    }
}

fn table_element_count(bounds: &[(i32, i32)]) -> Option<usize> {
    bounds.iter().try_fold(1usize, |count, (lower, upper)| {
        let dimension = usize::try_from(*upper as i64 - *lower as i64 + 1).ok()?;
        count.checked_mul(dimension)
    })
}

fn assign_value(value: Value, ty: &Type, span: Span) -> Result<Value, RuntimeError> {
    match (ty, value) {
        (Type::Integer, Value::Integer(v)) => Ok(Value::Integer(v)),
        (Type::Real, Value::Integer(v)) => Ok(Value::Real(v as f64)),
        (Type::Real, v @ Value::Real(_)) => Ok(v),
        (Type::Complex, Value::Integer(v)) => Ok(Value::Complex(Complex {
            real: v as f64,
            imaginary: 0.0,
        })),
        (Type::Complex, Value::Real(v)) => Ok(Value::Complex(Complex {
            real: v,
            imaginary: 0.0,
        })),
        (Type::Boolean, v @ Value::Boolean(_))
        | (Type::Character, v @ Value::Character(_))
        | (Type::String, v @ Value::String(_))
        | (Type::Complex, v @ Value::Complex(_))
        | (Type::Color, v @ Value::Color(_))
        | (Type::KeyCode, v @ Value::KeyCode(_))
        | (Type::File, v @ Value::File(_)) => Ok(v),
        (Type::String, Value::Character(v)) => Ok(Value::String(v.to_string())),
        (Type::Table { element, bounds }, Value::Table(mut table)) => {
            if !bounds.is_empty() && bounds != &table.bounds {
                return Err(runtime_error(
                    span,
                    "table bounds do not match the declared type",
                ));
            }
            for value in &mut table.values {
                if !matches!(value, Value::Void) {
                    *value = assign_value(value.clone(), element, span)?;
                }
            }
            Ok(Value::Table(table))
        }
        (expected, value) => Err(runtime_error(
            span,
            format!(
                "value `{value}` is incompatible with declared type `{}`",
                type_name(expected)
            ),
        )),
    }
}

fn type_name(ty: &Type) -> &'static str {
    match ty {
        Type::Integer => "цел",
        Type::Real => "вещ",
        Type::Boolean => "лог",
        Type::Character => "сим",
        Type::String => "лит",
        Type::Complex => "компл",
        Type::Color => "цвет",
        Type::KeyCode => "сканкод",
        Type::File => "файл",
        Type::Table { .. } => "таблица",
    }
}

fn required_type_module(ty: &Type) -> Option<Module> {
    match ty {
        Type::Complex => Some(Module::ComplexNumbers),
        Type::Color => Some(Module::Painter),
        Type::KeyCode => Some(Module::Keyboard),
        Type::File => Some(Module::Files),
        Type::Table { element, .. } => required_type_module(element),
        _ => None,
    }
}
fn algorithm_span(algorithm: &Algorithm) -> Span {
    algorithm.span
}

fn value_type(value: &Value) -> Type {
    match value {
        Value::Integer(_) => Type::Integer,
        Value::Real(_) => Type::Real,
        Value::Boolean(_) => Type::Boolean,
        Value::Character(_) => Type::Character,
        Value::String(_) => Type::String,
        Value::Complex(_) => Type::Complex,
        Value::Color(_) => Type::Color,
        Value::KeyCode(_) => Type::KeyCode,
        Value::File(_) => Type::File,
        Value::Table(v) => Type::Table {
            element: Box::new(v.values.first().map(value_type).unwrap_or(Type::Integer)),
            bounds: v.bounds.clone(),
        },
        Value::Void => Type::Integer,
    }
}

fn fallback_integer(value: Value, fallback: Value, span: Span) -> Result<Value, RuntimeError> {
    let fallback = integer(fallback, span)?;
    Ok(value
        .to_string()
        .trim()
        .parse::<i32>()
        .map(Value::Integer)
        .unwrap_or(Value::Integer(fallback)))
}
fn fallback_real(value: Value, fallback: Value, span: Span) -> Result<Value, RuntimeError> {
    let fallback = number_f64(fallback, span)?;
    Ok(value
        .to_string()
        .trim()
        .parse::<f64>()
        .map(Value::Real)
        .unwrap_or(Value::Real(fallback)))
}
fn as_char(value: &Value, span: Span) -> Result<char, RuntimeError> {
    match value {
        Value::Character(ch) => Ok(*ch),
        Value::String(text) if text.chars().count() == 1 => Ok(text.chars().next().unwrap()),
        _ => Err(runtime_error(span, "expected one character")),
    }
}
fn find_position(text: &str, fragment: &str, start: usize) -> i32 {
    let index = start.saturating_sub(1);
    let suffix = text.chars().skip(index).collect::<String>();
    suffix.find(fragment).map_or(0, |byte| {
        (index + suffix[..byte].chars().count() + 1) as i32
    })
}
fn cp1251_code(ch: char) -> Option<i32> {
    if (ch as u32) <= 0x7f {
        return Some(ch as i32);
    }
    if ('А'..='я').contains(&ch) {
        return Some(ch as i32 - 'А' as i32 + 0xC0);
    }
    match ch {
        'Ё' => Some(0xA8),
        'ё' => Some(0xB8),
        'Ђ' => Some(0x80),
        'Ѓ' => Some(0x81),
        '‚' => Some(0x82),
        'ѓ' => Some(0x83),
        '„' => Some(0x84),
        '…' => Some(0x85),
        '†' => Some(0x86),
        '‡' => Some(0x87),
        '€' => Some(0x88),
        '‰' => Some(0x89),
        'Љ' => Some(0x8A),
        '‹' => Some(0x8B),
        'Њ' => Some(0x8C),
        'Ќ' => Some(0x8D),
        'Ћ' => Some(0x8E),
        'Џ' => Some(0x8F),
        'ђ' => Some(0x90),
        '‘' => Some(0x91),
        '’' => Some(0x92),
        '“' => Some(0x93),
        '”' => Some(0x94),
        '•' => Some(0x95),
        '–' => Some(0x96),
        '—' => Some(0x97),
        '™' => Some(0x99),
        'љ' => Some(0x9A),
        '›' => Some(0x9B),
        'њ' => Some(0x9C),
        'ќ' => Some(0x9D),
        'ћ' => Some(0x9E),
        'џ' => Some(0x9F),
        ' ' => Some(0xA0),
        'Ў' => Some(0xA1),
        'ў' => Some(0xA2),
        'Ј' => Some(0xA3),
        '¤' => Some(0xA4),
        'Ґ' => Some(0xA5),
        '¦' => Some(0xA6),
        '§' => Some(0xA7),
        '©' => Some(0xA9),
        'Є' => Some(0xAA),
        '«' => Some(0xAB),
        '¬' => Some(0xAC),
        '­' => Some(0xAD),
        '®' => Some(0xAE),
        'Ї' => Some(0xAF),
        '°' => Some(0xB0),
        '±' => Some(0xB1),
        'ґ' => Some(0xB2),
        '³' => Some(0xB3),
        'µ' => Some(0xB5),
        '¶' => Some(0xB6),
        '·' => Some(0xB7),
        'є' => Some(0xBA),
        '»' => Some(0xBB),
        'ј' => Some(0xBC),
        'Ѕ' => Some(0xBD),
        'ѕ' => Some(0xBE),
        'ї' => Some(0xBF),
        _ => None,
    }
}
fn cp1251_char(code: i32) -> Option<char> {
    if (0..=0x7f).contains(&code) {
        return char::from_u32(code as u32);
    }
    if (0xC0..=0xFF).contains(&code) {
        return char::from_u32(('А' as i32 + code - 0xC0) as u32);
    }
    Some(match code {
        0x80 => 'Ђ',
        0x81 => 'Ѓ',
        0x82 => '‚',
        0x83 => 'ѓ',
        0x84 => '„',
        0x85 => '…',
        0x86 => '†',
        0x87 => '‡',
        0x88 => '€',
        0x89 => '‰',
        0x8A => 'Љ',
        0x8B => '‹',
        0x8C => 'Њ',
        0x8D => 'Ќ',
        0x8E => 'Ћ',
        0x8F => 'Џ',
        0x90 => 'ђ',
        0x91 => '‘',
        0x92 => '’',
        0x93 => '“',
        0x94 => '”',
        0x95 => '•',
        0x96 => '–',
        0x97 => '—',
        0x99 => '™',
        0x9A => 'љ',
        0x9B => '›',
        0x9C => 'њ',
        0x9D => 'ќ',
        0x9E => 'ћ',
        0x9F => 'џ',
        0xA0 => ' ',
        0xA1 => 'Ў',
        0xA2 => 'ў',
        0xA3 => 'Ј',
        0xA4 => '¤',
        0xA5 => 'Ґ',
        0xA6 => '¦',
        0xA7 => '§',
        0xA8 => 'Ё',
        0xA9 => '©',
        0xAA => 'Є',
        0xAB => '«',
        0xAC => '¬',
        0xAD => '­',
        0xAE => '®',
        0xAF => 'Ї',
        0xB0 => '°',
        0xB1 => '±',
        0xB2 => 'ґ',
        0xB3 => '³',
        0xB5 => 'µ',
        0xB6 => '¶',
        0xB7 => '·',
        0xB8 => 'ё',
        0xBA => 'є',
        0xBB => '»',
        0xBC => 'ј',
        0xBD => 'Ѕ',
        0xBE => 'ѕ',
        0xBF => 'ї',
        _ => return None,
    })
}

fn split_input_values(source: &str) -> Result<Vec<String>, String> {
    let mut values = Vec::new();
    let mut current = String::new();
    let mut quote = None;
    let mut escaped = false;
    let mut token_started = false;
    for ch in source.chars() {
        if let Some(delimiter) = quote {
            if escaped {
                current.push(match ch {
                    'n' => '\n',
                    'r' => '\r',
                    't' => '\t',
                    other => other,
                });
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == delimiter {
                quote = None;
            } else {
                current.push(ch);
            }
            continue;
        }
        match ch {
            '"' | '\'' => {
                quote = Some(ch);
                token_started = true;
            }
            ch if ch.is_whitespace() => {
                if token_started {
                    values.push(std::mem::take(&mut current));
                    token_started = false;
                }
            }
            _ => {
                current.push(ch);
                token_started = true;
            }
        }
    }
    if quote.is_some() {
        return Err("input contains an unterminated quoted value".to_owned());
    }
    if token_started {
        values.push(current);
    }
    Ok(values)
}

fn parse_input(raw: &str, ty: &Type, span: Span) -> Result<Value, RuntimeError> {
    let raw = raw.trim();
    match ty {
        Type::Integer => raw
            .parse::<i32>()
            .map(Value::Integer)
            .map_err(|_| runtime_error(span, "input is outside the Kumir integer range")),
        Type::Real => raw
            .parse::<f64>()
            .map(Value::Real)
            .map_err(|_| runtime_error(span, "input is not a real number")),
        Type::Complex => parse_complex_value(raw)
            .map(Value::Complex)
            .ok_or_else(|| runtime_error(span, "input is not a complex number")),
        Type::Boolean => match normalize(raw).as_str() {
            "да" => Ok(Value::Boolean(true)),
            "нет" => Ok(Value::Boolean(false)),
            _ => Err(runtime_error(span, "logical input must be `да` or `нет`")),
        },
        Type::Character if raw.chars().count() == 1 => {
            Ok(Value::Character(raw.chars().next().unwrap()))
        }
        Type::Character => Err(runtime_error(
            span,
            "character input must contain one character",
        )),
        Type::String => Ok(Value::String(raw.to_owned())),
        _ => Err(runtime_error(span, "input for this type is not supported")),
    }
}

fn parse_complex_value(source: &str) -> Option<Complex> {
    let compact = source
        .chars()
        .filter(|ch| !ch.is_whitespace())
        .collect::<String>()
        .replace(['е', 'Е'], "e");
    if compact.is_empty() {
        return None;
    }
    let mut value = Complex {
        real: 0.0,
        imaginary: 0.0,
    };
    let mut characters = compact.char_indices();
    let mut previous = characters.next()?.1;
    let mut term_start = 0;
    for (byte_index, character) in characters {
        if matches!(character, '+' | '-') && !matches!(previous, 'e' | 'E') {
            accumulate_complex_term(&compact[term_start..byte_index], &mut value)?;
            term_start = byte_index;
        }
        previous = character;
    }
    accumulate_complex_term(&compact[term_start..], &mut value)?;
    Some(value)
}

fn accumulate_complex_term(term: &str, value: &mut Complex) -> Option<()> {
    if term.is_empty() {
        return None;
    }
    if let Some(coefficient) = term.strip_suffix('i') {
        let coefficient = coefficient.strip_suffix('*').unwrap_or(coefficient);
        let imaginary = match coefficient {
            "" | "+" => 1.0,
            "-" => -1.0,
            _ => coefficient.parse::<f64>().ok()?,
        };
        value.imaginary += imaginary;
    } else {
        value.real += term.parse::<f64>().ok()?;
    }
    Some(())
}

fn string_byte_range(text: &str, start: usize, end: usize) -> Option<(usize, usize)> {
    if start > end {
        return None;
    }
    let mut byte_start = (start == 0).then_some(0);
    let mut byte_end = (end == 0).then_some(0);
    let mut character_count = 0;
    for (index, (byte_index, _)) in text.char_indices().enumerate() {
        if index == start {
            byte_start = Some(byte_index);
        }
        if index == end {
            byte_end = Some(byte_index);
            break;
        }
        character_count = index + 1;
    }
    if byte_start.is_none() && start == character_count {
        byte_start = Some(text.len());
    }
    if byte_end.is_none() && end == character_count {
        byte_end = Some(text.len());
    }
    Some((byte_start?, byte_end?))
}

#[cfg(test)]
mod memory_optimization_tests {
    use super::{parse_complex_value, string_byte_range};

    #[test]
    fn string_byte_ranges_keep_unicode_boundaries_and_reject_overflow() {
        let text = "aç🙂z";
        let (start, end) = string_byte_range(text, 1, 3).unwrap();
        assert_eq!(&text[start..end], "ç🙂");
        assert_eq!(
            string_byte_range(text, 4, 4),
            Some((text.len(), text.len()))
        );
        assert_eq!(string_byte_range(text, 5, 5), None);
    }

    #[test]
    fn complex_parser_splits_borrowed_terms_with_exponents_and_unicode_exponents() {
        let value = parse_complex_value("1е+2-3i").unwrap();
        assert_eq!(value.real, 100.0);
        assert_eq!(value.imaginary, -3.0);
        assert!(parse_complex_value("1+").is_none());
    }
}

fn render_output(values: &[Option<Value>]) -> String {
    let mut text = String::new();
    for value in values {
        match value {
            Some(value) => text.push_str(&value.to_string()),
            None => text.push('\n'),
        }
    }
    text
}

fn get_index(value: Value, indices: &[i32], span: Span) -> Result<Value, RuntimeError> {
    let Value::Table(table) = value else {
        return Err(runtime_error(span, "indexed value is not a table"));
    };
    if indices.len() != table.bounds.len() {
        return Err(runtime_error(span, "wrong number of table indices"));
    }
    let mut flat = 0usize;
    let mut stride = 1usize;
    for (index, (lo, hi)) in indices.iter().zip(&table.bounds).rev() {
        if index < lo || index > hi {
            return Err(runtime_error(
                span,
                "table index is outside its declared bounds",
            ));
        }
        flat += (index - lo) as usize * stride;
        stride *= (hi - lo + 1) as usize;
    }
    table
        .values
        .get(flat)
        .cloned()
        .ok_or_else(|| runtime_error(span, "table index is unavailable"))
}

fn set_index(
    table: &mut ArrayValue,
    indices: &[i32],
    value: Value,
    span: Span,
) -> Result<(), RuntimeError> {
    if indices.len() != table.bounds.len() {
        return Err(runtime_error(span, "wrong number of table indices"));
    }
    let mut flat = 0usize;
    let mut stride = 1usize;
    for (index, (lo, hi)) in indices.iter().zip(&table.bounds).rev() {
        if index < lo || index > hi {
            return Err(runtime_error(
                span,
                "table index is outside its declared bounds",
            ));
        }
        flat += (index - lo) as usize * stride;
        stride *= (hi - lo + 1) as usize;
    }
    let Some(slot) = table.values.get_mut(flat) else {
        return Err(runtime_error(span, "table index is unavailable"));
    };
    *slot = assign_value(value, &value_type(slot), span)?;
    Ok(())
}

fn statement_span(stmt: &Stmt) -> Span {
    match stmt {
        Stmt::Declare { span, .. }
        | Stmt::Assign { span, .. }
        | Stmt::Input { span, .. }
        | Stmt::Output { span, .. }
        | Stmt::Newline { span }
        | Stmt::If { span, .. }
        | Stmt::Choose { span, .. }
        | Stmt::While { span, .. }
        | Stmt::For { span, .. }
        | Stmt::Repeat { span, .. }
        | Stmt::RepeatUntil { span, .. }
        | Stmt::Loop { span, .. }
        | Stmt::Exit { span }
        | Stmt::Assert { span, .. }
        | Stmt::Stop { span }
        | Stmt::Pause { span }
        | Stmt::Call { span, .. }
        | Stmt::ModuleCall { span, .. }
        | Stmt::File { span, .. } => *span,
    }
}

fn source_column(source: &str, char_index: usize) -> usize {
    source.chars().take(char_index).count() + 1
}
fn normalize(source: &str) -> String {
    source
        .chars()
        .flat_map(char::to_lowercase)
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}
fn negated_logical_name(name: &str) -> Option<String> {
    let name = normalize(name);
    let (before, after) = name.split_once(" не ")?;
    if before.is_empty() || after.is_empty() || after.contains(" не ") {
        return None;
    }
    Some(format!("{before} {after}"))
}
fn is_repeat_close(source: &str) -> bool {
    starts_keyword(source, "кц при") || starts_keyword(source, "кц_при")
}
fn repeat_close_condition(source: &str) -> Option<&str> {
    let source = source.trim();
    if starts_keyword(source, "кц при") {
        source.split_once(char::is_whitespace).map(|(_, tail)| {
            tail.trim_start()
                .strip_prefix("при")
                .unwrap_or(tail.trim_start())
                .trim_start()
        })
    } else if starts_keyword(source, "кц_при") {
        source["кц_при".len()..].trim_start().into()
    } else {
        None
    }
}
fn starts_keyword(source: &str, keyword: &str) -> bool {
    let text = normalize(source);
    let key = normalize(keyword);
    text == key
        || text
            .strip_prefix(&key)
            .is_some_and(|rest| rest.starts_with(' ') || rest.starts_with('('))
}
fn is_keyword(source: &str, keyword: &str) -> bool {
    normalize(source) == normalize(keyword)
}
fn is_terminator(source: &str, keyword: &str) -> bool {
    if normalize(keyword) == "при" {
        starts_keyword(source, keyword)
    } else {
        is_keyword(source, keyword)
    }
}
fn strip_suffix_keyword<'a>(source: &'a str, keyword: &str) -> Option<&'a str> {
    let source = source.trim_end();
    let key = keyword.to_lowercase();
    if source.to_lowercase().ends_with(&key) {
        Some(source[..source.len().checked_sub(keyword.len())?].trim_end())
    } else {
        None
    }
}
fn split_keyword<'a>(source: &'a str, keyword: &str) -> Option<(&'a str, &'a str)> {
    let words = source
        .split_whitespace()
        .scan(0usize, |cursor, word| {
            let offset = source[*cursor..].find(word)? + *cursor;
            let end = offset + word.len();
            *cursor = end;
            Some((normalize(word), offset, end))
        })
        .collect::<Vec<_>>();
    let wanted = normalize(keyword)
        .split_whitespace()
        .map(str::to_owned)
        .collect::<Vec<_>>();
    if wanted.is_empty() {
        return None;
    }
    for start in 0..=words.len().saturating_sub(wanted.len()) {
        if words[start..start + wanted.len()]
            .iter()
            .map(|(word, _, _)| word)
            .eq(wanted.iter())
        {
            let left = words[start].1;
            let right = words[start + wanted.len() - 1].2;
            return Some((source[..left].trim_end(), source[right..].trim_start()));
        }
    }
    None
}
fn split_top_level(source: &str, delimiter: char) -> Vec<&str> {
    let mut out = Vec::new();
    let mut quote = None;
    let mut depth = 0usize;
    let mut start = 0usize;
    for (i, ch) in source.char_indices() {
        if let Some(q) = quote {
            if ch == q {
                quote = None
            }
            continue;
        }
        match ch {
            '"' | '\'' => quote = Some(ch),
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            _ if ch == delimiter && depth == 0 => {
                out.push(&source[start..i]);
                start = i + ch.len_utf8()
            }
            _ => {}
        }
    }
    out.push(&source[start..]);
    out
}

fn split_top_level_once(source: &str, delimiter: char) -> Option<(&str, &str)> {
    let mut quote = None;
    let mut depth = 0usize;
    for (index, ch) in source.char_indices() {
        if let Some(quoted) = quote {
            if ch == quoted {
                quote = None;
            }
            continue;
        }
        match ch {
            '\'' | '"' => quote = Some(ch),
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            _ if ch == delimiter && depth == 0 => {
                return Some((&source[..index], &source[index + ch.len_utf8()..]));
            }
            _ => {}
        }
    }
    None
}
fn split_names(source: &str) -> Vec<&str> {
    source
        .split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .collect()
}
fn is_identifier_start(ch: char) -> bool {
    ch.is_alphabetic() || ch == '_'
}
fn is_identifier_continue(ch: char) -> bool {
    is_identifier_start(ch) || ch.is_ascii_digit() || ch == '@'
}
fn error(span: Span, message: impl Into<String>) -> Diagnostic {
    Diagnostic {
        span,
        message: message.into(),
    }
}
fn runtime_error(span: Span, message: impl Into<String>) -> RuntimeError {
    RuntimeError {
        span,
        message: message.into(),
    }
}
