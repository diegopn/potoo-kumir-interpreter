use potoo_kumir_interpreter::{Host, Interpreter, parse};

struct TestHost(String);

impl Host for TestHost {
    fn input(&mut self) -> Result<String, String> {
        Err("no input".into())
    }

    fn output(&mut self, text: &str) -> Result<(), String> {
        self.0.push_str(text);
        Ok(())
    }
}

fn run(expression: &str) -> Result<String, String> {
    let source = format!("алг\nнач\nвывод {expression}\nкон");
    let program = parse(&source).expect("valid Kumir source");
    let mut interpreter = Interpreter::new(TestHost(String::new()));
    interpreter
        .run(&program)
        .map_err(|error| error.to_string())?;
    Ok(interpreter.into_host().0)
}

#[test]
fn accepts_real_functions_at_their_domain_boundaries() {
    for expression in [
        "arcsin(-1) < 0",
        "arcsin(1) > 0",
        "arccos(-1) > 0",
        "arccos(1) = 0",
        "ln(1) = 0",
        "lg(10) > 0.99",
        "sqrt(0) = 0",
        "ctg(1) > 0",
    ] {
        assert_eq!(run(expression).unwrap(), "да", "{expression}");
    }
}

#[test]
fn rejects_arguments_outside_real_function_domains() {
    for expression in [
        "arcsin(-1.01)",
        "arcsin(1.01)",
        "arccos(-1.01)",
        "arccos(1.01)",
        "ln(-1)",
        "ln(0)",
        "lg(-1)",
        "lg(0)",
        "sqrt(-1)",
        "ctg(0)",
        "ctg(-0.0)",
        "arcsin(sin(exp(1000)))",
        "arccos(sin(exp(1000)))",
        "ln(sin(exp(1000)))",
        "lg(sin(exp(1000)))",
        "sqrt(sin(exp(1000)))",
    ] {
        assert!(run(expression).is_err(), "{expression}");
    }
}

#[test]
fn arcctg_uses_the_reference_branch_for_negative_and_zero_arguments() {
    for expression in ["arcctg(-1) < 0", "arcctg(0) > 0", "arcctg(1) > 0"] {
        assert_eq!(run(expression).unwrap(), "да", "{expression}");
    }
}
