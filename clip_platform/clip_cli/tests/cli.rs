//! Runs the real binary against a database in a temporary directory.

use std::{
    io::Write,
    path::Path,
    process::{Command, Output, Stdio},
};

fn patina(db: &Path, password: &str, args: &[&str]) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_patina"))
        .env("PATINA_DB", db)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    writeln!(stdin, "{password}").unwrap();
    drop(stdin);
    child.wait_with_output().unwrap()
}

#[test]
fn values_survive_between_runs() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("test.db");
    for args in [
        &["init"][..],
        &["mkdir", "job/client 1"],
        &["add", "a@b.c", "-f", "job/client 1", "-l", "e-mail"],
        &["add", "123", "-f", "job/client 1"],
    ] {
        let output = patina(&db, "secret", args);
        assert!(output.status.success(), "{args:?}: {output:?}");
    }

    let output = patina(&db, "secret", &["ls", "job/client 1"]);
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "  1  e-mail\n  2  123\n"
    );
}

#[test]
fn wrong_password_error_names_operation_file_and_cause() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("test.db");
    assert!(patina(&db, "secret", &["init"]).status.success());

    let output = patina(&db, "wrong", &["ls"]);
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("cannot unlock database at"), "{stderr}");
    assert!(stderr.contains(db.to_str().unwrap()), "{stderr}");
    assert!(stderr.contains("caused by: "), "{stderr}");
}
