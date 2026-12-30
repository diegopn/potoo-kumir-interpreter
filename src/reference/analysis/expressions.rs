use super::*;

pub(in crate::reference) fn file_exprs(file: &FileExpr) -> Vec<&Expr> {
    match file {
        FileExpr::Call(_, args) => args.iter().collect(),
    }
}

pub(in crate::reference) fn is_file_builtin(name: &str) -> bool {
    file_function_names()
        .iter()
        .any(|item| normalize(item) == normalize(name))
}

pub(in crate::reference) fn is_string_output_procedure(name: &str) -> bool {
    matches!(
        normalize(name).as_str(),
        "вставить" | "заменить" | "удалить"
    )
}

pub(in crate::reference) fn validate_assignment_type(
    expected: &Type,
    expression: &Expr,
    declarations: &BTreeMap<String, Declaration>,
    algorithms: &BTreeMap<String, Algorithm>,
    profile: Profile,
    modules: &[Module],
    span: Span,
) -> Result<(), Diagnostic> {
    let actual =
        infer_expression_type(expression, declarations, algorithms, profile, modules, span)?;
    if let Some(actual) = actual {
        require_expression_assignable(expected, &actual, expression, span)?;
    }
    Ok(())
}

pub(in crate::reference) fn validate_expression_expected(
    expression: &Expr,
    expected: &Type,
    declarations: &BTreeMap<String, Declaration>,
    algorithms: &BTreeMap<String, Algorithm>,
    profile: Profile,
    modules: &[Module],
    span: Span,
) -> Result<(), Diagnostic> {
    let actual =
        infer_expression_type(expression, declarations, algorithms, profile, modules, span)?;
    if let Some(actual) = actual {
        require_expression_assignable(expected, &actual, expression, span)?;
    }
    Ok(())
}

pub(in crate::reference) fn require_expression_assignable(
    expected: &Type,
    actual: &Type,
    expression: &Expr,
    span: Span,
) -> Result<(), Diagnostic> {
    if matches!((expected, expression), (Type::Character, Expr::Literal(Value::String(text))) if text.chars().count() == 1)
    {
        return Ok(());
    }
    require_assignable(expected, actual, span)
}

pub(in crate::reference) fn require_assignable(
    expected: &Type,
    actual: &Type,
    span: Span,
) -> Result<(), Diagnostic> {
    if type_accepts(expected, actual) {
        Ok(())
    } else {
        Err(error(
            span,
            &format!(
                "value of type `{}` is incompatible with `{}`",
                type_name(actual),
                type_name(expected)
            ),
        ))
    }
}

pub(in crate::reference) fn validate_mutable_target(
    target: &Expr,
    declarations: &BTreeMap<String, Declaration>,
    span: Span,
) -> Result<(), Diagnostic> {
    let name = match target {
        Expr::Variable(name, _) => Some(name.as_str()),
        Expr::Index(array, _) => match array.as_ref() {
            Expr::Variable(name, _) => Some(name.as_str()),
            _ => None,
        },
        _ => None,
    };
    if let Some(name) = name {
        if declarations
            .get(name)
            .is_some_and(|declaration| declaration.constant)
        {
            return Err(error(span, &format!("cannot modify read-only `{name}`")));
        }
    }
    Ok(())
}

pub(in crate::reference) fn type_accepts(expected: &Type, actual: &Type) -> bool {
    match (expected, actual) {
        (Type::Real, Type::Integer) | (Type::Complex, Type::Integer | Type::Real) => true,
        (Type::String, Type::Character) => true,
        (
            Type::Table {
                element: expected_element,
                bounds: expected_bounds,
            },
            Type::Table {
                element: actual_element,
                bounds: actual_bounds,
            },
        ) => {
            (expected_bounds.is_empty()
                || actual_bounds.is_empty()
                || expected_bounds == actual_bounds)
                && type_accepts(expected_element, actual_element)
        }
        _ => expected == actual,
    }
}

