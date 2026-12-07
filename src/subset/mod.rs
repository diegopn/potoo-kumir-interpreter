use std::collections::BTreeMap;
use std::fmt;

const MAX_STEPS: usize = 1_000_000;

mod expression;
mod helpers;
mod model;
mod parser;
mod runtime;

use expression::parse_expression;
use helpers::*;
use model::{BinaryOp, ExecutorCommandExpr, Expr, Stmt};
pub use model::{
    Diagnostic, Execution, ExecutorCommand, ExecutorHost, ExecutorKind, Host, Program,
    RuntimeError, Span, Type, Value,
};
pub use parser::parse;
pub use runtime::Interpreter;
