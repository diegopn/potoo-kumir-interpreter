use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use potoo_kumir_interpreter::{Host, Interpreter, Profile, parse_with_profile};

#[derive(Default)]
struct TestHost {
    input: VecDeque<String>,
    output: Rc<RefCell<String>>,
}

impl Host for TestHost {
    fn input(&mut self) -> Result<String, String> {
        self.input
            .pop_front()
            .ok_or_else(|| "no input remains".to_owned())
    }

    fn output(&mut self, text: &str) -> Result<(), String> {
        self.output.borrow_mut().push_str(text);
        Ok(())
    }
}

#[test]
fn input_initializes_an_unassigned_variable() {
    let source = "алг\nцел x\nнач\nввод x\nвывод x\nкон";
    let program = parse_with_profile(source, Profile::Classic).expect("valid source");
    let output = Rc::new(RefCell::new(String::new()));
    let host = TestHost {
        input: VecDeque::from(["42".to_owned()]),
        output: output.clone(),
    };
    let mut interpreter = Interpreter::new(host);

    interpreter.run(&program).expect("input should assign x");

    assert_eq!(output.borrow().as_str(), "42");
}

fn execute_and_capture_output(source: &str) -> String {
    let program = parse_with_profile(source, Profile::Classic).expect("valid Kumir source");
    let output = Rc::new(RefCell::new(String::new()));
    let host = TestHost {
        input: VecDeque::new(),
        output: output.clone(),
    };
    let mut interpreter = Interpreter::new(host);

    interpreter.run(&program).expect("program should execute");

    output.borrow().clone()
}

#[test]
fn grouped_argument_type_and_result_parameter_execute() {
    let source = "алг\nнач\n  вещ x, y, z\n  x := 2\n  y := 3\n  гипотенуза(x, y, z)\n  вывод z\nкон\nалг гипотенуза (вещ a, b, рез вещ c)\nнач\n  c := a * 10 + b\nкон";

    assert_eq!(execute_and_capture_output(source), "23");
}

#[test]
fn grouped_parameter_modes_and_types_reset_between_segments() {
    let source = "алг\nнач\n  цел x, y, m, n\n  вещ c, d\n  x := 2\n  y := 3\n  m := 5\n  n := 7\n  c := 0\n  d := 0\n  transform(x, y, c, d, m, n)\n  вывод x, \":\", y, \":\", c, \":\", d, \":\", m, \":\", n\nкон\nалг transform (арг цел a, b, рез вещ c, d, аргрез цел m, n)\nнач\n  c := a + b\n  d := a * b\n  m := m + a\n  n := n + b\nкон";

    assert_eq!(execute_and_capture_output(source), "2:3:5:6:7:10");
}

#[test]
fn fully_typed_ungrouped_parameters_remain_valid() {
    let source = "алг\nнач\n  вещ x, result\n  x := 4\n  result := 0\n  increment(x, result)\n  вывод result\nкон\nалг increment (арг вещ source, рез вещ target)\nнач\n  target := source + 1\nкон";

    assert_eq!(execute_and_capture_output(source), "5");
}

#[test]
fn a_new_parameter_mode_requires_a_new_type() {
    let source = "алг\nнач\nкон\nалг malformed (вещ a, рез b)\nнач\nкон";
    let diagnostics = parse_with_profile(source, Profile::Classic)
        .expect_err("a new mode segment without a type should be rejected");
    let messages = diagnostics
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("\n");

    assert!(
        messages.contains("parameter `рез b` needs a declared type"),
        "unexpected diagnostic: {messages}"
    );
}

#[test]
fn a_typed_parameter_group_requires_at_least_one_name() {
    let source = "алг\nнач\nкон\nалг f (вещ, b)\nнач\nкон";
    let diagnostics = parse_with_profile(source, Profile::Classic)
        .expect_err("a type-only parameter group should be rejected");
    let messages = diagnostics
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("\n");

    assert!(
        messages.contains("parameter group `вещ` needs at least one name"),
        "unexpected diagnostic: {messages}"
    );
}

