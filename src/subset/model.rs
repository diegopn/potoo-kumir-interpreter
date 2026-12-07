use super::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Span {
    pub line: usize,
    pub column: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    pub span: Span,
    pub message: String,
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}:{}: {}",
            self.span.line, self.span.column, self.message
        )
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Integer(i64),
    Real(f64),
    Boolean(bool),
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Integer(value) => write!(f, "{value}"),
            Self::Real(value) => write!(f, "{value}"),
            Self::Boolean(value) => write!(f, "{}", if *value { "да" } else { "нет" }),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Type {
    Integer,
    Real,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExecutorKind {
    Robot,
    Draftsman,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ExecutorCommand {
    PaintCell,
    MoveUp,
    PenDown,
    PenUp,
    MoveVector { x: f64, y: f64 },
}

/// A host implementation for one of Kumir's independently configured executors.
pub trait ExecutorHost {
    fn execute(&mut self, executor: ExecutorKind, command: ExecutorCommand) -> Result<(), String>;
}

/// Services required by the algorithmic language. Executor support is optional.
pub trait Host {
    fn input(&mut self) -> Result<String, String>;
    fn output(&mut self, text: &str) -> Result<(), String>;

    fn executor_host(&mut self) -> Option<&mut dyn ExecutorHost> {
        None
    }
}

#[derive(Clone, Debug)]
pub struct Program {
    pub(super) name: Option<String>,
    pub(super) executor: Option<ExecutorKind>,
    pub(super) declarations: BTreeMap<String, Type>,
    pub(super) body: Vec<Stmt>,
}

impl Program {
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    pub fn executor(&self) -> Option<ExecutorKind> {
        self.executor
    }
}

#[derive(Clone, Debug)]
pub(super) enum Stmt {
    Assign {
        name: String,
        value: Expr,
        span: Span,
    },
    Input {
        names: Vec<String>,
        span: Span,
    },
    Output {
        values: Vec<Expr>,
        span: Span,
    },
    If {
        condition: Expr,
        then_body: Vec<Stmt>,
        else_body: Vec<Stmt>,
        span: Span,
    },
    While {
        condition: Expr,
        body: Vec<Stmt>,
        span: Span,
    },
    For {
        name: String,
        start: Expr,
        end: Expr,
        step: Expr,
        body: Vec<Stmt>,
        span: Span,
    },
    Executor {
        command: ExecutorCommandExpr,
        span: Span,
    },
}

#[derive(Clone, Debug)]
pub(super) enum ExecutorCommandExpr {
    PaintCell,
    MoveUp,
    PenDown,
    PenUp,
    MoveVector(Expr, Expr),
}

#[derive(Clone, Debug)]
pub(super) enum Expr {
    Integer(i64),
    Real(f64),
    Variable(String, Span),
    UnaryMinus(Box<Expr>),
    Binary(Box<Expr>, BinaryOp, Box<Expr>),
}

#[derive(Clone, Copy, Debug)]
pub(super) enum BinaryOp {
    Add,
    Subtract,
    Multiply,
    Divide,
    Equal,
    NotEqual,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RuntimeError {
    pub span: Span,
    pub message: String,
}

impl fmt::Display for RuntimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}:{}: {}",
            self.span.line, self.span.column, self.message
        )
    }
}

#[derive(Clone, Debug)]
pub struct Execution {
    pub variables: BTreeMap<String, Value>,
    pub steps: usize,
}
