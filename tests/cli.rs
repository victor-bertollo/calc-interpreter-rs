use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{self, Command, Output, Stdio};

fn run_with_stdin(arguments: &[&str], source: &[u8]) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_cals-interpreter-rs"))
        .args(arguments)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(source).unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn runs_script_from_file() {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("script with spaces {}", process::id()));
    fs::write(&path, "let x = 9;\nprint(sqrt(x));\n").unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_cals-interpreter-rs"))
        .arg(&path)
        .stdin(Stdio::null())
        .output();
    fs::remove_file(&path).unwrap();
    let output = output.unwrap();

    assert!(output.status.success());
    assert_eq!(output.stdout, b"3\n");
    assert!(output.stderr.is_empty());
}

#[test]
fn runs_script_from_stdin() {
    let output = run_with_stdin(&[], b"2+3; print(6);\n");

    assert!(output.status.success());
    assert_eq!(output.stdout, b"6\n");
    assert!(output.stderr.is_empty());
}

#[test]
fn rejects_incomplete_script_before_printing() {
    let output = run_with_stdin(&[], b"print(1); print(2)\n");
    let errors = String::from_utf8(output.stderr).unwrap();

    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    assert!(errors.contains("parser: UnexpectedToken"));
}

#[test]
fn repl_keeps_variables_after_errors() {
    let output = run_with_stdin(&["--repl"], b"let x = 2;\nx\n1/0;\nx + 1;\nprint(x * 3);\n");
    let errors = String::from_utf8(output.stderr).unwrap();

    assert!(output.status.success());
    assert_eq!(output.stdout, b"3\n6\n");
    assert!(errors.contains("parser: UnexpectedToken"));
    assert!(errors.contains("evaluation: DivisionByZero"));
}
