use potoo_kumir_interpreter::{Host, Interpreter, parse};

#[derive(Default)]
struct Output(String);

impl Host for Output {
    fn input(&mut self) -> Result<String, String> {
        Err("unexpected input".into())
    }

    fn output(&mut self, text: &str) -> Result<(), String> {
        self.0.push_str(text);
        Ok(())
    }
}

fn run(source: &str) -> Result<String, String> {
    let program = parse(source).map_err(|errors| format!("{errors:?}"))?;
    let mut interpreter = Interpreter::new(Output::default());
    interpreter
        .run(&program)
        .map_err(|error| error.to_string())?;
    Ok(interpreter.into_host().0)
}

#[test]
fn integer_division_uses_nonnegative_remainders() {
    let source = "алг\nнач\nвывод div(-7,3), \":\", mod(-7,3), \";\", div(7,3), \":\", mod(7,3), \";\", div(-6,3), \":\", mod(-6,3), \";\", -7 div 3, \":\", -7 mod 3\nкон";
    assert_eq!(run(source).unwrap(), "-3:2;2:1;-2:0;-3:2");

    for expression in [
        "div(7,0)",
        "mod(7,0)",
        "div(7,-3)",
        "mod(7,-3)",
        "7 div (-3)",
        "7 mod (-3)",
    ] {
        let source = format!("алг\nнач\nвывод {expression}\nкон");
        assert!(
            run(&source).unwrap_err().contains("divisor"),
            "{expression}"
        );
    }
    assert!(run("алг\nнач\nвывод 7.0 div 3\nкон").is_err());
}

#[test]
fn logical_operators_evaluate_only_needed_operands() {
    let source = "цел count\ncount := 0\nалг\nнач\nвывод нет и effect(), \":\", да или effect(), \":\", count, \";\"\nвывод да и effect(), \":\", нет или effect(), \":\", count\nкон\nалг лог effect\nнач\ncount := count + 1\nзнач := да\nкон";
    assert_eq!(run(source).unwrap(), "нет:да:0;да:да:2");
    assert_eq!(
        run("алг\nнач\nвывод нет и (1/0>1), \":\", да или (1/0>1)\nкон").unwrap(),
        "нет:да"
    );
}
