use std::ops::Range;

use crate::ast::{BinaryOp, Expr, ExprId, ExprKind, Identifier, Program, Stmt, UnaryOp};
use crate::grammar::{PRODUCTIONS, lookup};
use crate::lexer::{Token, TokenKind};

const MAX_EXPRESSION_NESTING: usize = 256;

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
    InvalidSyntaxTree {
        symbol: &'static str,
    },
    ExpressionTooDeep {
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

    fn token(&self, node: usize) -> Result<&'a Token, ParseError> {
        self.nodes[node].token.ok_or(ParseError::InvalidSyntaxTree {
            symbol: self.nodes[node].symbol,
        })
    }

    fn identifier(&self, node: usize) -> Result<Identifier, ParseError> {
        let token = self.token(node)?;
        let TokenKind::Ident(name) = token.kind() else {
            return Err(ParseError::InvalidSyntaxTree {
                symbol: self.nodes[node].symbol,
            });
        };

        Ok(Identifier {
            name: name.clone(),
            span: token.span(),
        })
    }

    fn to_ast(&self) -> Result<Program, ParseError> {
        let mut program = Program::default();
        let mut index = 0;

        loop {
            let node = &self.nodes[index];
            match node.children.as_slice() {
                [] => return Ok(program),
                &[statement, _, next] => {
                    let statement = self.lower_statement(statement, &mut program)?;
                    program.statements.push(statement);
                    index = next;
                }
                _ => {
                    return Err(ParseError::InvalidSyntaxTree {
                        symbol: node.symbol,
                    });
                }
            }
        }
    }

    fn lower_statement(&self, index: usize, program: &mut Program) -> Result<Stmt, ParseError> {
        let node = &self.nodes[index];
        match node.children.as_slice() {
            &[expression] => Ok(Stmt::Expr(self.lower_expression(expression, program, 0)?)),
            &[keyword, name, _, value] if self.nodes[keyword].symbol == "\"let\"" => {
                Ok(Stmt::Let {
                    name: self.identifier(name)?,
                    value: self.lower_expression(value, program, 0)?,
                })
            }
            &[keyword, _, expression, _] if self.nodes[keyword].symbol == "\"print\"" => {
                Ok(Stmt::Print(self.lower_expression(expression, program, 0)?))
            }
            _ => Err(ParseError::InvalidSyntaxTree {
                symbol: node.symbol,
            }),
        }
    }

    fn lower_expression(
        &self,
        index: usize,
        program: &mut Program,
        nesting: usize,
    ) -> Result<ExprId, ParseError> {
        if nesting > MAX_EXPRESSION_NESTING {
            let mut first = index;
            while let Some(&child) = self.nodes[first].children.first() {
                first = child;
            }

            return Err(ParseError::ExpressionTooDeep {
                span: self.token(first)?.span(),
            });
        }

        let node = &self.nodes[index];
        match (node.symbol, node.children.as_slice()) {
            ("<Expr>" | "<Term>", &[left, tail]) => {
                let left = self.lower_expression(left, program, nesting)?;
                self.lower_binary_tail(left, tail, program, nesting)
            }
            ("<Unary>", &[primary]) => self.lower_expression(primary, program, nesting),
            ("<Unary>", &[sign, operand]) => {
                let sign = self.token(sign)?;
                let operator = match sign.kind() {
                    TokenKind::Plus => UnaryOp::Plus,
                    TokenKind::Minus => UnaryOp::Minus,
                    _ => {
                        return Err(ParseError::InvalidSyntaxTree {
                            symbol: node.symbol,
                        });
                    }
                };
                let operand = self.lower_expression(operand, program, nesting + 1)?;
                let span = sign.span().start..program.expression(operand).span.end;

                Ok(program.push_expression(Expr {
                    kind: ExprKind::Unary { operator, operand },
                    span,
                }))
            }
            ("<Primary>", &[number]) => {
                let token = self.token(number)?;
                let TokenKind::Number(number) = token.kind() else {
                    return Err(ParseError::InvalidSyntaxTree {
                        symbol: node.symbol,
                    });
                };

                Ok(program.push_expression(Expr {
                    kind: ExprKind::Number(*number),
                    span: token.span(),
                }))
            }
            ("<Primary>", &[name, tail]) => {
                self.lower_call_or_variable(name, tail, program, nesting)
            }
            ("<Primary>", &[open, expression, close]) => {
                let span = self.token(open)?.span().start..self.token(close)?.span().end;
                let expression = self.lower_expression(expression, program, nesting + 1)?;
                program.set_expression_span(expression, span);

                Ok(expression)
            }
            _ => Err(ParseError::InvalidSyntaxTree {
                symbol: node.symbol,
            }),
        }
    }

    fn lower_binary_tail(
        &self,
        mut left: ExprId,
        mut tail: usize,
        program: &mut Program,
        nesting: usize,
    ) -> Result<ExprId, ParseError> {
        loop {
            let node = &self.nodes[tail];
            let (operator, right, next) = match node.children.as_slice() {
                [] => return Ok(left),
                &[operator, right, next] => (operator, right, next),
                _ => {
                    return Err(ParseError::InvalidSyntaxTree {
                        symbol: node.symbol,
                    });
                }
            };
            let operator = match self.token(operator)?.kind() {
                TokenKind::Plus => BinaryOp::Add,
                TokenKind::Minus => BinaryOp::Sub,
                TokenKind::Mul => BinaryOp::Mul,
                TokenKind::Div => BinaryOp::Div,
                _ => {
                    return Err(ParseError::InvalidSyntaxTree {
                        symbol: node.symbol,
                    });
                }
            };
            let right = self.lower_expression(right, program, nesting)?;
            let span = program.expression(left).span.start..program.expression(right).span.end;
            left = program.push_expression(Expr {
                kind: ExprKind::Binary {
                    operator,
                    left,
                    right,
                },
                span,
            });
            tail = next;
        }
    }

    fn lower_call_or_variable(
        &self,
        name: usize,
        tail: usize,
        program: &mut Program,
        nesting: usize,
    ) -> Result<ExprId, ParseError> {
        let name = self.identifier(name)?;
        let node = &self.nodes[tail];
        let expression = match node.children.as_slice() {
            [] => Expr {
                span: name.span.clone(),
                kind: ExprKind::Variable(name),
            },
            &[_, args, close] => Expr {
                span: name.span.start..self.token(close)?.span().end,
                kind: ExprKind::Call {
                    name,
                    arguments: self.lower_arguments(args, program, nesting + 1)?,
                },
            },
            _ => {
                return Err(ParseError::InvalidSyntaxTree {
                    symbol: node.symbol,
                });
            }
        };

        Ok(program.push_expression(expression))
    }

    fn lower_arguments(
        &self,
        index: usize,
        program: &mut Program,
        nesting: usize,
    ) -> Result<Vec<ExprId>, ParseError> {
        let node = &self.nodes[index];
        let (first, mut tail) = match node.children.as_slice() {
            [] => return Ok(Vec::new()),
            &[first, tail] => (first, tail),
            _ => {
                return Err(ParseError::InvalidSyntaxTree {
                    symbol: node.symbol,
                });
            }
        };
        let mut arguments = vec![self.lower_expression(first, program, nesting)?];

        loop {
            let node = &self.nodes[tail];
            match node.children.as_slice() {
                [] => return Ok(arguments),
                &[_, expression, next] => {
                    arguments.push(self.lower_expression(expression, program, nesting)?);
                    tail = next;
                }
                _ => {
                    return Err(ParseError::InvalidSyntaxTree {
                        symbol: node.symbol,
                    });
                }
            }
        }
    }
}

