use super::*;

pub(in crate::reference) fn is_builtin(name: &str, profile: Profile, modules: &[Module]) -> bool {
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

pub(in crate::reference) fn is_string_module_builtin(name: &str) -> bool {
    [
        "верхний регистр",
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

pub(in crate::reference) fn builtin(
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
            eval_binary(
                Value::Integer(a),
                if name == "div" {
                    BinaryOp::IntegerDivide
                } else {
                    BinaryOp::Modulo
                },
                Value::Integer(b),
                span,
            )
        }
        "int" => {
            arity(1)?;
            checked_real_integer(numeric(0)?.floor(), span)
        }
        "sqrt" => {
            arity(1)?;
            let v = numeric(0)?;
            if v >= 0.0 {
                Ok(Value::Real(v.sqrt()))
            } else {
                Err(runtime_error(span, "invalid square root argument"))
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
            let v = numeric(0)?;
            if v == 0.0 {
                Err(runtime_error(
                    span,
                    "cotangent is undefined at this argument",
                ))
            } else {
                Ok(Value::Real(1.0 / v.tan()))
            }
        }
        "arcsin" | "arccos" => {
            arity(1)?;
            let v = numeric(0)?;
            if !(-1.0..=1.0).contains(&v) {
                return Err(runtime_error(span, "invalid trigonometric argument"));
            }
            Ok(Value::Real(if name == "arcsin" {
                v.asin()
            } else {
                v.acos()
            }))
        }
        "arctg" => {
            arity(1)?;
            Ok(Value::Real(numeric(0)?.atan()))
        }
        "arcctg" => {
            arity(1)?;
            Ok(Value::Real((1.0 / numeric(0)?).atan()))
        }
        "ln" | "lg" => {
            arity(1)?;
            let v = numeric(0)?;
            if v > 0.0 {
                Ok(Value::Real(if name == "ln" { v.ln() } else { v.log10() }))
            } else {
                Err(runtime_error(span, "invalid logarithm argument"))
            }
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
        "верхний регистр" => {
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
