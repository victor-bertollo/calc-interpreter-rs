use std::ops::Range;

use crate::ast::{BinaryOp, ExprId, ExprKind, Program, UnaryOp};

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Value(f64);

impl Value {
    fn new(number: f64, span: &Range<usize>) -> Result<Self, EvalError> {
        if !number.is_finite() {
            return Err(EvalError::NonFiniteValue { span: span.clone() });
        }

        Ok(Self(number))
    }

    pub(crate) fn as_f64(self) -> f64 {
        self.0
    }
}

#[derive(Debug, PartialEq)]
pub(crate) enum EvalError {
    DivisionByZero { span: Range<usize> },
    NonFiniteValue { span: Range<usize> },
    UnsupportedExpression { span: Range<usize> },
    InvalidExpression,
}

enum EvalTask<'a> {
    Evaluate(ExprId),
    ApplyUnary(&'a UnaryOp, &'a Range<usize>),
    ApplyBinary(&'a BinaryOp, &'a Range<usize>),
}

pub(crate) fn evaluate_expression(
    program: &Program,
    expression: ExprId,
) -> Result<Value, EvalError> {
    let mut tasks = vec![EvalTask::Evaluate(expression)];
    let mut values: Vec<Value> = Vec::new();

    while let Some(task) = tasks.pop() {
        match task {
            EvalTask::Evaluate(id) => {
                let expression = program.expression(id);

                match &expression.kind {
                    ExprKind::Number(number) => values.push(Value::new(*number, &expression.span)?),
                    ExprKind::Unary { operator, operand } => {
                        tasks.push(EvalTask::ApplyUnary(operator, &expression.span));
                        tasks.push(EvalTask::Evaluate(*operand));
                    }
                    ExprKind::Binary {
                        operator,
                        left,
                        right,
                    } => {
                        tasks.push(EvalTask::ApplyBinary(operator, &expression.span));
                        tasks.push(EvalTask::Evaluate(*right));
                        tasks.push(EvalTask::Evaluate(*left));
                    }
                    ExprKind::Variable(_) | ExprKind::Call { .. } => {
                        return Err(EvalError::UnsupportedExpression {
                            span: expression.span.clone(),
                        });
                    }
                }
            }
            EvalTask::ApplyUnary(operator, span) => {
                let operand = values.pop().ok_or(EvalError::InvalidExpression)?.as_f64();
                let result = match operator {
                    UnaryOp::Plus => operand,
                    UnaryOp::Minus => -operand,
                };

                values.push(Value::new(result, span)?);
            }
            EvalTask::ApplyBinary(operator, span) => {
                let right = values.pop().ok_or(EvalError::InvalidExpression)?.as_f64();
                let left = values.pop().ok_or(EvalError::InvalidExpression)?.as_f64();
                let result = match operator {
                    BinaryOp::Add => left + right,
                    BinaryOp::Sub => left - right,
                    BinaryOp::Mul => left * right,
                    BinaryOp::Div if right == 0.0 => {
                        return Err(EvalError::DivisionByZero { span: span.clone() });
                    }
                    BinaryOp::Div => left / right,
                };

                values.push(Value::new(result, span)?);
            }
        }
    }

    values.pop().ok_or(EvalError::InvalidExpression)
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::ast::Stmt;
    use crate::lexer::tokenize_source;
    use crate::parser::parse_program;

    fn evaluate_source(source: &str) -> Result<Value, EvalError> {
        let tokens = tokenize_source(source).unwrap();
        let program = parse_program(&tokens).unwrap();
        let [Stmt::Expr(expression)] = program.statements.as_slice() else {
            panic!("expected one expression statement");
        };

        evaluate_expression(&program, *expression)
    }

    #[test]
    fn correct_arithmetic_evaluation() {
        for (source, expected) in [
            ("2+3*4;", 14.0),
            ("(2+3)*4;", 20.0),
            ("10-3-2;", 5.0),
            ("8/4/2;", 1.0),
            ("--2;", 2.0),
            ("2 * -1.5;", -3.0),
            ("+1 / 2;", 0.5),
        ] {
            let result = evaluate_source(source).unwrap();

            assert_eq!(result.as_f64(), expected, "{source}");
        }
    }

    #[test]
    fn reject_division_by_zero() {
        for (source, span) in [("1/0;", 0..3), ("1/-0;", 0..4), ("1 + 2/0;", 4..7)] {
            let result = evaluate_source(source).unwrap_err();

            assert_eq!(result, EvalError::DivisionByZero { span });
        }
    }

    #[test]
    fn reject_nonfinite_result() {
        let source = format!("{}*2;", "9".repeat(308));
        let result = evaluate_source(&source).unwrap_err();

        assert_eq!(
            result,
            EvalError::NonFiniteValue {
                span: 0..source.len() - 1,
            }
        );
    }

    #[test]
    fn correct_long_arithmetic_evaluation() {
        let source = format!("{}1;", "1+".repeat(2000));
        let result = evaluate_source(&source).unwrap();

        assert_eq!(result.as_f64(), 2001.0);
    }
}
