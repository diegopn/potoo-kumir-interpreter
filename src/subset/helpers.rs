use super::*;

pub(super) fn split_top_level(source: &str, delimiter: char) -> Vec<&str> {
    let mut output = Vec::new();
    let mut depth = 0usize;
    let mut start = 0;
    for (index, ch) in source.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            _ if ch == delimiter && depth == 0 => {
                output.push(&source[start..index]);
                start = index + ch.len_utf8();
            }
            _ => {}
        }
    }
    output.push(&source[start..]);
    output
}

pub(super) fn split_names(source: &str) -> Vec<&str> {
    source
        .split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .collect()
}

pub(super) fn split_keyword<'a>(source: &'a str, keyword: &str) -> Option<(&'a str, &'a str)> {
    let normalized = normalize(source);
    let keyword = normalize(keyword);
    let needle = format!(" {keyword} ");
    let index = normalized.find(&needle)?;
    let end = index + needle.len();
    Some((&source[..index], &source[end..]))
}

pub(super) fn strip_keyword_suffix<'a>(source: &'a str, keyword: &str) -> Option<&'a str> {
    let trimmed = source.trim_end();
    let lower = normalize(trimmed);
    let keyword = normalize(keyword);
    if lower.ends_with(&keyword) {
        let index = trimmed.len().checked_sub(keyword.len())?;
        let prefix = trimmed[..index].trim_end();
        if prefix.is_empty() || prefix.ends_with(char::is_whitespace) {
            return Some(prefix);
        }
    }
    None
}

pub(super) fn starts_with_keyword(source: &str, keyword: &str) -> bool {
    let source = source.trim_start();
    let lower = normalize(source);
    let keyword = normalize(keyword);
    lower
        .strip_prefix(&keyword)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(char::is_whitespace))
}

pub(super) fn is_keyword(source: &str, keyword: &str) -> bool {
    normalize(source.trim()) == normalize(keyword)
}

pub(super) fn normalize(source: &str) -> String {
    source.chars().flat_map(char::to_lowercase).collect()
}

pub(super) fn valid_identifier(name: &str) -> bool {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    is_identifier_start(first) && chars.all(is_identifier_continue)
}

pub(super) fn is_identifier_start(ch: char) -> bool {
    ch.is_alphabetic() || ch == '_'
}

pub(super) fn is_identifier_continue(ch: char) -> bool {
    is_identifier_start(ch) || ch.is_ascii_digit()
}

pub(super) fn error(span: Span, message: impl Into<String>) -> Diagnostic {
    Diagnostic {
        span,
        message: message.into(),
    }
}

pub(super) fn runtime_error(span: Span, message: impl Into<String>) -> RuntimeError {
    RuntimeError {
        span,
        message: message.into(),
    }
}