#[test]
fn result_mode_persists_across_a_later_type_group() {
    let source = r#"алг
нач
  цел x, y
  лит message
  вещ input
  x := 0
  y := 0
  message := ""
  input := 2.5
  test(x, y, message, input)
  вывод x, ":", y, ":", message, ":", input
кон
алг test (рез цел m, n, лит t, арг вещ source)
нач
  m := 1
  n := 2
  t := "ok"
кон"#;

    assert_eq!(execute_and_capture_output(source), "1:2:ok:2.5");
}

#[test]
fn repeated_algorithm_calls_keep_result_parameter_values() {
    let source = "алг\nнач\n  цел value, index\n  value := 0\n  нц для index от 1 до 200\n    increment(value)\n  кц\n  вывод value\nкон\nалг increment (аргрез цел value)\nнач\n  value := value + 1\nкон";

    assert_eq!(execute_and_capture_output(source), "200");
}

#[test]
fn counted_loop_preserves_accumulated_output() {
    let source = "алг\nнач\n  цел i, total\n  total := 0\n  нц для i от 1 до 3\n    total := total + i\n  кц\n  вывод total\nкон";

    assert_eq!(execute_and_capture_output(source), "6");
}

#[test]
fn prefix_negation_is_an_operator() {
    assert_eq!(
        execute_and_capture_output(
            "алг\nлог x\nнач\nx := да\nвывод не да, \":\", не x, \":\", не (x и да)\nкон"
        ),
        "нет:нет:нет"
    );
}

#[test]
fn compound_keywords_use_original_source_offsets() {
    let source = "алг\nнач\nцел i, x\nx := 0\nНЦ  ДЛЯ i от 1 до 3\nx := x + i\nкц\nвывод x\nкон\nалг add(АРГ\tРЕЗ цел a)\nнач\nкон";
    assert_eq!(execute_and_capture_output(source), "6");
    let source = "алг\nнач\nцел x\nx := 0\nНЦ\tПОКА x < 2\nx := x+1\nкц\nвывод x\nкон";
    assert_eq!(execute_and_capture_output(source), "2");
}

#[test]
fn uppercase_latin_exponents_are_real_literals() {
    assert_eq!(
        execute_and_capture_output("алг\nнач\nвывод 2E3, \":\", 2E-2\nкон"),
        "2000:0.02"
    );
}

#[test]
fn counted_loop_stops_before_overflowing_integer_bounds() {
    let source = "алг\nнач\nцел i\nнц для i от 2147483646 до 2147483647 шаг 2\nвывод i\nкц\nнц для i от -2147483647 до -2147483647 шаг -2\nвывод i\nкц\nкон";
    assert_eq!(execute_and_capture_output(source), "2147483646-2147483647");
}

#[test]
fn algorithm_exit_checks_postconditions() {
    let source = "алг\nнач\nf()\nвывод 1\nкон\nалг f\nнадо нет\nнач\nвыход\nкон";
    let program = parse_with_profile(source, Profile::Classic).expect("valid source");
    let mut interpreter = Interpreter::new(TestHost::default());
    let error = interpreter
        .run(&program)
        .expect_err("postcondition must fail");
    assert!(error.to_string().contains("postcondition"), "{error}");
}

struct FileTestHost {
    writes: Vec<String>,
    console: String,
    read: potoo_kumir_interpreter::Value,
}

impl Host for FileTestHost {
    fn input(&mut self) -> Result<String, String> {
        Err("unexpected console input".to_owned())
    }

    fn output(&mut self, text: &str) -> Result<(), String> {
        self.console.push_str(text);
        Ok(())
    }

    fn file_host(&mut self) -> Option<&mut dyn potoo_kumir_interpreter::FileHost> {
        Some(self)
    }
}

