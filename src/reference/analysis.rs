#[derive(Clone)]
struct ModuleSignature {
    arguments: Vec<Option<Type>>,
    result: ModuleResultType,
}

#[derive(Clone)]
enum ModuleResultType {
    Procedure,
    Value(Type),
    Unspecified,
}

fn module_signature(module: Module, name: &str) -> Option<ModuleSignature> {
    let name = normalize(name);
    let int = Type::Integer;
    let real = Type::Real;
    let boolean = Type::Boolean;
    let string = Type::String;
    let color = Type::Color;
    let integer_table = || Type::Table {
        element: Box::new(Type::Integer),
        bounds: Vec::new(),
    };
    let typed = |arguments: Vec<Type>, result: ModuleResultType| ModuleSignature {
        arguments: arguments.into_iter().map(Some).collect(),
        result,
    };
    let unknown_result_args = |arguments: Vec<Type>| ModuleSignature {
        arguments: arguments.into_iter().map(Some).collect(),
        result: ModuleResultType::Unspecified,
    };
    let procedure = |arguments: Vec<Type>| typed(arguments, ModuleResultType::Procedure);
    let value =
        |arguments: Vec<Type>, result: Type| typed(arguments, ModuleResultType::Value(result));

    let signature = match module {
        Module::Robot => {
            if matches!(
                name.as_str(),
                "закрасить" | "влево" | "вправо" | "вверх" | "вниз"
            ) {
                Some(procedure(Vec::new()))
            } else if matches!(
                name.as_str(),
                "слева стена"
                    | "справа стена"
                    | "сверху стена"
                    | "снизу стена"
                    | "слева свободно"
                    | "справа свободно"
                    | "сверху свободно"
                    | "снизу свободно"
                    | "клетка закрашена"
                    | "клетка чистая"
            ) {
                Some(value(Vec::new(), boolean))
            } else if matches!(name.as_str(), "температура" | "радиация") {
                Some(value(Vec::new(), real))
            } else if matches!(name.as_str(), "@@размер поля" | "@@робот") {
                Some(procedure(vec![int.clone(), int.clone()]))
            } else if matches!(name.as_str(), "@@закрашена" | "@@метка") {
                Some(value(vec![int.clone(), int.clone()], boolean))
            } else if matches!(
                name.as_str(),
                "@@верхняя буква" | "@@нижняя буква" | "@@температура" | "@@радиация"
            ) {
                Some(unknown_result_args(vec![int.clone(), int.clone()]))
            } else {
                None
            }
        }
        Module::Draftsman => match name.as_str() {
            "опустить перо" | "поднять перо" => Some(procedure(Vec::new())),
            "выбрать чернила" => Some(procedure(vec![color])),
            "сместиться в точку" | "сместиться на вектор" => {
                Some(procedure(vec![real.clone(), real.clone()]))
            }
            "написать" => Some(procedure(vec![real, string])),
            "@есть отрезок в области" => {
                Some(value(vec![real.clone(), real.clone(), real], boolean))
            }
            _ => None,
        },
        Module::Grasshopper => match name.as_str() {
            "вперед" | "назад" => Some(procedure(vec![int])),
            "перекрасить" => Some(procedure(Vec::new())),
            _ => None,
        },
        Module::IsometricRobot => match name.as_str() {
            "вперед" | "повернуть налево" | "повернуть направо" | "закрасить" => {
                Some(procedure(Vec::new()))
            }
            "впереди стена" | "впереди свободно" | "клетка закрашена" | "клетка чистая" => {
                Some(value(Vec::new(), boolean))
            }
            "@@есть точка" | "@@клетка закрашена" => {
                Some(value(vec![int.clone(), int.clone()], boolean))
            }
            "@@положение робота x"
            | "@@положение робота y"
            | "@@размер поля x"
            | "@@размер поля y" => Some(value(Vec::new(), int)),
            _ => None,
        },
        Module::Turtle => match name.as_str() {
            "опустить хвост" | "поднять хвост" => {
                Some(procedure(Vec::new()))
            }
            "вперед" | "назад" | "влево" | "вправо" => {
                Some(procedure(vec![int]))
            }
            _ => None,
        },
        Module::Keyboard => match name.as_str() {
            "сигнал клав" => Some(value(Vec::new(), boolean)),
            "код клав" => Some(value(Vec::new(), int)),
            "сброс клав" => Some(procedure(Vec::new())),
            _ => None,
        },
        Module::Painter => match name.as_str() {
            "cmyk" => Some(value(
                vec![int.clone(), int.clone(), int.clone(), int],
                color,
            )),
            "cmyka" => Some(value(
                vec![int.clone(), int.clone(), int.clone(), int.clone(), int],
                color,
            )),
            "rgb" | "hsl" | "hsv" => Some(value(vec![int.clone(), int.clone(), int], color)),
            "rgba" | "hsla" | "hsva" => Some(value(
                vec![int.clone(), int.clone(), int.clone(), int],
                color,
            )),
            "разложить в cmyk" => Some(procedure(vec![
                color,
                int.clone(),
                int.clone(),
                int.clone(),
                int,
            ])),
            "разложить в cmyka" => Some(procedure(vec![
                color,
                int.clone(),
                int.clone(),
                int.clone(),
                int.clone(),
            ])),
            "разложить в rgb" | "разложить в hsl" | "разложить в hsv" => {
                Some(procedure(vec![color, int.clone(), int.clone(), int]))
            }
            "разложить в rgba" | "разложить в hsla" | "разложить в hsva" => {
                Some(procedure(vec![
                    color,
                    int.clone(),
                    int.clone(),
                    int.clone(),
                    int,
                ]))
            }
            "новый лист" => Some(procedure(vec![int.clone(), int.clone(), color])),
            "загрузить лист" | "сохранить лист" => {
                Some(procedure(vec![string]))
            }
            "перо" => Some(procedure(vec![int.clone(), color])),
            "кисть" => Some(procedure(vec![color])),
            "убрать кисть" => Some(procedure(Vec::new())),
            "плотность" => Some(procedure(vec![int])),
            "шрифт" => Some(procedure(vec![string, int, boolean.clone(), boolean])),
            "в точку" | "линия в точку" | "залить" => {
                Some(procedure(vec![int.clone(), int]))
            }
            "линия" | "прямоугольник" | "эллипс" => {
                Some(procedure(vec![int.clone(), int.clone(), int.clone(), int]))
            }
            "многоугольник" => {
                Some(procedure(vec![int, integer_table(), integer_table()]))
            }
            "пиксель" => Some(procedure(vec![int.clone(), int.clone(), color])),
            "окружность" => Some(procedure(vec![int.clone(), int.clone(), int])),
            "надпись" => Some(procedure(vec![int.clone(), int, string])),
            "ширина листа" | "высота листа" | "центр x" | "центр y" => {
                Some(value(Vec::new(), int))
            }
            "ширина текста" => Some(value(vec![string], int)),
            "значение в точке" => Some(value(vec![int.clone(), int], color)),
            _ => None,
        },
        Module::Vodoley => {
            if matches!(
                name.as_str(),
                "наполни a"
                    | "наполни b"
                    | "наполни c"
                    | "наполни а"
                    | "наполни в"
                    | "наполни с"
                    | "вылей a"
                    | "вылей b"
                    | "вылей c"
                    | "вылей а"
                    | "вылей в"
                    | "вылей с"
                    | "перелей из a в b"
                    | "перелей из a в c"
                    | "перелей из b в a"
                    | "перелей из b в c"
                    | "перелей из c в a"
                    | "перелей из c в b"
                    | "перелей из а в в"
                    | "перелей из а в с"
                    | "перелей из в в а"
                    | "перелей из в в с"
                    | "перелей из с в а"
                    | "перелей из с в в"
            ) {
                Some(procedure(Vec::new()))
            } else if name == "@решено" {
                Some(value(Vec::new(), boolean))
            } else if name.starts_with("размер ") || name.starts_with("в сосуде ") {
                Some(value(Vec::new(), int))
            } else {
                None
            }
        }
        Module::ComplexNumbers | Module::Files | Module::Strings => None,
    };

    signature.or_else(|| {
        module_expected_arity(module, &name).map(|arity| ModuleSignature {
            arguments: vec![None; arity],
            result: ModuleResultType::Unspecified,
        })
    })
}

