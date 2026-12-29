use std::cell::RefCell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;
use std::thread::{self, ThreadId};

use potoo_kumir_interpreter::{
    ExecutionContext, FileHost, FileRequest, Host, Interpreter, ModuleCall, ModuleCallResult,
    ModuleHost, Value, parse,
};

struct ThreadHost {
    owner: ThreadId,
    events: Rc<RefCell<Vec<&'static str>>>,
    fail_pause: bool,
    panic_on_files: bool,
}

impl ThreadHost {
    fn event(&self, event: &'static str) {
        assert_eq!(thread::current().id(), self.owner);
        self.events.borrow_mut().push(event);
    }
}

impl Host for ThreadHost {
    fn input(&mut self) -> Result<String, String> {
        self.event("input");
        Ok("2".to_owned())
    }

    fn output(&mut self, _: &str) -> Result<(), String> {
        self.event("output");
        // A callback can run a separate interpreter on the same thread.
        struct Nested;
        impl Host for Nested {
            fn input(&mut self) -> Result<String, String> {
                Err("no input".to_owned())
            }
            fn output(&mut self, _: &str) -> Result<(), String> {
                Ok(())
            }
        }
        let program = parse("алг\nнач\nвывод 1\nкон").unwrap();
        Interpreter::new(Nested).run(&program).unwrap();
        Ok(())
    }

    fn file_host(&mut self) -> Option<&mut dyn FileHost> {
        self.event("files");
        assert!(!self.panic_on_files, "file callback panic");
        Some(self)
    }

    fn module_host(&mut self) -> Option<&mut dyn ModuleHost> {
        self.event("modules");
        Some(self)
    }

    fn pause(&mut self) -> Result<(), String> {
        self.event("pause");
        if self.fail_pause {
            Err("pause failed".to_owned())
        } else {
            Ok(())
        }
    }

    fn wait_millis(&mut self, _: i32) -> Result<(), String> {
        self.event("wait");
        Ok(())
    }

    fn time_millis(&mut self) -> Result<i32, String> {
        self.event("time");
        Ok(3)
    }

    fn random_number(&mut self, _: f64, _: f64) -> Result<f64, String> {
        self.event("random");
        Ok(0.5)
    }
}

impl FileHost for ThreadHost {
    fn file_request(&mut self, _: FileRequest) -> Result<Value, String> {
        self.event("file");
        Ok(Value::Void)
    }

    fn finish(&mut self) -> Result<(), String> {
        self.event("finish");
        Ok(())
    }
}

impl ModuleHost for ThreadHost {
    fn call(&mut self, _: ModuleCall) -> Result<ModuleCallResult, String> {
        self.event("module");
        Ok(ModuleCallResult {
            value: Value::Boolean(true),
            arguments: vec![],
        })
    }
}

fn host() -> ThreadHost {
    ThreadHost {
        owner: thread::current().id(),
        events: Rc::default(),
        fail_pause: false,
        panic_on_files: false,
    }
}

#[test]
fn callbacks_stay_on_the_calling_thread_and_keep_their_order() {
    let source = "использовать Файлы\nиспользовать Вертун\nалг\nнач\nцел x\nввод x\nпауза\nждать(0)\nвывод f(200), время(), rnd(1)\nесли @@финишная(1,2) то\nвывод 1\nвсе\nназначить вывод(\"out\")\nвывод 9\nкон\nалг цел f(цел n)\nнач\nесли n=0 то\nвывод 0\nзнач := 0\nиначе\nзнач := 1+f(n-1)\nвсе\nкон";
    let program = parse(source).unwrap();
    let host = host();
    let events = host.events.clone();
    let mut interpreter =
        Interpreter::new(host).with_execution_context(ExecutionContext::HiddenTeacherCode);
    interpreter.run(&program).unwrap();
    assert_eq!(
        *events.borrow(),
        [
            "input", "pause", "wait", "output", "time", "random", "output", "modules", "module",
            "output", "files", "file", "files", "file", "files", "finish"
        ]
    );
}

#[test]
fn callback_errors_and_panics_do_not_leave_execution_threads_waiting() {
    let program = parse("алг\nнач\nпауза\nвывод 1\nкон").unwrap();
    let mut host = host();
    host.fail_pause = true;
    let events = host.events.clone();
    let mut interpreter = Interpreter::new(host);
    assert!(
        interpreter
            .run(&program)
            .unwrap_err()
            .message
            .contains("pause failed")
    );
    assert_eq!(*events.borrow(), ["pause"]);

    let program = parse(
        "использовать Файлы\nалг\nнач\nf(200)\nкон\nалг f(цел n)\nнач\nесли n=0 то\nназначить вывод(\"out\")\nиначе\nf(n-1)\nвсе\nкон",
    ).unwrap();
    let mut host = interpreter.into_host();
    host.panic_on_files = true;
    let mut interpreter = Interpreter::new(host);
    assert!(catch_unwind(AssertUnwindSafe(|| interpreter.run(&program))).is_err());
    let host = interpreter.into_host();
    assert!(host.events.borrow().contains(&"files"));
}