impl potoo_kumir_interpreter::FileHost for FileTestHost {
    fn file_request(
        &mut self,
        request: potoo_kumir_interpreter::FileRequest,
    ) -> Result<potoo_kumir_interpreter::Value, String> {
        use potoo_kumir_interpreter::{FileRequest, Value};
        match request {
            FileRequest::Write { text, .. } => {
                self.writes.push(text);
                Ok(Value::Void)
            }
            FileRequest::Read { .. } => Ok(self.read.clone()),
            FileRequest::Call { name, .. } if name == "консоль" => {
                Ok(Value::File("console".to_owned()))
            }
            FileRequest::Call { name, .. } if name == "открыть на чтение" => {
                Ok(Value::File("input".to_owned()))
            }
            FileRequest::Call { .. } => Ok(Value::Void),
            _ => Err("unexpected file request".to_owned()),
        }
    }
}

#[test]
fn standalone_newline_follows_the_output_route() {
    use potoo_kumir_interpreter::Value;
    let source = "использовать Файлы\nалг\nнач\nназначить вывод(\"out\")\nвывод 1\nнс\nвывод 2, нс\nназначить вывод(\"\")\nнс\nкон";
    let program = parse_with_profile(source, Profile::Classic).expect("valid source");
    let mut interpreter = Interpreter::new(FileTestHost {
        writes: Vec::new(),
        console: String::new(),
        read: Value::Void,
    });
    interpreter.run(&program).expect("valid execution");
    let host = interpreter.into_host();
    assert_eq!(host.writes.concat(), "1\n2\n");
    assert_eq!(host.console, "\n");
}

#[test]
fn file_reads_require_a_text_response() {
    use potoo_kumir_interpreter::Value;
    let source =
        "использовать Файлы\nалг\nнач\nцел x\nназначить ввод(\"in\")\nввод x\nвывод x\nкон";
    let program = parse_with_profile(source, Profile::Classic).expect("valid source");
    for read in [Value::Integer(42), Value::Void] {
        let mut interpreter = Interpreter::new(FileTestHost {
            writes: Vec::new(),
            console: String::new(),
            read,
        });
        let error = interpreter
            .run(&program)
            .expect_err("nontext file response must fail");
        assert!(error.to_string().contains("must return text"), "{error}");
    }
    let mut interpreter = Interpreter::new(FileTestHost {
        writes: Vec::new(),
        console: String::new(),
        read: Value::String("42".to_owned()),
    });
    interpreter.run(&program).expect("text file response");
    assert_eq!(interpreter.into_host().console, "42");
}

#[test]
fn conditional_closures_preserve_each_loop_header() {
    for header in ["нц для i от 1 до 5", "нц пока x < 5", "нц 5 раз"] {
        for close in ["кц при x = 2", "кц_при x = 2"] {
            let source =
                format!("алг\nнач\nцел i, x\nx := 0\n{header}\nx := x + 1\n{close}\nвывод x\nкон");
            assert_eq!(
                execute_and_capture_output(&source),
                "2",
                "{header}, {close}"
            );
        }
    }
    let source = "алг\nнач\nцел x\nx := 0\nнц 3 раз\nx := x + 1\nкц при нет\nвывод x\nкон";
    assert_eq!(execute_and_capture_output(source), "3");
    let source = "алг\nнач\nцел x\nx := 0\nнц пока нет\nx := x + 1\nкц при да\nвывод x\nкон";
    assert_eq!(execute_and_capture_output(source), "0");
}

#[test]
fn compound_file_function_names_accept_repeated_spaces() {
    let source = "использовать Файлы\nалг\nнач\nфайл f\nf := открыть  на чтение(\"in\")\nкон";
    parse_with_profile(source, Profile::Classic).expect("valid compound file function");
}

