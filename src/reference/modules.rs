use super::*;

pub(super) fn modules_for_name(name: &str, enabled: &[Module]) -> Option<Module> {
    let name = normalize(name);
    enabled.iter().copied().find(|module| {
        module_expression_names(*module)
            .iter()
            .any(|command| normalize(command) == name)
    })
}

pub(super) fn match_prefixed_module_name(
    source: &str,
    enabled: &[Module],
) -> Option<(Module, &'static str)> {
    let mut names = enabled
        .iter()
        .flat_map(|module| {
            module_expression_names(*module)
                .iter()
                .filter(|name| name.starts_with('@'))
                .map(move |name| (*module, *name))
        })
        .collect::<Vec<_>>();
    names.sort_by_key(|(_, name)| std::cmp::Reverse(name.chars().count()));
    names
        .into_iter()
        .find(|(_, name)| starts_prefixed_name(source, name))
}

pub(super) fn starts_prefixed_name(source: &str, name: &str) -> bool {
    let source = normalize(source);
    let name = normalize(name);
    source == name
        || source.strip_prefix(&name).is_some_and(|rest| {
            rest.chars().next().is_some_and(|next| {
                next.is_whitespace()
                    || matches!(
                        next,
                        '(' | ')' | '[' | ']' | ',' | ':' | '=' | '<' | '>' | '+' | '-' | '*' | '/'
                    )
            })
        })
}

pub(super) fn module_expression_names(module: Module) -> &'static [&'static str] {
    match module {
        Module::Robot => &[
            "слева стена",
            "справа стена",
            "сверху стена",
            "снизу стена",
            "слева свободно",
            "справа свободно",
            "сверху свободно",
            "снизу свободно",
            "клетка закрашена",
            "клетка чистая",
            "радиация",
            "температура",
            "@@закрашена",
            "@@метка",
            "@@верхняя буква",
            "@@нижняя буква",
            "@@температура",
            "@@радиация",
        ],
        Module::Draftsman => &["@есть отрезок в области"],
        Module::IsometricRobot => &[
            "впереди стена",
            "впереди свободно",
            "клетка закрашена",
            "клетка чистая",
            "@@есть точка",
            "@@клетка закрашена",
            "@@положение робота x",
            "@@положение робота y",
            "@@размер поля x",
            "@@размер поля y",
        ],
        Module::Keyboard => &["сигнал клав", "код клав"],
        Module::Painter => &[
            "CMYK",
            "CMYKA",
            "RGB",
            "RGBA",
            "HSL",
            "HSLA",
            "HSV",
            "HSVA",
            "ширина листа",
            "высота листа",
            "центр x",
            "центр y",
            "ширина текста",
            "значение в точке",
        ],
        Module::Vodoley => &[
            "размер A",
            "размер B",
            "размер C",
            "размер А",
            "размер В",
            "размер С",
            "в сосуде A",
            "в сосуде B",
            "в сосуде C",
            "в сосуде А",
            "в сосуде В",
            "в сосуде С",
            "@решено",
        ],
        Module::Grasshopper
        | Module::Turtle
        | Module::ComplexNumbers
        | Module::Files
        | Module::Strings => &[],
    }
}

pub(super) fn module_zero_argument_names(module: Module) -> &'static [&'static str] {
    match module {
        Module::Robot => &[
            "слева стена",
            "справа стена",
            "сверху стена",
            "снизу стена",
            "слева свободно",
            "справа свободно",
            "сверху свободно",
            "снизу свободно",
            "клетка закрашена",
            "клетка чистая",
            "радиация",
            "температура",
        ],
        Module::IsometricRobot => &[
            "впереди стена",
            "впереди свободно",
            "клетка закрашена",
            "клетка чистая",
            "@@положение робота x",
            "@@положение робота y",
            "@@размер поля x",
            "@@размер поля y",
        ],
        Module::Keyboard => &["сигнал клав", "код клав"],
        Module::Painter => &["ширина листа", "высота листа", "центр x", "центр y"],
        Module::Vodoley => &[
            "размер A",
            "размер B",
            "размер C",
            "размер А",
            "размер В",
            "размер С",
            "в сосуде A",
            "в сосуде B",
            "в сосуде C",
            "в сосуде А",
            "в сосуде В",
            "в сосуде С",
            "@решено",
        ],
        Module::Draftsman
        | Module::Grasshopper
        | Module::Turtle
        | Module::ComplexNumbers
        | Module::Files
        | Module::Strings => &[],
    }
}

