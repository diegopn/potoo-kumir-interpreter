use super::*;

pub(in crate::reference) fn render_output(values: &[Option<Value>]) -> String {
    let mut text = String::new();
    for value in values {
        match value {
            Some(value) => text.push_str(&value.to_string()),
            None => text.push('\n'),
        }
    }
    text
}

pub(in crate::reference) fn get_index(
    value: &Value,
    indices: &[i32],
    span: Span,
) -> Result<Value, RuntimeError> {
    let Value::Table(table) = value else {
        return Err(runtime_error(span, "indexed value is not a table"));
    };
    if indices.len() != table.bounds.len() {
        return Err(runtime_error(span, "wrong number of table indices"));
    }
    let mut flat = 0usize;
    let mut stride = 1usize;
    for (index, (lo, hi)) in indices.iter().zip(&table.bounds).rev() {
        if index < lo || index > hi {
            return Err(runtime_error(
                span,
                "table index is outside its declared bounds",
            ));
        }
        flat += (index - lo) as usize * stride;
        stride *= (hi - lo + 1) as usize;
    }
    table
        .values
        .get(flat)
        .cloned()
        .ok_or_else(|| runtime_error(span, "table index is unavailable"))
}

pub(in crate::reference) fn set_index(
    table: &mut ArrayValue,
    indices: &[i32],
    value: Value,
    element_type: &Type,
    span: Span,
) -> Result<(), RuntimeError> {
    if indices.len() != table.bounds.len() {
        return Err(runtime_error(span, "wrong number of table indices"));
    }
    let mut flat = 0usize;
    let mut stride = 1usize;
    for (index, (lo, hi)) in indices.iter().zip(&table.bounds).rev() {
        if index < lo || index > hi {
            return Err(runtime_error(
                span,
                "table index is outside its declared bounds",
            ));
        }
        flat += (index - lo) as usize * stride;
        stride *= (hi - lo + 1) as usize;
    }
    let Some(slot) = table.values.get_mut(flat) else {
        return Err(runtime_error(span, "table index is unavailable"));
    };
    *slot = assign_value(value, element_type, span)?;
    Ok(())
}

pub(in crate::reference) fn statement_span(stmt: &Stmt) -> Span {
    match stmt {
        Stmt::Declare { span, .. }
        | Stmt::Assign { span, .. }
        | Stmt::Input { span, .. }
        | Stmt::Output { span, .. }
        | Stmt::Newline { span }
        | Stmt::If { span, .. }
        | Stmt::Choose { span, .. }
        | Stmt::While { span, .. }
        | Stmt::For { span, .. }
        | Stmt::Repeat { span, .. }
        | Stmt::RepeatUntil { span, .. }
        | Stmt::Loop { span, .. }
        | Stmt::Exit { span }
        | Stmt::Assert { span, .. }
        | Stmt::Stop { span }
        | Stmt::Pause { span }
        | Stmt::Call { span, .. }
        | Stmt::ModuleCall { span, .. }
        | Stmt::File { span, .. } => *span,
    }
}
