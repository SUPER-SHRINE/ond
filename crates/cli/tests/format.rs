use std::{
    fs,
    io::Write,
    process::{Command, Stdio},
};

#[test]
fn formats_stream_and_replaces_only_valid_files() {
    let input = b"package main\nfunc main(){unresolved()}";
    let expected = b"package main\nfunc main() {\n    unresolved()\n}\n";
    let mut child = Command::new(env!("CARGO_BIN_EXE_ond"))
        .args(["fmt", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input).unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(output.stdout, expected);
    assert!(output.stderr.is_empty());

    let path = std::env::temp_dir().join(format!("ond-fmt-test-{}.ond", std::process::id()));
    fs::write(&path, input).unwrap();
    let run = || {
        Command::new(env!("CARGO_BIN_EXE_ond"))
            .arg("fmt")
            .arg(&path)
            .output()
            .unwrap()
    };
    let formatted = run();
    let text = fs::read(&path).unwrap();
    let timestamp = fs::metadata(&path).unwrap().modified().unwrap();
    let unchanged = run();
    let unchanged_timestamp = fs::metadata(&path).unwrap().modified().unwrap();
    let invalid = b"package main\nfunc main(";
    fs::write(&path, invalid).unwrap();
    let failed = run();
    let after_failure = fs::read(&path).unwrap();
    fs::remove_file(path).unwrap();

    assert!(formatted.status.success(), "{formatted:?}");
    assert!(formatted.stdout.is_empty());
    assert_eq!(text, expected);
    assert!(unchanged.status.success(), "{unchanged:?}");
    assert_eq!(timestamp, unchanged_timestamp);
    assert_eq!(failed.status.code(), Some(1));
    assert!(failed.stdout.is_empty());
    assert!(String::from_utf8_lossy(&failed.stderr).contains(":2:"));
    assert_eq!(after_failure, invalid);
}
