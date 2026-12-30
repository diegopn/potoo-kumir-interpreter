use potoo_kumir_interpreter::{
    Host, Interpreter, Module, ModuleArgumentMode, ModuleCall, ModuleCallResult, ModuleHost, Value,
    parse,
};

struct PainterHost;

impl Host for PainterHost {
    fn input(&mut self) -> Result<String, String> {
        Err("no input".into())
    }

    fn output(&mut self, _: &str) -> Result<(), String> {
        Ok(())
    }

    fn module_host(&mut self) -> Option<&mut dyn ModuleHost> {
        Some(self)
    }
}

impl ModuleHost for PainterHost {
    fn call(&mut self, call: ModuleCall) -> Result<ModuleCallResult, String> {
        assert_eq!(call.module, Module::Painter);
        assert_eq!(call.arguments[0].mode, ModuleArgumentMode::Argument);
        assert_eq!(call.arguments[0].value, Value::Color("red".into()));
        for argument in &call.arguments[1..] {
            assert_eq!(argument.mode, ModuleArgumentMode::Result);
            assert_eq!(argument.value, Value::Void);
        }
        let mut arguments = vec![None];
        arguments.extend((1..call.arguments.len()).map(|n| Some(Value::Integer(n as i32))));
        Ok(ModuleCallResult {
            value: Value::Void,
            arguments,
        })
    }
}

#[test]
fn color_components_are_outputs_even_when_uninitialized() {
    for model in ["RGB", "HSL", "HSV", "CMYK"] {
        let names = if model == "CMYK" { "a,b,c,d" } else { "a,b,c" };
        let expected = if model == "CMYK" { "1234" } else { "123" };
        let source = format!(
            "использовать Рисователь\nалг\nнач\nцвет col\nцел {names}\ncol := красный\na := 99\nразложить в {model}(col,{names})\nвывод {names}\nкон"
        );
        let program = parse(&source).expect("color decomposition parses");
        let mut interpreter = Interpreter::new(PainterHost);
        let execution = interpreter.run(&program).expect("color decomposition runs");
        let values = names
            .split(',')
            .map(|name| execution.variables[name].to_string())
            .collect::<String>();
        assert_eq!(values, expected, "{model}");
    }
}

#[test]
fn color_components_must_be_assignable_integers() {
    for args in ["красный,1,b,c", "красный,s,b,c"] {
        let source = format!(
            "использовать Рисователь\nалг\nнач\nцел b,c\nлит s\nразложить в RGB({args})\nкон"
        );
        assert!(parse(&source).is_err(), "{args}");
    }
}
