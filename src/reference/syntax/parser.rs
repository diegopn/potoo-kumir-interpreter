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
            let line = line.trim_end_matches(' ');
            for part in split_source_line(line) {
                for text in split_implicit_layout(&part) {
                    if text.is_empty() || text.starts_with('#') {
                        continue;
                    }
                    layout_lines.push(SourceLine {
                        number: index + 1,
                        text,
                    });
                }
            }
        }
        let layout_lines = join_implicit_pri_lines(layout_lines);
        let mut lines = Vec::new();
        for line in layout_lines {
            let text = line.text;
            let number = line.number;
            let lower = normalize(&text);
            if starts_keyword(&text, "иначе") && lower != "иначе" {
                lines.push(SourceLine {
                    number,
                    text: "иначе".to_owned(),
                });
                lines.push(SourceLine {
                    number,
                    text: text["иначе".len()..].trim().to_owned(),
                });
            } else if starts_keyword(&text, "то") && lower != "то" {
                lines.push(SourceLine {
                    number,
                    text: text["то".len()..].trim().to_owned(),
                });
            } else if starts_keyword(&text, "если") {
                if let Some((header, inline)) = split_keyword(&text, "то") {
                    lines.push(SourceLine {
                        number,
                        text: format!("{} то", header.trim()),
                    });
                    if !inline.trim().is_empty() {
                        lines.push(SourceLine {
                            number,
                            text: inline.trim().to_owned(),
                        });
                    }
                } else {
                    lines.push(SourceLine { number, text });
                }
            } else if starts_keyword(&text, "при") {
                if let Some((header, inline)) = split_top_level_once(&text, ':') {
                    lines.push(SourceLine {
                        number,
                        text: header.trim().to_owned(),
                    });
                    if !inline.trim().is_empty() {
                        lines.push(SourceLine {
                            number,
                            text: inline.trim().to_owned(),
                        });
                    }
                } else {
                    lines.push(SourceLine { number, text });
                }
            } else {
                lines.push(SourceLine { number, text });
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
                validate_expr(initial, &global_declarations)?;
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
            if let Some(name) = algorithm
                .declarations
                .keys()
                .find(|name| global_declarations.contains_key(*name))
            {
                return Err(error(
                    algorithm.span,
                    format!("local declaration `{name}` conflicts with a global declaration"),
                ));
            }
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
                    validate_expr(initial, &scope)?;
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
                validate_expr(condition, &scope)?;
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
        while let Some(line) = self.current() {
            if is_keyword(&line.text, "нач") {
                self.at += 1;
                break;
            }
            if starts_keyword(&line.text, "дано") {
                let condition =
                    parse_expression(line.text["дано".len()..].trim(), self.span(), &self.modules)?;
                preconditions.push(condition);
                self.at += 1;
                continue;
            }
            if starts_keyword(&line.text, "надо") {
                let condition =
                    parse_expression(line.text["надо".len()..].trim(), self.span(), &self.modules)?;
                postconditions.push(condition);
                self.at += 1;
                continue;
            }
            if let Some(decls) = parse_declaration(&line.text, span, &self.modules)? {
                for (name, declaration) in decls {
                    let key = normalize(&name);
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
            body_declarations,
            body,
            span,
        })
    }

    fn block_until(&mut self, ends: &[&str]) -> Result<Vec<Stmt>, Diagnostic> {
        let mut body = Vec::new();
        loop {
            let Some(line) = self.current().cloned() else {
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

    fn statement(&mut self) -> Result<Stmt, Diagnostic> {
        let line = self
            .current()
            .cloned()
            .ok_or_else(|| self.error_here("expected a statement"))?;
        let span = self.span();
        let text = line.text.trim();
        if let Some(declarations) = parse_declaration(text, span, &self.modules)? {
            self.at += 1;
            return Ok(Stmt::Declare { declarations, span });
        }
        if starts_keyword(text, "если") {
            let header = text["если".len()..].trim();
            let condition_text = strip_suffix_keyword(header, "то").unwrap_or(header);
            let condition = parse_expression(condition_text, span, &self.modules)?;
            self.at += 1;
            if strip_suffix_keyword(header, "то").is_none()
                && self
                    .current()
                    .is_some_and(|line| is_keyword(&line.text, "то"))
            {
                self.at += 1;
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
                let label = self.current().unwrap().text["при".len()..]
                    .trim()
                    .to_owned();
                if split_top_level(&label, ',').len() != 1 {
                    return Err(self.error_here("each `при` branch takes one condition"));
                }
                let labels = vec![parse_expression(&label, span, &self.modules)?];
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
            let condition = parse_expression(text["нц пока".len()..].trim(), span, &self.modules)?;
            self.at += 1;
            let body = self.block_until(&["кц"])?;
            self.consume("кц")?;
            return Ok(Stmt::While {
                condition,
                body,
                span,
            });
        }
        if starts_keyword(text, "нц для") {
            let rest = text["нц для".len()..].trim();
            let (name, rest) = split_keyword(rest, "от")
                .ok_or_else(|| self.error_here("expected `от` in counted loop"))?;
            let (start, rest) = split_keyword(rest, "до")
                .ok_or_else(|| self.error_here("expected `до` in counted loop"))?;
            let (end, step) =
                split_keyword(rest, "шаг").map_or((rest, None), |(end, step)| (end, Some(step)));
            let name = normalize(name.trim());
            let start = parse_expression(start.trim(), span, &self.modules)?;
            let end = parse_expression(end.trim(), span, &self.modules)?;
            let step = match step {
                Some(step) => parse_expression(step.trim(), span, &self.modules)?,
                None => Expr::Literal(Value::Integer(1)),
            };
            self.at += 1;
            let body = self.block_until(&["кц"])?;
            self.consume("кц")?;
            return Ok(Stmt::For {
                name,
                start,
                end,
                step,
                body,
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
                    let close = self.current().unwrap().text.clone();
                    let condition = parse_expression(
                        repeat_close_condition(&close).unwrap_or_default(),
                        self.span(),
                        &self.modules,
                    )?;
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
            let count = parse_expression(
                strip_suffix_keyword(suffix, "раз").unwrap_or(suffix),
                span,
                &self.modules,
            )?;
            let body = self.block_until(&["кц"])?;
            self.consume("кц")?;
            return Ok(Stmt::Repeat { count, body, span });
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
                let condition =
                    parse_expression(text[keyword.len()..].trim(), span, &self.modules)?;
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
                        parse_expression(part.trim(), span, &self.modules).map(InputPart::Target)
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
                            parse_expression(part.trim(), span, &self.modules)
                                .map(OutputPart::Value)
                        }
                    })
                    .collect::<Result<Vec<_>, _>>()?
            };
            self.at += 1;
            return Ok(Stmt::Output { values, span });
        }
        if let Some((left, right)) = split_assignment(text) {
            let target = parse_expression(left.trim(), span, &self.modules)?;
            let value = parse_expression(right.trim(), span, &self.modules)?;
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

    fn validate_block(
        &self,
        body: &[Stmt],
        algorithms: &BTreeMap<String, Algorithm>,
        declarations: &BTreeMap<String, Declaration>,
    ) -> Result<(), Diagnostic> {
        let mut visible = declarations.clone();
        for statement in body {
            match statement {
                Stmt::Call {
                    name,
                    arguments,
                    span,
                } => {
                    if !algorithms.contains_key(&normalize(name))
                        && !is_builtin(name, self.profile, &self.modules)
                        && !(self.modules.contains(&Module::Files) && is_file_builtin(name))
                    {
                        return Err(error(
                            *span,
                            format!("unknown algorithm or procedure `{name}`"),
                        ));
                    }
                    if is_string_output_procedure(name) {
                        let (expected, result_index) = match normalize(name).as_str() {
                            "вставить" => (3, 1),
                            "заменить" => (4, 0),
                            "удалить" => (3, 0),
                            _ => unreachable!(),
                        };
                        if arguments.len() != expected {
                            return Err(error(
                                *span,
                                format!("`{name}` expects {expected} argument(s)"),
                            ));
                        }
                        for (index, argument) in arguments.iter().enumerate() {
                            if index == result_index {
                                validate_lvalue(argument, &visible)?;
                                if let Expr::Variable(name, _) = argument {
                                    if visible.get(name).is_some_and(|symbol| symbol.constant) {
                                        return Err(error(
                                            *span,
                                            format!("cannot pass read-only `{name}` as an output"),
                                        ));
                                    }
                                }
                            } else {
                                validate_expr(argument, &visible)?;
                            }
                        }
                    } else if let Some(callee) = algorithms.get(&normalize(name)) {
                        if arguments.len() != callee.parameters.len() {
                            return Err(error(
                                *span,
                                format!(
                                    "algorithm `{name}` expects {} argument(s)",
                                    callee.parameters.len()
                                ),
                            ));
                        }
                        for (parameter, argument) in callee.parameters.iter().zip(arguments) {
                            if parameter.mode == ParameterMode::Argument {
                                validate_expr(argument, &visible)?;
                            } else {
                                validate_lvalue(argument, &visible)?;
                            }
                        }
                    } else {
                        for arg in arguments {
                            validate_expr(arg, &visible)?;
                        }
                    }
                }
                Stmt::Declare {
                    declarations: declared,
                    ..
                } => {
                    for (name, declaration) in declared {
                        if visible.contains_key(name) {
                            return Err(error(
                                statement_span(statement),
                                format!("duplicate declaration `{name}`"),
                            ));
                        }
                        if let Some(initial) = &declaration.initial {
                            validate_expr(initial, &visible)?;
                        }
                        visible.insert(name.clone(), declaration.clone());
                    }
                }
                Stmt::Assign { target, value, .. } => {
                    validate_lvalue(target, &visible)?;
                    validate_expr(value, &visible)?;
                }
                Stmt::Input { targets, .. } => {
                    for target in targets {
                        if let InputPart::Target(target) = target {
                            validate_lvalue(target, &visible)?;
                        }
                    }
                }
                Stmt::Output { values, .. } => {
                    for value in values {
                        if let OutputPart::Value(expr) = value {
                            validate_expr(expr, &visible)?;
                        }
                    }
                }
                Stmt::If {
                    condition, yes, no, ..
                } => {
                    validate_expr(condition, &visible)?;
                    self.validate_block(yes, algorithms, &visible)?;
                    self.validate_block(no, algorithms, &visible)?;
                }
                Stmt::Choose {
                    value,
                    branches,
                    otherwise,
                    ..
                } => {
                    if let Some(value) = value {
                        validate_expr(value, &visible)?;
                    }
                    for (labels, body) in branches {
                        for label in labels {
                            validate_expr(label, &visible)?;
                        }
                        self.validate_block(body, algorithms, &visible)?;
                    }
                    self.validate_block(otherwise, algorithms, &visible)?;
                }
                Stmt::While {
                    condition, body, ..
                }
                | Stmt::RepeatUntil {
                    body, condition, ..
                } => {
                    validate_expr(condition, &visible)?;
                    self.validate_block(body, algorithms, &visible)?;
                }
                Stmt::For {
                    name,
                    start,
                    end,
                    step,
                    body,
                    span,
                } => {
                    let Some(declaration) = visible.get(name) else {
                        return Err(error(*span, format!("undefined loop variable `{name}`")));
                    };
                    if declaration.ty != Type::Integer {
                        return Err(error(*span, "counted-loop variable must have integer type"));
                    }
                    if declaration.constant {
                        return Err(error(*span, "counted-loop variable is read-only"));
                    }
                    validate_expr(start, &visible)?;
                    validate_expr(end, &visible)?;
                    validate_expr(step, &visible)?;
                    self.validate_block(body, algorithms, &visible)?;
                }
                Stmt::Repeat { count, body, .. } => {
                    validate_expr(count, &visible)?;
                    self.validate_block(body, algorithms, &visible)?;
                }
                Stmt::Loop { body, .. } => self.validate_block(body, algorithms, &visible)?,
                Stmt::ModuleCall {
                    module,
                    name,
                    arguments,
                    span,
                    ..
                } => {
                    if !self.modules.contains(module) {
                        return Err(error(
                            *span,
                            format!(
                                "module `{}` must be enabled with `использовать`",
                                module.canonical_name()
                            ),
                        ));
                    }
                    if let Some(expected) = module_expected_arity(*module, name) {
                        if arguments.len() != expected {
                            return Err(error(
                                *span,
                                format!("`{name}` expects {expected} argument(s)"),
                            ));
                        }
                    }
                    for (arg, mode) in
                        arguments
                            .iter()
                            .zip(module_argument_modes(*module, name, arguments.len()))
                    {
                        if mode == ModuleArgumentMode::Argument {
                            validate_expr(arg, &visible)?;
                        } else {
                            validate_lvalue(arg, &visible)?;
                        }
                    }
                }
                Stmt::File { request, span } => {
                    if !self.modules.contains(&Module::Files) {
                        return Err(error(
                            *span,
                            "file commands require the Файлы module or high-grade profile",
                        ));
                    }
                    for arg in file_exprs(request) {
                        validate_expr(arg, &visible)?;
                    }
                }
                Stmt::Assert { condition, .. } => validate_expr(condition, &visible)?,
                Stmt::Newline { .. }
                | Stmt::Exit { .. }
                | Stmt::Stop { .. }
                | Stmt::Pause { .. } => {}
            }
        }
        Ok(())
    }

    fn validate_types_block(
        &self,
        body: &[Stmt],
        algorithms: &BTreeMap<String, Algorithm>,
        declarations: &BTreeMap<String, Declaration>,
    ) -> Result<(), Diagnostic> {
        let mut visible = declarations.clone();
        for statement in body {
            let span = statement_span(statement);
            match statement {
                Stmt::Declare {
                    declarations: declared,
                    ..
                } => {
                    for (name, declaration) in declared {
                        if let Some(initial) = &declaration.initial {
                            validate_assignment_type(
                                &declaration.ty,
                                initial,
                                &visible,
                                algorithms,
                                self.profile,
                                &self.modules,
                                span,
                            )?;
                        }
                        visible.insert(name.clone(), declaration.clone());
                    }
                }
                Stmt::Assign { target, value, .. } => {
                    validate_mutable_target(target, &visible, span)?;
                    let target_type = infer_target_type(
                        target,
                        &visible,
                        algorithms,
                        self.profile,
                        &self.modules,
                        span,
                    )?;
                    let value_type = infer_expression_type(
                        value,
                        &visible,
                        algorithms,
                        self.profile,
                        &self.modules,
                        span,
                    )?;
                    if let (Some(expected), Some(actual)) = (target_type, value_type) {
                        require_assignable(&expected, &actual, span)?;
                    }
                }
                Stmt::Input { targets, .. } => {
                    for target in targets {
                        if let InputPart::Target(target) = target {
                            validate_mutable_target(target, &visible, span)?;
                            infer_target_type(
                                target,
                                &visible,
                                algorithms,
                                self.profile,
                                &self.modules,
                                span,
                            )?;
                        }
                    }
                }
                Stmt::Output { values, .. } => {
                    for value in values {
                        if let OutputPart::Value(expression) = value {
                            infer_expression_type(
                                expression,
                                &visible,
                                algorithms,
                                self.profile,
                                &self.modules,
                                span,
                            )?;
                        }
                    }
                }
                Stmt::If {
                    condition, yes, no, ..
                } => {
                    validate_expression_expected(
                        condition,
                        &Type::Boolean,
                        &visible,
                        algorithms,
                        self.profile,
                        &self.modules,
                        span,
                    )?;
                    self.validate_types_block(yes, algorithms, &visible)?;
                    self.validate_types_block(no, algorithms, &visible)?;
                }
                Stmt::Choose {
                    branches,
                    otherwise,
                    ..
                } => {
                    for (conditions, branch) in branches {
                        for condition in conditions {
                            validate_expression_expected(
                                condition,
                                &Type::Boolean,
                                &visible,
                                algorithms,
                                self.profile,
                                &self.modules,
                                span,
                            )?;
                        }
                        self.validate_types_block(branch, algorithms, &visible)?;
                    }
                    self.validate_types_block(otherwise, algorithms, &visible)?;
                }
                Stmt::While {
                    condition, body, ..
                }
                | Stmt::RepeatUntil {
                    body, condition, ..
                } => {
                    validate_expression_expected(
                        condition,
                        &Type::Boolean,
                        &visible,
                        algorithms,
                        self.profile,
                        &self.modules,
                        span,
                    )?;
                    self.validate_types_block(body, algorithms, &visible)?;
                }
                Stmt::For {
                    start,
                    end,
                    step,
                    body,
                    ..
                } => {
                    for expression in [start, end, step] {
                        validate_expression_expected(
                            expression,
                            &Type::Integer,
                            &visible,
                            algorithms,
                            self.profile,
                            &self.modules,
                            span,
                        )?;
                    }
                    self.validate_types_block(body, algorithms, &visible)?;
                }
                Stmt::Repeat { count, body, .. } => {
                    validate_expression_expected(
                        count,
                        &Type::Integer,
                        &visible,
                        algorithms,
                        self.profile,
                        &self.modules,
                        span,
                    )?;
                    self.validate_types_block(body, algorithms, &visible)?;
                }
                Stmt::Loop { body, .. } => {
                    self.validate_types_block(body, algorithms, &visible)?;
                }
                Stmt::Call {
                    name, arguments, ..
                } => {
                    validate_call_types(
                        name,
                        arguments,
                        &visible,
                        algorithms,
                        self.profile,
                        &self.modules,
                        span,
                        false,
                    )?;
                }
                Stmt::ModuleCall {
                    module,
                    name,
                    arguments,
                    span: module_span,
                } => {
                    validate_module_call_types(
                        *module,
                        name,
                        arguments,
                        &visible,
                        algorithms,
                        self.profile,
                        &self.modules,
                        *module_span,
                        false,
                    )?;
                }
                Stmt::File { request, .. } => {
                    let FileExpr::Call(name, arguments) = request;
                    validate_builtin_call_types(
                        name,
                        arguments,
                        &visible,
                        algorithms,
                        self.profile,
                        &self.modules,
                        span,
                        false,
                    )?;
                }
                Stmt::Assert { condition, .. } => validate_expression_expected(
                    condition,
                    &Type::Boolean,
                    &visible,
                    algorithms,
                    self.profile,
                    &self.modules,
                    span,
                )?,
                Stmt::Newline { .. }
                | Stmt::Exit { .. }
                | Stmt::Stop { .. }
                | Stmt::Pause { .. } => {}
            }
        }
        Ok(())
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
            column: 1,
        }
    }
    fn error_here(&self, message: &str) -> Diagnostic {
        error(self.span(), message)
    }
    fn error_at(&self, span: Span, message: &str) -> Diagnostic {
        error(span, message)
    }
}

fn join_implicit_pri_lines(lines: Vec<SourceLine>) -> Vec<SourceLine> {
    let mut joined = Vec::with_capacity(lines.len());
    let mut index = 0;
    while index < lines.len() {
        let line = &lines[index];
        if is_keyword(&line.text, "кц")
            && lines
                .get(index + 1)
                .is_some_and(|next| starts_keyword(&next.text, "при"))
        {
            let next = &lines[index + 1];
            let mut condition = next.text["при".len()..].trim().to_owned();
            index += 2;
            if condition.is_empty()
                && lines.get(index).is_some_and(|next| {
                    !["кон", "все", "иначе", "кц", "при", "то"]
                        .iter()
                        .any(|keyword| is_keyword(&next.text, keyword))
                })
            {
                condition = lines[index].text.clone();
                index += 1;
            }
            let text = if condition.is_empty() {
                "кц при".to_owned()
            } else {
                format!("кц при {condition}")
            };
            joined.push(SourceLine {
                number: line.number,
                text,
            });
        } else if is_keyword(&line.text, "при")
            && lines.get(index + 1).is_some_and(|next| {
                !["кон", "все", "иначе", "кц", "при", "то"]
                    .iter()
                    .any(|keyword| is_keyword(&next.text, keyword))
            })
        {
            let next = &lines[index + 1];
            joined.push(SourceLine {
                number: line.number,
                text: format!("при {}", next.text),
            });
            index += 2;
        } else {
            joined.push(line.clone());
            index += 1;
        }
    }
    joined
}

fn split_source_line(line: &str) -> Vec<String> {
    let mut output = Vec::new();
    let mut current = String::new();
    let mut quote = None;
    let mut escaped = false;
    for ch in line.chars() {
        if let Some(delimiter) = quote {
            current.push(ch);
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == delimiter {
                quote = None;
            }
            continue;
        }
        match ch {
            '"' | '\'' => {
                quote = Some(ch);
                current.push(ch);
            }
            '|' => break,
            ';' => {
                output.push(std::mem::take(&mut current));
            }
            _ => current.push(ch),
        }
    }
    output.push(current);
    output
}

fn split_implicit_layout(source: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut quote = None;
    let mut escaped = false;
    let mut word_start = None;
    for (byte, ch) in source.char_indices() {
        if let Some(delimiter) = quote {
            if word_start.take().is_some() {
                words.push((byte, byte, String::new()));
            }
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == delimiter {
                quote = None;
            }
            continue;
        }
        if ch == '"' || ch == '\'' {
            if let Some(start) = word_start.take() {
                words.push((start, byte, normalize(&source[start..byte])));
            }
            quote = Some(ch);
            continue;
        }
        if is_identifier_continue(ch) {
            word_start.get_or_insert(byte);
        } else if let Some(start) = word_start.take() {
            words.push((start, byte, normalize(&source[start..byte])));
        }
    }
    if let Some(start) = word_start {
        words.push((start, source.len(), normalize(&source[start..])));
    }
    words.retain(|(_, _, word)| !word.is_empty());

    let mut boundaries = vec![0, source.len()];
    for (index, (start, end, word)) in words.iter().enumerate() {
        if matches!(
            word.as_str(),
            "все" | "кц" | "кц_при" | "то" | "иначе" | "при"
        ) && *start > 0
        {
            boundaries.push(*start);
        }
        if matches!(word.as_str(), "нач" | "выбор" | "раз" | "то" | "иначе") && *end < source.len()
        {
            boundaries.push(*end);
        }
        if word == "нц" && *end < source.len() {
            let next = words.get(index + 1).map(|(_, _, next)| next.as_str());
            let first_loop_boundary = words[index + 1..]
                .iter()
                .map(|(_, _, candidate)| candidate.as_str())
                .find(|candidate| {
                    matches!(
                        *candidate,
                        "раз"
                            | "нц"
                            | "кц"
                            | "кц_при"
                            | "все"
                            | "то"
                            | "иначе"
                            | "при"
                            | "выбор"
                            | "нач"
                    )
                });
            let is_counted_loop = first_loop_boundary == Some("раз");
            if !matches!(next, Some("пока" | "для")) && !is_counted_loop {
                boundaries.push(*end);
            }
        }
    }
    boundaries.sort_unstable();
    boundaries.dedup();
    boundaries
        .windows(2)
        .map(|pair| source[pair[0]..pair[1]].trim().to_owned())
        .filter(|part| !part.is_empty())
        .collect()
}

fn parse_algorithm_header(
    source: &str,
    span: Span,
) -> Result<(String, Option<Type>, Vec<Parameter>), Diagnostic> {
    let (signature, result) = if let Some((ty, rest)) = take_type_prefix(source) {
        (rest.trim(), Some(ty))
    } else {
        (source.trim(), None)
    };
    if signature.is_empty() {
        return Ok(("main".to_owned(), result, Vec::new()));
    }
    let (name, parameter_text) = if let Some(open) = signature.find('(') {
        let close = signature
            .rfind(')')
            .ok_or_else(|| error(span, "expected `)` in algorithm header"))?;
        if close < open {
            return Err(error(span, "malformed algorithm parameter list"));
        }
        (&signature[..open], Some(&signature[open + 1..close]))
    } else {
        (signature, None)
    };
    let name = normalize(name.trim());
    if !valid_name(&name) {
        return Err(error(span, "invalid algorithm name"));
    }
    let mut parameters = Vec::new();
    if let Some(parameter_text) = parameter_text {
        let mut current_mode = ParameterMode::Argument;
        let mut current_type = None;
        for item in split_top_level(parameter_text, ',') {
            let item = item.trim();
            if item.is_empty() {
                continue;
            }
            let (mode, typed) = if starts_keyword(item, "аргрез") {
                (
                    Some(ParameterMode::ArgumentResult),
                    item["аргрез".len()..].trim(),
                )
            } else if starts_keyword(item, "арг рез") {
                (
                    Some(ParameterMode::ArgumentResult),
                    item["арг рез".len()..].trim(),
                )
            } else if starts_keyword(item, "арг") {
                (Some(ParameterMode::Argument), item["арг".len()..].trim())
            } else if starts_keyword(item, "рез") {
                (Some(ParameterMode::Result), item["рез".len()..].trim())
            } else {
                (None, item)
            };
            if let Some(mode) = mode {
                current_mode = mode;
                current_type = None;
            }
            let (ty, names, explicit_type) = if let Some((ty, names)) = take_type_prefix(typed) {
                (ty, names, true)
            } else if let Some(ty) = current_type.clone() {
                (ty, typed, false)
            } else {
                return Err(error(
                    span,
                    format!("parameter `{item}` needs a declared type"),
                ));
            };
            let names = split_names(names);
            if names.is_empty() {
                return Err(error(
                    span,
                    format!("parameter group `{item}` needs at least one name"),
                ));
            }
            if explicit_type {
                current_type = Some(ty.clone());
            }
            for name in names {
                if !valid_name(name) {
                    return Err(error(span, format!("invalid parameter name `{name}`")));
                }
                parameters.push(Parameter {
                    name: normalize(name),
                    ty: ty.clone(),
                    mode: current_mode,
                });
            }
        }
    }
    Ok((name, result, parameters))
}

fn parse_declaration(
    line: &str,
    span: Span,
    modules: &[Module],
) -> Result<Option<Vec<(String, Declaration)>>, Diagnostic> {
    let mut source = line.trim();
    let constant = if starts_keyword(source, "конст") {
        source = source["конст".len()..].trim();
        true
    } else {
        false
    };
    let Some((ty, names)) = take_type_prefix(source) else {
        return Ok(None);
    };
    let names = if starts_keyword(names, "таб") {
        names["таб".len()..].trim()
    } else {
        names
    };
    let mut result = Vec::new();
    for item in split_top_level(names, ',') {
        let item = item.trim();
        if item.is_empty() {
            continue;
        }
        let (name_with_shape, initial) = match split_declaration_initializer(item) {
            Some((name, value)) => (
                name.trim(),
                Some(parse_expression(value.trim(), span, modules)?),
            ),
            None => (item, None),
        };
        let (name, dims) =
            if let Some(open) = name_with_shape.find('[') {
                if !name_with_shape.ends_with(']') {
                    return Err(error(span, "malformed table bounds"));
                }
                let bounds = &name_with_shape[open + 1..name_with_shape.len() - 1];
                let mut dims = Vec::new();
                for bound in bounds.split(',') {
                    let (lo, hi) = bound
                        .split_once(':')
                        .ok_or_else(|| error(span, "table bounds must use `lower:upper`"))?;
                    let lo = lo.trim().parse::<i32>().map_err(|_| {
                        error(span, "table lower bound must be an integer constant")
                    })?;
                    let hi = hi.trim().parse::<i32>().map_err(|_| {
                        error(span, "table upper bound must be an integer constant")
                    })?;
                    if hi < lo {
                        return Err(error(span, "table upper bound is below its lower bound"));
                    }
                    dims.push((lo, hi));
                }
                if !(1..=3).contains(&dims.len()) {
                    return Err(error(span, "Kumir tables have one to three dimensions"));
                }
                (name_with_shape[..open].trim(), Some(dims))
            } else {
                (name_with_shape.trim(), None)
            };
        if !valid_name(name) {
            return Err(error(span, format!("invalid identifier `{name}`")));
        }
        let ty = match (&ty, dims) {
            (Type::Table { element, .. }, Some(bounds)) => Type::Table {
                element: element.clone(),
                bounds,
            },
            (Type::Table { element, .. }, None) => {
                let _ = element;
                return Err(error(span, "table declaration needs index bounds"));
            }
            (_, Some(bounds)) => Type::Table {
                element: Box::new(ty.clone()),
                bounds,
            },
            (_, None) => ty.clone(),
        };
        if let Type::Table { bounds, .. } = &ty {
            if table_element_count(bounds).is_none_or(|count| count > MAX_TABLE_ELEMENTS) {
                return Err(error(
                    span,
                    format!("table declaration exceeds the {MAX_TABLE_ELEMENTS}-element limit"),
                ));
            }
        }
        result.push((
            normalize(name),
            Declaration {
                ty,
                initial,
                constant,
            },
        ));
    }
    Ok(Some(result))
}

fn collect_local_declarations(
    body: &[Stmt],
    declarations: &mut BTreeMap<String, Declaration>,
    body_declarations: &mut BTreeSet<String>,
    span: Span,
) -> Result<(), Diagnostic> {
    for statement in body {
        match statement {
            Stmt::Declare {
                declarations: items,
                ..
            } => {
                for (name, declaration) in items {
                    let mut symbol = declaration.clone();
                    symbol.initial = None;
                    if declarations.insert(name.clone(), symbol).is_some() {
                        return Err(error(span, format!("duplicate declaration `{name}`")));
                    }
                    body_declarations.insert(name.clone());
                }
            }
            Stmt::If { yes, no, .. } => {
                collect_local_declarations(yes, declarations, body_declarations, span)?;
                collect_local_declarations(no, declarations, body_declarations, span)?;
            }
            Stmt::Choose {
                branches,
                otherwise,
                ..
            } => {
                for (_, nested) in branches {
                    collect_local_declarations(nested, declarations, body_declarations, span)?;
                }
                collect_local_declarations(otherwise, declarations, body_declarations, span)?;
            }
            Stmt::While { body, .. }
            | Stmt::For { body, .. }
            | Stmt::Repeat { body, .. }
            | Stmt::RepeatUntil { body, .. }
            | Stmt::Loop { body, .. } => {
                collect_local_declarations(body, declarations, body_declarations, span)?;
            }
            _ => {}
        }
    }
    Ok(())
}

fn take_type_prefix(source: &str) -> Option<(Type, &str)> {
    let source = source.trim_start();
    let word_end = source.find(char::is_whitespace).unwrap_or(source.len());
    let word = normalize(&source[..word_end]);
    let scalar = match word.as_str() {
        "цел" | "целтаб" => Type::Integer,
        "вещ" | "вещтаб" => Type::Real,
        "лог" | "логтаб" => Type::Boolean,
        "сим" | "симтаб" => Type::Character,
        "лит" | "литтаб" => Type::String,
        "компл" => Type::Complex,
        "цвет" => Type::Color,
        "сканкод" => Type::KeyCode,
        "файл" => Type::File,
        _ => return None,
    };
    let attached_table = word.ends_with("таб");
    let rest = source[word_end..].trim_start();
    if attached_table {
        return Some((
            Type::Table {
                element: Box::new(scalar),
                bounds: Vec::new(),
            },
            rest,
        ));
    }
    if starts_keyword(rest, "таб") {
        return Some((
            Type::Table {
                element: Box::new(scalar),
                bounds: Vec::new(),
            },
            rest["таб".len()..].trim_start(),
        ));
    }
    Some((scalar, rest))
}

fn valid_name(name: &str) -> bool {
    !name.trim().is_empty()
        && name
            .chars()
            .all(|ch| ch.is_alphanumeric() || ch == '_' || ch.is_whitespace())
        && name
            .chars()
            .next()
            .is_some_and(|ch| ch.is_alphabetic() || ch == '_')
}

fn split_assignment(source: &str) -> Option<(&str, &str)> {
    let mut quote = None;
    let mut depth = 0usize;
    let mut previous = None;
    let mut chars = source.char_indices().peekable();
    while let Some((byte, ch)) = chars.next() {
        if let Some(q) = quote {
            if ch == q && previous != Some('\\') {
                quote = None;
            }
        } else {
            match ch {
                '"' | '\'' => quote = Some(ch),
                '(' | '[' => depth += 1,
                ')' | ']' => depth = depth.saturating_sub(1),
                ':' if depth == 0 && chars.peek().is_some_and(|(_, next)| *next == '=') => {
                    return Some((&source[..byte], &source[byte + 2..]));
                }
                _ => {}
            }
        }
        previous = Some(ch);
    }
    None
}

fn split_declaration_initializer(source: &str) -> Option<(&str, &str)> {
    if let Some(found) = split_assignment(source) {
        return Some(found);
    }
    let mut quote = None;
    let mut depth = 0usize;
    for (byte, ch) in source.char_indices() {
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            }
            continue;
        }
        match ch {
            '"' | '\'' => quote = Some(ch),
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            '=' if depth == 0 => return Some((&source[..byte], &source[byte + 1..])),
            _ => {}
        }
    }
    None
}

fn parse_expression_list(
    source: &str,
    span: Span,
    modules: &[Module],
) -> Result<Vec<Expr>, Diagnostic> {
    let parts = split_top_level(source, ',');
    if parts.is_empty() || parts.iter().any(|part| part.trim().is_empty()) {
        return Err(error(span, "expected one or more values"));
    }
    parts
        .into_iter()
        .map(|part| parse_expression(part.trim(), span, modules))
        .collect()
}
