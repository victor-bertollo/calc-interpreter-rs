use std::ops::Range;

use crate::grammar::{PRODUCTIONS, lookup};
use crate::lexer::Token;

#[derive(Debug, PartialEq)]
pub(crate) enum ParseError {
    UnexpectedToken {
        expected: &'static str,
        found: &'static str,
        span: Range<usize>,
    },
    UnexpectedEnd {
        expected: &'static str,
    },
    TrailingToken {
        span: Range<usize>,
    },
}

pub(crate) fn parse_tokens(tokens: &[Token]) -> Result<(), ParseError> {
    let mut tokens = tokens.iter().peekable();
    let mut stack = vec!["$", "<Program>"];

    while let Some(symbol) = stack.pop() {
        let Some(token) = tokens.peek() else {
            return Err(ParseError::UnexpectedEnd { expected: symbol });
        };
        let lookahead = token.terminal_name();

        if symbol == lookahead {
            let _ = tokens.next();
            continue;
        }

        if symbol.starts_with('<')
            && let Some(production) = lookup(symbol, lookahead)
        {
            stack.extend(PRODUCTIONS[production].iter().rev().copied());
            continue;
        }

        return Err(ParseError::UnexpectedToken {
            expected: symbol,
            found: lookahead,
            span: token.span(),
        });
    }

    if let Some(token) = tokens.next() {
        return Err(ParseError::TrailingToken { span: token.span() });
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::lexer::tokenize_source;

    #[test]
    fn correct_program_parsing() {
        for source in ["1 + 2;", "let x = 2; print(min(-x, 4));", ""] {
            let tokens = tokenize_source(source).unwrap();

            assert_eq!(parse_tokens(&tokens), Ok(()));
        }
    }

    #[test]
    fn reject_missing_operand() {
        let tokens = tokenize_source("1 + ;").unwrap();
        let result = parse_tokens(&tokens).unwrap_err();

        assert_eq!(
            result,
            ParseError::UnexpectedToken {
                expected: "<Term>",
                found: "\";\"",
                span: 4..5,
            }
        );
    }

    #[test]
    fn reject_tokens_after_eof() {
        let mut tokens = tokenize_source("1;").unwrap();
        tokens.extend(tokenize_source("2;").unwrap());
        let result = parse_tokens(&tokens).unwrap_err();

        assert_eq!(result, ParseError::TrailingToken { span: 0..1 });
    }
}
