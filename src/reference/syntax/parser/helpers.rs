use super::*;

pub(super) fn split_assignment(source: &str) -> Option<(&str, &str)> {
    let mut quote = None;
    let mut depth = 0usize;
    let mut previous = None;
    let mut chars = source.char_indices().peekable();
    while let Some((byte, ch)) = chars.next() {
        if let Some(q) = quote {
            if ch == q && previous != Some('\\') {
                quote = None;
            }
        } else {
            match ch {
                '"' | '\'' => quote = Some(ch),
                '(' | '[' => depth += 1,
                ')' | ']' => depth = depth.saturating_sub(1),
                ':' if depth == 0 && chars.peek().is_some_and(|(_, next)| *next == '=') => {
                    return Some((&source[..byte], &source[byte + 2..]));
                }
                _ => {}
            }
        }
        previous = Some(ch);
    }
    None
}

pub(super) fn split_declaration_initializer(source: &str) -> Option<(&str, &str)> {
    if let Some(found) = split_assignment(source) {
        return Some(found);
    }
    let mut quote = None;
    let mut depth = 0usize;
    for (byte, ch) in source.char_indices() {
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            }
            continue;
        }
        match ch {
            '"' | '\'' => quote = Some(ch),
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            '=' if depth == 0 => return Some((&source[..byte], &source[byte + 1..])),
            _ => {}
        }
    }
    None
}

pub(in crate::reference) fn parse_expression_list(
    source: &str,
    span: Span,
    modules: &[Module],
) -> Result<Vec<Expr>, Diagnostic> {
    let parts = split_top_level(source, ',');
    if parts.is_empty() || parts.iter().any(|part| part.trim().is_empty()) {
        return Err(error(span, "expected one or more values"));
    }
    parts
        .into_iter()
        .map(|part| parse_expression(part.trim(), span, modules))
        .collect()
}
