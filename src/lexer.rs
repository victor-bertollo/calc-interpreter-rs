use std::ops::Range;

use crate::consts::{LET_IDENT, PRINT_IDENT};

#[derive(Debug, PartialEq)]
pub enum TokenKind {
    Number(f64),
    Ident(String),
    Let,
    Print,
    Plus,
    Minus,
    Mul,
    Div,
    LParen,
    RParen,
    Comma,
    Eq,
    Semi,
    EOF,
}

#[derive(Debug, PartialEq)]
pub struct Token {
    kind: TokenKind,
    start: usize,
    end: usize,
}

impl Token {
    pub(crate) fn kind(&self) -> &TokenKind {
        &self.kind
    }

    pub(crate) fn span(&self) -> Range<usize> {
        self.start..self.end
    }

    pub(crate) fn terminal_name(&self) -> &'static str {
        match &self.kind {
            TokenKind::Number(_) => "Number",
            TokenKind::Ident(_) => "Ident",
            TokenKind::Let => "\"let\"",
            TokenKind::Print => "\"print\"",
            TokenKind::Plus => "\"+\"",
            TokenKind::Minus => "\"-\"",
            TokenKind::Mul => "\"*\"",
            TokenKind::Div => "\"/\"",
            TokenKind::LParen => "\"(\"",
            TokenKind::RParen => "\")\"",
            TokenKind::Comma => "\",\"",
            TokenKind::Eq => "\"=\"",
            TokenKind::Semi => "\";\"",
            TokenKind::EOF => "$",
        }
    }
}

#[derive(Debug, PartialEq)]
pub enum SourceTokenizeError {
    CharParsing,
    NumberParsing(usize),
    NonFiniteNumber(usize),
    UnrecognizedChar(usize),
}

