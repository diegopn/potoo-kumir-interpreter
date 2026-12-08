use super::*;

mod validation;
use validation::{parse_declaration, parse_expression_list, validate_statement};

#[derive(Clone, Debug)]
struct SourceLine {
    number: usize,
    text: String,
}

pub fn parse(source: &str) -> Result<Program, Vec<Diagnostic>> {
    Parser::new(source).parse().map_err(|error| vec![error])
}

struct Parser {
    lines: Vec<SourceLine>,
    at: usize,
}

impl Parser {
    fn new(source: &str) -> Self {
        Self {
            lines: source
                .lines()
                .enumerate()
                .map(|(index, line)| SourceLine {
                    number: index + 1,
                    text: line.trim().to_owned(),
                })
                .collect(),
            at: 0,
        }
    }

    fn parse(mut self) -> Result<Program, Diagnostic> {
        self.skip_blank();
        let executor = if let Some(line) = self.current().cloned() {
            if starts_with_keyword(&line.text, "использовать") {
                let span = self.span();
                let name = line.text["использовать".len()..].trim().to_owned();
                self.at += 1;
                match normalize(&name).as_str() {
                    "робот" => Some(ExecutorKind::Robot),
                    "чертежник" | "чертёжник" => Some(ExecutorKind::Draftsman),
                    _ => {
                        return Err(error(
                            span,
                            "only the documented Робот and Чертежник modules are supported",
                        ));
                    }
                }
            } else {
                None
            }
        } else {
            None
        };

        self.skip_blank();
        let header = self
            .current()
            .ok_or_else(|| error(Span { line: 1, column: 1 }, "expected `алг` header"))?;
        if !starts_with_keyword(&header.text, "алг") {
            return Err(error(self.span(), "expected `алг` header"));
        }
        let name = header.text["алг".len()..].trim();
        let name = if name.is_empty() {
            None
        } else {
            Some(name.to_owned())
        };
        self.at += 1;

        self.skip_blank();
        if !self
            .current()
            .is_some_and(|line| is_keyword(&line.text, "нач"))
        {
            return Err(error(
                self.span(),
                "expected `нач` after the algorithm header",
            ));
        }
        self.at += 1;

        let mut declarations = BTreeMap::new();
        self.skip_blank();
        while self.at < self.lines.len() {
            let Some((ty, names)) = parse_declaration(&self.lines[self.at].text) else {
                break;
            };
            let span = self.span();
            for name in split_names(names) {
                if !valid_identifier(name) {
                    return Err(error(span, format!("invalid identifier `{name}`")));
                }
                let key = normalize(name);
                if declarations.insert(key.clone(), ty).is_some() {
                    return Err(error(span, format!("duplicate declaration `{name}`")));
                }
            }
            self.at += 1;
            self.skip_blank();
        }

        let body = self.block_until(&["кон"])?;
        if !self
            .current()
            .is_some_and(|line| is_keyword(&line.text, "кон"))
        {
            return Err(error(self.span(), "expected `кон` to finish the algorithm"));
        }
        self.at += 1;
        self.skip_blank();
        if self.at != self.lines.len() {
            return Err(error(self.span(), "unexpected text after `кон`"));
        }

        for statement in &body {
            validate_statement(statement, &declarations, executor)?;
        }
        Ok(Program {
            name,
            executor,
            declarations,
            body,
        })
    }

    fn block_until(&mut self, terminators: &[&str]) -> Result<Vec<Stmt>, Diagnostic> {
        let mut body = Vec::new();
        loop {
            self.skip_blank();
            let Some(line) = self.current().cloned() else {
                return Err(error(self.span(), "unexpected end of source"));
            };
            if terminators.iter().any(|end| is_keyword(&line.text, end)) {
                return Ok(body);
            }
            if ["кон", "иначе", "все", "кц"]
                .iter()
                .any(|end| is_keyword(&line.text, end))
            {
                return Err(error(
                    self.span(),
                    format!("unexpected block terminator `{}`", line.text),
                ));
            }
            body.push(self.statement()?);
        }
    }

