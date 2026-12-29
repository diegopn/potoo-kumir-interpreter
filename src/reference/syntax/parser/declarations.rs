use super::*;

pub(super) fn parse_algorithm_header(
    source: &str,
    span: Span,
) -> Result<(String, Option<Type>, Vec<Parameter>), Diagnostic> {
    let (signature, result) = if let Some((ty, rest)) = take_type_prefix(source) {
        (rest.trim(), Some(ty))
    } else {
        (source.trim(), None)
    };
    if signature.is_empty() {
        return Ok(("main".to_owned(), result, Vec::new()));
    }
    let (name, parameter_text) = if let Some(open) = signature.find('(') {
        let close = signature
            .rfind(')')
            .ok_or_else(|| error(span, "expected `)` in algorithm header"))?;
        if close < open || !signature[close + 1..].trim().is_empty() {
            return Err(error(span, "malformed algorithm parameter list"));
        }
        (&signature[..open], Some(&signature[open + 1..close]))
    } else {
        (signature, None)
    };
    let name = normalize(name.trim());
    if !valid_name(&name) {
        return Err(error(span, "invalid algorithm name"));
    }
    let mut parameters = Vec::new();
    if let Some(parameter_text) = parameter_text {
        let mut current_mode = ParameterMode::Argument;
        let mut current_type = None;
        for item in split_top_level(parameter_text, ',') {
            let item = item.trim();
            if item.is_empty() {
                if parameter_text.trim().is_empty() {
                    break;
                }
                return Err(error(span, "empty parameter group"));
            }
            let (mode, typed) = if starts_keyword(item, "аргрез") {
                (
                    Some(ParameterMode::ArgumentResult),
                    item["аргрез".len()..].trim(),
                )
            } else if starts_keyword(item, "арг рез") {
                (
                    Some(ParameterMode::ArgumentResult),
                    strip_keyword_prefix(item, "арг рез").unwrap_or_default(),
                )
            } else if starts_keyword(item, "арг") {
                (Some(ParameterMode::Argument), item["арг".len()..].trim())
            } else if starts_keyword(item, "рез") {
                (Some(ParameterMode::Result), item["рез".len()..].trim())
            } else {
                (None, item)
            };
            if let Some(mode) = mode {
                current_mode = mode;
                current_type = None;
            }
            let (ty, names, explicit_type) = if let Some((ty, names)) = take_type_prefix(typed) {
                (ty, names, true)
            } else if let Some(ty) = current_type.clone() {
                (ty, typed, false)
            } else {
                return Err(error(
                    span,
                    format!("parameter `{item}` needs a declared type"),
                ));
            };
            let names = split_names(names);
            if names.is_empty() {
                return Err(error(
                    span,
                    format!("parameter group `{item}` needs at least one name"),
                ));
            }
            if explicit_type {
                current_type = Some(ty.clone());
            }
            for name in names {
                if !valid_name(name) {
                    return Err(error(span, format!("invalid parameter name `{name}`")));
                }
                let name = normalize(name);
                if parameters
                    .iter()
                    .any(|parameter: &Parameter| parameter.name == name)
                {
                    return Err(error(span, format!("duplicate parameter `{name}`")));
                }
                parameters.push(Parameter {
                    name,
                    ty: ty.clone(),
                    mode: current_mode,
                });
            }
        }
    }
    Ok((name, result, parameters))
}