#[test]
fn deep_recursion_runs_on_a_small_caller_stack() {
    const CHILD: &str = "POTOO_TEST_SMALL_STACK";
    if std::env::var_os(CHILD).is_none() {
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "deep_recursion_runs_on_a_small_caller_stack"])
            .env(CHILD, "1")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "child failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        return;
    }
    let expression = (0..32).fold("f(n-1)".to_owned(), |expr, _| format!("1+({expr})"));
    let source = format!(
        "алг\nнач\nвывод f(1022)\nкон\nалг цел f(цел n)\nнач\nесли n = 0 то\nзнач := 0\nиначе\nзнач := {expression}\nвсе\nкон"
    );
    let program = parse_with_profile(&source, Profile::Classic).expect("valid source");
    let shallow = parse_with_profile(
        "алг\nнач\nцел x\nx := 0\nнц 3 раз\nесли да то\nx := x+1\nвывод x\nвсе\nкц\nкон",
        Profile::Classic,
    )
    .expect("valid shallow source");
    let recursive = parse_with_profile(
        "алг\nнач\nвывод f(1022)\nкон\nалг цел f(цел n)\nнач\nесли n=0 то\nзнач := 0\nиначе\nзнач := 1+f(n-1)\nвсе\nкон",
        Profile::Classic,
    ).expect("valid recursive source");
    let nested_controls = parse_with_profile(
        &format!(
            "алг\nнач\n{}вывод 1\n{}кон",
            "если да то\n".repeat(12),
            "все\n".repeat(12)
        ),
        Profile::Classic,
    )
    .expect("valid nested source");
    std::thread::Builder::new()
        .stack_size(128 * 1024)
        .spawn(move || {
            let mut shallow_interpreter = Interpreter::new(TestHost::default());
            shallow_interpreter.run(&shallow).expect("shallow program");
            assert_eq!(
                shallow_interpreter.into_host().output.borrow().as_str(),
                "123"
            );
            let mut nested_interpreter = Interpreter::new(TestHost::default());
            nested_interpreter
                .run(&nested_controls)
                .expect("nested program");
            assert_eq!(nested_interpreter.into_host().output.borrow().as_str(), "1");
            let mut recursive_interpreter = Interpreter::new(TestHost::default());
            recursive_interpreter
                .run(&recursive)
                .expect("recursive program");
            assert_eq!(
                recursive_interpreter.into_host().output.borrow().as_str(),
                "1022"
            );
            let mut interpreter = Interpreter::new(TestHost::default());
            interpreter
                .run(&program)
                .expect("historical recursion depth");
            assert_eq!(interpreter.into_host().output.borrow().as_str(), "32704");
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn recursion_limit_counts_the_main_algorithm() {
    let source = |depth| {
        format!(
            "алг\nнач\nвывод f({depth})\nкон\nалг цел f(цел n)\nнач\nесли n = 0 то\nзнач := 0\nиначе\nзнач := 1 + f(n-1)\nвсе\nкон"
        )
    };
    assert_eq!(execute_and_capture_output(&source(1022)), "1022");
    let program = parse_with_profile(&source(1023), Profile::Classic).expect("valid source");
    let mut interpreter = Interpreter::new(TestHost::default());
    let error = interpreter
        .run(&program)
        .expect_err("depth must be limited");
    assert!(error.to_string().contains("recursion limit"), "{error}");
}

#[test]
fn table_writes_use_the_declared_element_type() {
    let source = "алг\nнач\nвещ таб a[-1:0,2:3]\nлог таб b[1:2]\nлит таб c[1:2]\nсим таб d[1:2]\na[-1,2] := 1\na[-1,2] := 2.5\na[0,3] := 3.5\nb[1] := да\nc[1] := \"abc\"\nd[1] := 'x'\nвывод a[-1,2], \":\", a[0,3], \":\", b[1], \":\", c[1], \":\", d[1]\nкон";
    assert_eq!(execute_and_capture_output(source), "2.5:3.5:да:abc:x");
}

#[test]
fn conversion_result_can_start_undefined() {
    let source = "использовать Строки\nалг\nнач\nцел x\nвещ y\nлог ok\nx := лит_в_цел(\"42\", ok)\nвывод x, ok, \":\"\ny := лит_в_вещ(\"bad\", ok)\nвывод y, ok\nкон";
    let program = parse_with_profile(source, Profile::HighGrade).expect("valid source");
    let output = Rc::new(RefCell::new(String::new()));
    let mut interpreter = Interpreter::new(TestHost {
        input: VecDeque::new(),
        output: output.clone(),
    });
    interpreter
        .run(&program)
        .expect("conversion should succeed");
    assert_eq!(*output.borrow(), "42да:0нет");
    let invalid =
        "использовать Строки\nалг\nнач\nконст лог ok = да\nцел x\nx := лит_в_цел(\"42\", ok)\nкон";
    assert!(parse_with_profile(invalid, Profile::HighGrade).is_err());
}

#[test]
fn local_initializers_follow_source_order() {
    let source = "алг\nцел z = 2\nцел a = z\nцел b = 7\nнач\nвывод a, \":\", b\nкон";
    assert_eq!(execute_and_capture_output(source), "2:7");
}

#[test]
fn file_handles_support_equality_but_not_ordering() {
    use potoo_kumir_interpreter::Value;
    let source = "использовать Файлы\nалг\nнач\nфайл a, b, c\na := консоль\nb := a\nc := открыть на чтение(\"in\")\nвывод a=b, \":\", a<>c\nкон";
    let program = parse_with_profile(source, Profile::Classic).expect("valid source");
    let mut interpreter = Interpreter::new(FileTestHost {
        writes: Vec::new(),
        console: String::new(),
        read: Value::Void,
    });
    interpreter
        .run(&program)
        .expect("file comparison should succeed");
    assert_eq!(interpreter.into_host().console, "да:да");
    let invalid = source.replace("a=b", "a<b");
    assert!(parse_with_profile(&invalid, Profile::Classic).is_err());
}

#[test]
fn numeric_conversions_with_fallback_require_text() {
    let source = "алг\nнач\nвывод цел(\"42\", 9), \":\", цел(\"bad\", 9), \":\", вещ(\"1.5\", 2), \":\", цел(3.5)\nкон";
    assert_eq!(execute_and_capture_output(source), "42:9:1.5:3");
    for expression in ["цел(3, 0)", "вещ(3, 0)"] {
        let invalid = format!("алг\nнач\nвывод {expression}\nкон");
        assert!(parse_with_profile(&invalid, Profile::Classic).is_err());
    }
}

#[test]
fn compound_calls_do_not_consume_following_expressions() {
    let source =
        "использовать Строки\nалг\nнач\nвывод позиция после(1, \"abc\", \"b\") + sqrt(4)\nкон";
    let program = parse_with_profile(source, Profile::HighGrade).expect("valid source");
    let output = Rc::new(RefCell::new(String::new()));
    let mut interpreter = Interpreter::new(TestHost {
        input: VecDeque::new(),
        output: output.clone(),
    });
    interpreter
        .run(&program)
        .expect("expression should execute");
    assert_eq!(*output.borrow(), "4");
}

#[test]
fn compound_named_calls_keep_longer_names_and_profile_rules() {
    let source =
        "использовать Строки\nалг\nнач\nвывод ПОЗИЦИЯ  ПОСЛЕ(1, \"abc\", \"b\") + sqrt(4)\nкон";
    let program = parse_with_profile(source, Profile::HighGrade).expect("valid source");
    let output = Rc::new(RefCell::new(String::new()));
    Interpreter::new(TestHost {
        input: VecDeque::new(),
        output: output.clone(),
    })
    .run(&program)
    .unwrap();
    assert_eq!(*output.borrow(), "4");
}
