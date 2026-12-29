use super::*;

pub(in crate::reference) fn is_numeric_type(ty: &Type) -> bool {
    matches!(ty, Type::Integer | Type::Real | Type::Complex)
}

pub(in crate::reference) fn infer_binary_type(
    left: &Type,
    operator: BinaryOp,
    right: &Type,
    span: Span,
) -> Result<Type, Diagnostic> {
    use BinaryOp::*;
    if matches!(
        operator,
        Equal | NotEqual | Less | LessEqual | Greater | GreaterEqual
    ) {
        let compatible = (matches!(operator, Equal | NotEqual)
            && *left == Type::File
            && *right == Type::File)
            || (is_numeric_type(left)
                && is_numeric_type(right)
                && *left != Type::Complex
                && *right != Type::Complex)
            || left == right
                && matches!(
                    left,
                    Type::Boolean | Type::Character | Type::String | Type::Color | Type::KeyCode
                )
            || matches!(
                (left, right),
                (Type::Integer, Type::KeyCode) | (Type::KeyCode, Type::Integer)
            );
        return if compatible {
            Ok(Type::Boolean)
        } else {
            Err(error(span, "values of these types cannot be compared"))
        };
    }
    match operator {
        And | Or if *left == Type::Boolean && *right == Type::Boolean => Ok(Type::Boolean),
        And | Or => Err(error(span, "logical operators require logical values")),
        IntegerDivide | Modulo if *left == Type::Integer && *right == Type::Integer => {
            Ok(Type::Integer)
        }
        IntegerDivide | Modulo => Err(error(span, "integer division requires integers")),
        Add if *left == Type::String && *right == Type::String => Ok(Type::String),
        Add if *left == Type::Character && *right == Type::Character => Ok(Type::String),
        Add | Subtract | Multiply | Divide | Power
            if is_numeric_type(left) && is_numeric_type(right) =>
        {
            if *left == Type::Complex || *right == Type::Complex {
                if matches!(operator, Add | Subtract | Multiply | Divide) {
                    Ok(Type::Complex)
                } else {
                    Err(error(
                        span,
                        "this operator is not defined for complex values",
                    ))
                }
            } else {
                Ok(match operator {
                    Add | Subtract | Multiply
                        if *left == Type::Integer && *right == Type::Integer =>
                    {
                        Type::Integer
                    }
                    _ => Type::Real,
                })
            }
        }
        _ => Err(error(span, "incompatible types for this operator")),
    }
}

pub(in crate::reference) fn validate_expr(
    expr: &Expr,
    declarations: &BTreeMap<String, Declaration>,
    algorithms: &BTreeMap<String, Algorithm>,
) -> Result<(), Diagnostic> {
    match expr {
        Expr::Variable(name, span) if !declarations.contains_key(name) => {
            if algorithms.get(&normalize(name)).is_some_and(|algorithm| {
                algorithm.parameters.is_empty() && algorithm.result.is_some()
            }) {
                return Ok(());
            }
            if negated_logical_name(name)
                .and_then(|base| declarations.get(&base))
                .is_some_and(|declaration| declaration.ty == Type::Boolean)
            {
                Ok(())
            } else {
                Err(error(*span, &format!("undefined variable `{name}`")))
            }
        }
        Expr::Index(target, indices) => {
            validate_expr(target, declarations, algorithms)?;
            for index in indices {
                validate_expr(index, declarations, algorithms)?;
            }
            Ok(())
        }
        Expr::Slice(target, start, end) => {
            validate_expr(target, declarations, algorithms)?;
            validate_expr(start, declarations, algorithms)?;
            validate_expr(end, declarations, algorithms)
        }
        Expr::Call(name, _) if is_string_output_procedure(name) => Err(error(
            expr_span(expr),
            format!("`{name}` is a procedure and cannot be used as a value"),
        )),
        Expr::ModuleCall(module, name, arguments) => {
            if let Some(expected) = module_expected_arity(*module, name) {
                if arguments.len() != expected {
                    return Err(error(
                        expr_span(expr),
                        format!("`{name}` expects {expected} argument(s)"),
                    ));
                }
            }
            for argument in arguments {
                validate_expr(argument, declarations, algorithms)?;
            }
            Ok(())
        }
        Expr::Call(_, arguments) => {
            for arg in arguments {
                validate_expr(arg, declarations, algorithms)?;
            }
            Ok(())
        }
        Expr::Unary(_, value) => validate_expr(value, declarations, algorithms),
        Expr::Binary(left, _, right) => {
            validate_expr(left, declarations, algorithms)?;
            validate_expr(right, declarations, algorithms)
        }
        _ => Ok(()),
    }
}

pub(in crate::reference) fn validate_lvalue(
    target: &Expr,
    declarations: &BTreeMap<String, Declaration>,
    algorithms: &BTreeMap<String, Algorithm>,
) -> Result<(), Diagnostic> {
    match target {
        Expr::Variable(name, _) if declarations.contains_key(name) => Ok(()),
        Expr::Index(array, indices) => {
            let Expr::Variable(name, span) = array.as_ref() else {
                return Err(error(
                    expr_span(target),
                    "table target must be a table variable",
                ));
            };
            if !declarations
                .get(name)
                .is_some_and(|declaration| matches!(&declaration.ty, Type::Table { .. }))
            {
                return Err(error(*span, format!("`{name}` is not a table variable")));
            }
            for index in indices {
                validate_expr(index, declarations, algorithms)?;
            }
            Ok(())
        }
        Expr::Variable(name, span) => Err(error(*span, format!("undefined variable `{name}`"))),
        _ => Err(error(
            expr_span(target),
            "target must be a variable or table element",
        )),
    }
}

pub(in crate::reference) fn expr_span(expr: &Expr) -> Span {
    match expr {
        Expr::Variable(_, span) => *span,
        Expr::Index(target, _) => expr_span(target),
        _ => Span::default(),
    }
}
