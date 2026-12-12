//! Run the production command with process-boundary mocks for every external tool.
#![allow(unexpected_cfgs)]
#[cfg(not(verus_keep_ghost))]
use verus_builtin_macros::verus;
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;
verus! {
pub fn was_final_failure(program: bool, command: bool) -> (result: bool)
    ensures result == (program || command),
{ program || command }
}
#[cfg(not(verus_keep_ghost))]
fn main() -> std::process::ExitCode {
    cases::run()
}
#[cfg(not(verus_keep_ghost))]
mod cases {
    use std::{
        env, fs,
        io::Write,
        os::unix::fs::symlink,
        path::{Path, PathBuf},
        process::{Command, ExitCode},
    };

    fn name(path: &Path) -> &str {
        path.file_name().unwrap().to_str().unwrap()
    }

    fn fixture(program: &str, args: &[String]) -> u8 {
        let record = env::var_os("CHECK_TEST_LOG").unwrap();
        let row = serde_json::json!([
            program,
            args,
            env::var("CARGO_NET_OFFLINE").ok(),
            env::var("RUSTUP_TOOLCHAIN").ok()
        ]);
        writeln!(
            fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(record)
                .unwrap(),
            "{row}"
        )
        .unwrap();
        let fail = env::var("CHECK_TEST_FAIL").unwrap_or_default();
        if fail == program || (!args.is_empty() && fail == args[0]) {
            eprintln!("fixture rejected {fail}");
            return 37;
        }
        match program {
            "mkdir" => fs::create_dir(&args[0]).unwrap(),
            "cp" => {
                let dir = Path::new(args.last().unwrap());
                for src in &args[..args.len() - 1] {
                    if let Err(e) = fs::copy(src, dir.join(name(Path::new(src)))) {
                        eprintln!("cp: {src}: {}", e.kind());
                        return 1;
                    }
                }
            }
            "cargo" if args[0] == "metadata" => println!("{{\"packages\":[]}}"),
            "cargo" if args[0] == "build" || args[0] == "test" => {
                let dir = PathBuf::from(env::var_os("CARGO_TARGET_DIR").unwrap()).join("debug");
                fs::create_dir_all(&dir).unwrap();
                if !dir.join("chrono-pr").exists() {
                    symlink(env::current_exe().unwrap(), dir.join("chrono-pr")).unwrap();
                }
                println!("build/test report");
            }
            "python3" if args.iter().any(|s| s == "--mock-gh") => {
                fs::write(
                    "calls.jsonl",
                    b"{\"args\": [\"unrecorded\"], \"stdin\": \"\"}\n",
                )
                .unwrap();
                eprintln!("AssertionError: ('unexpected request', ['unrecorded'])");
                return 1;
            }
            "tail" => print!(
                "{}",
                fs::read_to_string(&args[2])
                    .unwrap()
                    .lines()
                    .last()
                    .unwrap()
            ),
            "cat" => print!("{}", fs::read_to_string(&args[0]).unwrap()),
            "chrono-host-bootstrap" if args[0] == "select-native-cargo-library" => {
                print!("selected library\n\n")
            }
            _ => {}
        }
        0
    }

    fn invoke(root: &Path, args: &[&str], fail: &str) -> (u8, String, Vec<serde_json::Value>) {
        let bin = root.join("bin");
        let scratch = root.join("scratch");
        if scratch.exists() {
            fs::remove_dir_all(&scratch).unwrap()
        }
        fs::create_dir(&scratch).unwrap();
        let log = root.join("calls");
        fs::write(&log, "").unwrap();
        let result = Command::new(env::current_exe().unwrap())
            .arg("--invoke-check")
            .args(args)
            .current_dir(root)
            .env("PWD", root)
            .env("PATH", &bin)
            .env("CHRONO_NATIVE_SCRATCH", scratch)
            .env("CHECK_TEST_FAIL", fail)
            .env("CHECK_TEST_LOG", &log)
            .env_remove("CARGO_NET_OFFLINE")
            .output()
            .unwrap();
        let rows = fs::read_to_string(log)
            .unwrap()
            .lines()
            .map(|s| serde_json::from_str(s).unwrap())
            .collect();
        (
            result.status.code().unwrap() as u8,
            String::from_utf8(result.stderr).unwrap(),
            rows,
        )
    }

