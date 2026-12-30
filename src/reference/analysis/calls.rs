use super::*;

pub(in crate::reference) fn validate_call_types(
    name: &str,
    arguments: &[Expr],
    declarations: &BTreeMap<String, Declaration>,
    algorithms: &BTreeMap<String, Algorithm>,
    profile: Profile,
    modules: &[Module],
    span: Span,
    value_context: bool,
) -> Result<Option<Type>, Diagnostic> {
    if let Some(algorithm) = algorithms.get(&normalize(name)) {
        if arguments.len() != algorithm.parameters.len() {
            return Err(error(
                span,
                &format!(
                    "algorithm `{name}` expects {} argument(s)",
                    algorithm.parameters.len()
                ),
            ));
        }
        if value_context
            && algorithm
                .parameters
                .iter()
                .any(|parameter| parameter.mode != ParameterMode::Argument)
        {
            return Err(error(
                span,
                "result parameters of user algorithms require a statement call",
            ));
        }
        for (parameter, argument) in algorithm.parameters.iter().zip(arguments) {
            let argument_type = if parameter.mode == ParameterMode::Argument {
                infer_expression_type(argument, declarations, algorithms, profile, modules, span)?
            } else {
                infer_target_type(argument, declarations, algorithms, profile, modules, span)?
            };
            if let Some(argument_type) = argument_type {
                require_expression_assignable(&parameter.ty, &argument_type, argument, span)?;
                if parameter.mode != ParameterMode::Argument
                    && !type_accepts(&argument_type, &parameter.ty)
                {
                    return Err(error(
                        span,
                        "result parameter type cannot be written back to the argument",
                    ));
                }
            }
            if parameter.mode != ParameterMode::Argument {
                validate_mutable_target(argument, declarations, span)?;
            }
        }
        if value_context && algorithm.result.is_none() {
            return Err(error(
                span,
                &format!("procedure `{name}` cannot be used as a value"),
            ));
        }
        return Ok(algorithm.result.clone());
    }

    if !is_builtin(name, profile, modules)
        && !(modules.contains(&Module::Files) && is_file_builtin(name))
    {
        return Err(error(
            span,
            &format!("unknown algorithm or function `{name}`"),
        ));
    }
    if is_string_output_procedure(name) && value_context {
        return Err(error(
            span,
            &format!("`{name}` is a procedure and cannot be used as a value"),
        ));
    }
    validate_builtin_call_types(
        name,
        arguments,
        declarations,
        algorithms,
        profile,
        modules,
        span,
        value_context,
    )
}