pub fn tokenize_source(source: &str) -> Result<Vec<Token>, SourceTokenizeError> {
    let mut tokens: Vec<Token> = Vec::new();
    let mut chars = source.char_indices().peekable();

    while let Some((start, ch)) = chars.next() {
        if ch.is_ascii_digit() {
            let mut dot = false;
            let mut last_ch = '\0';

            while matches!(chars.peek(), Some((_, next)) if next.is_ascii_digit() || *next == '.') {
                let Some((_, next_ch)) = chars.next() else {
                    return Err(SourceTokenizeError::CharParsing);
                };

                if next_ch == '.' {
                    if dot {
                        return Err(SourceTokenizeError::NumberParsing(start));
                    }

                    dot = true;
                }

                last_ch = next_ch;
            }

            if last_ch == '.' {
                return Err(SourceTokenizeError::NumberParsing(start));
            }

            let end = chars.peek().map_or(source.len(), |&(index, _)| index);
            let text = &source[start..end];

            let number = text
                .parse::<f64>()
                .map_err(|_| SourceTokenizeError::NumberParsing(start))?;

            if !number.is_finite() {
                return Err(SourceTokenizeError::NonFiniteNumber(start));
            }

            tokens.push(Token {
                kind: TokenKind::Number(number),
                start,
                end,
            });
            continue;
        }

        if ch.is_whitespace() {
            continue;
        }

        if ch.is_ascii_alphabetic() || ch == '_' {
            while matches!(chars.peek(), Some((_, next)) if next.is_ascii_alphanumeric() || *next == '_')
            {
                if chars.next().is_none() {
                    return Err(SourceTokenizeError::CharParsing);
                };
            }

            let end = chars.peek().map_or(source.len(), |&(index, _)| index);
            let text = &source[start..end];

            let kind = match text {
                LET_IDENT => TokenKind::Let,
                PRINT_IDENT => TokenKind::Print,
                _ => TokenKind::Ident(text.to_owned()),
            };

            tokens.push(Token { kind, start, end });
            continue;
        }

        let kind = match ch {
            '+' => TokenKind::Plus,
            '-' => TokenKind::Minus,
            '*' => TokenKind::Mul,
            '/' => TokenKind::Div,
            '(' => TokenKind::LParen,
            ')' => TokenKind::RParen,
            ',' => TokenKind::Comma,
            '=' => TokenKind::Eq,
            ';' => TokenKind::Semi,
            _ => return Err(SourceTokenizeError::UnrecognizedChar(start)),
        };

        tokens.push(Token {
            kind,
            start,
            end: start + 1,
        });
    }

    tokens.push(Token {
        kind: TokenKind::EOF,
        start: source.len(),
        end: source.len(),
    });
    Ok(tokens)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn correct_terminal_names() {
        let tokens = tokenize_source("let x = -(1 + 2) * 3 / 4; print(min(x, 5));").unwrap();
        let terminals: Vec<_> = tokens.iter().map(Token::terminal_name).collect();
        let expected = [
            "\"let\"",
            "Ident",
            "\"=\"",
            "\"-\"",
            "\"(\"",
            "Number",
            "\"+\"",
            "Number",
            "\")\"",
            "\"*\"",
            "Number",
            "\"/\"",
            "Number",
            "\";\"",
            "\"print\"",
            "\"(\"",
            "Ident",
            "\"(\"",
            "Ident",
            "\",\"",
            "Number",
            "\")\"",
            "\")\"",
            "\";\"",
            "$",
        ];

        assert_eq!(terminals, expected);
    }

    #[test]
    fn correct_tokenization() {
        let tokens = tokenize_source("1 + 2;").unwrap();
        let expected = &[
            Token {
                kind: TokenKind::Number(1.0),
                start: 0,
                end: 1,
            },
            Token {
                kind: TokenKind::Plus,
                start: 2,
                end: 3,
            },
            Token {
                kind: TokenKind::Number(2.0),
                start: 4,
                end: 5,
            },
            Token {
                kind: TokenKind::Semi,
                start: 5,
                end: 6,
            },
            Token {
                kind: TokenKind::EOF,
                start: 6,
                end: 6,
            },
        ];

        assert_eq!(&tokens, expected);
    }

    #[test]
    fn correct_float_number_parsing() {
        let tokens = tokenize_source("12.5").unwrap();
        let expected = &[
            Token {
                kind: TokenKind::Number(12.5),
                start: 0,
                end: 4,
            },
            Token {
                kind: TokenKind::EOF,
                start: 4,
                end: 4,
            },
        ];

        assert_eq!(&tokens, expected);
    }

    #[test]
    fn reject_nonfinite_number() {
        let source = "9".repeat(400);
        let result = tokenize_source(&source).unwrap_err();

        assert_eq!(result, SourceTokenizeError::NonFiniteNumber(0));
    }

    #[test]
    fn correct_sign_parsing() {
        let tokens = tokenize_source("-1.5").unwrap();
        let expected = &[
            Token {
                kind: TokenKind::Minus,
                start: 0,
                end: 1,
            },
            Token {
                kind: TokenKind::Number(1.5),
                start: 1,
                end: 4,
            },
            Token {
                kind: TokenKind::EOF,
                start: 4,
                end: 4,
            },
        ];

        assert_eq!(&tokens, expected);
    }

    #[test]
    fn correct_let_and_print_parsing() {
        let tokens = tokenize_source("let a = 1.5; print(-a);").unwrap();
        let expected = &[
            Token {
                kind: TokenKind::Let,
                start: 0,
                end: 3,
            },
            Token {
                kind: TokenKind::Ident("a".to_owned()),
                start: 4,
                end: 5,
            },
            Token {
                kind: TokenKind::Eq,
                start: 6,
                end: 7,
            },
            Token {
                kind: TokenKind::Number(1.5),
                start: 8,
                end: 11,
            },
            Token {
                kind: TokenKind::Semi,
                start: 11,
                end: 12,
            },
            Token {
                kind: TokenKind::Print,
                start: 13,
                end: 18,
            },
            Token {
                kind: TokenKind::LParen,
                start: 18,
                end: 19,
            },
            Token {
                kind: TokenKind::Minus,
                start: 19,
                end: 20,
            },
            Token {
                kind: TokenKind::Ident("a".to_owned()),
                start: 20,
                end: 21,
            },
            Token {
                kind: TokenKind::RParen,
                start: 21,
                end: 22,
            },
            Token {
                kind: TokenKind::Semi,
                start: 22,
                end: 23,
            },
            Token {
                kind: TokenKind::EOF,
                start: 23,
                end: 23,
            },
        ];

        assert_eq!(&tokens, expected);
    }

    #[test]
    fn correct_identifier_parsing() {
        let tokens = tokenize_source("let_x print2 min").unwrap();
        let expected = &[
            Token {
                kind: TokenKind::Ident("let_x".to_owned()),
                start: 0,
                end: 5,
            },
            Token {
                kind: TokenKind::Ident("print2".to_owned()),
                start: 6,
                end: 12,
            },
            Token {
                kind: TokenKind::Ident("min".to_owned()),
                start: 13,
                end: 16,
            },
            Token {
                kind: TokenKind::EOF,
                start: 16,
                end: 16,
            },
        ];

        assert_eq!(&tokens, expected);
    }

    #[test]
    fn reject_number_without_fractional_digits() {
        let result = tokenize_source("1 + 12.;").unwrap_err();

        assert_eq!(result, SourceTokenizeError::NumberParsing(4));
    }
}
