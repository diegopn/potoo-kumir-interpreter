use super::*;

pub(in crate::reference) fn normalize(source: &str) -> String {
    normalized_chars(source).collect()
}

fn normalized_chars(source: &str) -> impl Iterator<Item = char> + '_ {
    let mut chars = source
        .trim()
        .chars()
        .flat_map(char::to_lowercase)
        .peekable();
    std::iter::from_fn(move || {
        let character = chars.next()?;
        if character.is_whitespace() {
            while chars.peek().is_some_and(|next| next.is_whitespace()) {
                chars.next();
            }
            Some(' ')
        } else {
            Some(character)
        }
    })
}
pub(in crate::reference) fn negated_logical_name(name: &str) -> Option<String> {
    let name = normalize(name);
    let (before, after) = name.split_once(" не ")?;
    if before.is_empty() || after.is_empty() || after.contains(" не ") {
        return None;
    }
    Some(format!("{before} {after}"))
}
pub(in crate::reference) fn is_repeat_close(source: &str) -> bool {
    starts_keyword(source, "кц при") || starts_keyword(source, "кц_при")
}
pub(in crate::reference) fn repeat_close_condition(source: &str) -> Option<&str> {
    strip_keyword_prefix(source, "кц при").or_else(|| strip_keyword_prefix(source, "кц_при"))
}

pub(in crate::reference) fn strip_keyword_prefix<'a>(
    source: &'a str,
    keyword: &str,
) -> Option<&'a str> {
    let mut rest = source.trim_start();
    let words = keyword.split_whitespace().collect::<Vec<_>>();
    if words.is_empty() {
        return None;
    }
    for (index, word) in words.iter().enumerate() {
        let end = rest
            .char_indices()
            .find(|(_, ch)| ch.is_whitespace() || *ch == '(')
            .map_or(rest.len(), |(at, _)| at);
        if normalize(&rest[..end]) != normalize(word) {
            return None;
        }
        rest = &rest[end..];
        if index + 1 < words.len() {
            if !rest.starts_with(char::is_whitespace) {
                return None;
            }
            rest = rest.trim_start();
        }
    }
    Some(rest.trim_start())
}
pub(in crate::reference) fn starts_keyword(source: &str, keyword: &str) -> bool {
    let mut text = normalized_chars(source).peekable();
    for expected in normalized_chars(keyword) {
        if text.next() != Some(expected) {
            return false;
        }
    }
    text.peek().is_none_or(|next| *next == ' ' || *next == '(')
}
pub(in crate::reference) fn is_keyword(source: &str, keyword: &str) -> bool {
    normalized_chars(source).eq(normalized_chars(keyword))
}
pub(in crate::reference) fn is_terminator(source: &str, keyword: &str) -> bool {
    if is_keyword(keyword, "при") {
        starts_keyword(source, keyword)
    } else {
        is_keyword(source, keyword)
    }
}
pub(in crate::reference) fn strip_suffix_keyword<'a>(
    source: &'a str,
    keyword: &str,
) -> Option<&'a str> {
    let source = source.trim_end();
    let key = keyword.to_lowercase();
    if source.to_lowercase().ends_with(&key) {
        Some(source[..source.len().checked_sub(keyword.len())?].trim_end())
    } else {
        None
    }
}
pub(in crate::reference) fn split_keyword<'a>(
    source: &'a str,
    keyword: &str,
) -> Option<(&'a str, &'a str)> {
    let words = source
        .split_whitespace()
        .scan(0usize, |cursor, word| {
            let offset = source[*cursor..].find(word)? + *cursor;
            let end = offset + word.len();
            *cursor = end;
            Some((normalize(word), offset, end))
        })
        .collect::<Vec<_>>();
    let wanted = normalize(keyword)
        .split_whitespace()
        .map(str::to_owned)
        .collect::<Vec<_>>();
    if wanted.is_empty() || wanted.len() > words.len() {
        return None;
    }
    for start in 0..=words.len().saturating_sub(wanted.len()) {
        if words[start..start + wanted.len()]
            .iter()
            .map(|(word, _, _)| word)
            .eq(wanted.iter())
        {
            let left = words[start].1;
            let right = words[start + wanted.len() - 1].2;
            return Some((source[..left].trim_end(), source[right..].trim_start()));
        }
    }
    None
}
pub(in crate::reference) fn split_top_level(source: &str, delimiter: char) -> Vec<&str> {
    let mut out = Vec::new();
    let mut quote = None;
    let mut escaped = false;
    let mut depth = 0usize;
    let mut start = 0;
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
            '"' | '\'' => quote = Some(ch),
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            _ if ch == delimiter && depth == 0 => {
                out.push(&source[start..index]);
                start = index + ch.len_utf8();
            }
            _ => {}
        }
    }
    out.push(&source[start..]);
    out
}

pub(in crate::reference) fn split_top_level_once(
    source: &str,
    delimiter: char,
) -> Option<(&str, &str)> {
    let parts = split_top_level(source, delimiter);
    let first = *parts.first()?;
    (parts.len() > 1).then(|| (first, &source[first.len() + delimiter.len_utf8()..]))
}

pub(in crate::reference) fn split_names(source: &str) -> Vec<&str> {
    source
        .split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .collect()
}
pub(in crate::reference) fn is_identifier_start(ch: char) -> bool {
    ch.is_alphabetic() || ch == '_'
}
pub(in crate::reference) fn is_identifier_continue(ch: char) -> bool {
    is_identifier_start(ch) || ch.is_ascii_digit() || ch == '@'
}
pub(in crate::reference) fn error(span: Span, message: impl Into<String>) -> Diagnostic {
    Diagnostic {
        span,
        message: message.into(),
    }
}
pub(in crate::reference) fn runtime_error(span: Span, message: impl Into<String>) -> RuntimeError {
    RuntimeError {
        span,
        message: message.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::{is_keyword, normalize, starts_keyword};

    fn previous_normalize(source: &str) -> String {
        source
            .chars()
            .flat_map(char::to_lowercase)
            .collect::<String>()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn previous_starts_keyword(source: &str, keyword: &str) -> bool {
        let text = previous_normalize(source);
        let key = previous_normalize(keyword);
        text == key
            || text
                .strip_prefix(&key)
                .is_some_and(|rest| rest.starts_with(' ') || rest.starts_with('('))
    }

    #[test]
    fn streaming_normalization_matches_unicode_and_whitespace_behavior() {
        for source in [
            "",
            " \t\n",
            "  ВЫВОД\t\t(x)  ",
            "КЦ   ПРИ условие",
            "İstanbul",
            "ΟΣ",
        ] {
            assert_eq!(normalize(source), previous_normalize(source), "{source:?}");
        }
    }

    #[test]
    fn streaming_keyword_checks_match_previous_boundaries() {
        for (source, keyword) in [
            ("  ВЫВОД\t(x)", "вывод"),
            ("если  условие", "если"),
            ("кц   ПРИ условие", "кц при"),
            ("вывод1", "вывод"),
            ("", ""),
            ("(", ""),
        ] {
            assert_eq!(
                starts_keyword(source, keyword),
                previous_starts_keyword(source, keyword),
                "starts_keyword({source:?}, {keyword:?})"
            );
            assert_eq!(
                is_keyword(source, keyword),
                previous_normalize(source) == previous_normalize(keyword),
                "is_keyword({source:?}, {keyword:?})"
            );
        }
    }
}