fn validate_module_call_types(
    module: Module,
    name: &str,
    arguments: &[Expr],
    declarations: &BTreeMap<String, Declaration>,
    algorithms: &BTreeMap<String, Algorithm>,
    profile: Profile,
    modules: &[Module],
    span: Span,
    expression_call: bool,
) -> Result<Option<Type>, Diagnostic> {
    if !modules.contains(&module) {
        return Err(error(
            span,
            &format!(
                "module `{}` must be enabled with `использовать`",
                module.canonical_name()
            ),
        ));
    }

    let signature = module_signature(module, name).ok_or_else(|| {
        error(
            span,
            &format!(
                "unknown or unavailable command `{name}` in module `{}`",
                module.canonical_name()
            ),
        )
    })?;
    if arguments.len() != signature.arguments.len() {
        return Err(error(
            span,
            &format!("`{name}` expects {} argument(s)", signature.arguments.len()),
        ));
    }

    let modes = module_argument_modes(module, name, arguments.len());
    for ((argument, expected), mode) in arguments
        .iter()
        .zip(&signature.arguments)
        .zip(modes.iter().copied())
    {
        if mode != ModuleArgumentMode::Argument {
            validate_mutable_target(argument, declarations, span)?;
        }
        let actual = if mode == ModuleArgumentMode::Argument {
            infer_expression_type(argument, declarations, algorithms, profile, modules, span)?
        } else {
            infer_target_type(argument, declarations, algorithms, profile, modules, span)?
        };
        if let (Some(expected), Some(actual)) = (expected, actual) {
            require_assignable(expected, &actual, span)?;
        }
    }

    if expression_call {
        if modes
            .iter()
            .any(|mode| *mode != ModuleArgumentMode::Argument)
        {
            return Err(error(
                span,
                "module output arguments cannot be used in an expression call",
            ));
        }
        match signature.result {
            ModuleResultType::Procedure => Err(error(
                span,
                &format!("`{name}` is a procedure and cannot be used as a value"),
            )),
            ModuleResultType::Value(ty) => Ok(Some(ty)),
            ModuleResultType::Unspecified => Ok(None),
        }
    } else {
        Ok(None)
    }
}

