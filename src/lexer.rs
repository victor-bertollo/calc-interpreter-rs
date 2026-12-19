#[derive(Debug, PartialEq)]
pub enum TokenKind {
    Number(f64),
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

#[derive(Debug, PartialEq)]
pub enum ErrSourceTokenize {
    CharParsing,
    NumberParsing(usize),
    NonFiniteNumber(usize),
    UnrecognizedChar(usize),
}

pub fn tokenize_source(source: &str) -> Result<Vec<Token>, ErrSourceTokenize> {
    let mut tokens: Vec<Token> = Vec::new();
    let mut chars = source.char_indices().peekable();

    while let Some((start, ch)) = chars.next() {
        if ch.is_ascii_digit() {
            let mut dot = false;
            let mut last_ch = '\0';

            while matches!(chars.peek(), Some((_, next)) if next.is_ascii_digit() || *next == '.') {
                let Some((_, next_ch)) = chars.next() else {
                    return Err(ErrSourceTokenize::CharParsing);
                };

                if next_ch == '.' {
                    if dot {
                        return Err(ErrSourceTokenize::NumberParsing(start));
                    }

                    dot = true;
                }

                last_ch = next_ch;
            }

            if last_ch == '.' {
                return Err(ErrSourceTokenize::NumberParsing(start));
            }

            let end = chars.peek().map_or(source.len(), |&(index, _)| index);
            let text = &source[start..end];

            let number = text
                .parse::<f64>()
                .map_err(|_| ErrSourceTokenize::NumberParsing(start))?;

            if !number.is_finite() {
                return Err(ErrSourceTokenize::NonFiniteNumber(start));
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
            _ => return Err(ErrSourceTokenize::UnrecognizedChar(start)),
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

        assert_eq!(result, ErrSourceTokenize::NonFiniteNumber(0));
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
}
