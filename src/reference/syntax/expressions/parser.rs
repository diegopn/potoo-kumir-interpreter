use super::*;

pub(in crate::reference::syntax) fn parse_expression(
    source: &str,
    span: Span,
    modules: &[Module],
) -> Result<Expr, Diagnostic> {
    let trimmed = source.trim();
    let span = span.for_slice(source, trimmed);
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
            if matches!(self.peek(), TokenKind::Plus | TokenKind::Minus) {
                return Err(self.error_here(
                    "parenthesize a signed operand after a binary operator, for example 3 + (-2)",
                ));
            }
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
            if matches!(self.peek(), TokenKind::Plus | TokenKind::Minus) {
                return Err(self.error_here(
                    "parenthesize a signed operand after a binary operator, for example 3 + (-2)",
                ));
            }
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
