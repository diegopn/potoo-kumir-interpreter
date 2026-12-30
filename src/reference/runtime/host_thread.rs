use super::*;
use std::sync::mpsc::{self, Receiver, Sender};

const EXECUTION_STACK: usize = 32 * 1024 * 1024;

enum Request {
    Input(Sender<Result<String, String>>),
    Output(String, Sender<Result<(), String>>),
    Files(Sender<bool>),
    File(FileRequest, Sender<Result<Value, String>>),
    Finish(Sender<Result<(), String>>),
    Modules(Sender<bool>),
    Module(ModuleCall, Sender<Result<ModuleCallResult, String>>),
    Pause(Sender<Result<(), String>>),
    Wait(i32, Sender<Result<(), String>>),
    Time(Sender<Result<i32, String>>),
    Random(f64, f64, Sender<Result<f64, String>>),
    Done,
}

#[derive(Debug)]
pub(super) struct RemoteHost(Sender<Request>);

impl RemoteHost {
    fn request<T>(
        &self,
        request: impl FnOnce(Sender<Result<T, String>>) -> Request,
    ) -> Result<T, String> {
        let (sender, receiver) = mpsc::channel();
        self.0
            .send(request(sender))
            .map_err(|_| "host connection closed".to_owned())?;
        receiver
            .recv()
            .map_err(|_| "host connection closed".to_owned())?
    }

    fn available(&self, request: impl FnOnce(Sender<bool>) -> Request) -> bool {
        let (sender, receiver) = mpsc::channel();
        self.0.send(request(sender)).is_ok() && receiver.recv().unwrap_or(false)
    }
}

impl Host for RemoteHost {
    fn input(&mut self) -> Result<String, String> {
        self.request(Request::Input)
    }

    fn output(&mut self, text: &str) -> Result<(), String> {
        self.request(|reply| Request::Output(text.to_owned(), reply))
    }

    fn file_host(&mut self) -> Option<&mut dyn FileHost> {
        self.available(Request::Files).then_some(self)
    }

    fn module_host(&mut self) -> Option<&mut dyn ModuleHost> {
        self.available(Request::Modules).then_some(self)
    }

    fn pause(&mut self) -> Result<(), String> {
        self.request(Request::Pause)
    }

    fn wait_millis(&mut self, millis: i32) -> Result<(), String> {
        self.request(|reply| Request::Wait(millis, reply))
    }

    fn time_millis(&mut self) -> Result<i32, String> {
        self.request(Request::Time)
    }

    fn random_number(&mut self, low: f64, high: f64) -> Result<f64, String> {
        self.request(|reply| Request::Random(low, high, reply))
    }
}

impl FileHost for RemoteHost {
    fn file_request(&mut self, request: FileRequest) -> Result<Value, String> {
        self.request(|reply| Request::File(request, reply))
    }

    fn finish(&mut self) -> Result<(), String> {
        self.request(Request::Finish)
    }
}

impl ModuleHost for RemoteHost {
    fn call(&mut self, call: ModuleCall) -> Result<ModuleCallResult, String> {
        self.request(|reply| Request::Module(call, reply))
    }
}

// Service host callbacks on the caller's thread, including hosts that are not Send.
fn serve(host: &mut impl Host, requests: Receiver<Request>) {
    while let Ok(request) = requests.recv() {
        match request {
            Request::Input(reply) => {
                let _ = reply.send(host.input());
            }
            Request::Output(text, reply) => {
                let _ = reply.send(host.output(&text));
            }
            Request::Pause(reply) => {
                let _ = reply.send(host.pause());
            }
            Request::Wait(millis, reply) => {
                let _ = reply.send(host.wait_millis(millis));
            }
            Request::Time(reply) => {
                let _ = reply.send(host.time_millis());
            }
            Request::Random(low, high, reply) => {
                let _ = reply.send(host.random_number(low, high));
            }
            Request::Files(reply) => {
                let Some(files) = host.file_host() else {
                    let _ = reply.send(false);
                    continue;
                };
                if reply.send(true).is_ok() {
                    // The borrowed service is used immediately by the interpreter.
                    match requests.recv() {
                        Ok(Request::File(request, reply)) => {
                            let _ = reply.send(files.file_request(request));
                        }
                        Ok(Request::Finish(reply)) => {
                            let _ = reply.send(files.finish());
                        }
                        _ => return,
                    }
                }
            }
            Request::Modules(reply) => {
                let Some(modules) = host.module_host() else {
                    let _ = reply.send(false);
                    continue;
                };
                if reply.send(true).is_ok() {
                    match requests.recv() {
                        Ok(Request::Module(call, reply)) => {
                            let _ = reply.send(modules.call(call));
                        }
                        _ => return,
                    }
                }
            }
            Request::Done => return,
            Request::File(..) | Request::Finish(..) | Request::Module(..) => return,
        }
    }
}

impl<H: Host> Interpreter<H> {
    pub(super) fn on_fresh_stack<T: Send>(
        &mut self,
        operation: impl FnOnce(&mut Interpreter<RemoteHost>) -> T + Send,
    ) -> Result<T, RuntimeError> {
        let (sender, requests) = mpsc::channel();
        let mut interpreter = Interpreter {
            host: RemoteHost(sender),
            execution_context: self.execution_context,
            steps: self.steps,
            recursion: self.recursion,
            stack_cost: 0,
            stack_budget: SEGMENT_STACK_BUDGET,
            globals: std::mem::take(&mut self.globals),
            shadowed_globals: std::mem::take(&mut self.shadowed_globals),
            last_variables: std::mem::take(&mut self.last_variables),
            stopped: self.stopped,
            routed_input: self.routed_input.take(),
            routed_output: self.routed_output.take(),
        };
        let result = std::thread::scope(|scope| {
            let worker = std::thread::Builder::new()
                .stack_size(EXECUTION_STACK)
                .spawn_scoped(scope, || {
                    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        operation(&mut interpreter)
                    }));
                    let _ = interpreter.host.0.send(Request::Done);
                    result
                })
                .map_err(|error| {
                    runtime_error(
                        Span { line: 1, column: 1 },
                        format!("cannot start execution thread: {error}"),
                    )
                })?;
            serve(&mut self.host, requests);
            Ok(worker
                .join()
                .unwrap_or_else(|panic| std::panic::resume_unwind(panic)))
        });
        self.steps = interpreter.steps;
        self.recursion = interpreter.recursion;
        self.globals = interpreter.globals;
        self.shadowed_globals = interpreter.shadowed_globals;
        self.last_variables = interpreter.last_variables;
        self.stopped = interpreter.stopped;
        self.routed_input = interpreter.routed_input;
        self.routed_output = interpreter.routed_output;
        match result? {
            Ok(value) => Ok(value),
            Err(panic) => std::panic::resume_unwind(panic),
        }
    }
}
