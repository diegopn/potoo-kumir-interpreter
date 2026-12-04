fn parse_expression(source: &str, span: Span, modules: &[Module]) -> Result<Expr, Diagnostic> {
    let trimmed = source.trim();
    if let Some((name, args)) = parse_named_call(trimmed, span, modules)? {
        return Ok(Expr::Call(name, args));
    }
    if let Some(name) = parse_zero_argument_call(trimmed, modules) {
        return Ok(Expr::Call(name, Vec::new()));
    }
    if let Some((module, name)) = match_module_query(trimmed, modules) {
        return Ok(Expr::ModuleCall(module, name.to_owned(), Vec::new()));
    }
    let tokens = lex_expression(trimmed, span, modules)?;
    let mut parser = ExpressionParser {
        tokens,
        at: 0,
        base: span,
    };
    let expr = parser.logical_or()?;
    if !matches!(parser.peek(), TokenKind::End) {
        return Err(parser.error_here("unexpected token in expression"));
    }
    Ok(expr)
}

#[derive(Clone, Debug)]
struct Token {
    kind: TokenKind,
    column: usize,
}

#[derive(Clone, Debug, PartialEq)]
enum TokenKind {
    Literal(Value),
    Identifier(String),
    Plus,
    Minus,
    Star,
    Slash,
    Power,
    IntegerDivide,
    Modulo,
    Equal,
    NotEqual,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
    And,
    Or,
    Not,
    LeftParen,
    RightParen,
    LeftBracket,
    RightBracket,
    Colon,
    Comma,
    End,
}

