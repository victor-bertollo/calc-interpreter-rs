use std::io::{self, Read, Write};
use std::process::ExitCode;

mod ast;
mod consts;
mod eval;
mod grammar;
mod lexer;
mod parser;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            let _ = writeln!(io::stderr().lock(), "{error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let mut source = String::new();
    io::stdin()
        .lock()
        .read_to_string(&mut source)
        .map_err(|error| format!("stdin: {error}"))?;

    let tokens = lexer::tokenize_source(&source).map_err(|error| format!("lexer: {error:?}"))?;
    let program = parser::parse_program(&tokens).map_err(|error| format!("parser: {error:?}"))?;
    let mut evaluator = eval::Evaluator::default();
    let mut output = io::stdout().lock();

    for statement in &program.statements {
        evaluator
            .execute_statement(&program, statement, &mut output)
            .map_err(|error| match error {
                eval::ExecuteError::Evaluation(error) => format!("evaluation: {error:?}"),
                eval::ExecuteError::Output(error) => format!("stdout: {error}"),
            })?;
    }

    output.flush().map_err(|error| format!("stdout: {error}"))
}