fn runtime_value_matches(expected: &Type, value: &Value) -> bool {
    !matches!(value, Value::Void) && type_accepts(expected, &value_type(value))
}

fn validate_module_result_value(
    signature: &ModuleSignature,
    name: &str,
    value: &Value,
    span: Span,
) -> Result<(), RuntimeError> {
    match &signature.result {
        ModuleResultType::Procedure if !matches!(value, Value::Void) => Err(runtime_error(
            span,
            format!("module procedure `{name}` returned a value"),
        )),
        ModuleResultType::Value(expected) if !runtime_value_matches(expected, value) => {
            Err(runtime_error(
                span,
                format!(
                    "module function `{name}` returned an incompatible value; expected `{}`",
                    type_name(expected)
                ),
            ))
        }
        _ => Ok(()),
    }
}

fn file_exprs(file: &FileExpr) -> Vec<&Expr> {
    match file {
        FileExpr::Call(_, args) => args.iter().collect(),
    }
}

fn is_file_builtin(name: &str) -> bool {
    file_function_names()
        .iter()
        .any(|item| normalize(item) == normalize(name))
}

fn is_string_output_procedure(name: &str) -> bool {
    matches!(
        normalize(name).as_str(),
        "вставить" | "заменить" | "удалить"
    )
}

fn validate_assignment_type(
    expected: &Type,
    expression: &Expr,
    declarations: &BTreeMap<String, Declaration>,
    algorithms: &BTreeMap<String, Algorithm>,
    profile: Profile,
    modules: &[Module],
    span: Span,
) -> Result<(), Diagnostic> {
    let actual =
        infer_expression_type(expression, declarations, algorithms, profile, modules, span)?;
    if let Some(actual) = actual {
        require_assignable(expected, &actual, span)?;
    }
    Ok(())
}

