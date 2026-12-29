//! A separate, limited Kumir interpreter.
//!
//! This API has its own parser, runtime, and host types. Its numeric variables
//! start at zero, integers use `i64`, input calls the host once per variable, and
//! output inserts spaces between expressions. It supports only a small grammar
//! and the Robot and Draftsman host commands.
//!
//! Use the crate-level `parse` and `Interpreter` for the profile-aware Kumir
//! implementation. Programs and host types from the two APIs are not interchangeable.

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
