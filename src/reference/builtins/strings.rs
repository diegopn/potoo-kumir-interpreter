use super::*;

pub(in crate::reference) fn as_char(value: &Value, span: Span) -> Result<char, RuntimeError> {
    match value {
        Value::Character(ch) => Ok(*ch),
        Value::String(text) if text.chars().count() == 1 => Ok(text.chars().next().unwrap()),
        _ => Err(runtime_error(span, "expected one character")),
    }
}
pub(in crate::reference) fn find_position(text: &str, fragment: &str, start: usize) -> i32 {
    let index = start.saturating_sub(1);
    let suffix = text.chars().skip(index).collect::<String>();
    suffix.find(fragment).map_or(0, |byte| {
        (index + suffix[..byte].chars().count() + 1) as i32
    })
}
pub(in crate::reference) fn cp1251_code(ch: char) -> Option<i32> {
    if (ch as u32) <= 0x7f {
        return Some(ch as i32);
    }
    if ('А'..='я').contains(&ch) {
        return Some(ch as i32 - 'А' as i32 + 0xC0);
    }
    match ch {
        'Ё' => Some(0xA8),
        'ё' => Some(0xB8),
        'Ђ' => Some(0x80),
        'Ѓ' => Some(0x81),
        '‚' => Some(0x82),
        'ѓ' => Some(0x83),
        '„' => Some(0x84),
        '…' => Some(0x85),
        '†' => Some(0x86),
        '‡' => Some(0x87),
        '€' => Some(0x88),
        '‰' => Some(0x89),
        'Љ' => Some(0x8A),
        '‹' => Some(0x8B),
        'Њ' => Some(0x8C),
        'Ќ' => Some(0x8D),
        'Ћ' => Some(0x8E),
        'Џ' => Some(0x8F),
        'ђ' => Some(0x90),
        '‘' => Some(0x91),
        '’' => Some(0x92),
        '“' => Some(0x93),
        '”' => Some(0x94),
        '•' => Some(0x95),
        '–' => Some(0x96),
        '—' => Some(0x97),
        '™' => Some(0x99),
        'љ' => Some(0x9A),
        '›' => Some(0x9B),
        'њ' => Some(0x9C),
        'ќ' => Some(0x9D),
        'ћ' => Some(0x9E),
        'џ' => Some(0x9F),
        ' ' => Some(0xA0),
        'Ў' => Some(0xA1),
        'ў' => Some(0xA2),
        'Ј' => Some(0xA3),
        '¤' => Some(0xA4),
        'Ґ' => Some(0xA5),
        '¦' => Some(0xA6),
        '§' => Some(0xA7),
        '©' => Some(0xA9),
        'Є' => Some(0xAA),
        '«' => Some(0xAB),
        '¬' => Some(0xAC),
        '­' => Some(0xAD),
        '®' => Some(0xAE),
        'Ї' => Some(0xAF),
        '°' => Some(0xB0),
        '±' => Some(0xB1),
        'ґ' => Some(0xB2),
        '³' => Some(0xB3),
        'µ' => Some(0xB5),
        '¶' => Some(0xB6),
        '·' => Some(0xB7),
        'є' => Some(0xBA),
        '»' => Some(0xBB),
        'ј' => Some(0xBC),
        'Ѕ' => Some(0xBD),
        'ѕ' => Some(0xBE),
        'ї' => Some(0xBF),
        _ => None,
    }
}
pub(in crate::reference) fn cp1251_char(code: i32) -> Option<char> {
    if (0..=0x7f).contains(&code) {
        return char::from_u32(code as u32);
    }
    if (0xC0..=0xFF).contains(&code) {
        return char::from_u32(('А' as i32 + code - 0xC0) as u32);
    }
    Some(match code {
        0x80 => 'Ђ',
        0x81 => 'Ѓ',
        0x82 => '‚',
        0x83 => 'ѓ',
        0x84 => '„',
        0x85 => '…',
        0x86 => '†',
        0x87 => '‡',
        0x88 => '€',
        0x89 => '‰',
        0x8A => 'Љ',
        0x8B => '‹',
        0x8C => 'Њ',
        0x8D => 'Ќ',
        0x8E => 'Ћ',
        0x8F => 'Џ',
        0x90 => 'ђ',
        0x91 => '‘',
        0x92 => '’',
        0x93 => '“',
        0x94 => '”',
        0x95 => '•',
        0x96 => '–',
        0x97 => '—',
        0x99 => '™',
        0x9A => 'љ',
        0x9B => '›',
        0x9C => 'њ',
        0x9D => 'ќ',
        0x9E => 'ћ',
        0x9F => 'џ',
        0xA0 => ' ',
        0xA1 => 'Ў',
        0xA2 => 'ў',
        0xA3 => 'Ј',
        0xA4 => '¤',
        0xA5 => 'Ґ',
        0xA6 => '¦',
        0xA7 => '§',
        0xA8 => 'Ё',
        0xA9 => '©',
        0xAA => 'Є',
        0xAB => '«',
        0xAC => '¬',
        0xAD => '­',
        0xAE => '®',
        0xAF => 'Ї',
        0xB0 => '°',
        0xB1 => '±',
        0xB2 => 'ґ',
        0xB3 => '³',
        0xB5 => 'µ',
        0xB6 => '¶',
        0xB7 => '·',
        0xB8 => 'ё',
        0xBA => 'є',
        0xBB => '»',
        0xBC => 'ј',
        0xBD => 'Ѕ',
        0xBE => 'ѕ',
        0xBF => 'ї',
        _ => return None,
    })
}

