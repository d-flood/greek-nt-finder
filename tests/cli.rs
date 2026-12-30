use std::{
    io::Write,
    process::{Command, Output, Stdio},
};

const JOHN: &str = "Ἐν ἀρχῇ ἦν ὁ λόγος,\nκαὶ ὁ λόγος ἦν πρὸς τὸν θεόν, καὶ θεὸς ἦν ὁ λόγος.";
const MATTHEW: &str = "Βίβλος γενέσεως Ἰησοῦ χριστοῦ, υἱοῦ Δαυίδ, υἱοῦ Ἀβραάμ.";

fn run(args: &[&str], input: &[u8]) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_greek-nt-finder"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // The process may exit before reading its input.
    let _ = child.stdin.take().unwrap().write_all(input);
    child.wait_with_output().unwrap()
}

#[test]
fn reads_stdin() {
    let input = format!("{JOHN}\n{MATTHEW}");
    for args in [&[][..], &["-"]] {
        let result = run(args, input.as_bytes());
        assert!(result.status.success());
        assert_eq!(result.stdout, b"John 1:1\nMatthew 1:1\n");
    }
}

#[test]
fn reads_file() {
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/data/2JO.csv");
    let result = run(&[file], b"");
    assert!(result.status.success());
    assert_eq!(result.stdout, "2 John 1:1–13\n".as_bytes());
}

#[test]
fn prints_positions() {
    let input = format!("{JOHN}\n{MATTHEW}");
    let john = JOHN.len() - 1;
    let (start, end) = (JOHN.len() + 1, input.len() - 1);
    for args in [
        &["--positions"][..],
        &["--positions", "-"],
        &["-", "--positions"],
    ] {
        let result = run(args, input.as_bytes());
        assert!(result.status.success());
        assert_eq!(
            String::from_utf8(result.stdout).unwrap(),
            format!("John 1:1\t0\t{john}\nMatthew 1:1\t{start}\t{end}\n")
        );
    }
}

#[test]
fn no_match_succeeds_silently() {
    for args in [&[][..], &["--positions"]] {
        let result = run(args, "και ειπεν".as_bytes());
        assert!(result.status.success());
        assert!(result.stdout.is_empty() && result.stderr.is_empty());
    }
}

#[test]
fn reports_input_errors() {
    for (args, input) in [
        (&["absent.txt"][..], &b""[..]),
        (&["--unknown"], b""),
        (&["-", "extra"], b""),
        (&[], b"\xff"),
    ] {
        let result = run(args, input);
        assert_eq!(result.status.code(), Some(2));
        assert!(result.stdout.is_empty() && !result.stderr.is_empty());
    }
}
