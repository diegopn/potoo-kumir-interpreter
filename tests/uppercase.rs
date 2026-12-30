use std::cell::RefCell;
use std::rc::Rc;

use potoo_kumir_interpreter::{Host, Interpreter, Profile, parse_with_profile};

struct Output(Rc<RefCell<String>>);

impl Host for Output {
    fn input(&mut self) -> Result<String, String> {
        Err("no input".into())
    }

    fn output(&mut self, text: &str) -> Result<(), String> {
        self.0.borrow_mut().push_str(text);
        Ok(())
    }
}

#[test]
fn uppercase_uses_the_registered_name_in_high_grade() {
    let source = "алг\nнач\nвывод верхний регистр(\"Ёжик Abc\"), нижний регистр(\"ЁЖИК AbC\")\nкон";
    let program = parse_with_profile(source, Profile::HighGrade).expect("valid high-grade program");
    let output = Rc::new(RefCell::new(String::new()));
    Interpreter::new(Output(output.clone()))
        .run(&program)
        .unwrap();
    assert_eq!(&*output.borrow(), "ЁЖИК ABCёжик abc");
}

#[test]
fn uppercase_name_and_profile_match_the_reference() {
    let public_name = "алг\nнач\nвывод ВЕРХНИЙ РЕГИСТР(\"a\")\nкон";
    let misspelling = "алг\nнач\nвывод верний регистр(\"a\")\nкон";
    assert!(parse_with_profile(public_name, Profile::HighGrade).is_ok());
    assert!(parse_with_profile(public_name, Profile::Classic).is_err());
    assert!(parse_with_profile(misspelling, Profile::HighGrade).is_err());
}
