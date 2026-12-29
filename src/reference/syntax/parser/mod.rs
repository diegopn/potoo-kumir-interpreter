use super::*;

mod declarations;
mod helpers;
mod layout;
mod validation;

pub(in crate::reference) use declarations::valid_name;
use declarations::{collect_local_declarations, parse_algorithm_header, parse_declaration};
pub(in crate::reference) use helpers::parse_expression_list;
use helpers::{split_assignment, split_declaration_initializer};
use layout::{join_implicit_pri_lines, split_implicit_layout, split_source_line};

pub fn parse(source: &str, profile: Profile) -> Result<Program, Vec<Diagnostic>> {
    Parser::new(source, profile)
        .parse()
        .map_err(|error| vec![error])
}

pub fn parse_classic(source: &str) -> Result<Program, Vec<Diagnostic>> {
    parse(source, Profile::Classic)
}

pub fn parse_high_grade(source: &str) -> Result<Program, Vec<Diagnostic>> {
    parse(source, Profile::HighGrade)
}

struct Parser {
    lines: Vec<SourceLine>,
    at: usize,
    profile: Profile,
    modules: Vec<Module>,
}

impl Parser {
    fn new(source: &str, profile: Profile) -> Self {
        let mut layout_lines = Vec::new();
        for (index, line) in source.lines().enumerate() {
            let span = Span {
                line: index + 1,
                column: 1,
            };
            for part in split_source_line(line) {
                for text in split_implicit_layout(part) {
                    if text.is_empty() || text.starts_with('#') {
                        continue;
                    }
                    layout_lines.push(SourceLine {
                        number: index + 1,
                        column: span.for_slice(line, text).column,
                        text: text.to_owned(),
                        condition_span: None,
                    });
                }
            }
        }
        let layout_lines = join_implicit_pri_lines(layout_lines);
        let mut lines = Vec::new();
        for line in layout_lines {
            let text = line.text.as_str();
            if starts_keyword(text, "иначе") && !is_keyword(text, "иначе") {
                lines.push(line.fragment(&text[.."иначе".len()]));
                lines.push(line.fragment(text["иначе".len()..].trim()));
            } else if starts_keyword(text, "то") && !is_keyword(text, "то") {
                lines.push(line.fragment(text["то".len()..].trim()));
            } else if starts_keyword(text, "если") {
                if let Some((header, inline)) = split_keyword(text, "то") {
                    let mut header = line.fragment(header.trim());
                    header.text.push_str(" то");
                    lines.push(header);
                    if !inline.trim().is_empty() {
                        lines.push(line.fragment(inline.trim()));
                    }
                } else {
                    lines.push(line);
                }
            } else if starts_keyword(text, "при") {
                if let Some((header, inline)) = split_top_level_once(text, ':') {
                    lines.push(line.fragment(header.trim()));
                    if !inline.trim().is_empty() {
                        lines.push(line.fragment(inline.trim()));
                    }
                } else {
                    lines.push(line);
                }
            } else {
                lines.push(line);
            }
        }
        Self {
            lines,
            at: 0,
            profile,
            modules: vec![Module::Files],
        }
    }

