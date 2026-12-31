use super::*;

impl<H: Host> Interpreter<H> {
    pub(super) fn file_request(
        &mut self,
        request: &FileExpr,
        variables: &mut BTreeMap<String, Value>,
        program: &Program,
        span: Span,
    ) -> Result<Value, RuntimeError> {
        let evaluated = |expr: &Expr, variables: &mut BTreeMap<String, Value>, this: &mut Self| {
            this.evaluate(expr, variables, program, span)
        };
        let FileExpr::Call(name, arguments) = request;
        let values = arguments
            .iter()
            .map(|arg| evaluated(arg, variables, self))
            .collect::<Result<Vec<_>, _>>()?;
        self.call_file(name, values, span)
    }

    pub(super) fn target_type(
        &self,
        target: &Expr,
        algorithm: &Algorithm,
        _variables: &BTreeMap<String, Value>,
        program: &Program,
        span: Span,
    ) -> Result<Type, RuntimeError> {
        match target {
            Expr::Variable(name, _) => algorithm
                .declarations
                .get(name)
                .or_else(|| program.global_declarations.get(name))
                .map(|d| d.ty.clone())
                .ok_or_else(|| runtime_error(span, format!("undefined variable `{name}`"))),
            Expr::Index(array, indices) => {
                let Expr::Variable(name, _) = array.as_ref() else {
                    return Err(runtime_error(
                        span,
                        "indexed target must be a table variable",
                    ));
                };
                let declaration = algorithm
                    .declarations
                    .get(name)
                    .or_else(|| program.global_declarations.get(name))
                    .ok_or_else(|| runtime_error(span, format!("undefined variable `{name}`")))?;
                let Type::Table { element, bounds } = &declaration.ty else {
                    return Err(runtime_error(span, "indexed target is not a table"));
                };
                if indices.len() > bounds.len() {
                    return Err(runtime_error(span, "too many table indices"));
                }
                if indices.len() == bounds.len() {
                    Ok((**element).clone())
                } else {
                    Ok(Type::Table {
                        element: element.clone(),
                        bounds: bounds[indices.len()..].to_vec(),
                    })
                }
            }
            _ => Err(runtime_error(
                span,
                "input target must be a variable or table element",
            )),
        }
    }

    pub(super) fn assign_target(
        &mut self,
        target: &Expr,
        value: Value,
        algorithm: &Algorithm,
        variables: &mut BTreeMap<String, Value>,
        program: &Program,
        span: Span,
    ) -> Result<(), RuntimeError> {
        match target {
            Expr::Variable(name, _) => {
                let declaration = algorithm
                    .declarations
                    .get(name)
                    .or_else(|| program.global_declarations.get(name))
                    .ok_or_else(|| runtime_error(span, format!("undefined variable `{name}`")))?;
                if declaration.constant {
                    return Err(runtime_error(
                        span,
                        format!("cannot assign to constant `{name}`"),
                    ));
                }
                let value = assign_value(value, &declaration.ty, span)?;
                if let Some(slot) = variables.get_mut(name) {
                    *slot = value;
                } else {
                    variables.insert(name.clone(), value);
                }
                Ok(())
            }
            Expr::Index(array_expr, index_exprs) => {
                let Expr::Variable(name, _) = array_expr.as_ref() else {
                    return Err(runtime_error(
                        span,
                        "table assignment target must be a table variable",
                    ));
                };
                let declaration = algorithm
                    .declarations
                    .get(name)
                    .or_else(|| program.global_declarations.get(name))
                    .ok_or_else(|| runtime_error(span, format!("undefined variable `{name}`")))?;
                if declaration.constant {
                    return Err(runtime_error(
                        span,
                        format!("cannot assign to constant `{name}`"),
                    ));
                }
                let mut indices = Vec::new();
                for index in index_exprs {
                    indices.push(integer(
                        self.evaluate(index, variables, program, span)?,
                        span,
                    )?);
                }
                let Some(Value::Table(mut table)) = variables.remove(name) else {
                    return Err(runtime_error(span, format!("`{name}` is not a table")));
                };
                let Type::Table { element, .. } = &declaration.ty else {
                    variables.insert(name.clone(), Value::Table(table));
                    return Err(runtime_error(span, "indexed target is not a table"));
                };
                let result = set_index(&mut table, &indices, value, element, span);
                variables.insert(name.clone(), Value::Table(table));
                result
            }
            _ => Err(runtime_error(
                span,
                "assignment target must be a variable or table element",
            )),
        }
    }

    pub(super) fn tick(&mut self, span: Span) -> Result<(), RuntimeError> {
        self.steps += 1;
        if self.steps > MAX_STEPS {
            Err(runtime_error(span, "execution step limit exceeded"))
        } else {
            Ok(())
        }
    }

    pub(super) fn ensure_module_context(
        &self,
        module: Module,
        name: &str,
        span: Span,
    ) -> Result<(), RuntimeError> {
        let name = normalize(name);
        let teacher_only = match module {
            Module::Robot | Module::IsometricRobot => name.starts_with("@@"),
            Module::Draftsman => name == "@есть отрезок в области",
            _ => false,
        };
        if teacher_only && self.execution_context != ExecutionContext::HiddenTeacherCode {
            return Err(runtime_error(
                span,
                format!(
                    "`{name}` is available only in hidden teacher code for module `{}`",
                    module.canonical_name()
                ),
            ));
        }
        Ok(())
    }
}