pub(crate) fn parse_program(tokens: &[Token]) -> Result<Program, ParseError> {
    parse_tokens(tokens)?.to_ast()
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

    fn arithmetic_shape(program: &Program, id: ExprId) -> String {
        match &program.expression(id).kind {
            ExprKind::Number(number) => number.to_string(),
            ExprKind::Unary { operator, operand } => {
                format!("({operator:?} {})", arithmetic_shape(program, *operand))
            }
            ExprKind::Binary {
                operator,
                left,
                right,
            } => format!(
                "({} {operator:?} {})",
                arithmetic_shape(program, *left),
                arithmetic_shape(program, *right)
            ),
            kind => panic!("unexpected expression: {kind:?}"),
        }
    }

    #[test]
    fn correct_arithmetic_ast() {
        for (source, expected) in [
            ("2+3*4;", "(2 Add (3 Mul 4))"),
            ("(2+3)*4;", "((2 Add 3) Mul 4)"),
            ("10-3-2;", "((10 Sub 3) Sub 2)"),
            ("8/4/2;", "((8 Div 4) Div 2)"),
            ("--2;", "(Minus (Minus 2))"),
        ] {
            let tokens = tokenize_source(source).unwrap();
            let program = parse_program(&tokens).unwrap();
            let [Stmt::Expr(expression)] = program.statements.as_slice() else {
                panic!("expected one expression statement");
            };

            assert_eq!(arithmetic_shape(&program, *expression), expected);
            assert_eq!(program.expression(*expression).span, 0..source.len() - 1);
        }
    }

    #[test]
    fn correct_statement_and_call_ast() {
        let tokens = tokenize_source("let x = 2; print(min(-x, 4)); x; f();").unwrap();
        let program = parse_program(&tokens).unwrap();
        let [
            Stmt::Let { name, value },
            Stmt::Print(call),
            Stmt::Expr(variable),
            Stmt::Expr(empty_call),
        ] = program.statements.as_slice()
        else {
            panic!("unexpected statements: {:?}", program.statements);
        };

        assert_eq!(name.name, "x");
        assert_eq!(name.span, 4..5);
        assert_eq!(program.expression(*value).kind, ExprKind::Number(2.0));

        let ExprKind::Call { name, arguments } = &program.expression(*call).kind else {
            panic!("expected a call inside print");
        };
        assert_eq!(name.name, "min");
        assert_eq!(name.span, 17..20);
        let [first, second] = arguments.as_slice() else {
            panic!("expected two arguments");
        };
        let ExprKind::Unary { operator, operand } = &program.expression(*first).kind else {
            panic!("expected a unary expression");
        };
        assert_eq!(*operator, UnaryOp::Minus);
        assert!(
            matches!(&program.expression(*operand).kind, ExprKind::Variable(name) if name.name == "x")
        );
        assert_eq!(program.expression(*second).kind, ExprKind::Number(4.0));
        assert!(
            matches!(&program.expression(*variable).kind, ExprKind::Variable(name) if name.name == "x")
        );
        assert!(matches!(
            &program.expression(*empty_call).kind,
            ExprKind::Call { name, arguments } if name.name == "f" && arguments.is_empty()
        ));
    }

    #[test]
    fn reject_deeply_nested_expression() {
        let depth = MAX_EXPRESSION_NESTING + 1;
        let source = format!("{}1{};", "(".repeat(depth), ")".repeat(depth));
        let tokens = tokenize_source(&source).unwrap();

        assert_eq!(
            parse_program(&tokens).unwrap_err(),
            ParseError::ExpressionTooDeep {
                span: depth..depth + 1,
            }
        );
    }

    #[test]
    fn correct_long_expression_ast() {
        let source = format!("{}1;", "1+".repeat(2000));
        let tokens = tokenize_source(&source).unwrap();

        assert!(parse_program(&tokens).is_ok());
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
