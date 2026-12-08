use super::*;

pub(super) fn parse_expression(source: &str, span: Span) -> Result<Expr, Diagnostic> {
    let tokens = lex_expression(source, span)?;
    let mut parser = ExpressionParser {
        tokens,
        at: 0,
        base: span,
    };
    let expr = parser.comparison()?;
    if !matches!(parser.peek(), ExprTokenKind::End) {
        return Err(error(
            parser.current_span(span),
            "unexpected token in expression",
        ));
    }
    Ok(expr)
}

#[derive(Clone, Debug)]
struct ExprToken {
    kind: ExprTokenKind,
    column: usize,
}

#[derive(Clone, Debug, PartialEq)]
enum ExprTokenKind {
    Integer(i64),
    Real(f64),
    Identifier(String),
    Plus,
    Minus,
    Star,
    Slash,
    Equal,
    NotEqual,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
    LeftParen,
    RightParen,
    End,
}

fn lex_expression(source: &str, span: Span) -> Result<Vec<ExprToken>, Diagnostic> {
    let mut tokens = Vec::new();
    let mut at = 0;
    let mut column = 1;
    while at < source.len() {
        let ch = source[at..]
            .chars()
            .next()
            .expect("byte offset must point to a character boundary");
        let token_column = column;
        if ch.is_whitespace() {
            at += ch.len_utf8();
            column += 1;
            continue;
        }
        if ch.is_ascii_digit() {
            let start = at;
            while at < source.len() && source.as_bytes()[at].is_ascii_digit() {
                at += 1;
                column += 1;
            }
            if source.as_bytes().get(at) == Some(&b'.') {
                at += 1;
                column += 1;
                let fractional = at;
                while at < source.len() && source.as_bytes()[at].is_ascii_digit() {
                    at += 1;
                    column += 1;
                }
                if fractional == at {
                    return Err(error(
                        Span {
                            column: token_column,
                            ..span
                        },
                        "real literal requires digits after the decimal point",
                    ));
                }
                let number = source[start..at].parse::<f64>().map_err(|_| {
                    error(
                        Span {
                            column: token_column,
                            ..span
                        },
                        "invalid real literal",
                    )
                })?;
                tokens.push(ExprToken {
                    kind: ExprTokenKind::Real(number),
                    column: token_column,
                });
            } else {
                let number = source[start..at].parse::<i64>().map_err(|_| {
                    error(
                        Span {
                            column: token_column,
                            ..span
                        },
                        "integer literal is out of range",
                    )
                })?;
                tokens.push(ExprToken {
                    kind: ExprTokenKind::Integer(number),
                    column: token_column,
                });
            }
            continue;
        }
        if is_identifier_start(ch) {
            let start = at;
            while at < source.len() {
                let current = source[at..]
                    .chars()
                    .next()
                    .expect("byte offset must point to a character boundary");
                if !is_identifier_continue(current) {
                    break;
                }
                at += current.len_utf8();
                column += 1;
            }
            tokens.push(ExprToken {
                kind: ExprTokenKind::Identifier(normalize(&source[start..at])),
                column: token_column,
            });
            continue;
        }
        let next = source[at + ch.len_utf8()..].chars().next();
        let kind = match (ch, next) {
            ('<', Some('=')) => {
                at += 2;
                column += 2;
                ExprTokenKind::LessEqual
            }
            ('>', Some('=')) => {
                at += 2;
                column += 2;
                ExprTokenKind::GreaterEqual
            }
            ('<', Some('>')) | ('!', Some('=')) => {
                at += 2;
                column += 2;
                ExprTokenKind::NotEqual
            }
            ('+', _) => {
                at += ch.len_utf8();
                column += 1;
                ExprTokenKind::Plus
            }
            ('-', _) => {
                at += ch.len_utf8();
                column += 1;
                ExprTokenKind::Minus
            }
            ('*', _) | ('×', _) => {
                at += ch.len_utf8();
                column += 1;
                ExprTokenKind::Star
            }
            ('/', _) | ('÷', _) => {
                at += ch.len_utf8();
                column += 1;
                ExprTokenKind::Slash
            }
            ('=', _) => {
                at += ch.len_utf8();
                column += 1;
                ExprTokenKind::Equal
            }
            ('<', _) => {
                at += ch.len_utf8();
                column += 1;
                ExprTokenKind::Less
            }
            ('>', _) => {
                at += ch.len_utf8();
                column += 1;
                ExprTokenKind::Greater
            }
            ('(', _) => {
                at += ch.len_utf8();
                column += 1;
                ExprTokenKind::LeftParen
            }
            (')', _) => {
                at += ch.len_utf8();
                column += 1;
                ExprTokenKind::RightParen
            }
            _ => {
                return Err(error(
                    Span {
                        column: token_column,
                        ..span
                    },
                    format!("unsupported character `{ch}` in expression"),
                ));
            }
        };
        tokens.push(ExprToken {
            kind,
            column: token_column,
        });
    }
    tokens.push(ExprToken {
        kind: ExprTokenKind::End,
        column,
    });
    Ok(tokens)
}

