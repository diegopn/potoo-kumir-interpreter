//! Profile-aware Kumir 2.1 language implementation and host contracts.
//!
//! The reference API targets the versioned 2.1.0-rc11 classic and high-grade
//! manuals. Graphics, files, keyboard input, and executor environments remain
//! host services; the interpreter never accesses those resources directly.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

pub const MAX_INTEGER: i32 = i32::MAX;
pub const MIN_INTEGER: i32 = i32::MIN;
pub const MAX_STEPS: usize = 1_000_000;
pub const MAX_TABLE_ELEMENTS: usize = 1_000_000;

mod model;
use model::{
    Algorithm, BinaryOp, Declaration, Expr, FileExpr, InputPart, OutputPart, SourceLine, Stmt,
    UnaryOp,
};
pub use model::{
    ArrayValue, Complex, Diagnostic, Execution, ExecutionContext, FileHost, FileRequest, Host,
    Module, ModuleArgument, ModuleArgumentMode, ModuleCall, ModuleCallResult, ModuleHost,
    Parameter, ParameterMode, Profile, Program, RuntimeError, Span, Type, Value,
};

mod syntax;
pub use syntax::{parse, parse_classic, parse_high_grade};
use syntax::{parse_expression_list, valid_name};

mod modules;
use modules::*;
mod analysis;
use analysis::*;
mod runtime;
pub use runtime::Interpreter;
mod builtins;
use builtins::*;