pub(in crate::reference) fn validate_builtin_call_types(
    name: &str,
    arguments: &[Expr],
    declarations: &BTreeMap<String, Declaration>,
    algorithms: &BTreeMap<String, Algorithm>,
    profile: Profile,
    modules: &[Module],
    span: Span,
    value_context: bool,
) -> Result<Option<Type>, Diagnostic> {
    let name = normalize(name);
    let arity = |allowed: &[usize]| {
        if allowed.contains(&arguments.len()) {
            Ok(())
        } else {
            Err(error(
                span,
                &format!(
                    "`{name}` expects {} argument(s)",
                    allowed
                        .iter()
                        .map(usize::to_string)
                        .collect::<Vec<_>>()
                        .join(" or ")
                ),
            ))
        }
    };
    let argument_type = |index: usize| -> Result<Option<Type>, Diagnostic> {
        arguments.get(index).map_or(Ok(None), |argument| {
            infer_expression_type(argument, declarations, algorithms, profile, modules, span)
        })
    };
    let expect = |index: usize, expected: &Type| -> Result<(), Diagnostic> {
        if let Some(actual) = argument_type(index)? {
            require_assignable(expected, &actual, span)?;
        }
        Ok(())
    };
    let expect_numeric = |index: usize| -> Result<(), Diagnostic> {
        if let Some(actual) = argument_type(index)? {
            if !matches!(actual, Type::Integer | Type::Real) {
                return Err(error(span, "numeric argument expected"));
            }
        }
        Ok(())
    };
    let expect_text = |index: usize| -> Result<(), Diagnostic> {
        if let Some(actual) = argument_type(index)? {
            if !matches!(actual, Type::String | Type::Character) {
                return Err(error(span, "text argument expected"));
            }
        }
        Ok(())
    };

    for argument in arguments {
        infer_expression_type(argument, declarations, algorithms, profile, modules, span)?;
    }

    if modules.contains(&Module::Files) && is_file_builtin(&name) {
        let (allowed, result, parameter) = match name.as_str() {
            "открыть на чтение" | "открыть на запись" | "открыть на добавление" => {
                (&[1][..], Some(Type::File), Some(Type::String))
            }
            "закрыть" | "начать чтение" => (&[1][..], None, Some(Type::File)),
            "конец файла" | "есть данные" => {
                (&[1][..], Some(Type::Boolean), Some(Type::File))
            }
            "установить кодировку" => (&[1][..], None, Some(Type::String)),
            "можно открыть на чтение"
            | "можно открыть на запись"
            | "существует"
            | "является каталогом"
            | "создать каталог"
            | "удалить_файл"
            | "удалить_каталог" => {
                (&[1][..], Some(Type::Boolean), Some(Type::String))
            }
            "полный путь" => (&[1][..], Some(Type::String), Some(Type::String)),
            "рабочий каталог" | "каталог программы" => {
                (&[0][..], Some(Type::String), None)
            }
            "консоль" => (&[0][..], Some(Type::File), None),
            "назначить ввод" | "назначить вывод" => {
                (&[1][..], None, Some(Type::String))
            }
            _ => return Err(error(span, "unsupported file operation")),
        };
        arity(allowed)?;
        if let Some(parameter) = parameter {
            expect(0, &parameter)?;
        }
        if value_context && result.is_none() {
            return Err(error(
                span,
                &format!("`{name}` is a procedure and cannot be used as a value"),
            ));
        }
        return Ok(result);
    }

    match name.as_str() {
        "цел" => {
            arity(&[1, 2])?;
            if arguments.len() == 2 {
                expect_text(0)?;
                expect(1, &Type::Integer)?;
            } else {
                expect_numeric(0)?;
            }
        }
        "вещ" => {
            arity(&[1, 2])?;
            if arguments.len() == 2 {
                expect_text(0)?;
                expect_numeric(1)?;
            } else {
                expect_numeric(0)?;
            }
        }
        "лог" => {
            arity(&[2])?;
            expect(1, &Type::Boolean)?;
        }
        "abs" | "sign" | "sqrt" | "sin" | "cos" | "tg" | "ctg" | "arcsin" | "arccos" | "arctg"
        | "arcctg" | "ln" | "lg" | "exp" | "int" | "rnd" => {
            arity(&[1])?;
            expect_numeric(0)?;
        }
        "iabs" | "irnd" => {
            arity(&[1])?;
            expect(0, &Type::Integer)?;
        }
        "rand" => {
            arity(&[2])?;
            expect_numeric(0)?;
            expect_numeric(1)?;
        }
        "irand" | "div" | "mod" | "imin" | "imax" => {
            arity(&[2])?;
            expect(0, &Type::Integer)?;
            expect(1, &Type::Integer)?;
        }
        "min" | "max" => {
            arity(&[2])?;
            expect_numeric(0)?;
            expect_numeric(1)?;
        }
        "длин" => {
            arity(&[1])?;
            if let Some(actual) = argument_type(0)? {
                if !matches!(actual, Type::String | Type::Table { .. }) {
                    return Err(error(span, "`длин` expects text or a table"));
                }
            }
        }
        "код" | "юникод" => {
            arity(&[1])?;
            expect_text(0)?;
        }
        "символ" | "юнисимвол" => {
            arity(&[1])?;
            expect(0, &Type::Integer)?;
        }
        "цел_в_лит" => {
            arity(&[1])?;
            expect(0, &Type::Integer)?;
        }
        "вещ_в_лит" => {
            arity(&[1])?;
            expect_numeric(0)?;
        }
        "лит_в_цел" | "лит_в_вещ" => {
            arity(&[1, 2])?;
            expect_text(0)?;
            if arguments.len() == 2 {
                if !matches!(arguments[1], Expr::Variable(_, _)) {
                    return Err(error(
                        span,
                        "conversion result parameter must be a variable",
                    ));
                }
                validate_mutable_target(&arguments[1], declarations, span)?;
                let target_type = infer_target_type(
                    &arguments[1],
                    declarations,
                    algorithms,
                    profile,
                    modules,
                    span,
                )?;
                if let Some(target_type) = target_type {
                    require_assignable(&Type::Boolean, &target_type, span)?;
                }
            }
        }
        "позиция" | "поз" => {
            arity(&[2])?;
            expect_text(0)?;
            expect_text(1)?;
        }
        "позиция после" | "поз после" => {
            arity(&[3])?;
            expect(0, &Type::Integer)?;
            expect_text(1)?;
            expect_text(2)?;
        }
        "верхний регистр" | "нижний регистр" => {
            arity(&[1])?;
            expect_text(0)?;
        }
        "вставить" => {
            arity(&[3])?;
            expect_text(0)?;
            validate_mutable_target(&arguments[1], declarations, span)?;
            let target_type = infer_target_type(
                &arguments[1],
                declarations,
                algorithms,
                profile,
                modules,
                span,
            )?;
            if let Some(target_type) = target_type {
                require_assignable(&Type::String, &target_type, span)?;
            }
            expect(2, &Type::Integer)?;
        }
        "заменить" => {
            arity(&[4])?;
            validate_mutable_target(&arguments[0], declarations, span)?;
            let target_type = infer_target_type(
                &arguments[0],
                declarations,
                algorithms,
                profile,
                modules,
                span,
            )?;
            if let Some(target_type) = target_type {
                require_assignable(&Type::String, &target_type, span)?;
            }
            expect_text(1)?;
            expect_text(2)?;
            expect(3, &Type::Boolean)?;
        }
        "удалить" => {
            arity(&[3])?;
            validate_mutable_target(&arguments[0], declarations, span)?;
            let target_type = infer_target_type(
                &arguments[0],
                declarations,
                algorithms,
                profile,
                modules,
                span,
            )?;
            if let Some(target_type) = target_type {
                require_assignable(&Type::String, &target_type, span)?;
            }
            expect(1, &Type::Integer)?;
            expect(2, &Type::Integer)?;
        }
        "re" | "im" => {
            arity(&[1])?;
            expect(0, &Type::Complex)?;
        }
        "время" => arity(&[0])?,
        "ждать" => {
            arity(&[1])?;
            expect(0, &Type::Integer)?;
            if value_context {
                return Err(error(
                    span,
                    "`ждать` is a procedure and cannot be used as a value",
                ));
            }
        }
        _ => {
            for argument in arguments {
                infer_expression_type(argument, declarations, algorithms, profile, modules, span)?;
            }
        }
    }
    Ok(builtin_result_type(&name))
}