#[cfg(test)]
mod expression_lexer_tests {
    use super::{ExprTokenKind, Span, lex_expression};

    #[test]
    fn token_columns_count_unicode_scalars() {
        let tokens = lex_expression("а × 2", Span::default()).expect("expression should tokenize");

        assert_eq!(tokens[0].column, 1);
        assert_eq!(tokens[0].kind, ExprTokenKind::Identifier("а".to_owned()));
        assert_eq!(tokens[1].column, 3);
        assert_eq!(tokens[1].kind, ExprTokenKind::Star);
        assert_eq!(tokens[2].column, 5);
        assert_eq!(tokens[2].kind, ExprTokenKind::Integer(2));
    }
}

struct ExpressionParser {
    tokens: Vec<ExprToken>,
    at: usize,
    base: Span,
}

impl ExpressionParser {
    fn comparison(&mut self) -> Result<Expr, Diagnostic> {
        let mut expr = self.additive()?;
        loop {
            let op = match self.peek() {
                ExprTokenKind::Equal => BinaryOp::Equal,
                ExprTokenKind::NotEqual => BinaryOp::NotEqual,
                ExprTokenKind::Less => BinaryOp::Less,
                ExprTokenKind::LessEqual => BinaryOp::LessEqual,
                ExprTokenKind::Greater => BinaryOp::Greater,
                ExprTokenKind::GreaterEqual => BinaryOp::GreaterEqual,
                _ => break,
            };
            self.at += 1;
            let rhs = self.additive()?;
            expr = Expr::Binary(Box::new(expr), op, Box::new(rhs));
        }
        Ok(expr)
    }

    fn additive(&mut self) -> Result<Expr, Diagnostic> {
        let mut expr = self.multiplicative()?;
        loop {
            let op = match self.peek() {
                ExprTokenKind::Plus => BinaryOp::Add,
                ExprTokenKind::Minus => BinaryOp::Subtract,
                _ => break,
            };
            self.at += 1;
            let rhs = self.multiplicative()?;
            expr = Expr::Binary(Box::new(expr), op, Box::new(rhs));
        }
        Ok(expr)
    }

    fn multiplicative(&mut self) -> Result<Expr, Diagnostic> {
        let mut expr = self.unary()?;
        loop {
            let op = match self.peek() {
                ExprTokenKind::Star => BinaryOp::Multiply,
                ExprTokenKind::Slash => BinaryOp::Divide,
                _ => break,
            };
            self.at += 1;
            let rhs = self.unary()?;
            expr = Expr::Binary(Box::new(expr), op, Box::new(rhs));
        }
        Ok(expr)
    }

    fn unary(&mut self) -> Result<Expr, Diagnostic> {
        if matches!(self.peek(), ExprTokenKind::Minus) {
            self.at += 1;
            return Ok(Expr::UnaryMinus(Box::new(self.unary()?)));
        }
        self.primary()
    }

    fn primary(&mut self) -> Result<Expr, Diagnostic> {
        let token = self.tokens[self.at].clone();
        match token.kind {
            ExprTokenKind::Integer(value) => {
                self.at += 1;
                Ok(Expr::Integer(value))
            }
            ExprTokenKind::Real(value) => {
                self.at += 1;
                Ok(Expr::Real(value))
            }
            ExprTokenKind::Identifier(name) => {
                self.at += 1;
                Ok(Expr::Variable(
                    name,
                    Span {
                        line: self.base.line,
                        column: token.column,
                    },
                ))
            }
            ExprTokenKind::LeftParen => {
                self.at += 1;
                let expr = self.comparison()?;
                if !matches!(self.peek(), ExprTokenKind::RightParen) {
                    return Err(self.error_at_current("expected `)`"));
                }
                self.at += 1;
                Ok(expr)
            }
            _ => {
                Err(self
                    .error_at_current("expected a number, variable, or parenthesized expression"))
            }
        }
    }

    fn peek(&self) -> &ExprTokenKind {
        &self.tokens[self.at].kind
    }

    fn error_at_current(&self, message: &str) -> Diagnostic {
        Diagnostic {
            span: Span {
                line: self.base.line,
                column: self.tokens[self.at].column,
            },
            message: message.to_owned(),
        }
    }

    fn current_span(&self, base: Span) -> Span {
        Span {
            line: base.line,
            column: self.tokens[self.at].column,
        }
    }
}