    fn parse(mut self) -> Result<Program, Diagnostic> {
        let mut global_declarations = BTreeMap::new();
        let mut global_initializers = Vec::new();
        let mut preamble = Vec::new();
        if self.profile == Profile::HighGrade && !self.modules.contains(&Module::Strings) {
            self.modules.push(Module::Strings);
        }
        while let Some(line) = self.current().cloned() {
            if starts_keyword(&line.text, "использовать") {
                let name = line.text["использовать".len()..].trim();
                let module = Module::from_name(name)
                    .ok_or_else(|| self.error_here("unknown module in `использовать`"))?;
                if module == Module::Strings && self.profile == Profile::Classic {
                    return Err(self.error_here(
                        "the Строки library is available only in the high-grade profile",
                    ));
                }
                if !self.modules.contains(&module) {
                    self.modules.push(module);
                }
                self.at += 1;
            } else if starts_keyword(&line.text, "алг") {
                break;
            } else {
                if let Some(declarations) =
                    parse_declaration(&line.text, self.span(), &self.modules)?
                {
                    for (name, declaration) in declarations {
                        if global_declarations
                            .insert(name.clone(), declaration.clone())
                            .is_some()
                        {
                            return Err(
                                self.error_here(&format!("duplicate global declaration `{name}`"))
                            );
                        }
                        global_initializers.push((name, declaration));
                    }
                    self.at += 1;
                } else {
                    let statement = self.statement()?;
                    if matches!(
                        statement,
                        Stmt::If { .. }
                            | Stmt::Choose { .. }
                            | Stmt::While { .. }
                            | Stmt::For { .. }
                            | Stmt::Repeat { .. }
                            | Stmt::RepeatUntil { .. }
                            | Stmt::Loop { .. }
                            | Stmt::Declare { .. }
                    ) {
                        return Err(self.error_here(
                            "program preamble accepts declarations and non-branching commands only",
                        ));
                    }
                    preamble.push(statement);
                }
            }
        }
        let mut algorithms = BTreeMap::new();
        let mut main = None;
        while self.at < self.lines.len() {
            let algorithm = self.algorithm()?;
            if main.is_none() {
                main = Some(algorithm.name.clone());
            }
            let key = normalize(&algorithm.name);
            if algorithms.insert(key.clone(), algorithm).is_some() {
                return Err(self.error_here(&format!("duplicate algorithm `{key}`")));
            }
        }
        let main = main.ok_or_else(|| {
            self.error_at(Span { line: 1, column: 1 }, "expected an `алг` definition")
        })?;
        for declaration in global_declarations.values() {
            if let Some(module) = required_type_module(&declaration.ty) {
                if !self.modules.contains(&module) {
                    return Err(error(
                        Span { line: 1, column: 1 },
                        format!(
                            "type `{}` requires `использовать {}`",
                            type_name(&declaration.ty),
                            module.canonical_name()
                        ),
                    ));
                }
            }
            if let Some(initial) = &declaration.initial {
                validate_expr(initial, &global_declarations, &algorithms)?;
                validate_assignment_type(
                    &declaration.ty,
                    initial,
                    &global_declarations,
                    &algorithms,
                    self.profile,
                    &self.modules,
                    Span { line: 1, column: 1 },
                )?;
            }
        }
        for algorithm in algorithms.values() {
            for declaration in algorithm.declarations.values() {
                if let Some(module) = required_type_module(&declaration.ty) {
                    if !self.modules.contains(&module) {
                        return Err(error(
                            algorithm_span(algorithm),
                            format!(
                                "type `{}` requires `использовать {}`",
                                type_name(&declaration.ty),
                                module.canonical_name()
                            ),
                        ));
                    }
                }
                if let Some(initial) = &declaration.initial {
                    let mut scope = global_declarations.clone();
                    scope.extend(algorithm.declarations.clone());
                    validate_expr(initial, &scope, &algorithms)?;
                    validate_assignment_type(
                        &declaration.ty,
                        initial,
                        &scope,
                        &algorithms,
                        self.profile,
                        &self.modules,
                        algorithm_span(algorithm),
                    )?;
                }
            }
            let mut scope = global_declarations.clone();
            scope.extend(
                algorithm
                    .declarations
                    .iter()
                    .filter(|(name, _)| !algorithm.body_declarations.contains(*name))
                    .map(|(name, declaration)| (name.clone(), declaration.clone())),
            );
            for condition in algorithm
                .preconditions
                .iter()
                .chain(algorithm.postconditions.iter())
            {
                validate_expr(condition, &scope, &algorithms)?;
                validate_expression_expected(
                    condition,
                    &Type::Boolean,
                    &scope,
                    &algorithms,
                    self.profile,
                    &self.modules,
                    algorithm_span(algorithm),
                )?;
            }
            self.validate_block(&algorithm.body, &algorithms, &scope)?;
            self.validate_types_block(&algorithm.body, &algorithms, &scope)?;
        }
        let preamble_scope = global_declarations.clone();
        self.validate_block(&preamble, &algorithms, &preamble_scope)?;
        self.validate_types_block(&preamble, &algorithms, &preamble_scope)?;
        Ok(Program {
            profile: self.profile,
            modules: self.modules,
            main: normalize(&main),
            global_declarations,
            global_initializers,
            preamble,
            algorithms,
        })
    }

