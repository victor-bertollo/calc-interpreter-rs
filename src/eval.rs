use std::collections::HashMap;
use std::io::{self, Write};
use std::ops::Range;

use crate::ast::{BinaryOp, ExprId, ExprKind, Program, Stmt, UnaryOp};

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
    DivisionByZero {
        span: Range<usize>,
    },
    NonFiniteValue {
        span: Range<usize>,
    },
    NegativeSquareRoot {
        span: Range<usize>,
    },
    UnknownFunction {
        name: String,
        span: Range<usize>,
    },
    WrongArity {
        name: String,
        expected: usize,
        actual: usize,
        span: Range<usize>,
    },
    UndefinedVariable {
        name: String,
        span: Range<usize>,
    },
    DuplicateVariable {
        name: String,
        span: Range<usize>,
    },
    ReservedName {
        name: String,
        span: Range<usize>,
    },
    InvalidExpression,
}

enum BuiltinFn {
    Abs,
    Sqrt,
    Min,
    Max,
}

impl BuiltinFn {
    fn from_name(name: &str) -> Option<Self> {
        match name {
            "abs" => Some(Self::Abs),
            "sqrt" => Some(Self::Sqrt),
            "min" => Some(Self::Min),
            "max" => Some(Self::Max),
            _ => None,
        }
    }

    fn arity(&self) -> usize {
        match self {
            Self::Abs | Self::Sqrt => 1,
            Self::Min | Self::Max => 2,
        }
    }

    fn evaluate(&self, arguments: &[Value], span: &Range<usize>) -> Result<Value, EvalError> {
        let result = match (self, arguments) {
            (Self::Abs, [number]) => number.as_f64().abs(),
            (Self::Sqrt, [number]) if number.as_f64() < 0.0 => {
                return Err(EvalError::NegativeSquareRoot { span: span.clone() });
            }
            (Self::Sqrt, [number]) => number.as_f64().sqrt(),
            (Self::Min, [left, right]) => left.as_f64().min(right.as_f64()),
            (Self::Max, [left, right]) => left.as_f64().max(right.as_f64()),
            _ => return Err(EvalError::InvalidExpression),
        };

        Value::new(result, span)
    }
}

enum EvalTask<'a> {
    Evaluate(ExprId),
    ApplyUnary(&'a UnaryOp, &'a Range<usize>),
    ApplyBinary(&'a BinaryOp, &'a Range<usize>),
    Call(BuiltinFn, &'a Range<usize>),
}

#[derive(Debug)]
pub(crate) enum ExecuteError {
    Evaluation(EvalError),
    Output(io::Error),
}

impl From<EvalError> for ExecuteError {
    fn from(error: EvalError) -> Self {
        Self::Evaluation(error)
    }
}

#[derive(Default)]
pub(crate) struct Evaluator {
    variables: HashMap<String, Value>,
}

impl Evaluator {
    pub(crate) fn execute_statement(
        &mut self,
        program: &Program,
        statement: &Stmt,
        output: &mut impl Write,
    ) -> Result<Option<Value>, ExecuteError> {
        match statement {
            Stmt::Let { name, value } => {
                if BuiltinFn::from_name(&name.name).is_some() {
                    return Err(EvalError::ReservedName {
                        name: name.name.clone(),
                        span: name.span.clone(),
                    }
                    .into());
                }

                if self.variables.contains_key(&name.name) {
                    return Err(EvalError::DuplicateVariable {
                        name: name.name.clone(),
                        span: name.span.clone(),
                    }
                    .into());
                }

                let value = evaluate_expression(program, *value, &self.variables)?;
                self.variables.insert(name.name.clone(), value);

                Ok(None)
            }
            Stmt::Print(value) => {
                let value = evaluate_expression(program, *value, &self.variables)?;
                writeln!(output, "{}", value.as_f64()).map_err(ExecuteError::Output)?;

                Ok(None)
            }
            Stmt::Expr(value) => Ok(Some(evaluate_expression(program, *value, &self.variables)?)),
        }
    }
}

