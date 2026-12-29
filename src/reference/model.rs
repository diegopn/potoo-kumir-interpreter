use super::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Span {
    pub line: usize,
    pub column: usize,
}

impl Span {
    pub(super) fn for_slice(self, source: &str, slice: &str) -> Self {
        // Repeated text must use the slice's offset, not a search for its contents.
        let offset = (slice.as_ptr() as usize)
            .checked_sub(source.as_ptr() as usize)
            .expect("slice must belong to source");
        let prefix = source.get(..offset).expect("slice must belong to source");
        Self {
            column: self.column.max(1) + prefix.chars().count(),
            ..self
        }
    }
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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Profile {
    #[default]
    Classic,
    HighGrade,
}

/// Selects which source section is currently being executed.
///
/// Kumir executor manuals restrict their `@@` inspection algorithms to the
/// hidden teacher-authored section. Student-visible code is the default.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ExecutionContext {
    #[default]
    Student,
    HiddenTeacherCode,
}

impl Profile {
    pub fn parse(value: &str) -> Result<Self, String> {
        match normalize(value).as_str() {
            "classic" | "классический" | "классика" => Ok(Self::Classic),
            "high-grade" | "highgrade" | "olympiad" | "высокий" => Ok(Self::HighGrade),
            _ => Err(format!(
                "unknown Kumir profile `{value}`; use classic or high-grade"
            )),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Module {
    Robot,
    Draftsman,
    Grasshopper,
    IsometricRobot,
    Turtle,
    Keyboard,
    Painter,
    Vodoley,
    ComplexNumbers,
    Files,
    Strings,
}

impl Module {
    pub fn from_name(name: &str) -> Option<Self> {
        match normalize(name).as_str() {
            "робот" => Some(Self::Robot),
            "чертежник" | "чертёжник" | "рисование" => {
                Some(Self::Draftsman)
            }
            "кузнечик" => Some(Self::Grasshopper),
            "вертун" | "изометрический робот" => {
                Some(Self::IsometricRobot)
            }
            "черепаха" => Some(Self::Turtle),
            "клавиатура" => Some(Self::Keyboard),
            "рисователь" | "художник" => Some(Self::Painter),
            "водолей" => Some(Self::Vodoley),
            "комплексные числа" | "компл" => Some(Self::ComplexNumbers),
            "файлы" => Some(Self::Files),
            "строки" => Some(Self::Strings),
            _ => None,
        }
    }

    pub fn canonical_name(self) -> &'static str {
        match self {
            Self::Robot => "Робот",
            Self::Draftsman => "Чертежник",
            Self::Grasshopper => "Кузнечик",
            Self::IsometricRobot => "Вертун",
            Self::Turtle => "Черепаха",
            Self::Keyboard => "Клавиатура",
            Self::Painter => "Рисователь",
            Self::Vodoley => "Водолей",
            Self::ComplexNumbers => "Комплексные числа",
            Self::Files => "Файлы",
            Self::Strings => "Строки",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Type {
    Integer,
    Real,
    Boolean,
    Character,
    String,
    Complex,
    Color,
    KeyCode,
    File,
    Table {
        element: Box<Type>,
        bounds: Vec<(i32, i32)>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Complex {
    pub real: f64,
    pub imaginary: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ArrayValue {
    pub bounds: Vec<(i32, i32)>,
    pub values: Vec<Value>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Integer(i32),
    Real(f64),
    Boolean(bool),
    Character(char),
    String(String),
    Complex(Complex),
    Color(String),
    KeyCode(i32),
    File(String),
    Table(ArrayValue),
    Void,
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Integer(value) | Self::KeyCode(value) => write!(f, "{value}"),
            Self::Real(value) => write!(f, "{value}"),
            Self::Boolean(value) => write!(f, "{}", if *value { "да" } else { "нет" }),
            Self::Character(value) => write!(f, "{value}"),
            Self::String(value) | Self::Color(value) | Self::File(value) => f.write_str(value),
            Self::Complex(value) => {
                if value.imaginary == 0.0 {
                    write!(f, "{}", value.real)
                } else if value.real == 0.0 {
                    write!(f, "{}i", value.imaginary)
                } else if value.real > 0.0 {
                    write!(f, "{}*i+{}", value.imaginary, value.real)
                } else {
                    write!(f, "{}*i{}", value.imaginary, value.real)
                }
            }
            Self::Table(_) => f.write_str("<таблица>"),
            Self::Void => Ok(()),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Parameter {
    pub name: String,
    pub ty: Type,
    pub mode: ParameterMode,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParameterMode {
    Argument,
    Result,
    ArgumentResult,
}

#[derive(Clone, Debug)]
pub struct Program {
    pub profile: Profile,
    pub modules: Vec<Module>,
    pub main: String,
    pub(super) global_declarations: BTreeMap<String, Declaration>,
    pub(super) global_initializers: Vec<(String, Declaration)>,
    pub(super) preamble: Vec<Stmt>,
    pub(super) algorithms: BTreeMap<String, Algorithm>,
}

#[derive(Clone, Debug)]
pub(super) struct Declaration {
    pub(super) ty: Type,
    pub(super) initial: Option<Expr>,
    pub(super) constant: bool,
}

#[derive(Clone, Debug)]
pub(super) struct Algorithm {
    pub(super) name: String,
    pub(super) parameters: Vec<Parameter>,
    pub(super) result: Option<Type>,
    pub(super) preconditions: Vec<Expr>,
    pub(super) postconditions: Vec<Expr>,
    pub(super) declarations: BTreeMap<String, Declaration>,
    pub(super) initializers: Vec<(String, Declaration)>,
    pub(super) body_declarations: BTreeSet<String>,
    pub(super) body: Vec<Stmt>,
    pub(super) span: Span,
}

impl Program {
    pub fn algorithms(&self) -> impl Iterator<Item = &str> {
        self.algorithms.keys().map(String::as_str)
    }

    pub fn has_module(&self, module: Module) -> bool {
        self.modules.contains(&module)
    }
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

#[derive(Clone, Debug)]
pub enum FileRequest {
    Open {
        path: String,
        mode: String,
    },
    Close {
        handle: Value,
    },
    /// Reads the next line of text. The interpreter splits its values according
    /// to `ввод` arguments and `нс` line separators.
    Read {
        handle: Value,
    },
    Write {
        handle: Value,
        text: String,
    },
    Append {
        path: String,
        text: String,
    },
    Seek {
        handle: Value,
        position: i32,
    },
    Position {
        handle: Value,
    },
    Call {
        name: String,
        arguments: Vec<Value>,
    },
}

/// A host boundary for Kumir file commands. Implementations own handles and
/// must decide which paths and access modes their application permits.
pub trait FileHost {
    fn file_request(&mut self, request: FileRequest) -> Result<Value, String>;

    fn finish(&mut self) -> Result<(), String> {
        Ok(())
    }
}

#[derive(Clone, Debug)]
pub struct ModuleCall {
    pub module: Module,
    pub name: String,
    pub arguments: Vec<ModuleArgument>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModuleArgumentMode {
    Argument,
    Result,
    ArgumentResult,
}

#[derive(Clone, Debug)]
pub struct ModuleArgument {
    pub value: Value,
    pub mode: ModuleArgumentMode,
}

#[derive(Clone, Debug)]
pub struct ModuleCallResult {
    pub value: Value,
    /// Updated argument values. Result positions are `Some`; argument-only
    /// positions are `None`. The vector is empty when the call has no outputs.
    pub arguments: Vec<Option<Value>>,
}

/// Adapter for Kumir's separately configured actor modules. The generic call
/// preserves the language command and its values; rendering and environment
/// behavior belong to the embedding application.
pub trait ModuleHost {
    fn call(&mut self, call: ModuleCall) -> Result<ModuleCallResult, String>;
}

pub trait Host {
    /// Reads one line of input, optionally including its line ending.
    fn input(&mut self) -> Result<String, String>;
    fn output(&mut self, text: &str) -> Result<(), String>;

    fn file_host(&mut self) -> Option<&mut dyn FileHost> {
        None
    }

    fn module_host(&mut self) -> Option<&mut dyn ModuleHost> {
        None
    }

    fn pause(&mut self) -> Result<(), String> {
        Ok(())
    }

    fn wait_millis(&mut self, millis: i32) -> Result<(), String> {
        let _ = millis;
        self.pause()
    }

    fn time_millis(&mut self) -> Result<i32, String> {
        Err("clock service is unavailable".to_owned())
    }

    /// Returns a random sample from the half-open range `[low, high)`.
    /// Integer library functions request an upper bound one greater than the
    /// largest value allowed by the Kumir call.
    fn random_number(&mut self, low: f64, high: f64) -> Result<f64, String> {
        let _ = (low, high);
        Err("random-number service is unavailable".to_owned())
    }
}

#[derive(Clone, Debug)]
pub(super) struct SourceLine {
    pub(super) number: usize,
    pub(super) column: usize,
    pub(super) text: String,
    pub(super) condition_span: Option<Span>,
}

impl SourceLine {
    pub(super) fn span(&self) -> Span {
        Span {
            line: self.number,
            column: self.column,
        }
    }

    pub(super) fn fragment(&self, text: &str) -> Self {
        if let Some(span) = self.condition_span {
            // A joined condition may come from a later physical line.
            let prefix = if self.text.starts_with("кц при ") {
                "кц при "
            } else {
                "при "
            };
            let suffix = &self.text[prefix.len()..];
            if text.as_ptr() as usize >= suffix.as_ptr() as usize {
                let span = span.for_slice(suffix, text);
                return Self {
                    number: span.line,
                    column: span.column,
                    text: text.to_owned(),
                    condition_span: None,
                };
            }
        }
        Self {
            column: self.span().for_slice(&self.text, text).column,
            number: self.number,
            text: text.to_owned(),
            condition_span: self.condition_span,
        }
    }
}

#[derive(Clone, Debug)]
pub(super) enum Stmt {
    Declare {
        declarations: Vec<(String, Declaration)>,
        span: Span,
    },
    Assign {
        target: Expr,
        value: Expr,
        span: Span,
    },
    Input {
        targets: Vec<InputPart>,
        span: Span,
    },
    Output {
        values: Vec<OutputPart>,
        span: Span,
    },
    Newline {
        span: Span,
    },
    If {
        condition: Expr,
        yes: Vec<Stmt>,
        no: Vec<Stmt>,
        span: Span,
    },
    Choose {
        value: Option<Expr>,
        branches: Vec<(Vec<Expr>, Vec<Stmt>)>,
        otherwise: Vec<Stmt>,
        span: Span,
    },
    While {
        condition: Expr,
        body: Vec<Stmt>,
        until: Option<Expr>,
        span: Span,
    },
    For {
        name: String,
        start: Expr,
        end: Expr,
        step: Expr,
        body: Vec<Stmt>,
        until: Option<Expr>,
        span: Span,
    },
    Repeat {
        count: Expr,
        body: Vec<Stmt>,
        until: Option<Expr>,
        span: Span,
    },
    RepeatUntil {
        body: Vec<Stmt>,
        condition: Expr,
        span: Span,
    },
    Loop {
        body: Vec<Stmt>,
        span: Span,
    },
    Exit {
        span: Span,
    },
    Assert {
        condition: Expr,
        span: Span,
    },
    Stop {
        span: Span,
    },
    Pause {
        span: Span,
    },
    Call {
        name: String,
        arguments: Vec<Expr>,
        span: Span,
    },
    ModuleCall {
        module: Module,
        name: String,
        arguments: Vec<Expr>,
        span: Span,
    },
    File {
        request: FileExpr,
        span: Span,
    },
}

#[derive(Clone, Debug)]
pub(super) enum OutputPart {
    Value(Expr),
    Newline,
}

#[derive(Clone, Debug)]
pub(super) enum InputPart {
    Target(Expr),
    Newline,
}

#[derive(Clone, Debug)]
pub(super) enum FileExpr {
    Call(String, Vec<Expr>),
}

#[derive(Clone, Debug)]
pub(super) enum Expr {
    Literal(Value),
    Variable(String, Span),
    Index(Box<Expr>, Vec<Expr>),
    Slice(Box<Expr>, Box<Expr>, Box<Expr>),
    Call(String, Vec<Expr>),
    ModuleCall(Module, String, Vec<Expr>),
    Unary(UnaryOp, Box<Expr>),
    Binary(Box<Expr>, BinaryOp, Box<Expr>),
}

#[derive(Clone, Copy, Debug)]
pub(super) enum UnaryOp {
    Negate,
    Not,
    Positive,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum BinaryOp {
    Add,
    Subtract,
    Multiply,
    Divide,
    IntegerDivide,
    Modulo,
    Power,
    Equal,
    NotEqual,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
    And,
    Or,
}
