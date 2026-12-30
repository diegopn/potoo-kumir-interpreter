use super::*;

#[derive(Clone, Debug)]
pub struct Interpreter<H: Host> {
    host: H,
    execution_context: ExecutionContext,
    steps: usize,
    recursion: usize,
    stack_cost: usize,
    stack_budget: usize,
    globals: BTreeMap<String, Value>,
    shadowed_globals: BTreeSet<String>,
    last_variables: BTreeMap<String, Value>,
    stopped: bool,
    routed_input: Option<Value>,
    routed_output: Option<Value>,
}

#[derive(Clone, Debug)]
enum Flow {
    Continue,
    Exit,
    Stop,
}

struct AlgorithmInvocation {
    value: Value,
    outputs: Vec<Option<Value>>,
}

mod calls;
mod evaluation;
mod execution;
mod host_thread;
mod state;

// Blocks and algorithms use more native stack than expression entries.
const CALLER_STACK_BUDGET: usize = 20;
const SEGMENT_STACK_BUDGET: usize = 512;
const FRAME_STACK_COST: usize = 4;
const EXPR_STACK_COST: usize = 2;

impl<H: Host> Interpreter<H> {
    pub fn new(host: H) -> Self {
        Self {
            host,
            execution_context: ExecutionContext::Student,
            steps: 0,
            recursion: 0,
            stack_cost: 0,
            stack_budget: CALLER_STACK_BUDGET,
            globals: BTreeMap::new(),
            shadowed_globals: BTreeSet::new(),
            last_variables: BTreeMap::new(),
            stopped: false,
            routed_input: None,
            routed_output: None,
        }
    }

    /// Sets the source section allowed to call context-restricted executor
    /// algorithms. The default is [`ExecutionContext::Student`].
    pub fn with_execution_context(mut self, context: ExecutionContext) -> Self {
        self.execution_context = context;
        self
    }

    pub fn run(&mut self, program: &Program) -> Result<Execution, RuntimeError> {
        self.steps = 0;
        self.recursion = 0;
        self.stack_cost = 0;
        self.globals.clear();
        self.shadowed_globals.clear();
        self.last_variables.clear();
        self.stopped = false;
        self.routed_input = None;
        self.routed_output = None;
        for (name, declaration) in &program.global_declarations {
            self.globals
                .insert(name.clone(), undefined_value(&declaration.ty));
        }
        let mut globals = self.globals.clone();
        for (name, declaration) in &program.global_initializers {
            if let Some(initial) = &declaration.initial {
                let value = self.evaluate(initial, &mut globals, program, Span::default())?;
                globals.insert(
                    name.clone(),
                    assign_value(value, &declaration.ty, Span::default())?,
                );
            }
        }
        self.globals = globals;
        let preamble = Algorithm {
            name: "".to_owned(),
            parameters: Vec::new(),
            result: None,
            preconditions: Vec::new(),
            postconditions: Vec::new(),
            declarations: program.global_declarations.clone(),
            initializers: Vec::new(),
            body_declarations: BTreeSet::new(),
            body: program.preamble.clone(),
            span: Span::default(),
        };
        let mut globals = self.globals.clone();
        let _ = self.execute_block(&program.preamble, &preamble, program, &mut globals)?;
        self.globals = globals;
        let _result = self.run_algorithm(
            &program.main,
            Vec::new(),
            program,
            Span { line: 1, column: 1 },
        )?;
        if let Some(host) = self.host.file_host() {
            host.finish()
                .map_err(|message| runtime_error(Span { line: 1, column: 1 }, message))?;
        }
        let variables = self.last_variables.clone();
        Ok(Execution {
            variables,
            steps: self.steps,
        })
    }

    pub fn into_host(self) -> H {
        self.host
    }
}
