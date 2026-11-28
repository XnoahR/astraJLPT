//! Runs the JavaScript tests in `js-tests/` (translation engine and reader
//! coverage) as part of `cargo test`. Skipped with a notice when Node.js is
//! not installed.

use std::path::Path;
use std::process::Command;

#[test]
fn javascript_tests() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("js-tests");
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.to_string_lossy().ends_with(".test.cjs"))
        .collect();
    files.sort();

    let output = match Command::new("node").arg("--test").args(&files).output() {
        Ok(o) => o,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            eprintln!("skipping JavaScript tests: node is not installed");
            return;
        }
        Err(e) => panic!("running node: {e}"),
    };
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "node --test failed:\n{stdout}\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
}