pub(in crate::reference) fn infer_target_type(
    target: &Expr,
    declarations: &BTreeMap<String, Declaration>,
    algorithms: &BTreeMap<String, Algorithm>,
    profile: Profile,
    modules: &[Module],
    span: Span,
) -> Result<Option<Type>, Diagnostic> {
    match target {
        Expr::Variable(name, _) => Ok(declarations
            .get(name)
            .map(|declaration| declaration.ty.clone())),
        Expr::Index(array, indices) => {
            let Some(array_type) =
                infer_expression_type(array, declarations, algorithms, profile, modules, span)?
            else {
                return Ok(None);
            };
            for index in indices {
                validate_expression_expected(
                    index,
                    &Type::Integer,
                    declarations,
                    algorithms,
                    profile,
                    modules,
                    span,
                )?;
            }
            match array_type {
                Type::Table { element, bounds }
                    if bounds.is_empty() || indices.len() == bounds.len() =>
                {
                    Ok(Some(*element))
                }
                Type::Table { .. } => Err(error(span, "wrong number of table indices")),
                _ => Err(error(span, "indexed value must be a table")),
            }
        }
        _ => Ok(None),
    }
}

pub(in crate::reference) fn infer_expression_type(
    expression: &Expr,
    declarations: &BTreeMap<String, Declaration>,
    algorithms: &BTreeMap<String, Algorithm>,
    profile: Profile,
    modules: &[Module],
    span: Span,
) -> Result<Option<Type>, Diagnostic> {
    match expression {
        Expr::Literal(value) => Ok(Some(value_type(value))),
        Expr::Variable(name, variable_span) => {
            if let Some(declaration) = declarations.get(name) {
                return Ok(Some(declaration.ty.clone()));
            }
            if negated_logical_name(name)
                .and_then(|base| declarations.get(&base))
                .is_some_and(|declaration| declaration.ty == Type::Boolean)
            {
                return Ok(Some(Type::Boolean));
            }
            if let Some(algorithm) = algorithms.get(&normalize(name))
                && algorithm.parameters.is_empty()
                && algorithm.result.is_some()
            {
                return Ok(algorithm.result.clone());
            }
            Err(error(
                *variable_span,
                &format!("undefined variable `{name}`"),
            ))
        }
        Expr::Index(_, _) => {
            infer_target_type(expression, declarations, algorithms, profile, modules, span)
        }
        Expr::Slice(target, start, end) => {
            let base =
                infer_expression_type(target, declarations, algorithms, profile, modules, span)?;
            validate_expression_expected(
                start,
                &Type::Integer,
                declarations,
                algorithms,
                profile,
                modules,
                span,
            )?;
            validate_expression_expected(
                end,
                &Type::Integer,
                declarations,
                algorithms,
                profile,
                modules,
                span,
            )?;
            if base.is_some_and(|ty| ty != Type::String) {
                return Err(error(span, "string slice requires a text value"));
            }
            Ok(Some(Type::String))
        }
        Expr::Call(name, arguments) => validate_call_types(
            name,
            arguments,
            declarations,
            algorithms,
            profile,
            modules,
            span,
            true,
        ),
        Expr::ModuleCall(module, name, arguments) => validate_module_call_types(
            *module,
            name,
            arguments,
            declarations,
            algorithms,
            profile,
            modules,
            span,
            true,
        ),
        Expr::Unary(operator, value) => {
            let Some(value_type) =
                infer_expression_type(value, declarations, algorithms, profile, modules, span)?
            else {
                return Ok(None);
            };
            match operator {
                UnaryOp::Not if value_type == Type::Boolean => Ok(Some(Type::Boolean)),
                UnaryOp::Not => Err(error(span, "logical negation requires a logical value")),
                UnaryOp::Negate | UnaryOp::Positive if is_numeric_type(&value_type) => {
                    Ok(Some(value_type))
                }
                UnaryOp::Negate | UnaryOp::Positive => {
                    Err(error(span, "numeric unary operator requires a number"))
                }
            }
        }
        Expr::Binary(left, operator, right) => {
            let left_type =
                infer_expression_type(left, declarations, algorithms, profile, modules, span)?;
            let right_type =
                infer_expression_type(right, declarations, algorithms, profile, modules, span)?;
            match (left_type, right_type) {
                (Some(left), Some(right)) => {
                    infer_binary_type(&left, *operator, &right, span).map(Some)
                }
                _ => Ok(None),
            }
        }
    }
}