fn evaluate_expression(
    program: &Program,
    expression: ExprId,
    variables: &HashMap<String, Value>,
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
                    ExprKind::Call { name, arguments } => {
                        let Some(function) = BuiltinFn::from_name(&name.name) else {
                            return Err(EvalError::UnknownFunction {
                                name: name.name.clone(),
                                span: name.span.clone(),
                            });
                        };
                        let expected = function.arity();
                        let actual = arguments.len();
                        if actual != expected {
                            return Err(EvalError::WrongArity {
                                name: name.name.clone(),
                                expected,
                                actual,
                                span: name.span.clone(),
                            });
                        }

                        tasks.push(EvalTask::Call(function, &expression.span));
                        tasks.extend(arguments.iter().rev().copied().map(EvalTask::Evaluate));
                    }
                    ExprKind::Variable(name) => {
                        let value = variables.get(&name.name).copied().ok_or_else(|| {
                            EvalError::UndefinedVariable {
                                name: name.name.clone(),
                                span: name.span.clone(),
                            }
                        })?;
                        values.push(value);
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
            EvalTask::Call(function, span) => {
                let start = values
                    .len()
                    .checked_sub(function.arity())
                    .ok_or(EvalError::InvalidExpression)?;
                let result = function.evaluate(&values[start..], span)?;

                values.truncate(start);
                values.push(result);
            }
        }
    }

    values.pop().ok_or(EvalError::InvalidExpression)
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::lexer::tokenize_source;
    use crate::parser::parse_program;

    fn execute_source(evaluator: &mut Evaluator, source: &str) -> Result<Option<Value>, EvalError> {
        let tokens = tokenize_source(source).unwrap();
        let program = parse_program(&tokens).unwrap();
        let [statement] = program.statements.as_slice() else {
            panic!("expected one statement");
        };

        match evaluator.execute_statement(&program, statement, &mut Vec::new()) {
            Ok(value) => Ok(value),
            Err(ExecuteError::Evaluation(error)) => Err(error),
            Err(ExecuteError::Output(error)) => panic!("unexpected output error: {error}"),
        }
    }

    fn evaluate_source(source: &str) -> Result<Value, EvalError> {
        Ok(execute_source(&mut Evaluator::default(), source)?
            .expect("expected an expression result"))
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

    #[test]
    fn correct_builtin_function_evaluation() {
        for (source, expected) in [
            ("abs(-4);", 4.0),
            ("sqrt(9);", 3.0),
            ("min(4, -2);", -2.0),
            ("2 + max(abs(-8), sqrt(9));", 10.0),
        ] {
            let result = evaluate_source(source).unwrap();

            assert_eq!(result.as_f64(), expected, "{source}");
        }
    }

    #[test]
    fn reject_invalid_builtin_calls() {
        assert_eq!(
            evaluate_source("sqrt(-1);").unwrap_err(),
            EvalError::NegativeSquareRoot { span: 0..8 }
        );
        assert_eq!(
            evaluate_source("f();").unwrap_err(),
            EvalError::UnknownFunction {
                name: "f".to_owned(),
                span: 0..1,
            }
        );
        assert_eq!(
            evaluate_source("min(1/0);").unwrap_err(),
            EvalError::WrongArity {
                name: "min".to_owned(),
                expected: 2,
                actual: 1,
                span: 0..3,
            }
        );
    }

    #[test]
    fn evaluate_arguments_left_to_right() {
        let result = evaluate_source("max(1/0, sqrt(-1));").unwrap_err();

        assert_eq!(result, EvalError::DivisionByZero { span: 4..7 });
    }

    #[test]
    fn correct_variable_and_print_execution() {
        let tokens = tokenize_source("let x = 2; let y = x * 3; print(max(y, 4));").unwrap();
        let program = parse_program(&tokens).unwrap();
        let mut evaluator = Evaluator::default();
        let mut output = Vec::new();
        let results = program
            .statements
            .iter()
            .map(|statement| evaluator.execute_statement(&program, statement, &mut output))
            .collect::<Result<Vec<_>, _>>()
            .unwrap();

        assert_eq!(results, [None, None, None]);
        assert_eq!(output, b"6\n");
        assert_eq!(
            execute_source(&mut evaluator, "y;").unwrap(),
            Some(Value(6.0))
        );
    }

    #[test]
    fn reject_invalid_variable_names() {
        let mut evaluator = Evaluator::default();
        execute_source(&mut evaluator, "let x = 2;").unwrap();

        assert_eq!(
            execute_source(&mut evaluator, "let x = 3;").unwrap_err(),
            EvalError::DuplicateVariable {
                name: "x".to_owned(),
                span: 4..5,
            }
        );
        assert_eq!(
            execute_source(&mut evaluator, "let min = 1;").unwrap_err(),
            EvalError::ReservedName {
                name: "min".to_owned(),
                span: 4..7,
            }
        );
        assert_eq!(
            execute_source(&mut evaluator, "x;").unwrap(),
            Some(Value(2.0))
        );
    }

    #[test]
    fn failed_initializer_does_not_declare_variable() {
        let mut evaluator = Evaluator::default();

        assert_eq!(
            execute_source(&mut evaluator, "let x = x;").unwrap_err(),
            EvalError::UndefinedVariable {
                name: "x".to_owned(),
                span: 8..9,
            }
        );
        assert_eq!(
            execute_source(&mut evaluator, "let x = 1/0;").unwrap_err(),
            EvalError::DivisionByZero { span: 8..11 }
        );
        assert_eq!(execute_source(&mut evaluator, "let x = 4;").unwrap(), None);
    }

    #[test]
    fn report_failed_print() {
        struct BrokenOutput;

        impl Write for BrokenOutput {
            fn write(&mut self, _: &[u8]) -> io::Result<usize> {
                Err(io::ErrorKind::BrokenPipe.into())
            }

            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }

        let tokens = tokenize_source("print(5);").unwrap();
        let program = parse_program(&tokens).unwrap();
        let error = Evaluator::default()
            .execute_statement(&program, &program.statements[0], &mut BrokenOutput)
            .unwrap_err();

        assert!(
            matches!(error, ExecuteError::Output(error) if error.kind() == io::ErrorKind::BrokenPipe)
        );
    }
}
