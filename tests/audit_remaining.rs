use potoo_kumir_interpreter::{Host, Interpreter, Profile, parse_with_profile};
use std::cell::RefCell;
use std::rc::Rc;

struct TestHost(Rc<RefCell<String>>);
impl Host for TestHost {
    fn input(&mut self) -> Result<String, String> {
        Err("sem entrada".into())
    }
    fn output(&mut self, text: &str) -> Result<(), String> {
        self.0.borrow_mut().push_str(text);
        Ok(())
    }
}
fn run(source: &str) -> Result<String, String> {
    let program =
        parse_with_profile(source, Profile::Classic).map_err(|error| format!("{error:?}"))?;
    let output = Rc::new(RefCell::new(String::new()));
    let mut interpreter = Interpreter::new(TestHost(output.clone()));
    interpreter
        .run(&program)
        .map_err(|error| error.to_string())?;
    Ok(output.borrow().clone())
}

#[test]
fn resolves_zero_argument_algorithms_in_commands_and_expressions() {
    let source =
        "алг\nнач\nf\nвывод g + 1\nкон\nалг f\nнач\nвывод 7\nкон\nалг цел g\nнач\nзнач := 4\nкон";
    assert_eq!(run(source).unwrap(), "75");
}

#[test]
fn character_literals_use_the_expected_type() {
    assert_eq!(
        run("алг\nсим c\nлит s\nнач\nc := \"x\"\ns := \"x\"\nвывод c, s\nкон").unwrap(),
        "xx"
    );
    assert!(run("алг\nсим c\nнач\nc := \"xy\"\nкон").is_err());
}

#[test]
fn numeric_words_in_names_and_escaped_separators() {
    assert_eq!(
        run("алг\nцел ноябрь 7\nнач\nноябрь 7 := 3\nвывод ноябрь 7 + 2, \"a\\\",b\", \"c\"\nкон")
            .unwrap(),
        "5a\",bc"
    );
}

#[test]
fn stop_in_a_function_skips_return_conversion_and_pending_output() {
    assert_eq!(
        run("алг\nнач\nвывод f + 1\nкон\nалг цел f\nнач\nстоп\nкон").unwrap(),
        ""
    );
}

#[test]
fn rejects_malformed_headers_and_declarations() {
    for source in [
        "алг\nнач\nкон\nалг цел f(цел x,x)\nнач\nзнач := 1\nкон",
        "алг\nнач\nкон\nалг f(цел x) мусор\nнач\nкон",
        "алг\nцел\nнач\nкон",
        "алг\nнач\nесли да\nвывод 1\nвсе\nкон",
    ] {
        assert!(run(source).is_err(), "{source}");
    }
}

#[test]
fn reads_large_tables_by_index() {
    assert_eq!(
        run("алг\nцел таб a[1:10000]\nнач\na[10000] := 8\nвывод a[10000]\nкон").unwrap(),
        "8"
    );
}

#[test]
fn local_variables_shadow_globals_without_overwriting_them_across_calls() {
    let source = "цел x\nx := 1\nалг\nнач\nцел x\nx := 2\nshow\nвывод x\nshow\nкон\nалг show\nнач\nвывод x\nx := 3\nкон";
    assert_eq!(run(source).unwrap(), "123");
}

#[test]
fn output_parameters_are_rejected_in_expression_calls_during_parsing() {
    let source = "алг\nнач\nцел x\nx := 0\nвывод f(x)\nкон\nалг цел f(рез цел y)\nнач\ny := 9\nзнач := 2\nкон";
    let diagnostics = potoo_kumir_interpreter::parse(source).unwrap_err();
    assert!(diagnostics[0].message.contains("statement call"));
    let statement =
        "алг\nнач\nцел x\nf(x)\nвывод x\nкон\nалг цел f(рез цел y)\nнач\ny := 9\nзнач := 2\nкон";
    assert_eq!(run(statement).unwrap(), "9");
}

#[test]
fn isometric_robot_finish_query_requires_teacher_context_and_forwards_arguments() {
    use potoo_kumir_interpreter::{
        ExecutionContext, Module, ModuleArgumentMode, ModuleCall, ModuleCallResult, ModuleHost,
        Value,
    };
    struct FinishHost(Rc<RefCell<String>>);
    impl Host for FinishHost {
        fn input(&mut self) -> Result<String, String> {
            Err("no input".into())
        }
        fn output(&mut self, text: &str) -> Result<(), String> {
            self.0.borrow_mut().push_str(text);
            Ok(())
        }
        fn module_host(&mut self) -> Option<&mut dyn ModuleHost> {
            Some(self)
        }
    }
    impl ModuleHost for FinishHost {
        fn call(&mut self, call: ModuleCall) -> Result<ModuleCallResult, String> {
            assert_eq!(call.module, Module::IsometricRobot);
            assert_eq!(call.name, "@@финишная");
            assert_eq!(call.arguments.len(), 2);
            assert!(
                call.arguments
                    .iter()
                    .all(|arg| arg.mode == ModuleArgumentMode::Argument)
            );
            assert!(matches!(call.arguments[0].value, Value::Integer(1)));
            assert!(matches!(call.arguments[1].value, Value::Integer(2)));
            Ok(ModuleCallResult {
                value: Value::Boolean(true),
                arguments: vec![],
            })
        }
    }
    let source = "использовать Вертун\nалг\nнач\nесли @@финишная(1,2) то\nвывод 1\nвсе\nкон";
    let program = potoo_kumir_interpreter::parse(source).expect("finish query parses");
    let output = Rc::new(RefCell::new(String::new()));
    let mut student = Interpreter::new(FinishHost(output.clone()));
    assert!(
        student
            .run(&program)
            .unwrap_err()
            .to_string()
            .contains("hidden teacher code")
    );
    let mut teacher = Interpreter::new(FinishHost(output.clone()))
        .with_execution_context(ExecutionContext::HiddenTeacherCode);
    teacher.run(&program).expect("teacher query succeeds");
    assert_eq!(&*output.borrow(), "1");
}
