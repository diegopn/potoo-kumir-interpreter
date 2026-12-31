use super::*;

pub(in crate::reference) fn match_prefixed_module_name(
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

pub(in crate::reference) fn starts_prefixed_name(source: &str, name: &str) -> bool {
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

pub(in crate::reference) fn match_module_query(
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

pub(in crate::reference) fn split_module_marker(value: &str) -> (Module, String) {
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

pub(in crate::reference) fn parse_module_statement(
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
            || normalized
                .strip_prefix(&prefix)
                .is_some_and(|rest| rest.starts_with([' ', '(']))
        {
            let rest = strip_keyword_prefix(source, name).unwrap_or_default();
            let args_text = if rest.starts_with('(') && rest.ends_with(')') {
                &rest[1..rest.len() - 1]
            } else {
                rest
            };
            let args = if args_text.is_empty() {
                Vec::new()
            } else {
                parse_expression_list(args_text, span.for_slice(source, args_text), enabled)?
            };
            return Ok(Some((module, name.to_owned(), args)));
        }
    }
    Ok(None)
}

pub(in crate::reference) fn parse_file_statement(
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

pub(in crate::reference) fn parse_named_call(
    source: &str,
    span: Span,
    modules: &[Module],
) -> Result<Option<(String, Vec<Expr>)>, Diagnostic> {
    static NAMES: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
    let names = NAMES.get_or_init(|| {
        let mut names = file_function_names().to_vec();
        names.extend([
            "верхний регистр",
            "нижний регистр",
            "позиция после",
            "поз после",
        ]);
        names.sort_by_key(|name| std::cmp::Reverse(name.chars().count()));
        names
    });
    for &name in names {
        if file_function_names().contains(&name) && !modules.contains(&Module::Files) {
            continue;
        }
        if [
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

pub(in crate::reference) fn parse_zero_argument_call(
    source: &str,
    modules: &[Module],
) -> Option<String> {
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

pub(in crate::reference) fn parse_specific_call(
    source: &str,
    name: &str,
    span: Span,
    modules: &[Module],
) -> Result<Option<(String, Vec<Expr>)>, Diagnostic> {
    let source = source.trim();
    if !starts_keyword(source, name) {
        return Ok(None);
    }
    let rest = strip_keyword_prefix(source, name).unwrap_or_default();
    if !is_single_parenthesized_call(rest) {
        return Ok(None);
    }
    let args_source = &rest[1..rest.len() - 1];
    let args = if args_source.trim().is_empty() {
        Vec::new()
    } else {
        parse_expression_list(args_source, span.for_slice(source, args_source), modules)?
    };
    Ok(Some((normalize(name), args)))
}

fn is_single_parenthesized_call(source: &str) -> bool {
    if !source.starts_with('(') {
        return false;
    }
    let mut depth = 0usize;
    let mut quote = None;
    let mut escaped = false;
    for (index, ch) in source.char_indices() {
        if let Some(delimiter) = quote {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == delimiter {
                quote = None;
            }
            continue;
        }
        match ch {
            '\'' | '"' => quote = Some(ch),
            '(' => depth += 1,
            ')' => {
                let Some(next_depth) = depth.checked_sub(1) else {
                    return false;
                };
                depth = next_depth;
                if depth == 0 {
                    return index + ch.len_utf8() == source.len();
                }
            }
            _ => {}
        }
    }
    false
}

pub(in crate::reference) fn parse_call_statement(
    source: &str,
    span: Span,
    modules: &[Module],
) -> Result<Option<(String, Vec<Expr>)>, Diagnostic> {
    let Some(open) = source.find('(') else {
        let name = normalize(source.trim());
        return Ok(valid_name(&name).then_some((name, Vec::new())));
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
        parse_expression_list(args_text, span.for_slice(source, args_text), modules)?
    };
    Ok(Some((name, args)))
}
