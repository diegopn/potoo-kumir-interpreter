use super::*;

pub(super) fn join_implicit_pri_lines(lines: Vec<SourceLine>) -> Vec<SourceLine> {
    let mut joined = Vec::with_capacity(lines.len());
    let mut index = 0;
    while index < lines.len() {
        let line = &lines[index];
        if is_keyword(&line.text, "кц")
            && lines
                .get(index + 1)
                .is_some_and(|next| starts_keyword(&next.text, "при"))
        {
            let next = &lines[index + 1];
            let condition_text = next.text["при".len()..].trim();
            let mut condition_span = next.span().for_slice(&next.text, condition_text);
            let mut condition = condition_text.to_owned();
            index += 2;
            if condition.is_empty()
                && lines.get(index).is_some_and(|next| {
                    !["кон", "все", "иначе", "кц", "при", "то"]
                        .iter()
                        .any(|keyword| is_keyword(&next.text, keyword))
                })
            {
                condition = lines[index].text.clone();
                condition_span = lines[index].span();
                index += 1;
            }
            let text = if condition.is_empty() {
                "кц при".to_owned()
            } else {
                format!("кц при {condition}")
            };
            joined.push(SourceLine {
                number: line.number,
                column: line.column,
                text,
                condition_span: Some(condition_span),
            });
        } else if is_keyword(&line.text, "при")
            && lines.get(index + 1).is_some_and(|next| {
                !["кон", "все", "иначе", "кц", "при", "то"]
                    .iter()
                    .any(|keyword| is_keyword(&next.text, keyword))
            })
        {
            let next = &lines[index + 1];
            joined.push(SourceLine {
                number: line.number,
                column: line.column,
                text: format!("при {}", next.text),
                condition_span: Some(next.span()),
            });
            index += 2;
        } else {
            joined.push(line.clone());
            index += 1;
        }
    }
    joined
}

pub(super) fn split_source_line(line: &str) -> Vec<&str> {
    let mut output = Vec::new();
    let mut start = 0;
    let mut quote = None;
    let mut escaped = false;
    for (index, ch) in line.char_indices() {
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
            '|' => {
                output.push(&line[start..index]);
                return output;
            }
            ';' => {
                output.push(&line[start..index]);
                start = index + ch.len_utf8();
            }
            _ => {}
        }
    }
    output.push(&line[start..]);
    output
}

pub(super) fn split_implicit_layout(source: &str) -> Vec<&str> {
    let mut words = Vec::new();
    let mut quote = None;
    let mut escaped = false;
    let mut word_start = None;
    for (byte, ch) in source.char_indices() {
        if let Some(delimiter) = quote {
            if word_start.take().is_some() {
                words.push((byte, byte, String::new()));
            }
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == delimiter {
                quote = None;
            }
            continue;
        }
        if ch == '"' || ch == '\'' {
            if let Some(start) = word_start.take() {
                words.push((start, byte, normalize(&source[start..byte])));
            }
            quote = Some(ch);
            continue;
        }
        if is_identifier_continue(ch) {
            word_start.get_or_insert(byte);
        } else if let Some(start) = word_start.take() {
            words.push((start, byte, normalize(&source[start..byte])));
        }
    }
    if let Some(start) = word_start {
        words.push((start, source.len(), normalize(&source[start..])));
    }
    words.retain(|(_, _, word)| !word.is_empty());

    let mut boundaries = vec![0, source.len()];
    for (index, (start, end, word)) in words.iter().enumerate() {
        if matches!(
            word.as_str(),
            "все" | "кц" | "кц_при" | "то" | "иначе" | "при"
        ) && *start > 0
        {
            boundaries.push(*start);
        }
        if matches!(word.as_str(), "нач" | "выбор" | "раз" | "то" | "иначе") && *end < source.len()
        {
            boundaries.push(*end);
        }
        if word == "нц" && *end < source.len() {
            let next = words.get(index + 1).map(|(_, _, next)| next.as_str());
            let first_loop_boundary = words[index + 1..]
                .iter()
                .map(|(_, _, candidate)| candidate.as_str())
                .find(|candidate| {
                    matches!(
                        *candidate,
                        "раз"
                            | "нц"
                            | "кц"
                            | "кц_при"
                            | "все"
                            | "то"
                            | "иначе"
                            | "при"
                            | "выбор"
                            | "нач"
                    )
                });
            let is_counted_loop = first_loop_boundary == Some("раз");
            if !matches!(next, Some("пока" | "для")) && !is_counted_loop {
                boundaries.push(*end);
            }
        }
    }
    boundaries.sort_unstable();
    boundaries.dedup();
    boundaries
        .windows(2)
        .map(|pair| source[pair[0]..pair[1]].trim())
        .filter(|part| !part.is_empty())
        .collect()
}