    fn statement(&mut self) -> Result<Stmt, Diagnostic> {
        self.skip_blank();
        let line = self
            .current()
            .cloned()
            .ok_or_else(|| error(self.span(), "expected a statement"))?;
        let span = self.span();
        let lower = normalize(&line.text);

        if starts_with_keyword(&line.text, "если") {
            let header = line.text["если".len()..].trim();
            let Some(condition_text) = strip_keyword_suffix(header, "то") else {
                return Err(error(span, "expected `то` after the condition"));
            };
            let condition = parse_expression(condition_text, span)?;
            self.at += 1;
            let then_body = self.block_until(&["иначе", "все"])?;
            let else_body = if self
                .current()
                .is_some_and(|end| is_keyword(&end.text, "иначе"))
            {
                self.at += 1;
                self.block_until(&["все"])?
            } else {
                Vec::new()
            };
            if !self
                .current()
                .is_some_and(|end| is_keyword(&end.text, "все"))
            {
                return Err(error(self.span(), "expected `все` to close `если`"));
            }
            self.at += 1;
            return Ok(Stmt::If {
                condition,
                then_body,
                else_body,
                span,
            });
        }

        if starts_with_keyword(&line.text, "нц пока") {
            let condition_text = line.text["нц пока".len()..].trim();
            let condition = parse_expression(condition_text, span)?;
            self.at += 1;
            let body = self.block_until(&["кц"])?;
            self.consume("кц")?;
            return Ok(Stmt::While {
                condition,
                body,
                span,
            });
        }

        if starts_with_keyword(&line.text, "нц для") {
            let rest = line.text["нц для".len()..].trim();
            let Some((name, rest)) = split_keyword(rest, "от") else {
                return Err(error(span, "expected `от` in counted loop"));
            };
            let Some((start_text, rest)) = split_keyword(rest, "до") else {
                return Err(error(span, "expected `до` in counted loop"));
            };
            if !valid_identifier(name.trim()) {
                return Err(error(span, "invalid counted-loop variable"));
            }
            let (end_text, step_text) =
                split_keyword(rest, "шаг").map_or((rest, None), |(end, step)| (end, Some(step)));
            let start = parse_expression(start_text.trim(), span)?;
            let end = parse_expression(end_text.trim(), span)?;
            let step = match step_text {
                Some(text) => parse_expression(text.trim(), span)?,
                None => Expr::Integer(1),
            };
            self.at += 1;
            let body = self.block_until(&["кц"])?;
            self.consume("кц")?;
            return Ok(Stmt::For {
                name: normalize(name.trim()),
                start,
                end,
                step,
                body,
                span,
            });
        }

        if starts_with_keyword(&line.text, "ввод") {
            let names = split_names(line.text["ввод".len()..].trim())
                .into_iter()
                .map(normalize)
                .collect::<Vec<_>>();
            if names.is_empty() || names.iter().any(|name| !valid_identifier(name)) {
                return Err(error(span, "`ввод` requires declared variable names"));
            }
            self.at += 1;
            return Ok(Stmt::Input { names, span });
        }

        if starts_with_keyword(&line.text, "вывод") {
            let values = parse_expression_list(line.text["вывод".len()..].trim(), span)?;
            self.at += 1;
            return Ok(Stmt::Output { values, span });
        }

        if let Some((left, right)) = line.text.split_once(":=") {
            let name = left.trim();
            if !valid_identifier(name) {
                return Err(error(span, "assignment target must be a variable name"));
            }
            let value = parse_expression(right.trim(), span)?;
            self.at += 1;
            return Ok(Stmt::Assign {
                name: normalize(name),
                value,
                span,
            });
        }

        if let Some(executor) = self.executor_statement(&lower, span)? {
            self.at += 1;
            return Ok(Stmt::Executor {
                command: executor,
                span,
            });
        }

        Err(error(
            span,
            format!("unsupported statement `{}`", line.text),
        ))
    }

    fn executor_statement(
        &self,
        line: &str,
        span: Span,
    ) -> Result<Option<ExecutorCommandExpr>, Diagnostic> {
        let Some(kind) = self.executor_kind_before_program() else {
            return Ok(None);
        };
        let command = match (kind, line) {
            (ExecutorKind::Robot, "закрасить") => ExecutorCommandExpr::PaintCell,
            (ExecutorKind::Robot, "вверх") => ExecutorCommandExpr::MoveUp,
            (ExecutorKind::Draftsman, "опустить перо") => ExecutorCommandExpr::PenDown,
            (ExecutorKind::Draftsman, "поднять перо") => ExecutorCommandExpr::PenUp,
            (ExecutorKind::Draftsman, _)
                if line.starts_with("сместиться на вектор(") && line.ends_with(')') =>
            {
                let args = &line["сместиться на вектор(".len()..line.len() - 1];
                let values = parse_expression_list(args, span)?;
                if values.len() != 2 {
                    return Err(error(
                        span,
                        "`сместиться на вектор` requires two coordinates",
                    ));
                }
                let mut values = values.into_iter();
                ExecutorCommandExpr::MoveVector(
                    values.next().expect("length checked"),
                    values.next().expect("length checked"),
                )
            }
            _ => return Ok(None),
        };
        Ok(Some(command))
    }

    fn executor_kind_before_program(&self) -> Option<ExecutorKind> {
        self.lines.iter().find_map(|line| {
            if starts_with_keyword(&line.text, "использовать") {
                match normalize(line.text["использовать".len()..].trim()).as_str() {
                    "робот" => Some(ExecutorKind::Robot),
                    "чертежник" | "чертёжник" => Some(ExecutorKind::Draftsman),
                    _ => None,
                }
            } else {
                None
            }
        })
    }

    fn consume(&mut self, keyword: &str) -> Result<(), Diagnostic> {
        if self
            .current()
            .is_some_and(|line| is_keyword(&line.text, keyword))
        {
            self.at += 1;
            Ok(())
        } else {
            Err(error(self.span(), format!("expected `{keyword}`")))
        }
    }

    fn skip_blank(&mut self) {
        while self.at < self.lines.len() && self.lines[self.at].text.is_empty() {
            self.at += 1;
        }
    }

    fn current(&self) -> Option<&SourceLine> {
        self.lines.get(self.at)
    }

    fn span(&self) -> Span {
        Span {
            line: self
                .current()
                .map_or_else(|| self.lines.len() + 1, |line| line.number),
            column: 1,
        }
    }
}
