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
            let mut condition = next.text["при".len()..].trim().to_owned();
            index += 2;
            if condition.is_empty()
                && lines.get(index).is_some_and(|next| {
                    !["кон", "все", "иначе", "кц", "при", "то"]
                        .iter()
                        .any(|keyword| is_keyword(&next.text, keyword))
                })
            {
                condition = lines[index].text.clone();
                index += 1;
            }
            let text = if condition.is_empty() {
                "кц при".to_owned()
            } else {
                format!("кц при {condition}")
            };
            joined.push(SourceLine {
                number: line.number,
                text,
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
                text: format!("при {}", next.text),
            });
            index += 2;
        } else {
            joined.push(line.clone());
            index += 1;
        }
    }
    joined
}

pub(super) fn split_source_line(line: &str) -> Vec<String> {
    let mut output = Vec::new();
    let mut current = String::new();
    let mut quote = None;
    let mut escaped = false;
    for ch in line.chars() {
        if let Some(delimiter) = quote {
            current.push(ch);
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
            '"' | '\'' => {
                quote = Some(ch);
                current.push(ch);
            }
            '|' => break,
            ';' => {
                output.push(std::mem::take(&mut current));
            }
            _ => current.push(ch),
        }
    }
    output.push(current);
    output
}

pub(super) fn split_implicit_layout(source: &str) -> Vec<String> {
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
        .map(|pair| source[pair[0]..pair[1]].trim().to_owned())
        .filter(|part| !part.is_empty())
        .collect()
}