pub(super) fn keyboard_key_code(name: &str) -> Option<i32> {
    let name = normalize(name);
    let key = name.strip_prefix("кл_")?;
    let special = match key {
        "назад" | "backspace" => Some(0x0100_0003),
        "tab" => Some(0x0100_0001),
        "ввод" | "enter" | "return" => Some(0x0100_0004),
        "пробел" | "space" => Some(32),
        "pageup" | "pgup" => Some(0x0100_0016),
        "pagedown" | "pgdown" => Some(0x0100_0017),
        "home" => Some(0x0100_0010),
        "end" => Some(0x0100_0011),
        "insert" => Some(0x0100_0006),
        "delete" => Some(0x0100_0007),
        "влево" => Some(0x0100_0012),
        "вверх" => Some(0x0100_0013),
        "вправо" => Some(0x0100_0014),
        "вниз" => Some(0x0100_0015),
        "х" => Some('[' as i32),
        "ъ" => Some(']' as i32),
        "ж" => Some(';' as i32),
        "э" => Some('\'' as i32),
        "б" => Some(',' as i32),
        "ю" => Some('.' as i32),
        _ => None,
    };
    if special.is_some() {
        return special;
    }
    if let Some(number) = key.strip_prefix('f').and_then(|n| n.parse::<i32>().ok()) {
        if (1..=12).contains(&number) && key == format!("f{number}") {
            return Some(0x0100_0030 + number - 1);
        }
    }
    if key.len() == 1 {
        let ch = key.chars().next()?;
        if ch.is_ascii_digit() {
            return Some(ch as i32);
        }
        if ch.is_ascii_lowercase() {
            return Some(ch.to_ascii_uppercase() as i32);
        }
    }
    let latin = match key {
        "й" => 'Q',
        "ц" => 'W',
        "у" => 'E',
        "к" => 'R',
        "е" => 'T',
        "н" => 'Y',
        "г" => 'U',
        "ш" => 'I',
        "щ" => 'O',
        "з" => 'P',
        "ф" => 'A',
        "ы" => 'S',
        "в" => 'D',
        "а" => 'F',
        "п" => 'G',
        "р" => 'H',
        "о" => 'J',
        "л" => 'K',
        "д" => 'L',
        "я" => 'Z',
        "ч" => 'X',
        "с" => 'C',
        "м" => 'V',
        "и" => 'B',
        "т" => 'N',
        "ь" => 'M',
        _ => return None,
    };
    Some(latin as i32)
}

pub(super) fn match_module_query(
    source: &str,
    enabled: &[Module],
) -> Option<(Module, &'static str)> {
    let key = normalize(source);
    let module = modules_for_name(&key, enabled)?;
    let name = module_zero_argument_names(module)
        .iter()
        .find(|name| normalize(name) == key)?;
    Some((module, *name))
}

pub(super) fn split_module_marker(value: &str) -> (Module, String) {
    let value = value.trim_start_matches('@');
    let (module_name, command) = value.split_once(':').unwrap_or(("", value));
    let module = Module::from_name(module_name)
        .or_else(|| {
            [
                Module::Robot,
                Module::Draftsman,
                Module::Grasshopper,
                Module::IsometricRobot,
                Module::Turtle,
                Module::Keyboard,
                Module::Painter,
                Module::Vodoley,
                Module::ComplexNumbers,
            ]
            .into_iter()
            .find(|module| normalize(module.canonical_name()) == normalize(module_name))
        })
        .unwrap_or(Module::Robot);
    (module, command.to_owned())
}