pub(in crate::reference) fn split_input_values(source: &str) -> Result<Vec<String>, String> {
    let mut values = Vec::new();
    let mut current = String::new();
    let mut quote = None;
    let mut escaped = false;
    let mut token_started = false;
    for ch in source.chars() {
        if let Some(delimiter) = quote {
            if escaped {
                current.push(match ch {
                    'n' => '\n',
                    'r' => '\r',
                    't' => '\t',
                    other => other,
                });
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == delimiter {
                quote = None;
            } else {
                current.push(ch);
            }
            continue;
        }
        match ch {
            '"' | '\'' => {
                quote = Some(ch);
                token_started = true;
            }
            ch if ch.is_whitespace() => {
                if token_started {
                    values.push(std::mem::take(&mut current));
                    token_started = false;
                }
            }
            _ => {
                current.push(ch);
                token_started = true;
            }
        }
    }
    if quote.is_some() {
        return Err("input contains an unterminated quoted value".to_owned());
    }
    if token_started {
        values.push(current);
    }
    Ok(values)
}

pub(in crate::reference) fn parse_input(
    raw: &str,
    ty: &Type,
    span: Span,
) -> Result<Value, RuntimeError> {
    let raw = raw.trim();
    match ty {
        Type::Integer => raw
            .parse::<i32>()
            .map(Value::Integer)
            .map_err(|_| runtime_error(span, "input is outside the Kumir integer range")),
        Type::Real => raw
            .parse::<f64>()
            .map(Value::Real)
            .map_err(|_| runtime_error(span, "input is not a real number")),
        Type::Complex => parse_complex_value(raw)
            .map(Value::Complex)
            .ok_or_else(|| runtime_error(span, "input is not a complex number")),
        Type::Boolean => match normalize(raw).as_str() {
            "да" => Ok(Value::Boolean(true)),
            "нет" => Ok(Value::Boolean(false)),
            _ => Err(runtime_error(span, "logical input must be `да` or `нет`")),
        },
        Type::Character if raw.chars().count() == 1 => {
            Ok(Value::Character(raw.chars().next().unwrap()))
        }
        Type::Character => Err(runtime_error(
            span,
            "character input must contain one character",
        )),
        Type::String => Ok(Value::String(raw.to_owned())),
        _ => Err(runtime_error(span, "input for this type is not supported")),
    }
}

pub(in crate::reference) fn parse_complex_value(source: &str) -> Option<Complex> {
    let compact = source
        .chars()
        .filter(|ch| !ch.is_whitespace())
        .collect::<String>()
        .replace(['е', 'Е'], "e");
    if compact.is_empty() {
        return None;
    }
    let mut value = Complex {
        real: 0.0,
        imaginary: 0.0,
    };
    let mut characters = compact.char_indices();
    let mut previous = characters.next()?.1;
    let mut term_start = 0;
    for (byte_index, character) in characters {
        if matches!(character, '+' | '-') && !matches!(previous, 'e' | 'E') {
            accumulate_complex_term(&compact[term_start..byte_index], &mut value)?;
            term_start = byte_index;
        }
        previous = character;
    }
    accumulate_complex_term(&compact[term_start..], &mut value)?;
    Some(value)
}

pub(in crate::reference) fn accumulate_complex_term(term: &str, value: &mut Complex) -> Option<()> {
    if term.is_empty() {
        return None;
    }
    if let Some(coefficient) = term.strip_suffix('i') {
        let coefficient = coefficient.strip_suffix('*').unwrap_or(coefficient);
        let imaginary = match coefficient {
            "" | "+" => 1.0,
            "-" => -1.0,
            _ => coefficient.parse::<f64>().ok()?,
        };
        value.imaginary += imaginary;
    } else {
        value.real += term.parse::<f64>().ok()?;
    }
    Some(())
}

pub(in crate::reference) fn string_byte_range(
    text: &str,
    start: usize,
    end: usize,
) -> Option<(usize, usize)> {
    if start > end {
        return None;
    }
    let mut byte_start = (start == 0).then_some(0);
    let mut byte_end = (end == 0).then_some(0);
    let mut character_count = 0;
    for (index, (byte_index, _)) in text.char_indices().enumerate() {
        if index == start {
            byte_start = Some(byte_index);
        }
        if index == end {
            byte_end = Some(byte_index);
            break;
        }
        character_count = index + 1;
    }
    if byte_start.is_none() && start == character_count {
        byte_start = Some(text.len());
    }
    if byte_end.is_none() && end == character_count {
        byte_end = Some(text.len());
    }
    Some((byte_start?, byte_end?))
}

#[cfg(test)]
mod memory_optimization_tests {
    use super::{parse_complex_value, string_byte_range};

    #[test]
    fn string_byte_ranges_keep_unicode_boundaries_and_reject_overflow() {
        let text = "aç🙂z";
        let (start, end) = string_byte_range(text, 1, 3).unwrap();
        assert_eq!(&text[start..end], "ç🙂");
        assert_eq!(
            string_byte_range(text, 4, 4),
            Some((text.len(), text.len()))
        );
        assert_eq!(string_byte_range(text, 5, 5), None);
    }

    #[test]
    fn complex_parser_splits_borrowed_terms_with_exponents_and_unicode_exponents() {
        let value = parse_complex_value("1е+2-3i").unwrap();
        assert_eq!(value.real, 100.0);
        assert_eq!(value.imaginary, -3.0);
        assert!(parse_complex_value("1+").is_none());
    }
}