fn lex_expression(source: &str, span: Span, modules: &[Module]) -> Result<Vec<Token>, Diagnostic> {
    let chars: Vec<char> = source.chars().collect();
    let mut tokens = Vec::new();
    let mut at = 0usize;
    while at < chars.len() {
        let ch = chars[at];
        if ch.is_whitespace() {
            at += 1;
            continue;
        }
        let column = source_column(source, at);
        if ch == '@' {
            let remaining = chars[at..].iter().collect::<String>();
            let Some((module, command)) = match_prefixed_module_name(&remaining, modules) else {
                return Err(error(
                    Span { column, ..span },
                    "unknown or unavailable `@` module function",
                ));
            };
            at += command.chars().count();
            let mut after_name = at;
            while after_name < chars.len() && chars[after_name].is_whitespace() {
                after_name += 1;
            }
            let has_arguments = chars.get(after_name) == Some(&'(');
            if !has_arguments
                && !module_zero_argument_names(module)
                    .iter()
                    .any(|candidate| normalize(candidate) == normalize(command))
            {
                return Err(error(
                    Span { column, ..span },
                    format!("`{command}` requires a parenthesized argument list"),
                ));
            }
            tokens.push(Token {
                kind: TokenKind::Identifier(format!(
                    "@{}:{}",
                    module.canonical_name(),
                    normalize(command)
                )),
                column,
            });
            continue;
        }
        if ch == '-'
            && chars
                .get(at + 1..at + 11)
                .is_some_and(|digits| digits.iter().copied().eq("2147483648".chars()))
            && chars.get(at + 11).is_none_or(|next| {
                !is_identifier_continue(*next) && !matches!(*next, '.' | 'е' | 'Е')
            })
            && tokens.last().is_none_or(|token| {
                matches!(
                    token.kind,
                    TokenKind::Plus
                        | TokenKind::Minus
                        | TokenKind::Star
                        | TokenKind::Slash
                        | TokenKind::Power
                        | TokenKind::IntegerDivide
                        | TokenKind::Modulo
                        | TokenKind::Equal
                        | TokenKind::NotEqual
                        | TokenKind::Less
                        | TokenKind::LessEqual
                        | TokenKind::Greater
                        | TokenKind::GreaterEqual
                        | TokenKind::And
                        | TokenKind::Or
                        | TokenKind::Not
                        | TokenKind::LeftParen
                        | TokenKind::LeftBracket
                        | TokenKind::Comma
                        | TokenKind::Colon
                )
            })
        {
            tokens.push(Token {
                kind: TokenKind::Literal(Value::Integer(i32::MIN)),
                column,
            });
            at += 11;
            continue;
        }
        if ch == '"' || ch == '\'' {
            let quote = ch;
            at += 1;
            let mut value = String::new();
            while at < chars.len() && chars[at] != quote {
                if chars[at] == '\\' && at + 1 < chars.len() {
                    at += 1;
                    value.push(match chars[at] {
                        'n' => '\n',
                        'r' => '\r',
                        't' => '\t',
                        other => other,
                    });
                } else {
                    value.push(chars[at]);
                }
                at += 1;
            }
            if at == chars.len() {
                return Err(error(Span { column, ..span }, "unterminated text literal"));
            }
            at += 1;
            let v = if quote == '\'' && value.chars().count() == 1 {
                Value::Character(value.chars().next().unwrap())
            } else {
                Value::String(value)
            };
            tokens.push(Token {
                kind: TokenKind::Literal(v),
                column,
            });
            continue;
        }
        if ch == '$' {
            at += 1;
            let start = at;
            while at < chars.len() && chars[at].is_ascii_hexdigit() {
                at += 1;
            }
            if start == at {
                return Err(error(
                    Span { column, ..span },
                    "hexadecimal integer needs digits after `$`",
                ));
            }
            let raw = chars[start..at].iter().collect::<String>();
            let value = i32::from_str_radix(&raw, 16).map_err(|_| {
                error(
                    Span { column, ..span },
                    "integer literal is outside the Kumir 32-bit range",
                )
            })?;
            tokens.push(Token {
                kind: TokenKind::Literal(Value::Integer(value)),
                column,
            });
            continue;
        }
        if ch.is_ascii_digit() {
            let start = at;
            while at < chars.len() && chars[at].is_ascii_digit() {
                at += 1;
            }
            if at < chars.len()
                && chars[at] == '.'
                && chars.get(at + 1).is_some_and(char::is_ascii_digit)
            {
                at += 1;
                while at < chars.len() && chars[at].is_ascii_digit() {
                    at += 1;
                }
            }
            if at < chars.len() && matches!(chars[at], 'e' | 'E' | 'е' | 'Е') {
                at += 1;
                if at < chars.len() && matches!(chars[at], '+' | '-') {
                    at += 1;
                }
                let exp_start = at;
                while at < chars.len() && chars[at].is_ascii_digit() {
                    at += 1;
                }
                if exp_start == at {
                    return Err(error(Span { column, ..span }, "real exponent needs digits"));
                }
            }
            let raw = chars[start..at]
                .iter()
                .collect::<String>()
                .replace(['е', 'Е'], "e");
            let number = if raw.contains('.') || raw.contains('e') {
                Value::Real(
                    raw.parse()
                        .map_err(|_| error(Span { column, ..span }, "invalid real literal"))?,
                )
            } else {
                Value::Integer(raw.parse::<i32>().map_err(|_| {
                    error(
                        Span { column, ..span },
                        "integer literal is outside the Kumir 32-bit range",
                    )
                })?)
            };
            if at < chars.len() && chars[at] == 'i' && modules.contains(&Module::ComplexNumbers) {
                at += 1;
                let imaginary = match &number {
                    Value::Integer(v) => *v as f64,
                    Value::Real(v) => *v,
                    _ => 0.0,
                };
                tokens.push(Token {
                    kind: TokenKind::Literal(Value::Complex(Complex {
                        real: 0.0,
                        imaginary,
                    })),
                    column,
                });
            } else {
                tokens.push(Token {
                    kind: TokenKind::Literal(number),
                    column,
                });
            }
            continue;
        }
        if is_identifier_start(ch) {
            let start = at;
            at += 1;
            while at < chars.len() && is_identifier_continue(chars[at]) {
                at += 1;
            }
            let mut words = vec![chars[start..at].iter().collect::<String>()];
            loop {
                let whitespace = at;
                while at < chars.len() && chars[at].is_whitespace() {
                    at += 1;
                }
                if at == whitespace || at >= chars.len() || !is_identifier_start(chars[at]) {
                    at = whitespace;
                    break;
                }
                let next_start = at;
                at += 1;
                while at < chars.len() && is_identifier_continue(chars[at]) {
                    at += 1;
                }
                let next_word = chars[next_start..at].iter().collect::<String>();
                let normalized_word = normalize(&next_word);
                if normalized_word == "не" && !words.iter().any(|word| normalize(word) == "не")
                {
                    while at < chars.len() && chars[at].is_whitespace() {
                        at += 1;
                    }
                    if at < chars.len() && is_identifier_start(chars[at]) {
                        words.push(next_word);
                        continue;
                    }
                    at = whitespace;
                    break;
                }
                if ["и", "или", "не", "div", "mod"].contains(&normalized_word.as_str()) {
                    at = whitespace;
                    break;
                }
                words.push(next_word);
            }
            let name = normalize(&words.join(" "));
            let call_follows = chars[at..]
                .iter()
                .skip_while(|ch| ch.is_whitespace())
                .next()
                == Some(&'(');
            let kind = match name.as_str() {
                "да" => TokenKind::Literal(Value::Boolean(true)),
                "нет" => TokenKind::Literal(Value::Boolean(false)),
                "истина" => TokenKind::Literal(Value::Boolean(true)),
                "ложь" => TokenKind::Literal(Value::Boolean(false)),
                "и" => TokenKind::And,
                "или" => TokenKind::Or,
                "не" => TokenKind::Not,
                "pi" => TokenKind::Literal(Value::Real(std::f64::consts::PI)),
                "e" => TokenKind::Literal(Value::Real(std::f64::consts::E)),
                "максцел" => TokenKind::Literal(Value::Integer(MAX_INTEGER)),
                "максвещ" => TokenKind::Literal(Value::Real(f64::MAX)),
                "i" if modules.contains(&Module::ComplexNumbers) => {
                    TokenKind::Literal(Value::Complex(Complex {
                        real: 0.0,
                        imaginary: 1.0,
                    }))
                }
                "красный" | "красная" | "красное" | "red" if modules.contains(&Module::Painter) => {
                    TokenKind::Literal(Value::Color("red".to_owned()))
                }
                "синий" | "синяя" | "синее" | "blue" if modules.contains(&Module::Painter) => {
                    TokenKind::Literal(Value::Color("blue".to_owned()))
                }
                "зеленый" | "зелёный" | "зеленая" | "зелёная" | "green"
                    if modules.contains(&Module::Painter) =>
                {
                    TokenKind::Literal(Value::Color("green".to_owned()))
                }
                "черный" | "чёрный" | "black" if modules.contains(&Module::Painter) => {
                    TokenKind::Literal(Value::Color("black".to_owned()))
                }
                "белый" | "белая" | "белое" | "white" if modules.contains(&Module::Painter) => {
                    TokenKind::Literal(Value::Color("white".to_owned()))
                }
                "желтый" | "жёлтый" | "yellow" if modules.contains(&Module::Painter) => {
                    TokenKind::Literal(Value::Color("yellow".to_owned()))
                }
                "прозрачный" | "прозрачная" | "прозрачное"
                    if modules.contains(&Module::Painter) =>
                {
                    TokenKind::Literal(Value::Color("transparent".to_owned()))
                }
                "серый" | "серая" | "серое" if modules.contains(&Module::Painter) => {
                    TokenKind::Literal(Value::Color("gray".to_owned()))
                }
                "фиолетовый" | "фиолетовая" | "фиолетовое"
                    if modules.contains(&Module::Painter) =>
                {
                    TokenKind::Literal(Value::Color("violet".to_owned()))
                }
                "голубой" | "голубая" | "голубое" if modules.contains(&Module::Painter) => {
                    TokenKind::Literal(Value::Color("cyan".to_owned()))
                }
                "оранжевый" | "оранжевая" | "оранжевое" if modules.contains(&Module::Painter) => {
                    TokenKind::Literal(Value::Color("orange".to_owned()))
                }
                _ if modules.contains(&Module::Keyboard) && keyboard_key_code(&name).is_some() => {
                    TokenKind::Literal(Value::KeyCode(keyboard_key_code(&name).unwrap()))
                }
                "div" if !call_follows => TokenKind::IntegerDivide,
                "mod" if !call_follows => TokenKind::Modulo,
                _ => {
                    if let Some(module) = modules_for_name(&name, modules).filter(|module| {
                        call_follows
                            || module_zero_argument_names(*module)
                                .iter()
                                .any(|item| normalize(item) == name)
                    }) {
                        TokenKind::Identifier(format!("@{}:{name}", module.canonical_name()))
                    } else {
                        TokenKind::Identifier(name)
                    }
                }
            };
            tokens.push(Token { kind, column });
            continue;
        }
        let next = chars.get(at + 1).copied();
        let (kind, width) = match (ch, next) {
            ('<', Some('=')) => (TokenKind::LessEqual, 2),
            ('>', Some('=')) => (TokenKind::GreaterEqual, 2),
            ('<', Some('>')) | ('!', Some('=')) => (TokenKind::NotEqual, 2),
            ('*', Some('*')) => (TokenKind::Power, 2),
            ('+', _) => (TokenKind::Plus, 1),
            ('-', _) => (TokenKind::Minus, 1),
            ('*' | '×', _) => (TokenKind::Star, 1),
            ('/' | '÷', _) => (TokenKind::Slash, 1),
            ('=', _) => (TokenKind::Equal, 1),
            ('<', _) => (TokenKind::Less, 1),
            ('>', _) => (TokenKind::Greater, 1),
            ('(', _) => (TokenKind::LeftParen, 1),
            (')', _) => (TokenKind::RightParen, 1),
            ('[', _) => (TokenKind::LeftBracket, 1),
            (']', _) => (TokenKind::RightBracket, 1),
            (':', _) => (TokenKind::Colon, 1),
            (',', _) => (TokenKind::Comma, 1),
            _ => {
                return Err(error(
                    Span { column, ..span },
                    format!("unsupported character `{ch}` in expression"),
                ));
            }
        };
        at += width;
        tokens.push(Token { kind, column });
    }
    tokens.push(Token {
        kind: TokenKind::End,
        column: source.chars().count() + 1,
    });
    Ok(tokens)
}