fn validate_expression_expected(
    expression: &Expr,
    expected: &Type,
    declarations: &BTreeMap<String, Declaration>,
    algorithms: &BTreeMap<String, Algorithm>,
    profile: Profile,
    modules: &[Module],
    span: Span,
) -> Result<(), Diagnostic> {
    let actual =
        infer_expression_type(expression, declarations, algorithms, profile, modules, span)?;
    if let Some(actual) = actual {
        require_assignable(expected, &actual, span)?;
    }
    Ok(())
}

fn require_assignable(expected: &Type, actual: &Type, span: Span) -> Result<(), Diagnostic> {
    if type_accepts(expected, actual) {
        Ok(())
    } else {
        Err(error(
            span,
            &format!(
                "value of type `{}` is incompatible with `{}`",
                type_name(actual),
                type_name(expected)
            ),
        ))
    }
}

fn validate_mutable_target(
    target: &Expr,
    declarations: &BTreeMap<String, Declaration>,
    span: Span,
) -> Result<(), Diagnostic> {
    let name = match target {
        Expr::Variable(name, _) => Some(name.as_str()),
        Expr::Index(array, _) => match array.as_ref() {
            Expr::Variable(name, _) => Some(name.as_str()),
            _ => None,
        },
        _ => None,
    };
    if let Some(name) = name {
        if declarations
            .get(name)
            .is_some_and(|declaration| declaration.constant)
        {
            return Err(error(span, &format!("cannot modify read-only `{name}`")));
        }
    }
    Ok(())
}

fn type_accepts(expected: &Type, actual: &Type) -> bool {
    match (expected, actual) {
        (Type::Real, Type::Integer) | (Type::Complex, Type::Integer | Type::Real) => true,
        (Type::String, Type::Character) => true,
        (
            Type::Table {
                element: expected_element,
                bounds: expected_bounds,
            },
            Type::Table {
                element: actual_element,
                bounds: actual_bounds,
            },
        ) => {
            (expected_bounds.is_empty()
                || actual_bounds.is_empty()
                || expected_bounds == actual_bounds)
                && type_accepts(expected_element, actual_element)
        }
        _ => expected == actual,
    }
}

fn infer_target_type(
    target: &Expr,
    declarations: &BTreeMap<String, Declaration>,
    algorithms: &BTreeMap<String, Algorithm>,
    profile: Profile,
    modules: &[Module],
    span: Span,
) -> Result<Option<Type>, Diagnostic> {
    match target {
        Expr::Variable(name, _) => Ok(declarations
            .get(name)
            .map(|declaration| declaration.ty.clone())),
        Expr::Index(array, indices) => {
            let Some(array_type) =
                infer_expression_type(array, declarations, algorithms, profile, modules, span)?
            else {
                return Ok(None);
            };
            for index in indices {
                validate_expression_expected(
                    index,
                    &Type::Integer,
                    declarations,
                    algorithms,
                    profile,
                    modules,
                    span,
                )?;
            }
            match array_type {
                Type::Table { element, bounds }
                    if bounds.is_empty() || indices.len() == bounds.len() =>
                {
                    Ok(Some(*element))
                }
                Type::Table { .. } => Err(error(span, "wrong number of table indices")),
                _ => Err(error(span, "indexed value must be a table")),
            }
        }
        _ => Ok(None),
    }
}