    fn expect(root: &Path) {
        use serde_json::{Value, json};
        let public = ["public", "./check.sh", "5"];
        let native = ["native", ".chrono-harness/native-check.sh", "5", "--native"];
        let linux = [
            "native",
            ".chrono-harness/native-check.sh",
            "5",
            "--linux-process-group",
        ];
        let mut a = public.to_vec();
        a.push("--bad");
        assert_eq!(invoke(root, &a, "").0, 2);
        let mut a = public.to_vec();
        a.push("--linux-process-group");
        let (code, _, calls) = invoke(root, &a, "");
        assert_eq!(code, 0);
        assert_eq!(
            calls[0][1],
            json!([
                "native-scratch",
                "run",
                "/bin/bash",
                ".chrono-harness/native-check.sh",
                "--linux-process-group"
            ])
        );
        let (code, stderr, calls) = invoke(root, &native, "");
        assert_eq!(code, 0, "{stderr}");
        let selector = calls
            .iter()
            .position(|v| v[1][0] == "select-native-cargo-library")
            .unwrap();
        assert_eq!(calls[selector + 1][1][0], "check-compiler-sources");
        assert_eq!(calls[selector + 1][1][2], "selected library");
        assert!(calls.iter().all(|row| row[3].is_null()));
        assert!(calls[0][2].is_null());
        assert_eq!(calls[2][2], "true");
        let (code, _, calls) = invoke(root, &linux, "");
        assert_eq!(code, 0);
        assert_eq!(calls[0][1][0], "test");
        assert_eq!(
            calls[0][1].as_array().unwrap().last(),
            Some(&json!("quiet_descendant"))
        );
        assert!(calls.iter().all(|r| r[2] == Value::Null));
        for (fail, expected) in [
            ("metadata", 37),
            ("jq", 1),
            ("fmt", 37),
            ("build", 37),
            ("verify-contribution-queue", 37),
            ("mkdir", 37),
            ("cp", 37),
            ("test", 37),
            ("select-native-cargo-library", 1),
            ("check-compiler-sources", 1),
        ] {
            let (code, stderr, rows) = invoke(root, &native, fail);
            assert_eq!(code, expected, "{fail}: {stderr}");
            let last = rows.last().unwrap();
            assert!(
                super::was_final_failure(last[0] == fail, last[1][0] == fail),
                "execution continued past {fail}"
            );
        }
    }

    pub fn run() -> ExitCode {
        let argv: Vec<_> = env::args().collect();
        let program = name(Path::new(&argv[0]));
        if argv.get(1).is_some_and(|s| s == "--invoke-check") {
            let args: Vec<_> = env::args_os().skip(2).collect();
            let [kind, entry, major, rest @ ..] = args.as_slice() else {
                return ExitCode::from(2);
            };
            return ExitCode::from(chrono_pr::development_command::run(
                kind, entry, major, rest,
            ));
        }
        if env::var_os("CHECK_TEST_LOG").is_some() {
            return ExitCode::from(fixture(program, &argv[1..]));
        }
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let bin = root.join("bin");
        fs::create_dir(&bin).unwrap();
        for tool in [
            "cargo",
            "jq",
            "mkdir",
            "cp",
            "python3",
            "tail",
            "cat",
            "chrono-host-bootstrap",
        ] {
            symlink(env::current_exe().unwrap(), bin.join(tool)).unwrap();
        }
        let suite = root.join("crates/pr/tests/contribution_queue_contract");
        fs::create_dir_all(&suite).unwrap();
        for input in ["contract.py", "historical.json"] {
            fs::write(suite.join(input), input).unwrap();
        }
        expect(root);
        ExitCode::SUCCESS
    }
}
