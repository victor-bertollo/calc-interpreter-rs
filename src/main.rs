use std::env;
use std::fmt;
use std::fs;
use std::io::{self, BufRead, IsTerminal, Read, Write};
use std::path::PathBuf;
use std::process::ExitCode;

mod ast;
mod consts;
mod eval;
mod grammar;
mod lexer;
mod parser;

enum OutputMode {
    Script,
    Repl,
}

enum RunError {
    Lex(lexer::SourceTokenizeError),
    Parse(parser::ParseError),
    Evaluation(eval::EvalError),
    Output(io::Error),
}

impl fmt::Display for RunError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Lex(error) => write!(formatter, "lexer: {error:?}"),
            Self::Parse(error) => write!(formatter, "parser: {error:?}"),
            Self::Evaluation(error) => write!(formatter, "evaluation: {error:?}"),
            Self::Output(error) => write!(formatter, "stdout: {error}"),
        }
    }
}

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
    let mut arguments = env::args_os().skip(1);
    let argument = arguments.next();
    if arguments.next().is_some() {
        return Err("expected one script path or --repl".to_owned());
    }

    let stdin = io::stdin();
    let interactive = stdin.is_terminal();
    let mut output = io::stdout().lock();

    let repl = match &argument {
        Some(argument) => argument == "--repl",
        None => interactive,
    };
    if repl {
        return run_repl(
            &mut stdin.lock(),
            &mut output,
            &mut io::stderr().lock(),
            interactive,
        );
    }

    let source = match argument {
        Some(argument) => {
            let path = PathBuf::from(argument);
            fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?
        }
        None => {
            let mut source = String::new();
            stdin
                .lock()
                .read_to_string(&mut source)
                .map_err(|error| format!("stdin: {error}"))?;
            source
        }
    };

    execute_source(
        &source,
        &mut eval::Evaluator::default(),
        &mut output,
        OutputMode::Script,
    )
    .map_err(|error| error.to_string())?;
    output.flush().map_err(|error| format!("stdout: {error}"))
}

fn execute_source(
    source: &str,
    evaluator: &mut eval::Evaluator,
    output: &mut impl Write,
    mode: OutputMode,
) -> Result<(), RunError> {
    let tokens = lexer::tokenize_source(source).map_err(RunError::Lex)?;
    let program = parser::parse_program(&tokens).map_err(RunError::Parse)?;

    for statement in &program.statements {
        let value = evaluator
            .execute_statement(&program, statement, output)
            .map_err(|error| match error {
                eval::ExecuteError::Evaluation(error) => RunError::Evaluation(error),
                eval::ExecuteError::Output(error) => RunError::Output(error),
            })?;

        if matches!(mode, OutputMode::Repl)
            && let Some(value) = value
        {
            writeln!(output, "{}", value.as_f64()).map_err(RunError::Output)?;
        }
    }

    Ok(())
}

fn run_repl(
    input: &mut impl BufRead,
    output: &mut impl Write,
    errors: &mut impl Write,
    show_prompt: bool,
) -> Result<(), String> {
    let mut evaluator = eval::Evaluator::default();
    let mut source = String::new();

    loop {
        if show_prompt {
            write!(errors, "> ").map_err(|error| format!("stderr: {error}"))?;
            errors.flush().map_err(|error| format!("stderr: {error}"))?;
        }

        source.clear();
        let read = input
            .read_line(&mut source)
            .map_err(|error| format!("stdin: {error}"))?;
        if read == 0 {
            return Ok(());
        }

        if let Err(error) = execute_source(&source, &mut evaluator, output, OutputMode::Repl) {
            if matches!(error, RunError::Output(_)) {
                return Err(error.to_string());
            }
            writeln!(errors, "{error}").map_err(|error| format!("stderr: {error}"))?;
        }

        output.flush().map_err(|error| format!("stdout: {error}"))?;
    }
}