fn infer_expression_type(
    expression: &Expr,
    declarations: &BTreeMap<String, Declaration>,
    algorithms: &BTreeMap<String, Algorithm>,
    profile: Profile,
    modules: &[Module],
    span: Span,
) -> Result<Option<Type>, Diagnostic> {
    match expression {
        Expr::Literal(value) => Ok(Some(value_type(value))),
        Expr::Variable(name, variable_span) => {
            if let Some(declaration) = declarations.get(name) {
                return Ok(Some(declaration.ty.clone()));
            }
            if negated_logical_name(name)
                .and_then(|base| declarations.get(&base))
                .is_some_and(|declaration| declaration.ty == Type::Boolean)
            {
                return Ok(Some(Type::Boolean));
            }
            Err(error(
                *variable_span,
                &format!("undefined variable `{name}`"),
            ))
        }
        Expr::Index(_, _) => {
            infer_target_type(expression, declarations, algorithms, profile, modules, span)
        }
        Expr::Slice(target, start, end) => {
            let base =
                infer_expression_type(target, declarations, algorithms, profile, modules, span)?;
            validate_expression_expected(
                start,
                &Type::Integer,
                declarations,
                algorithms,
                profile,
                modules,
                span,
            )?;
            validate_expression_expected(
                end,
                &Type::Integer,
                declarations,
                algorithms,
                profile,
                modules,
                span,
            )?;
            if base.is_some_and(|ty| ty != Type::String) {
                return Err(error(span, "string slice requires a text value"));
            }
            Ok(Some(Type::String))
        }
        Expr::Call(name, arguments) => validate_call_types(
            name,
            arguments,
            declarations,
            algorithms,
            profile,
            modules,
            span,
            true,
        ),
        Expr::ModuleCall(module, name, arguments) => validate_module_call_types(
            *module,
            name,
            arguments,
            declarations,
            algorithms,
            profile,
            modules,
            span,
            true,
        ),
        Expr::Unary(operator, value) => {
            let Some(value_type) =
                infer_expression_type(value, declarations, algorithms, profile, modules, span)?
            else {
                return Ok(None);
            };
            match operator {
                UnaryOp::Not if value_type == Type::Boolean => Ok(Some(Type::Boolean)),
                UnaryOp::Not => Err(error(span, "logical negation requires a logical value")),
                UnaryOp::Negate | UnaryOp::Positive if is_numeric_type(&value_type) => {
                    Ok(Some(value_type))
                }
                UnaryOp::Negate | UnaryOp::Positive => {
                    Err(error(span, "numeric unary operator requires a number"))
                }
            }
        }
        Expr::Binary(left, operator, right) => {
            let left_type =
                infer_expression_type(left, declarations, algorithms, profile, modules, span)?;
            let right_type =
                infer_expression_type(right, declarations, algorithms, profile, modules, span)?;
            match (left_type, right_type) {
                (Some(left), Some(right)) => {
                    infer_binary_type(&left, *operator, &right, span).map(Some)
                }
                _ => Ok(None),
            }
        }
    }
}

