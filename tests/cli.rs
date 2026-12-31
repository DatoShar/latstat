use std::io::Write;
use std::process::{Command, Output, Stdio};

fn run(args: &[&str], input: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_latstat"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn valid_json_and_correct_threshold_exit() {
    let result = run(&["--json", "--p95-max", "50"], "10\n20\n50\n");
    assert_eq!(result.status.code(), Some(0));
    let out = String::from_utf8(result.stdout).unwrap();
    assert_eq!(out.trim(),
        r#"{"unit":"ms","count":3,"min":10,"max":50,"mean":26.667,"p50":20,"p90":50,"p95":50,"p99":50}"#);
    let result = run(&["--p95-max", "49"], "10\n20\n50\n");
    assert_eq!(result.status.code(), Some(1));
    assert!(String::from_utf8(result.stderr).unwrap().contains("exceeds limit"));
}

#[test]
fn invalid_input_exit_two() {
    let result = run(&[], "12\nnot a number\n");
    assert_eq!(result.status.code(), Some(2));
    assert!(result.stdout.is_empty());
    assert!(String::from_utf8(result.stderr).unwrap().contains("line 2"));
}

#[test]
fn reads_example_file() {
    let result = run(&["--json", "examples/latency.txt"], "");
    assert_eq!(result.status.code(), Some(0));
    let out = String::from_utf8(result.stdout).unwrap();
    assert!(out.contains("\"count\":20"));
}

#[test]
fn bad_options_fail() {
    for args in [
        vec!["--wat"],
        vec!["--p95-max"],
        vec!["--p95-max", "-1"],
        vec!["first", "second"],
    ] {
        let result = run(&args, "");
        assert_eq!(result.status.code(), Some(2));
    }
}
