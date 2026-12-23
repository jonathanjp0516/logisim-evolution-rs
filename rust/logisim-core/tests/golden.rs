//! Runs every circuit in `tests/golden` and compares the output and the exit
//! status with what the Java version printed. The first line of `NAME.txt`
//! holds the options, the rest is the recorded output.

use std::{fs, path::Path, process::Command};

#[test]
fn same_output_as_java() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden");
    let mut files: Vec<_> = fs::read_dir(&dir).unwrap().map(|e| e.unwrap().path()).collect();
    files.retain(|p| p.extension().is_some_and(|e| e == "circ"));
    files.sort();
    assert!(!files.is_empty());
    let mut failed = vec![];
    for circ in &files {
        let golden = fs::read_to_string(circ.with_extension("txt")).unwrap();
        let (options, expected) = golden.split_once('\n').unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_logisim-core"))
            .current_dir(&dir)
            .args(options.split(' '))
            .arg(circ)
            .output()
            .unwrap();
        let actual = format!("{}exit {}\n", String::from_utf8_lossy(&out.stdout), out.status.code().unwrap_or(-1));
        if actual != expected {
            failed.push(circ.file_name().unwrap().to_owned());
        }
    }
    assert!(failed.is_empty(), "{} of {} differ: {failed:?}", failed.len(), files.len());
}
