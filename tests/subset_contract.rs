use std::collections::VecDeque;

use potoo_kumir_interpreter::{reference, subset};

#[derive(Default)]
struct TestHost {
    input: VecDeque<String>,
    output: String,
    reads: usize,
}

impl TestHost {
    fn new(input: &[&str]) -> Self {
        Self {
            input: input.iter().map(|value| (*value).to_owned()).collect(),
            ..Self::default()
        }
    }

    fn read(&mut self) -> Result<String, String> {
        self.reads += 1;
        self.input.pop_front().ok_or_else(|| "no input".to_owned())
    }

    fn write(&mut self, text: &str) -> Result<(), String> {
        self.output.push_str(text);
        Ok(())
    }
}

impl reference::Host for TestHost {
    fn input(&mut self) -> Result<String, String> {
        self.read()
    }

    fn output(&mut self, text: &str) -> Result<(), String> {
        self.write(text)
    }
}

impl subset::Host for TestHost {
    fn input(&mut self) -> Result<String, String> {
        self.read()
    }

    fn output(&mut self, text: &str) -> Result<(), String> {
        self.write(text)
    }
}

#[test]
fn common_arithmetic_has_the_same_result() {
    let source = "алг\nнач\nцел x\nx := 2 + 3 * 4\nвывод x\nкон";
    let mut main = reference::Interpreter::new(TestHost::default());
    let mut small = subset::Interpreter::new(TestHost::default());

    main.run(&reference::parse_classic(source).unwrap())
        .unwrap();
    small.run(&subset::parse(source).unwrap()).unwrap();

    assert_eq!(main.into_host().output, "14");
    assert_eq!(small.into_host().output, "14");
}

#[test]
fn uninitialized_variables_and_integer_ranges_differ() {
    let source = "алг\nнач\nцел x\nвывод x\nкон";
    let mut main = reference::Interpreter::new(TestHost::default());
    let mut small = subset::Interpreter::new(TestHost::default());

    assert!(
        main.run(&reference::parse_classic(source).unwrap())
            .is_err()
    );
    let execution = small.run(&subset::parse(source).unwrap()).unwrap();
    assert_eq!(execution.variables["x"], subset::Value::Integer(0));
    assert_eq!(small.into_host().output, "0");

    let source = "алг\nнач\nцел x\nx := 2147483648\nвывод x\nкон";
    assert!(reference::parse_classic(source).is_err());
    let mut small = subset::Interpreter::new(TestHost::default());
    let execution = small.run(&subset::parse(source).unwrap()).unwrap();
    assert_eq!(execution.variables["x"], subset::Value::Integer(2147483648));
    assert_eq!(small.into_host().output, "2147483648");
}

#[test]
fn input_grouping_and_output_separators_differ() {
    let source = "алг\nнач\nцел x, y\nввод x, y\nвывод x, y\nкон";
    let mut main = reference::Interpreter::new(TestHost::new(&["2 3"]));
    let mut small = subset::Interpreter::new(TestHost::new(&["2", "3"]));

    main.run(&reference::parse_classic(source).unwrap())
        .unwrap();
    small.run(&subset::parse(source).unwrap()).unwrap();

    let main = main.into_host();
    let small = small.into_host();
    assert_eq!((main.reads, main.output.as_str()), (1, "23"));
    assert_eq!((small.reads, small.output.as_str()), (2, "2 3"));
}
