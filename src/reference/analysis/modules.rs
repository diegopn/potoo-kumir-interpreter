use super::*;

#[derive(Clone)]
pub(in crate::reference) struct ModuleSignature {
    pub(in crate::reference) arguments: Vec<Option<Type>>,
    pub(in crate::reference) result: ModuleResultType,
}

#[derive(Clone)]
pub(in crate::reference) enum ModuleResultType {
    Procedure,
    Value(Type),
    Unspecified,
}

pub(in crate::reference) fn module_signature(
    module: Module,
    name: &str,
) -> Option<ModuleSignature> {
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
            "@@есть точка" | "@@клетка закрашена" | "@@финишная" => {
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

pub(in crate::reference) fn validate_module_call_types(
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

pub(in crate::reference) fn runtime_value_matches(expected: &Type, value: &Value) -> bool {
    !matches!(value, Value::Void) && type_accepts(expected, &value_type(value))
}

pub(in crate::reference) fn validate_module_result_value(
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