fn validate_call_types(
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
        for (parameter, argument) in algorithm.parameters.iter().zip(arguments) {
            let argument_type = if parameter.mode == ParameterMode::Argument {
                infer_expression_type(argument, declarations, algorithms, profile, modules, span)?
            } else {
                infer_target_type(argument, declarations, algorithms, profile, modules, span)?
            };
            if let Some(argument_type) = argument_type {
                require_assignable(&parameter.ty, &argument_type, span)?;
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

fn validate_builtin_call_types(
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
                expect(1, &Type::Integer)?;
            } else {
                expect_numeric(0)?;
            }
        }
        "вещ" => {
            arity(&[1, 2])?;
            if arguments.len() == 2 {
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
        "верний регистр" | "нижний регистр" => {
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

fn builtin_result_type(name: &str) -> Option<Type> {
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
        "цел_в_лит" | "вещ_в_лит" | "верний регистр" | "нижний регистр" => {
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

fn is_numeric_type(ty: &Type) -> bool {
    matches!(ty, Type::Integer | Type::Real | Type::Complex)
}

fn infer_binary_type(
    left: &Type,
    operator: BinaryOp,
    right: &Type,
    span: Span,
) -> Result<Type, Diagnostic> {
    use BinaryOp::*;
    if matches!(
        operator,
        Equal | NotEqual | Less | LessEqual | Greater | GreaterEqual
    ) {
        let compatible = (is_numeric_type(left)
            && is_numeric_type(right)
            && *left != Type::Complex
            && *right != Type::Complex)
            || left == right
                && matches!(
                    left,
                    Type::Boolean | Type::Character | Type::String | Type::Color | Type::KeyCode
                )
            || matches!(
                (left, right),
                (Type::Integer, Type::KeyCode) | (Type::KeyCode, Type::Integer)
            );
        return if compatible {
            Ok(Type::Boolean)
        } else {
            Err(error(span, "values of these types cannot be compared"))
        };
    }
    match operator {
        And | Or if *left == Type::Boolean && *right == Type::Boolean => Ok(Type::Boolean),
        And | Or => Err(error(span, "logical operators require logical values")),
        Add if *left == Type::String && *right == Type::String => Ok(Type::String),
        Add if *left == Type::Character && *right == Type::Character => Ok(Type::String),
        Add | Subtract | Multiply | Divide | IntegerDivide | Modulo | Power
            if is_numeric_type(left) && is_numeric_type(right) =>
        {
            if *left == Type::Complex || *right == Type::Complex {
                if matches!(operator, Add | Subtract | Multiply | Divide) {
                    Ok(Type::Complex)
                } else {
                    Err(error(
                        span,
                        "this operator is not defined for complex values",
                    ))
                }
            } else {
                Ok(match operator {
                    Add | Subtract | Multiply
                        if *left == Type::Integer && *right == Type::Integer =>
                    {
                        Type::Integer
                    }
                    IntegerDivide => Type::Integer,
                    Modulo if *left == Type::Integer && *right == Type::Integer => Type::Integer,
                    Modulo => Type::Real,
                    _ => Type::Real,
                })
            }
        }
        _ => Err(error(span, "incompatible types for this operator")),
    }
}

fn validate_expr(
    expr: &Expr,
    declarations: &BTreeMap<String, Declaration>,
) -> Result<(), Diagnostic> {
    match expr {
        Expr::Variable(name, span) if !declarations.contains_key(name) => {
            if negated_logical_name(name)
                .and_then(|base| declarations.get(&base))
                .is_some_and(|declaration| declaration.ty == Type::Boolean)
            {
                Ok(())
            } else {
                Err(error(*span, &format!("undefined variable `{name}`")))
            }
        }
        Expr::Index(target, indices) => {
            validate_expr(target, declarations)?;
            for index in indices {
                validate_expr(index, declarations)?;
            }
            Ok(())
        }
        Expr::Slice(target, start, end) => {
            validate_expr(target, declarations)?;
            validate_expr(start, declarations)?;
            validate_expr(end, declarations)
        }
        Expr::Call(name, _) if is_string_output_procedure(name) => Err(error(
            expr_span(expr),
            format!("`{name}` is a procedure and cannot be used as a value"),
        )),
        Expr::ModuleCall(module, name, arguments) => {
            if let Some(expected) = module_expected_arity(*module, name) {
                if arguments.len() != expected {
                    return Err(error(
                        expr_span(expr),
                        format!("`{name}` expects {expected} argument(s)"),
                    ));
                }
            }
            for argument in arguments {
                validate_expr(argument, declarations)?;
            }
            Ok(())
        }
        Expr::Call(_, arguments) => {
            for arg in arguments {
                validate_expr(arg, declarations)?;
            }
            Ok(())
        }
        Expr::Unary(_, value) => validate_expr(value, declarations),
        Expr::Binary(left, _, right) => {
            validate_expr(left, declarations)?;
            validate_expr(right, declarations)
        }
        _ => Ok(()),
    }
}

fn validate_lvalue(
    target: &Expr,
    declarations: &BTreeMap<String, Declaration>,
) -> Result<(), Diagnostic> {
    match target {
        Expr::Variable(name, _) if declarations.contains_key(name) => Ok(()),
        Expr::Index(array, indices) => {
            let Expr::Variable(name, span) = array.as_ref() else {
                return Err(error(
                    expr_span(target),
                    "table target must be a table variable",
                ));
            };
            if !declarations
                .get(name)
                .is_some_and(|declaration| matches!(&declaration.ty, Type::Table { .. }))
            {
                return Err(error(*span, format!("`{name}` is not a table variable")));
            }
            for index in indices {
                validate_expr(index, declarations)?;
            }
            Ok(())
        }
        Expr::Variable(name, span) => Err(error(*span, format!("undefined variable `{name}`"))),
        _ => Err(error(
            expr_span(target),
            "target must be a variable or table element",
        )),
    }
}

fn expr_span(expr: &Expr) -> Span {
    match expr {
        Expr::Variable(_, span) => *span,
        Expr::Index(target, _) => expr_span(target),
        _ => Span::default(),
    }
}
