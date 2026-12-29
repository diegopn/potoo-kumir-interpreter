use std::collections::VecDeque;

use potoo_kumir_interpreter::{Host, Interpreter, Profile, parse_with_profile};

struct LinesHost {
    lines: VecDeque<String>,
    output: String,
}

impl Host for LinesHost {
    fn input(&mut self) -> Result<String, String> {
        self.lines
            .pop_front()
            .ok_or_else(|| "no input remains".into())
    }

    fn output(&mut self, text: &str) -> Result<(), String> {
        self.output.push_str(text);
        Ok(())
    }
}

fn run(source: &str, lines: &[&str]) -> String {
    let program = parse_with_profile(source, Profile::Classic).expect("valid source");
    let host = LinesHost {
        lines: lines.iter().map(|line| (*line).to_owned()).collect(),
        output: String::new(),
    };
    let mut interpreter = Interpreter::new(host);
    interpreter.run(&program).expect("valid input");
    let host = interpreter.into_host();
    assert!(host.lines.is_empty(), "unused input lines");
    host.output
}

#[test]
fn text_input_preserves_the_line_verbatim() {
    let source = "алг\nнач\nлит s\nввод s\nвывод s\nкон";
    for (input, expected) in [
        ("hello world", "hello world"),
        ("", ""),
        ("  привет мир \t", "  привет мир \t"),
        ("\"hello world\"", "\"hello world\""),
        ("'hello world'", "'hello world'"),
        ("unclosed \"quote", "unclosed \"quote"),
        ("hello world\r\n", "hello world"),
    ] {
        assert_eq!(run(source, &[input]), expected, "{input:?}");
    }
}

#[test]
fn text_input_consumes_the_remainder_before_the_next_field() {
    let source = "алг\nнач\nцел n, m\nлит s\nввод n, s, m\nвывод n, \"|\", s, \"|\", m\nкон";
    assert_eq!(run(source, &["42 hello world", "7"]), "42| hello world|7");
    assert_eq!(
        run(source, &["42 \"hello world\"", "7"]),
        "42| \"hello world\"|7"
    );
}

#[test]
fn empty_and_consecutive_text_fields_use_separate_lines() {
    let source =
        "алг\nнач\nлит a, b\nцел n\nввод a, b, n\nвывод \"[\", a, \"][\", b, \"]\", n\nкон";
    assert_eq!(run(source, &["", "two words", "5"]), "[][two words]5");
}

#[test]
fn newline_separates_input_groups() {
    let source = "алг\nнач\nцел n\nлит s\nввод n, нс, s\nвывод n, \"|\", s\nкон";
    assert_eq!(run(source, &["42", "hello world"]), "42|hello world");
}

#[test]
fn character_before_text_consumes_one_character() {
    let source =
        "алг\nнач\nцел n\nсим c\nлит s\nввод n, c, s\nвывод n, \"[\", c, \"][\", s, \"]\"\nкон";
    assert_eq!(run(source, &["42 abc def"]), "42[ ][abc def]");
}
