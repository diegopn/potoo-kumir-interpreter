use super::*;

pub(in crate::reference) fn undefined_value(ty: &Type) -> Value {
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

pub(in crate::reference) fn table_element_count(bounds: &[(i32, i32)]) -> Option<usize> {
    bounds.iter().try_fold(1usize, |count, (lower, upper)| {
        let dimension = usize::try_from(*upper as i64 - *lower as i64 + 1).ok()?;
        count.checked_mul(dimension)
    })
}

pub(in crate::reference) fn assign_value(
    value: Value,
    ty: &Type,
    span: Span,
) -> Result<Value, RuntimeError> {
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
        (Type::Character, Value::String(text)) => {
            let mut chars = text.chars();
            match (chars.next(), chars.next()) {
                (Some(character), None) => Ok(Value::Character(character)),
                _ => Err(runtime_error(span, "character requires exactly one symbol")),
            }
        }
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

pub(in crate::reference) fn type_name(ty: &Type) -> &'static str {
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

pub(in crate::reference) fn required_type_module(ty: &Type) -> Option<Module> {
    match ty {
        Type::Complex => Some(Module::ComplexNumbers),
        Type::Color => Some(Module::Painter),
        Type::KeyCode => Some(Module::Keyboard),
        Type::File => Some(Module::Files),
        Type::Table { element, .. } => required_type_module(element),
        _ => None,
    }
}
pub(in crate::reference) fn algorithm_span(algorithm: &Algorithm) -> Span {
    algorithm.span
}

pub(in crate::reference) fn value_type(value: &Value) -> Type {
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

pub(in crate::reference) fn fallback_integer(
    value: Value,
    fallback: Value,
    span: Span,
) -> Result<Value, RuntimeError> {
    let fallback = integer(fallback, span)?;
    Ok(value
        .to_string()
        .trim()
        .parse::<i32>()
        .map(Value::Integer)
        .unwrap_or(Value::Integer(fallback)))
}
pub(in crate::reference) fn fallback_real(
    value: Value,
    fallback: Value,
    span: Span,
) -> Result<Value, RuntimeError> {
    let fallback = number_f64(fallback, span)?;
    Ok(value
        .to_string()
        .trim()
        .parse::<f64>()
        .map(Value::Real)
        .unwrap_or(Value::Real(fallback)))
}
