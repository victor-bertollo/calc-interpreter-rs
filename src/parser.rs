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

#[derive(Debug)]
pub(crate) struct SyntaxTree<'a> {
    nodes: Vec<SyntaxNode<'a>>,
}

#[derive(Debug)]
struct SyntaxNode<'a> {
    symbol: &'static str,
    token: Option<&'a Token>,
    children: Vec<usize>,
}

impl<'a> SyntaxTree<'a> {
    fn push_node(
        &mut self,
        symbol: &'static str,
        token: Option<&'a Token>,
        parent: Option<usize>,
    ) -> usize {
        let index = self.nodes.len();
        self.nodes.push(SyntaxNode {
            symbol,
            token,
            children: Vec::new(),
        });

        if let Some(parent) = parent {
            self.nodes[parent].children.push(index);
        }

        index
    }
}

pub(crate) fn parse_tokens(tokens: &[Token]) -> Result<SyntaxTree<'_>, ParseError> {
    let mut tree = SyntaxTree { nodes: Vec::new() };
    let mut tokens = tokens.iter().peekable();
    let mut stack = vec![("$", None), ("<Program>", None)];

    while let Some((symbol, parent)) = stack.pop() {
        let Some(token) = tokens.peek().copied() else {
            return Err(ParseError::UnexpectedEnd { expected: symbol });
        };
        let lookahead = token.terminal_name();

        if symbol == lookahead {
            if parent.is_some() {
                tree.push_node(symbol, Some(token), parent);
            }

            let _ = tokens.next();
            continue;
        }

        if symbol.starts_with('<')
            && let Some(production) = lookup(symbol, lookahead)
        {
            let node = tree.push_node(symbol, None, parent);
            stack.extend(
                PRODUCTIONS[production]
                    .iter()
                    .rev()
                    .map(|&child| (child, Some(node))),
            );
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

    Ok(tree)
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::lexer::tokenize_source;

    #[test]
    fn correct_program_parsing() {
        for source in ["1 + 2;", "let x = 2; print(min(-x, 4));", ""] {
            let tokens = tokenize_source(source).unwrap();

            assert!(parse_tokens(&tokens).is_ok(), "{source}");
        }
    }

    #[test]
    fn correct_syntax_tree() {
        let tokens = tokenize_source("1 + 2;").unwrap();
        let tree = parse_tokens(&tokens).unwrap();
        let root = &tree.nodes[0];
        let children: Vec<_> = root
            .children
            .iter()
            .map(|&index| &tree.nodes[index])
            .collect();
        let symbols: Vec<_> = children.iter().map(|node| node.symbol).collect();

        assert_eq!(root.symbol, "<Program>");
        assert_eq!(symbols, ["<Stmt>", "\";\"", "<Program>"]);
        assert!(children[2].children.is_empty());

        let leaves: Vec<_> = tree.nodes.iter().filter_map(|node| node.token).collect();

        assert_eq!(leaves, [&tokens[0], &tokens[1], &tokens[2], &tokens[3]]);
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