pub(in crate::reference) fn builtin_result_type(name: &str) -> Option<Type> {
    let name = normalize(name);
    let integer = [
        "цел",
        "iabs",
        "sign",
        "div",
        "mod",
        "int",
        "irnd",
        "irand",
        "код",
        "юникод",
        "длин",
        "максцел",
        "время",
        "позиция",
        "поз",
        "позиция после",
        "поз после",
    ];
    let real = [
        "вещ",
        "abs",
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
        "rand",
        "rnd",
        "максвещ",
        "re",
        "im",
    ];
    if integer.contains(&name.as_str()) {
        return Some(Type::Integer);
    }
    if real.contains(&name.as_str()) {
        return Some(Type::Real);
    }
    match name.as_str() {
        "лог" => Some(Type::Boolean),
        "символ" | "юнисимвол" => Some(Type::Character),
        "цел_в_лит" | "вещ_в_лит" | "верхний регистр" | "нижний регистр" => {
            Some(Type::String)
        }
        "лит_в_цел" => Some(Type::Integer),
        "лит_в_вещ" => Some(Type::Real),
        "открыть на чтение" | "открыть на запись" | "открыть на добавление" | "консоль" => {
            Some(Type::File)
        }
        "конец файла"
        | "есть данные"
        | "можно открыть на чтение"
        | "можно открыть на запись"
        | "существует"
        | "является каталогом"
        | "создать каталог"
        | "удалить_файл"
        | "удалить_каталог" => Some(Type::Boolean),
        "полный путь" | "рабочий каталог" | "каталог программы" => {
            Some(Type::String)
        }
        "imin" | "imax" => Some(Type::Integer),
        "ждать" | "вставить" | "заменить" | "удалить" => None,
        _ => None,
    }
}