struct ExpressionParser {
    tokens: Vec<Token>,
    at: usize,
    base: Span,
}

impl ExpressionParser {
    fn logical_or(&mut self) -> Result<Expr, Diagnostic> {
        self.binary_chain(Self::logical_and, &[(TokenKind::Or, BinaryOp::Or)])
    }
    fn logical_and(&mut self) -> Result<Expr, Diagnostic> {
        self.binary_chain(Self::comparison, &[(TokenKind::And, BinaryOp::And)])
    }
    fn comparison(&mut self) -> Result<Expr, Diagnostic> {
        self.binary_chain(
            Self::additive,
            &[
                (TokenKind::Equal, BinaryOp::Equal),
                (TokenKind::NotEqual, BinaryOp::NotEqual),
                (TokenKind::Less, BinaryOp::Less),
                (TokenKind::LessEqual, BinaryOp::LessEqual),
                (TokenKind::Greater, BinaryOp::Greater),
                (TokenKind::GreaterEqual, BinaryOp::GreaterEqual),
            ],
        )
    }
    fn additive(&mut self) -> Result<Expr, Diagnostic> {
        self.binary_chain(
            Self::multiplicative,
            &[
                (TokenKind::Plus, BinaryOp::Add),
                (TokenKind::Minus, BinaryOp::Subtract),
            ],
        )
    }
    fn multiplicative(&mut self) -> Result<Expr, Diagnostic> {
        self.binary_chain(
            Self::unary,
            &[
                (TokenKind::Star, BinaryOp::Multiply),
                (TokenKind::Slash, BinaryOp::Divide),
                (TokenKind::IntegerDivide, BinaryOp::IntegerDivide),
                (TokenKind::Modulo, BinaryOp::Modulo),
            ],
        )
    }
    fn binary_chain(
        &mut self,
        next: fn(&mut Self) -> Result<Expr, Diagnostic>,
        ops: &[(TokenKind, BinaryOp)],
    ) -> Result<Expr, Diagnostic> {
        let mut expr = next(self)?;
        loop {
            let Some((_, op)) = ops.iter().find(|(token, _)| {
                std::mem::discriminant(token) == std::mem::discriminant(self.peek())
            }) else {
                break;
            };
            let op = *op;
            self.at += 1;
            let rhs = next(self)?;
            expr = Expr::Binary(Box::new(expr), op, Box::new(rhs));
        }
        Ok(expr)
    }
    fn unary(&mut self) -> Result<Expr, Diagnostic> {
        let op = match self.peek() {
            TokenKind::Minus => Some(UnaryOp::Negate),
            TokenKind::Plus => Some(UnaryOp::Positive),
            TokenKind::Not => Some(UnaryOp::Not),
            _ => None,
        };
        if let Some(op) = op {
            self.at += 1;
            return Ok(Expr::Unary(op, Box::new(self.unary()?)));
        }
        self.power()
    }
    fn power(&mut self) -> Result<Expr, Diagnostic> {
        let mut expr = self.primary()?;
        if matches!(self.peek(), TokenKind::Power) {
            self.at += 1;
            let rhs = self.unary()?;
            expr = Expr::Binary(Box::new(expr), BinaryOp::Power, Box::new(rhs));
        }
        Ok(expr)
    }
    fn primary(&mut self) -> Result<Expr, Diagnostic> {
        let token = self.tokens[self.at].clone();
        let mut expr = match token.kind {
            TokenKind::Literal(value) => {
                self.at += 1;
                Expr::Literal(value)
            }
            TokenKind::Identifier(name) => {
                self.at += 1;
                if matches!(self.peek(), TokenKind::LeftParen) {
                    self.at += 1;
                    let mut args = Vec::new();
                    if !matches!(self.peek(), TokenKind::RightParen) {
                        loop {
                            args.push(self.logical_or()?);
                            if !matches!(self.peek(), TokenKind::Comma) {
                                break;
                            }
                            self.at += 1;
                        }
                    }
                    self.expect(TokenKind::RightParen, "expected `)` after arguments")?;
                    if name.starts_with('@') {
                        let (module, command) = split_module_marker(&name);
                        Expr::ModuleCall(module, command, args)
                    } else {
                        Expr::Call(name, args)
                    }
                } else if name.starts_with('@') {
                    let (module, command) = split_module_marker(&name);
                    Expr::ModuleCall(module, command, Vec::new())
                } else if name == "время" {
                    Expr::Call(name, Vec::new())
                } else {
                    Expr::Variable(
                        name.clone(),
                        Span {
                            column: token.column,
                            ..self.base
                        },
                    )
                }
            }
            TokenKind::LeftParen => {
                self.at += 1;
                let inner = self.logical_or()?;
                self.expect(TokenKind::RightParen, "expected `)`")?;
                inner
            }
            _ => {
                return Err(self.error_here(
                    "expected a value, variable, function call, or parenthesized expression",
                ));
            }
        };
        while matches!(self.peek(), TokenKind::LeftBracket) {
            self.at += 1;
            let first = self.logical_or()?;
            if matches!(self.peek(), TokenKind::Colon) {
                self.at += 1;
                let end = self.logical_or()?;
                self.expect(TokenKind::RightBracket, "expected `]` after string slice")?;
                expr = Expr::Slice(Box::new(expr), Box::new(first), Box::new(end));
                continue;
            }
            let mut indices = vec![first];
            while matches!(self.peek(), TokenKind::Comma) {
                self.at += 1;
                indices.push(self.logical_or()?);
            }
            self.expect(TokenKind::RightBracket, "expected `]` after table indices")?;
            expr = Expr::Index(Box::new(expr), indices);
        }
        Ok(expr)
    }
    fn expect(&mut self, token: TokenKind, message: &str) -> Result<(), Diagnostic> {
        if std::mem::discriminant(self.peek()) == std::mem::discriminant(&token) {
            self.at += 1;
            Ok(())
        } else {
            Err(self.error_here(message))
        }
    }
    fn peek(&self) -> &TokenKind {
        &self.tokens[self.at].kind
    }
    fn error_here(&self, message: &str) -> Diagnostic {
        error(
            Span {
                column: self.tokens[self.at].column,
                ..self.base
            },
            message,
        )
    }
}
