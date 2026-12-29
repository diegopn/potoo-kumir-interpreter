use super::*;

pub(super) fn split_assignment(source: &str) -> Option<(&str, &str)> {
    let mut quote = None;
    let mut escaped = false;
    let mut depth = 0usize;
    let mut chars = source.char_indices().peekable();
    while let Some((byte, ch)) = chars.next() {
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
            '"' | '\'' => quote = Some(ch),
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            ':' if depth == 0 && chars.peek().is_some_and(|(_, next)| *next == '=') => {
                return Some((&source[..byte], &source[byte + 2..]));
            }
            _ => {}
        }
    }
    None
}

pub(super) fn split_declaration_initializer(source: &str) -> Option<(&str, &str)> {
    split_assignment(source).or_else(|| split_top_level_once(source, '='))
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
        .map(|part| parse_expression(part, span.for_slice(source, part), modules))
        .collect()
}