    fn algorithm(&mut self) -> Result<Algorithm, Diagnostic> {
        let header = self
            .current()
            .cloned()
            .ok_or_else(|| self.error_here("expected `алг`"))?;
        let span = self.span();
        if !starts_keyword(&header.text, "алг") {
            return Err(self.error_here("expected `алг`"));
        }
        let (name, result, parameters) =
            parse_algorithm_header(header.text["алг".len()..].trim(), span)?;
        self.at += 1;
        let mut declarations = BTreeMap::new();
        for parameter in &parameters {
            declarations.insert(
                normalize(&parameter.name),
                Declaration {
                    ty: parameter.ty.clone(),
                    initial: None,
                    constant: parameter.mode == ParameterMode::Argument,
                },
            );
        }
        if let Some(ty) = result.clone() {
            declarations.insert(
                "знач".to_owned(),
                Declaration {
                    ty,
                    initial: None,
                    constant: false,
                },
            );
        }
        let mut preconditions = Vec::new();
        let mut postconditions = Vec::new();
        let mut initializers = Vec::new();
        while let Some(line) = self.current() {
            if is_keyword(&line.text, "нач") {
                self.at += 1;
                break;
            }
            if starts_keyword(&line.text, "дано") {
                let condition = parse_expression(
                    &line.text["дано".len()..],
                    self.span()
                        .for_slice(&line.text, &line.text["дано".len()..]),
                    &self.modules,
                )?;
                preconditions.push(condition);
                self.at += 1;
                continue;
            }
            if starts_keyword(&line.text, "надо") {
                let condition = parse_expression(
                    &line.text["надо".len()..],
                    self.span()
                        .for_slice(&line.text, &line.text["надо".len()..]),
                    &self.modules,
                )?;
                postconditions.push(condition);
                self.at += 1;
                continue;
            }
            if let Some(decls) = parse_declaration(&line.text, self.span(), &self.modules)? {
                for (name, declaration) in decls {
                    let key = normalize(&name);
                    if declaration.initial.is_some() {
                        initializers.push((key.clone(), declaration.clone()));
                    }
                    if declarations.insert(key.clone(), declaration).is_some() {
                        return Err(self.error_here(&format!("duplicate declaration `{key}`")));
                    }
                }
                self.at += 1;
            } else {
                return Err(
                    self.error_here("expected a declaration or `нач` before the algorithm body")
                );
            }
        }
        while let Some(line) = self.current() {
            if let Some(decls) = parse_declaration(&line.text, self.span(), &self.modules)? {
                for (name, declaration) in decls {
                    let key = normalize(&name);
                    if declarations.insert(key.clone(), declaration).is_some() {
                        return Err(self.error_here(&format!("duplicate declaration `{key}`")));
                    }
                }
                self.at += 1;
            } else {
                break;
            }
        }
        let body = self.block_until(&["кон"])?;
        let mut body_declarations = BTreeSet::new();
        collect_local_declarations(&body, &mut declarations, &mut body_declarations, span)?;
        self.consume("кон")?;
        Ok(Algorithm {
            name: normalize(&name),
            parameters,
            result,
            preconditions,
            postconditions,
            declarations,
            initializers,
            body_declarations,
            body,
            span,
        })
    }

    fn block_until(&mut self, ends: &[&str]) -> Result<Vec<Stmt>, Diagnostic> {
        let mut body = Vec::new();
        loop {
            let Some(line) = self.current() else {
                return Err(self.error_here("unexpected end of source"));
            };
            if ends.iter().any(|end| is_terminator(&line.text, end)) {
                return Ok(body);
            }
            if ["кон", "иначе", "все", "кц", "при", "кц_при"]
                .iter()
                .any(|end| is_keyword(&line.text, end))
            {
                return Err(
                    self.error_here(&format!("unexpected block terminator `{}`", line.text))
                );
            }
            body.push(self.statement()?);
        }
    }

    fn block_until_repeat_close(&mut self) -> Result<Vec<Stmt>, Diagnostic> {
        let mut body = Vec::new();
        loop {
            let Some(line) = self.current() else {
                return Err(self.error_here("unexpected end of source"));
            };
            if is_keyword(&line.text, "кц") || is_repeat_close(&line.text) {
                return Ok(body);
            }
            body.push(self.statement()?);
        }
    }

    fn loop_body_and_until(&mut self) -> Result<(Vec<Stmt>, Option<Expr>), Diagnostic> {
        let body = self.block_until_repeat_close()?;
        let condition = if self
            .current()
            .is_some_and(|line| is_repeat_close(&line.text))
        {
            let line = self.current().unwrap();
            let condition = repeat_close_condition(&line.text).unwrap_or_default();
            let span = line
                .condition_span
                .unwrap_or_else(|| line.span().for_slice(&line.text, condition));
            let condition = parse_expression(condition, span, &self.modules)?;
            self.at += 1;
            Some(condition)
        } else {
            self.consume("кц")?;
            None
        };
        Ok((body, condition))
    }