pub(super) fn parse_module_statement(
    source: &str,
    span: Span,
    enabled: &[Module],
) -> Result<Option<(Module, String, Vec<Expr>)>, Diagnostic> {
    let normalized = normalize(source);
    let mut commands = enabled
        .iter()
        .flat_map(|module| {
            module_command_names(*module)
                .iter()
                .map(move |name| (*module, *name))
        })
        .collect::<Vec<_>>();
    commands.sort_by_key(|(_, name)| std::cmp::Reverse(name.chars().count()));
    for (module, name) in commands {
        if !enabled.contains(&module) {
            continue;
        }
        let prefix = normalize(name);
        if normalized == prefix
            || normalized.starts_with(&(prefix.clone() + " "))
            || normalized.starts_with(&(prefix.clone() + "("))
        {
            let rest = source[name.len()..].trim();
            let args_text = if rest.starts_with('(') && rest.ends_with(')') {
                &rest[1..rest.len() - 1]
            } else {
                rest
            };
            let args = if args_text.is_empty() {
                Vec::new()
            } else {
                parse_expression_list(args_text, span, enabled)?
            };
            return Ok(Some((module, name.to_owned(), args)));
        }
    }
    Ok(None)
}

pub(super) fn parse_file_statement(
    source: &str,
    span: Span,
    enabled: &[Module],
) -> Result<Option<FileExpr>, Diagnostic> {
    if !enabled.contains(&Module::Files) {
        return Ok(None);
    }
    let names = file_function_names();
    for command in names {
        if let Some((name, args)) = parse_specific_call(source, command, span, enabled)? {
            return Ok(Some(FileExpr::Call(name, args)));
        }
    }
    Ok(None)
}

pub(super) fn parse_named_call(
    source: &str,
    span: Span,
    modules: &[Module],
) -> Result<Option<(String, Vec<Expr>)>, Diagnostic> {
    let mut names = file_function_names().to_vec();
    names.extend([
        "верний регистр",
        "нижний регистр",
        "позиция после",
        "поз после",
    ]);
    names.sort_by_key(|name| std::cmp::Reverse(name.chars().count()));
    for name in names {
        if file_function_names().contains(&name) && !modules.contains(&Module::Files) {
            continue;
        }
        if [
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
        .contains(&name)
            && !modules.contains(&Module::Strings)
        {
            continue;
        }
        if let Some(call) = parse_specific_call(source, name, span, modules)? {
            return Ok(Some(call));
        }
    }
    Ok(None)
}

pub(super) fn parse_zero_argument_call(source: &str, modules: &[Module]) -> Option<String> {
    let name = normalize(source);
    if name == "время" {
        return Some(name);
    }
    if modules.contains(&Module::Files)
        && ["рабочий каталог", "каталог программы", "консоль"].contains(&name.as_str())
    {
        return Some(name);
    }
    None
}

pub(super) fn parse_specific_call(
    source: &str,
    name: &str,
    span: Span,
    modules: &[Module],
) -> Result<Option<(String, Vec<Expr>)>, Diagnostic> {
    let source = source.trim();
    if !starts_keyword(source, name) {
        return Ok(None);
    }
    let rest = source[name.len()..].trim();
    if !rest.starts_with('(') || !rest.ends_with(')') {
        return Ok(None);
    }
    let args_source = &rest[1..rest.len() - 1];
    let args = if args_source.trim().is_empty() {
        Vec::new()
    } else {
        parse_expression_list(args_source, span, modules)?
    };
    Ok(Some((normalize(name), args)))
}

pub(super) fn file_function_names() -> &'static [&'static str] {
    &[
        "открыть на чтение",
        "открыть на запись",
        "открыть на добавление",
        "закрыть",
        "начать чтение",
        "конец файла",
        "есть данные",
        "установить кодировку",
        "можно открыть на чтение",
        "можно открыть на запись",
        "существует",
        "является каталогом",
        "создать каталог",
        "удалить_файл",
        "удалить_каталог",
        "полный путь",
        "рабочий каталог",
        "каталог программы",
        "назначить ввод",
        "назначить вывод",
        "консоль",
    ]
}

pub(super) fn parse_call_statement(
    source: &str,
    span: Span,
    modules: &[Module],
) -> Result<Option<(String, Vec<Expr>)>, Diagnostic> {
    let Some(open) = source.find('(') else {
        return Ok(None);
    };
    if !source.ends_with(')') {
        return Ok(None);
    }
    let name = normalize(source[..open].trim());
    if !valid_name(&name) {
        return Ok(None);
    }
    let args_text = &source[open + 1..source.len() - 1];
    let args = if args_text.trim().is_empty() {
        Vec::new()
    } else {
        parse_expression_list(args_text, span, modules)?
    };
    Ok(Some((name, args)))
}

