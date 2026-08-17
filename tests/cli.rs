use std::env;
use std::ffi::OsStr;
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_FILE_ID: AtomicU64 = AtomicU64::new(0);

struct TempCsv {
    path: PathBuf,
}

impl TempCsv {
    fn new(contents: &str) -> Self {
        let id = NEXT_FILE_ID.fetch_add(1, Ordering::Relaxed);
        let path = env::temp_dir().join(format!("payments-cli-{}-{id}.csv", std::process::id()));
        fs::write(&path, contents).expect("temporary CSV should be writable");
        Self { path }
    }
}

impl Drop for TempCsv {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

fn run_cli<S: AsRef<OsStr>>(arguments: &[S]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_krk_the"))
        .args(arguments)
        .output()
        .expect("payment engine should start")
}

#[test]
fn reads_the_only_argument_and_writes_accounts_to_stdout() {
    let input = TempCsv::new(
        "type,client,tx,amount\n\
         deposit,1,1,0.3\n\
         withdrawal,1,2,0.1\n\
         withdrawal,1,3,0.2\n",
    );
    let output = run_cli(&[input.path.as_path()]);

    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "client,available,held,total,locked\n\
         1,0.0000,0.0000,0.0000,false\n"
    );
    assert!(output.stderr.is_empty());
}

#[test]
fn requires_exactly_one_cli_argument() {
    for arguments in [&[][..], &["first.csv", "second.csv"][..]] {
        let output = run_cli(arguments);
        let stderr = String::from_utf8(output.stderr).unwrap();

        assert_eq!(output.status.code(), Some(1));
        assert!(output.stdout.is_empty());
        assert!(stderr.contains("usage:"));
        assert!(stderr.contains("<transactions.csv>"));
    }
}

#[test]
fn reports_a_missing_input_file_without_writing_csv() {
    let missing = env::temp_dir().join(format!(
        "payments-missing-{}-{}.csv",
        std::process::id(),
        NEXT_FILE_ID.fetch_add(1, Ordering::Relaxed)
    ));
    let output = run_cli(&[missing.as_path()]);

    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    assert!(!output.stderr.is_empty());
}
