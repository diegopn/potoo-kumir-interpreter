use super::*;

pub(super) fn validate_statement(
    statement: &Stmt,
    declarations: &BTreeMap<String, Type>,
    executor: Option<ExecutorKind>,
) -> Result<(), Diagnostic> {
    match statement {
        Stmt::Assign { name, value, span } => {
            if !declarations.contains_key(name) {
                return Err(error(*span, format!("undefined variable `{name}`")));
            }
            validate_expression(value, declarations)?;
        }
        Stmt::Input { names, span } => {
            for name in names {
                if !declarations.contains_key(name) {
                    return Err(error(*span, format!("undefined variable `{name}`")));
                }
            }
        }
        Stmt::Output { values, .. } => {
            for value in values {
                validate_expression(value, declarations)?;
            }
        }
        Stmt::If {
            condition,
            then_body,
            else_body,
            ..
        } => {
            validate_expression(condition, declarations)?;
            for child in then_body.iter().chain(else_body) {
                validate_statement(child, declarations, executor)?;
            }
        }
        Stmt::While {
            condition, body, ..
        } => {
            validate_expression(condition, declarations)?;
            for child in body {
                validate_statement(child, declarations, executor)?;
            }
        }
        Stmt::For {
            name,
            start,
            end,
            step,
            body,
            span,
        } => {
            if declarations.get(name) != Some(&Type::Integer) {
                return Err(error(
                    *span,
                    "counted-loop variable must be declared with `цел`",
                ));
            }
            validate_expression(start, declarations)?;
            validate_expression(end, declarations)?;
            validate_expression(step, declarations)?;
            for child in body {
                validate_statement(child, declarations, executor)?;
            }
        }
        Stmt::Executor { span, .. } if executor.is_none() => {
            return Err(error(*span, "executor command requires `использовать`"));
        }
        Stmt::Executor { command, .. } => {
            if let ExecutorCommandExpr::MoveVector(x, y) = command {
                validate_expression(x, declarations)?;
                validate_expression(y, declarations)?;
            }
        }
    }
    Ok(())
}

fn validate_expression(
    expr: &Expr,
    declarations: &BTreeMap<String, Type>,
) -> Result<(), Diagnostic> {
    match expr {
        Expr::Variable(name, span) if !declarations.contains_key(name) => {
            Err(error(*span, format!("undefined variable `{name}`")))
        }
        Expr::UnaryMinus(value) => validate_expression(value, declarations),
        Expr::Binary(left, _, right) => {
            validate_expression(left, declarations)?;
            validate_expression(right, declarations)
        }
        _ => Ok(()),
    }
}

pub(super) fn parse_declaration(line: &str) -> Option<(Type, &str)> {
    if starts_with_keyword(line, "цел") {
        Some((Type::Integer, line["цел".len()..].trim()))
    } else if starts_with_keyword(line, "вещ") {
        Some((Type::Real, line["вещ".len()..].trim()))
    } else {
        None
    }
}

pub(super) fn parse_expression_list(source: &str, span: Span) -> Result<Vec<Expr>, Diagnostic> {
    let parts = split_top_level(source, ',');
    if parts.is_empty() || parts.iter().any(|part| part.trim().is_empty()) {
        return Err(error(span, "expected one or more expressions"));
    }
    parts
        .into_iter()
        .map(|part| parse_expression(part.trim(), span))
        .collect()
}