pub(super) fn module_command_names(module: Module) -> &'static [&'static str] {
    match module {
        Module::Robot => &[
            "закрасить",
            "влево",
            "вправо",
            "вверх",
            "вниз",
            "слева стена",
            "справа стена",
            "сверху стена",
            "снизу стена",
            "слева свободно",
            "справа свободно",
            "сверху свободно",
            "снизу свободно",
            "клетка закрашена",
            "клетка чистая",
            "радиация",
            "температура",
            "@@размер поля",
            "@@робот",
        ],
        Module::Draftsman => &[
            "опустить перо",
            "поднять перо",
            "выбрать чернила",
            "сместиться в точку",
            "сместиться на вектор",
            "написать",
        ],
        Module::Grasshopper => &["вперед", "назад", "перекрасить"],
        Module::IsometricRobot => &[
            "вперед",
            "повернуть налево",
            "повернуть направо",
            "закрасить",
            "впереди стена",
            "впереди свободно",
            "клетка закрашена",
            "клетка чистая",
        ],
        Module::Turtle => &[
            "опустить хвост",
            "поднять хвост",
            "вперед",
            "назад",
            "влево",
            "вправо",
        ],
        Module::Keyboard => &["сигнал клав", "код клав", "сброс клав"],
        Module::Painter => &[
            "CMYK",
            "CMYKA",
            "RGB",
            "RGBA",
            "HSL",
            "HSLA",
            "HSV",
            "HSVA",
            "разложить в CMYK",
            "разложить в RGB",
            "разложить в RGBA",
            "разложить в HSL",
            "разложить в HSLA",
            "разложить в HSV",
            "разложить в HSVA",
            "новый лист",
            "загрузить лист",
            "сохранить лист",
            "перо",
            "кисть",
            "убрать кисть",
            "плотность",
            "шрифт",
            "в точку",
            "линия в точку",
            "линия",
            "многоугольник",
            "пиксель",
            "прямоугольник",
            "окружность",
            "эллипс",
            "надпись",
            "залить",
            "ширина листа",
            "высота листа",
            "центр x",
            "центр y",
            "ширина текста",
            "значение в точке",
        ],
        Module::Vodoley => &[
            "наполни A",
            "наполни B",
            "наполни C",
            "наполни А",
            "наполни В",
            "наполни С",
            "вылей A",
            "вылей B",
            "вылей C",
            "вылей А",
            "вылей В",
            "вылей С",
            "перелей из A в B",
            "перелей из A в C",
            "перелей из B в A",
            "перелей из B в C",
            "перелей из C в A",
            "перелей из C в B",
            "перелей из А в В",
            "перелей из А в С",
            "перелей из В в А",
            "перелей из В в С",
            "перелей из С в А",
            "перелей из С в В",
            "размер A",
            "размер B",
            "размер C",
            "размер А",
            "размер В",
            "размер С",
            "в сосуде A",
            "в сосуде B",
            "в сосуде C",
            "в сосуде А",
            "в сосуде В",
            "в сосуде С",
        ],
        Module::ComplexNumbers | Module::Files | Module::Strings => &[],
    }
}

pub(super) fn module_argument_modes(
    module: Module,
    name: &str,
    argument_count: usize,
) -> Vec<ModuleArgumentMode> {
    let mut modes = vec![ModuleArgumentMode::Argument; argument_count];
    if module == Module::Painter && normalize(name).starts_with("разложить в ") {
        for mode in modes.iter_mut().skip(1) {
            *mode = ModuleArgumentMode::ArgumentResult;
        }
    } else if module == Module::Robot
        && matches!(normalize(name).as_str(), "@@размер поля" | "@@робот")
    {
        modes.fill(ModuleArgumentMode::Result);
    }
    modes
}