pub(super) fn parse_declaration(
    line: &str,
    span: Span,
    modules: &[Module],
) -> Result<Option<Vec<(String, Declaration)>>, Diagnostic> {
    let mut source = line.trim();
    let constant = if starts_keyword(source, "конст") {
        source = source["конст".len()..].trim();
        true
    } else {
        false
    };
    let Some((ty, names)) = take_type_prefix(source) else {
        return Ok(None);
    };
    let names = if starts_keyword(names, "таб") {
        names["таб".len()..].trim()
    } else {
        names
    };
    if names.trim().is_empty() {
        return Err(error(span, "declaration needs at least one name"));
    }
    let mut result = Vec::new();
    for item in split_top_level(names, ',') {
        let item = item.trim();
        if item.is_empty() {
            return Err(error(span, "empty name in declaration"));
        }
        let (name_with_shape, initial) = match split_declaration_initializer(item) {
            Some((name, value)) => (
                name.trim(),
                Some(parse_expression(
                    value,
                    span.for_slice(line, value),
                    modules,
                )?),
            ),
            None => (item, None),
        };
        let (name, dims) =
            if let Some(open) = name_with_shape.find('[') {
                if !name_with_shape.ends_with(']') {
                    return Err(error(span, "malformed table bounds"));
                }
                let bounds = &name_with_shape[open + 1..name_with_shape.len() - 1];
                let mut dims = Vec::new();
                for bound in bounds.split(',') {
                    let (lo, hi) = bound
                        .split_once(':')
                        .ok_or_else(|| error(span, "table bounds must use `lower:upper`"))?;
                    let lo = lo.trim().parse::<i32>().map_err(|_| {
                        error(span, "table lower bound must be an integer constant")
                    })?;
                    let hi = hi.trim().parse::<i32>().map_err(|_| {
                        error(span, "table upper bound must be an integer constant")
                    })?;
                    if hi < lo {
                        return Err(error(span, "table upper bound is below its lower bound"));
                    }
                    dims.push((lo, hi));
                }
                if !(1..=3).contains(&dims.len()) {
                    return Err(error(span, "Kumir tables have one to three dimensions"));
                }
                (name_with_shape[..open].trim(), Some(dims))
            } else {
                (name_with_shape.trim(), None)
            };
        if !valid_name(name) {
            return Err(error(span, format!("invalid identifier `{name}`")));
        }
        let ty = match (&ty, dims) {
            (Type::Table { element, .. }, Some(bounds)) => Type::Table {
                element: element.clone(),
                bounds,
            },
            (Type::Table { element, .. }, None) => {
                let _ = element;
                return Err(error(span, "table declaration needs index bounds"));
            }
            (_, Some(bounds)) => Type::Table {
                element: Box::new(ty.clone()),
                bounds,
            },
            (_, None) => ty.clone(),
        };
        if let Type::Table { bounds, .. } = &ty {
            if table_element_count(bounds).is_none_or(|count| count > MAX_TABLE_ELEMENTS) {
                return Err(error(
                    span,
                    format!("table declaration exceeds the {MAX_TABLE_ELEMENTS}-element limit"),
                ));
            }
        }
        result.push((
            normalize(name),
            Declaration {
                ty,
                initial,
                constant,
            },
        ));
    }
    Ok(Some(result))
}

pub(super) fn collect_local_declarations(
    body: &[Stmt],
    declarations: &mut BTreeMap<String, Declaration>,
    body_declarations: &mut BTreeSet<String>,
    span: Span,
) -> Result<(), Diagnostic> {
    for statement in body {
        match statement {
            Stmt::Declare {
                declarations: items,
                ..
            } => {
                for (name, declaration) in items {
                    let mut symbol = declaration.clone();
                    symbol.initial = None;
                    if declarations.insert(name.clone(), symbol).is_some() {
                        return Err(error(span, format!("duplicate declaration `{name}`")));
                    }
                    body_declarations.insert(name.clone());
                }
            }
            Stmt::If { yes, no, .. } => {
                collect_local_declarations(yes, declarations, body_declarations, span)?;
                collect_local_declarations(no, declarations, body_declarations, span)?;
            }
            Stmt::Choose {
                branches,
                otherwise,
                ..
            } => {
                for (_, nested) in branches {
                    collect_local_declarations(nested, declarations, body_declarations, span)?;
                }
                collect_local_declarations(otherwise, declarations, body_declarations, span)?;
            }
            Stmt::While { body, .. }
            | Stmt::For { body, .. }
            | Stmt::Repeat { body, .. }
            | Stmt::RepeatUntil { body, .. }
            | Stmt::Loop { body, .. } => {
                collect_local_declarations(body, declarations, body_declarations, span)?;
            }
            _ => {}
        }
    }
    Ok(())
}

pub(super) fn take_type_prefix(source: &str) -> Option<(Type, &str)> {
    let source = source.trim_start();
    let word_end = source.find(char::is_whitespace).unwrap_or(source.len());
    let word = normalize(&source[..word_end]);
    let scalar = match word.as_str() {
        "цел" | "целтаб" => Type::Integer,
        "вещ" | "вещтаб" => Type::Real,
        "лог" | "логтаб" => Type::Boolean,
        "сим" | "симтаб" => Type::Character,
        "лит" | "литтаб" => Type::String,
        "компл" => Type::Complex,
        "цвет" => Type::Color,
        "сканкод" => Type::KeyCode,
        "файл" => Type::File,
        _ => return None,
    };
    let attached_table = word.ends_with("таб");
    let rest = source[word_end..].trim_start();
    if attached_table {
        return Some((
            Type::Table {
                element: Box::new(scalar),
                bounds: Vec::new(),
            },
            rest,
        ));
    }
    if starts_keyword(rest, "таб") {
        return Some((
            Type::Table {
                element: Box::new(scalar),
                bounds: Vec::new(),
            },
            rest["таб".len()..].trim_start(),
        ));
    }
    Some((scalar, rest))
}

pub(in crate::reference) fn valid_name(name: &str) -> bool {
    !name.trim().is_empty()
        && name
            .chars()
            .all(|ch| ch.is_alphanumeric() || ch == '_' || ch.is_whitespace())
        && name
            .chars()
            .next()
            .is_some_and(|ch| ch.is_alphabetic() || ch == '_')
}