    fn statement(&mut self) -> Result<Stmt, Diagnostic> {
        let span = self.span();
        let Some(line) = self.lines.get(self.at) else {
            return Err(error(span, "expected a statement"));
        };
        let text = line.text.trim();
        if let Some(declarations) = parse_declaration(text, span, &self.modules)? {
            self.at += 1;
            return Ok(Stmt::Declare { declarations, span });
        }
        if starts_keyword(text, "если") {
            let header = text["если".len()..].trim();
            let inline_then = strip_suffix_keyword(header, "то");
            let condition = parse_expression(
                inline_then.unwrap_or(header),
                span.for_slice(text, inline_then.unwrap_or(header)),
                &self.modules,
            )?;
            self.at += 1;
            if inline_then.is_none() {
                self.consume("то")?;
            }
            let yes = self.block_until(&["иначе", "все"])?;
            let no = if self
                .current()
                .is_some_and(|line| is_keyword(&line.text, "иначе"))
            {
                self.at += 1;
                self.block_until(&["все"])?
            } else {
                Vec::new()
            };
            self.consume("все")?;
            return Ok(Stmt::If {
                condition,
                yes,
                no,
                span,
            });
        }
        if starts_keyword(text, "выбор") {
            let value_text = text["выбор".len()..].trim();
            if !value_text.is_empty() {
                return Err(self.error_here("`выбор` takes condition branches and no selector"));
            }
            let value = None;
            self.at += 1;
            let mut branches = Vec::new();
            let mut otherwise = Vec::new();
            while self
                .current()
                .is_some_and(|line| starts_keyword(&line.text, "при"))
            {
                let line = self.current().unwrap();
                let label = line.text["при".len()..].trim();
                if split_top_level(label, ',').len() != 1 {
                    return Err(self.error_here("each `при` branch takes one condition"));
                }
                let label_span = line
                    .condition_span
                    .unwrap_or_else(|| line.span().for_slice(&line.text, label));
                let labels = vec![parse_expression(label, label_span, &self.modules)?];
                self.at += 1;
                branches.push((labels, self.block_until(&["при", "иначе", "все"])?));
            }
            if self
                .current()
                .is_some_and(|line| is_keyword(&line.text, "иначе"))
            {
                self.at += 1;
                otherwise = self.block_until(&["все"])?;
            }
            self.consume("все")?;
            return Ok(Stmt::Choose {
                value,
                branches,
                otherwise,
                span,
            });
        }
        if starts_keyword(text, "нц пока") {
            let condition = strip_keyword_prefix(text, "нц пока").unwrap_or_default();
            let condition =
                parse_expression(condition, span.for_slice(text, condition), &self.modules)?;
            self.at += 1;
            let (body, until) = self.loop_body_and_until()?;
            return Ok(Stmt::While {
                condition,
                body,
                until,
                span,
            });
        }
        if starts_keyword(text, "нц для") {
            let rest = strip_keyword_prefix(text, "нц для").unwrap_or_default();
            let (name, rest) = split_keyword(rest, "от")
                .ok_or_else(|| self.error_here("expected `от` in counted loop"))?;
            let (start, rest) = split_keyword(rest, "до")
                .ok_or_else(|| self.error_here("expected `до` in counted loop"))?;
            let (end, step) =
                split_keyword(rest, "шаг").map_or((rest, None), |(end, step)| (end, Some(step)));
            let name = normalize(name.trim());
            let start = parse_expression(start, span.for_slice(text, start), &self.modules)?;
            let end = parse_expression(end, span.for_slice(text, end), &self.modules)?;
            let step = match step {
                Some(step) => parse_expression(step, span.for_slice(text, step), &self.modules)?,
                None => Expr::Literal(Value::Integer(1)),
            };
            self.at += 1;
            let (body, until) = self.loop_body_and_until()?;
            return Ok(Stmt::For {
                name,
                start,
                end,
                step,
                body,
                until,
                span,
            });
        }
        if starts_keyword(text, "нц") {
            let suffix = text["нц".len()..].trim();
            self.at += 1;
            if suffix.is_empty() {
                let body = self.block_until_repeat_close()?;
                if self
                    .current()
                    .is_some_and(|line| is_repeat_close(&line.text))
                {
                    let line = self.current().unwrap();
                    let condition = repeat_close_condition(&line.text).unwrap_or_default();
                    let condition_span = line
                        .condition_span
                        .unwrap_or_else(|| line.span().for_slice(&line.text, condition));
                    let condition = parse_expression(condition, condition_span, &self.modules)?;
                    self.at += 1;
                    return Ok(Stmt::RepeatUntil {
                        body,
                        condition,
                        span,
                    });
                }
                self.consume("кц")?;
                return Ok(Stmt::Loop { body, span });
            }
            let count = strip_suffix_keyword(suffix, "раз").unwrap_or(suffix);
            let count = parse_expression(count, span.for_slice(text, count), &self.modules)?;
            let (body, until) = self.loop_body_and_until()?;
            return Ok(Stmt::Repeat {
                count,
                body,
                until,
                span,
            });
        }
        if is_repeat_close(text) {
            return Err(self.error_here("`кц при` must close a `нц` repeat-until loop"));
        }
        if is_keyword(text, "нс") {
            self.at += 1;
            return Ok(Stmt::Newline { span });
        }
        if is_keyword(text, "выход") {
            self.at += 1;
            return Ok(Stmt::Exit { span });
        }
        if is_keyword(text, "стоп") {
            self.at += 1;
            return Ok(Stmt::Stop { span });
        }
        if is_keyword(text, "пауза") {
            self.at += 1;
            return Ok(Stmt::Pause { span });
        }
        for keyword in ["утв", "дано", "надо"] {
            if starts_keyword(text, keyword) {
                let condition = &text[keyword.len()..];
                let condition =
                    parse_expression(condition, span.for_slice(text, condition), &self.modules)?;
                self.at += 1;
                return Ok(Stmt::Assert { condition, span });
            }
        }
        if starts_keyword(text, "ввод") {
            let source = text["ввод".len()..].trim();
            let targets = split_top_level(source, ',')
                .into_iter()
                .map(|part| {
                    if is_keyword(part.trim(), "нс") {
                        Ok(InputPart::Newline)
                    } else {
                        parse_expression(part, span.for_slice(text, part), &self.modules)
                            .map(InputPart::Target)
                    }
                })
                .collect::<Result<Vec<_>, _>>()?;
            self.at += 1;
            return Ok(Stmt::Input { targets, span });
        }
        if starts_keyword(text, "вывод") {
            let source = text["вывод".len()..].trim();
            let values = if source.is_empty() {
                Vec::new()
            } else {
                split_top_level(source, ',')
                    .into_iter()
                    .map(|part| {
                        if is_keyword(part.trim(), "нс") {
                            Ok(OutputPart::Newline)
                        } else {
                            parse_expression(part, span.for_slice(text, part), &self.modules)
                                .map(OutputPart::Value)
                        }
                    })
                    .collect::<Result<Vec<_>, _>>()?
            };
            self.at += 1;
            return Ok(Stmt::Output { values, span });
        }
        if let Some((left, right)) = split_assignment(text) {
            let target = parse_expression(left, span.for_slice(text, left), &self.modules)?;
            let value = parse_expression(right, span.for_slice(text, right), &self.modules)?;
            self.at += 1;
            return Ok(Stmt::Assign {
                target,
                value,
                span,
            });
        }
        if let Some(module_call) = parse_module_statement(text, span, &self.modules)? {
            self.at += 1;
            return Ok(Stmt::ModuleCall {
                module: module_call.0,
                name: module_call.1,
                arguments: module_call.2,
                span,
            });
        }
        if let Some(file) = parse_file_statement(text, span, &self.modules)? {
            self.at += 1;
            return Ok(Stmt::File {
                request: file,
                span,
            });
        }
        if let Some((name, arguments)) = parse_call_statement(text, span, &self.modules)? {
            self.at += 1;
            return Ok(Stmt::Call {
                name,
                arguments,
                span,
            });
        }
        Err(self.error_here(&format!("unsupported statement `{text}`")))
    }

    fn consume(&mut self, keyword: &str) -> Result<(), Diagnostic> {
        if self
            .current()
            .is_some_and(|line| is_keyword(&line.text, keyword))
        {
            self.at += 1;
            Ok(())
        } else {
            Err(self.error_here(&format!("expected `{keyword}`")))
        }
    }

    fn current(&self) -> Option<&SourceLine> {
        self.lines.get(self.at)
    }
    fn span(&self) -> Span {
        Span {
            line: self
                .current()
                .map_or(self.lines.last().map_or(1, |l| l.number + 1), |line| {
                    line.number
                }),
            column: self.current().map_or(1, |line| line.column),
        }
    }
    fn error_here(&self, message: &str) -> Diagnostic {
        error(self.span(), message)
    }
    fn error_at(&self, span: Span, message: &str) -> Diagnostic {
        error(span, message)
    }
}