pub(super) fn module_expected_arity(module: Module, name: &str) -> Option<usize> {
    let name = normalize(name);
    let matches = |names: &[&str]| names.iter().any(|candidate| normalize(candidate) == name);
    match module {
        Module::Robot => {
            if matches(&["@@размер поля", "@@робот"]) {
                Some(2)
            } else if matches(&[
                "@@закрашена",
                "@@метка",
                "@@верхняя буква",
                "@@нижняя буква",
                "@@температура",
                "@@радиация",
            ]) {
                Some(2)
            } else if matches(&[
                "закрасить",
                "влево",
                "вправо",
                "вверх",
                "вниз",
                "слева стена",
                "справа стена",
                "сверху стена",
                "снизу стена",
                "слева свободно",
                "справа свободно",
                "сверху свободно",
                "снизу свободно",
                "клетка закрашена",
                "клетка чистая",
                "радиация",
                "температура",
            ]) {
                Some(0)
            } else {
                None
            }
        }
        Module::Draftsman => {
            if name == "@есть отрезок в области" {
                Some(3)
            } else if name == "выбрать чернила" {
                Some(1)
            } else if matches(&["сместиться в точку", "сместиться на вектор"])
            {
                Some(2)
            } else if name == "написать" {
                Some(2)
            } else if matches(&["опустить перо", "поднять перо"]) {
                Some(0)
            } else {
                None
            }
        }
        Module::Grasshopper => {
            if matches(&["вперед", "назад"]) {
                Some(1)
            } else if name == "перекрасить" {
                Some(0)
            } else {
                None
            }
        }
        Module::IsometricRobot => {
            if matches(&["@@есть точка", "@@клетка закрашена"]) {
                Some(2)
            } else if matches(&[
                "@@положение робота x",
                "@@положение робота y",
                "@@размер поля x",
                "@@размер поля y",
            ]) {
                Some(0)
            } else if matches(&[
                "вперед",
                "повернуть налево",
                "повернуть направо",
                "закрасить",
                "впереди стена",
                "впереди свободно",
                "клетка закрашена",
                "клетка чистая",
                "@@положение робота x",
                "@@положение робота y",
                "@@размер поля x",
                "@@размер поля y",
            ]) {
                Some(0)
            } else {
                None
            }
        }
        Module::Turtle => {
            if matches(&["вперед", "назад", "влево", "вправо"]) {
                Some(1)
            } else if matches(&["опустить хвост", "поднять хвост"]) {
                Some(0)
            } else {
                None
            }
        }
        Module::Keyboard => matches(&["сигнал клав", "код клав", "сброс клав"]).then_some(0),
        Module::Painter => match name.as_str() {
            "hsl" | "hsv" | "rgb" => Some(3),
            "cmyk" => Some(4),
            "cmyka" => Some(5),
            "rgba" | "hsla" | "hsva" => Some(4),
            "разложить в cmyk" | "разложить в hsla" | "разложить в hsva" => {
                Some(5)
            }
            "разложить в rgb" | "разложить в hsl" | "разложить в hsv" => {
                Some(4)
            }
            "разложить в rgba" => Some(5),
            "новый лист" => Some(3),
            "загрузить лист" | "сохранить лист" | "плотность" => {
                Some(1)
            }
            "перо" | "шрифт" => Some(if name == "перо" { 2 } else { 4 }),
            "кисть" => Some(1),
            "убрать кисть" | "ширина листа" | "высота листа" | "центр x" | "центр y" => {
                Some(0)
            }
            "в точку" | "линия в точку" | "значение в точке" | "залить" => {
                Some(2)
            }
            "линия" | "прямоугольник" | "эллипс" => Some(4),
            "многоугольник" => Some(3),
            "пиксель" => Some(3),
            "окружность" => Some(3),
            "надпись" => Some(3),
            "ширина текста" => Some(1),
            _ => None,
        },
        Module::Vodoley => matches(&[
            "наполни A",
            "наполни B",
            "наполни C",
            "наполни А",
            "наполни В",
            "наполни С",
            "вылей A",
            "вылей B",
            "вылей C",
            "вылей А",
            "вылей В",
            "вылей С",
            "перелей из A в B",
            "перелей из A в C",
            "перелей из B в A",
            "перелей из B в C",
            "перелей из C в A",
            "перелей из C в B",
            "перелей из А в В",
            "перелей из А в С",
            "перелей из В в А",
            "перелей из В в С",
            "перелей из С в А",
            "перелей из С в В",
            "размер A",
            "размер B",
            "размер C",
            "размер А",
            "размер В",
            "размер С",
            "в сосуде A",
            "в сосуде B",
            "в сосуде C",
            "в сосуде А",
            "в сосуде В",
            "в сосуде С",
            "@решено",
        ])
        .then_some(0),
        Module::ComplexNumbers | Module::Files | Module::Strings => None,
    }
}
