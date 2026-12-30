use potoo_kumir_interpreter::{Profile, parse_with_profile};

#[test]
fn diagnostics_point_to_the_original_unicode_column() {
    for (source, line, column, message) in [
        (
            "алг\nнач\n    вывод 42, missing\nкон",
            3,
            15,
            "undefined variable",
        ),
        (
            "алг\nнач\n\tвывод 1, 2 + missing\nкон",
            3,
            15,
            "undefined variable",
        ),
        (
            "алг\nнач\n  цел x; x := 1; вывод x, x, missing\nкон",
            3,
            30,
            "undefined variable",
        ),
        (
            "алг\nнач\n  вывод 1, 1, f(1, missing)\nкон",
            3,
            20,
            "undefined variable",
        ),
        (
            "алг\n  цел x = missing\nнач\nкон",
            2,
            11,
            "undefined variable",
        ),
        (
            "алг\nнач\n  если да и missing то\n  все\nкон",
            3,
            13,
            "undefined variable",
        ),
        (
            "алг\nцел i\nнач\n  нц для i от 1 до missing шаг 2\n  кц\nкон",
            4,
            20,
            "undefined variable",
        ),
        (
            "алг\nнач\n  вывод верхний регистр(\"a\" + missing)\nкон",
            3,
            31,
            "undefined variable",
        ),
        (
            "алг\nнач\n  нц\n  кц при missing\nкон",
            4,
            10,
            "undefined variable",
        ),
        (
            "алг\nнач\n  нц\n  кц\n  при\n    missing\nкон",
            6,
            5,
            "undefined variable",
        ),
        (
            "алг\nнач\n  выбор\n  при\n    missing: вывод 1\n  все\nкон",
            5,
            5,
            "undefined variable",
        ),
        (
            "алг\nнач\n  вывод 1, 2 + ?\nкон",
            3,
            16,
            "unsupported character",
        ),
        ("алг\nнач\n  вывод 1, 2 + )\nкон", 3, 16, "expected a value"),
    ] {
        let diagnostics = parse_with_profile(source, Profile::HighGrade).unwrap_err();
        let diagnostic = &diagnostics[0];
        assert_eq!(
            (diagnostic.span.line, diagnostic.span.column),
            (line, column),
            "{source:?}: {diagnostic}"
        );
        assert!(
            diagnostic.message.contains(message),
            "{source:?}: {diagnostic}"
        );
    }
}

#[test]
fn runtime_errors_keep_the_variable_column() {
    use potoo_kumir_interpreter::{Host, Interpreter, parse};

    struct TestHost;

    impl Host for TestHost {
        fn input(&mut self) -> Result<String, String> {
            Err("no input".into())
        }

        fn output(&mut self, _: &str) -> Result<(), String> {
            Ok(())
        }
    }

    let program = parse("алг\nцел число\nнач\n  вывод 42, число\nкон").unwrap();
    let error = Interpreter::new(TestHost).run(&program).unwrap_err();
    assert_eq!((error.span.line, error.span.column), (4, 13));
    assert!(error.message.contains("has not been assigned"));
}
