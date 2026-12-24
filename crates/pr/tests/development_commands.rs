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
mod launcher {
    include!("../src/bin/development-check.rs");

    pub(super) fn invoke() -> std::process::ExitCode {
        main()
    }
}
#[cfg(not(verus_keep_ghost))]
#[path = "../../../.chrono-harness/setup_check_retention.rs"]
mod retention;

// Substitute the linked builder at its call boundary. No release binary or cargo runs.
#[cfg(not(verus_keep_ghost))]
extern crate self as chrono_host_release;
#[cfg(not(verus_keep_ghost))]
mod verified_recipe {
    pub mod template_build {
        pub mod host {
            use std::{ffi::OsString, os::unix::ffi::OsStrExt};

            pub fn run_script_for_bash(args: &[OsString], bash3: bool) -> Result<i32, String> {
                let raw: Vec<_> = args.iter().map(|s| s.as_bytes()).collect();
                println!("{}", serde_json::json!([raw, bash3]));
                if args.len() != 5 {
                    return Err("fixture expects five build arguments".into());
                }
                if args[4] == "error" {
                    return Err("fixture rejected destination".into());
                }
                Ok(if args[4] == "failed" {
                    126
                } else if bash3 {
                    37
                } else {
                    0
                })
            }
        }
    }
}
#[cfg(not(verus_keep_ghost))]
#[path = "../../../.github/release/native/src/bin/build-release.rs"]
mod release_build;

#[cfg(not(verus_keep_ghost))]
mod cases {
    use std::{
        env,
        ffi::OsStr,
        fs,
        io::{Read, Write},
        os::{
            fd::{AsFd, OwnedFd},
            unix::{ffi::OsStrExt, fs::symlink, net::UnixStream, process::CommandExt},
        },
        path::{Path, PathBuf},
        process::{Command, ExitCode, Stdio},
    };

    fn name(path: &Path) -> &str {
        path.file_name().unwrap().to_str().unwrap()
    }

    const STAGE: &str = ".chrono-harness/.check-retention.stage ";
    const POLICY: &str = ".chrono-harness/retention.json";

    // Only mktemp's stderr and ln's stdout pass through the installer unchanged.
    fn barrier(channel: impl AsFd) {
        let mut pipe = fs::File::from(channel.as_fd().try_clone_to_owned().unwrap());
        pipe.write_all(b"!").unwrap();
        let mut ack = [0];
        pipe.read_exact(&mut ack).unwrap();
        assert_eq!(ack, *b"+");
    }

    fn fixture(program: &str, args: &[String]) -> u8 {
        let record = env::var_os("CHECK_TEST_LOG").unwrap();
        let row = serde_json::json!([
            program,
            args,
            env::var("CARGO_NET_OFFLINE").ok(),
            env::var("RUSTUP_TOOLCHAIN").ok(),
            env::var_os("CARGO_TARGET_DIR").map(PathBuf::from),
            env::var_os("TMPDIR").map(PathBuf::from)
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
        if program == "cargo" && fail == "signal" {
            // SAFETY: SIGKILL targets this recorded Rust fixture alone.
            unsafe { libc::raise(libc::SIGKILL) };
            unreachable!();
        }
        if fail == program || (!args.is_empty() && fail == args[0]) {
            eprintln!("fixture rejected {fail}");
            return 37;
        }
        match program {
            "mktemp" => {
                assert_eq!(args, [".chrono-harness/.check-retention.XXXXXXXX"]);
                if fail == "killed" {
                    // SAFETY: terminate only this Rust fixture, without a core dump.
                    unsafe { libc::raise(libc::SIGKILL) };
                    unreachable!();
                }
                fs::File::create_new(STAGE).unwrap();
                if fail == "stop-stage" {
                    barrier(std::io::stderr());
                }
                println!("{STAGE}\n");
            }
            "ln" => {
                assert_eq!(args, [STAGE, POLICY]);
                fs::hard_link(STAGE, POLICY).unwrap();
                if fail == "stop-link" {
                    barrier(std::io::stdout());
                }
            }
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
                if fail == "denied-product" {
                    fs::File::create_new(dir.join("chrono-pr")).unwrap();
                } else if fail != "missing-product" && !dir.join("chrono-pr").exists() {
                    symlink(env::current_exe().unwrap(), dir.join("chrono-pr")).unwrap();
                }
                println!("build/test report");
            }
            "python3" if args.iter().any(|s| s == "--mock-gh") => {
                assert_eq!(args, ["-I", "-B", "contract.py", "--mock-gh", "unrecorded"]);
                assert_eq!(fs::read("tape.json").unwrap(), b"[]\n");
                let call = if fail == "wrong-call" {
                    "{\"args\": [], \"stdin\": \"\"}\n"
                } else {
                    "{\"args\": [\"unrecorded\"], \"stdin\": \"\"}\n"
                };
                fs::write("calls.jsonl", call).unwrap();
                if fail == "delivered" {
                    fs::write("delivered.jsonl", b"{}\n").unwrap();
                }
                if fail == "output" {
                    println!("unexpected body");
                }
                if fail == "wrong-tail" {
                    eprintln!("other assertion");
                } else {
                    eprintln!("AssertionError: ('unexpected request', ['unrecorded'])");
                }
                return if fail == "accepted" { 0 } else { 1 };
            }
            "python3" if matches!(fail.as_str(), "tape.json" | "response.out" | "response.err") => {
                fs::create_dir(Path::new("offline-contract").join(fail)).unwrap();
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

    fn invoke(
        root: &Path,
        args: &[impl AsRef<OsStr>],
        fail: &str,
    ) -> (u8, String, Vec<serde_json::Value>) {
        let scratch = root.join("scratch");
        if scratch.exists() {
            fs::remove_dir_all(&scratch).unwrap()
        }
        fs::create_dir(&scratch).unwrap();
        let bin = if matches!(fail, "missing-tool" | "denied-tool") {
            let empty = scratch.join("bin");
            fs::create_dir(&empty).unwrap();
            if fail == "denied-tool" {
                for tool in ["cargo", "chrono-host-bootstrap"] {
                    fs::File::create_new(empty.join(tool)).unwrap();
                }
            }
            empty
        } else {
            root.join("bin")
        };
        let log = root.join("calls");
        fs::write(&log, "").unwrap();
        let mut command = Command::new(env::current_exe().unwrap());
        command
            .env("RUSTUP_TOOLCHAIN", "inherited-toolchain")
            .env("CARGO_TARGET_DIR", "inherited-target")
            .env("TMPDIR", root);
        match fail {
            "no-scratch" => command.env_remove("CHRONO_NATIVE_SCRATCH"),
            "empty-scratch" => command.env("CHRONO_NATIVE_SCRATCH", ""),
            _ => command.env("CHRONO_NATIVE_SCRATCH", scratch),
        };
        let result = command
            .arg0("development-check")
            .args(args)
            .current_dir(root)
            .env("PWD", root)
            .env("PATH", &bin)
            .env("CHECK_TEST_FAIL", fail)
            .env("CHECK_TEST_LOG", &log)
            .env_remove("CARGO_NET_OFFLINE")
            .output()
            .unwrap();
        if matches!(
            fail,
            "missing-tool"
                | "denied-tool"
                | "missing-product"
                | "denied-product"
                | "signal"
                | "test"
        ) {
            assert!(result.stdout.is_empty(), "{fail}: {:?}", result.stdout);
        }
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

    fn expect_commands(root: &Path, rows: &[serde_json::Value], is_linux: bool) {
        use serde_json::{Value, json};
        let manifest = "crates/pr/Cargo.toml";
        let scratch = root.join("scratch");
        let exe = scratch.join("cargo/debug/chrono-pr");
        let portable = scratch.join("offline-contract");
        let start = if is_linux { 1 } else { 5 };
        assert_eq!(
            rows[start + 2][1],
            json!(["-I", "-B", portable.join("contract.py"), exe])
        );
        assert_eq!(rows[start + 4][1], json!(["-n", "1", "response.err"]));
        assert_eq!(rows[start + 5][1], json!(["calls.jsonl"]));
        if is_linux {
            assert_eq!(
                rows[0][1],
                json!([
                    "test",
                    "--locked",
                    "--features",
                    "test-gh",
                    "--manifest-path",
                    manifest,
                    "--test",
                    "lifecycle",
                    "quiet_descendant"
                ])
            );
        } else {
            assert_eq!(
                rows[0][1],
                json!([
                    "metadata",
                    "--locked",
                    "--all-features",
                    "--manifest-path",
                    manifest,
                    "--format-version",
                    "1"
                ])
            );
            assert_eq!(
                rows[2][1],
                json!(["fmt", "--check", "--manifest-path", manifest])
            );
            assert_eq!(
                rows[3][1],
                json!([
                    "build",
                    "--locked",
                    "--message-format=json-render-diagnostics",
                    "--manifest-path",
                    manifest
                ])
            );
            assert_eq!(rows[4][1], json!(["verify-contribution-queue", exe]));
            assert_eq!(
                rows[11][1],
                json!([
                    "test",
                    "--locked",
                    "--features",
                    "test-gh",
                    "--manifest-path",
                    manifest,
                    "--",
                    "--test-threads=2"
                ])
            );
            let jq = rows[1][1].as_array().unwrap();
            assert_eq!(
                jq[..3],
                json!(["-e", "--arg", "product"]).as_array().unwrap()[..]
            );
            assert_eq!(jq[3], json!(root.canonicalize().unwrap().join(manifest)));
            assert_eq!(jq[5], json!(scratch.join("dependencies.json")));
            assert_eq!(
                rows[12][1],
                json!([
                    "select-native-cargo-library",
                    root.canonicalize().unwrap().join(manifest),
                    scratch.join("build.jsonl")
                ])
            );
            assert_eq!(rows[13][1][1], "native");
            assert_eq!(rows[13][1].as_array().unwrap().len(), 13);
        }
        let mut offline = false;
        for row in rows {
            assert_eq!(row[2], if offline { json!("true") } else { Value::Null });
            assert_eq!(row[3], Value::Null);
            assert_eq!(row[4], json!(scratch.join("cargo")));
            assert_eq!(
                row[5],
                json!(if is_linux { root } else { scratch.as_path() })
            );
            if row[0] == "jq" {
                offline = true;
            }
        }
        assert_eq!(offline, !is_linux);
        // Include the final source check and exclude all later commands on Linux.
        let names: Vec<_> = rows.iter().map(|r| r[0].as_str().unwrap()).collect();
        assert_eq!(
            &names[start..start + 6],
            ["mkdir", "cp", "python3", "python3", "tail", "cat"]
        );
        if is_linux {
            assert_eq!(names[0], "cargo");
            assert_eq!(names.len(), 7);
        } else {
            assert_eq!(
                &names[..start],
                ["cargo", "jq", "cargo", "cargo", "chrono-pr"]
            );
            assert_eq!(
                &names[11..],
                ["cargo", "chrono-host-bootstrap", "chrono-host-bootstrap"]
            );
        }
    }

    fn command_errors(root: &Path) {
        let bootstrap = root.canonicalize().unwrap().join("chrono-host-bootstrap");
        let product = root.join("scratch/cargo/debug/chrono-pr");
        for (major, denied) in [("5", 126), ("3", 1)] {
            let linux = ["native", "my check", major, "--linux-process-group"];
            assert_eq!(
                invoke(root, &linux, "missing-tool"),
                (
                    127,
                    "my check: line 25: cargo: command not found\n".into(),
                    vec![]
                )
            );
            assert_eq!(
                invoke(root, &linux, "denied-tool"),
                (
                    126,
                    "my check: line 25: cargo: Permission denied\n".into(),
                    vec![]
                )
            );
            let public = ["public", "./check.sh", major, "--native"];
            assert_eq!(
                invoke(root, &public, "missing-tool"),
                (
                    127,
                    "./check.sh: line 12: exec: chrono-host-bootstrap: not found\n".into(),
                    vec![]
                )
            );
            assert_eq!(
                invoke(root, &public, "denied-tool"),
                (
                    denied,
                    format!(
                        "./check.sh: line 12: {}: Permission denied\n",
                        bootstrap.display()
                    ),
                    vec![]
                )
            );
            for (fault, expected, message) in [
                ("missing-product", 127, "No such file or directory"),
                ("denied-product", 126, "Permission denied"),
            ] {
                let (code, stderr, rows) =
                    invoke(root, &["native", "worker", major, "--native"], fault);
                assert_eq!(code, expected, "{fault} on Bash {major}");
                assert_eq!(
                    stderr,
                    format!("worker: line 46: {}: {message}\n", product.display())
                );
                assert_eq!(rows.len(), 4);
                assert_eq!(rows[3][0], "cargo");
                assert_eq!(rows[3][1][0], "build");
            }
        }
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
        for args in [
            &["unknown", "./check.sh", "5", "--native"][..],
            &native[..2],
            &public[..1],
            &public[..0],
        ] {
            assert_eq!(
                invoke(root, args, ""),
                (2, String::new(), vec![]),
                "{args:?}"
            );
        }
        let raw = [
            OsStr::new("native"),
            OsStr::from_bytes(b"x\xff"),
            OsStr::new("5"),
        ];
        let (code, stderr, calls) = invoke(root, &raw, "");
        assert_eq!(code, 1);
        assert_eq!(stderr, "x\u{fffd}: line 23: $1: unbound variable\n");
        assert!(calls.is_empty());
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
        a.push("--native");
        let (code, stderr, calls) = invoke(root, &a, "");
        assert_eq!(code, 2);
        assert_eq!(
            stderr,
            "usage: ./check.sh [--native|--linux-process-group]\n"
        );
        assert!(calls.is_empty());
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
        expect_commands(root, &calls, false);
        let (code, _, calls) = invoke(root, &linux, "");
        assert_eq!(code, 0);
        assert_eq!(calls[0][1][0], "test");
        assert_eq!(
            calls[0][1].as_array().unwrap().last(),
            Some(&json!("quiet_descendant"))
        );
        assert!(calls.iter().all(|r| r[2] == Value::Null));
        expect_commands(root, &calls, true);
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
        let (code, stderr, rows) = invoke(root, &linux, "test");
        assert_eq!(code, 37);
        assert_eq!(stderr, "fixture rejected test\n");
        assert_eq!(rows.len(), 1);
        let (code, stderr, killed) = invoke(root, &linux, "signal");
        assert_eq!(code, 137);
        assert_eq!(stderr, "");
        assert_eq!(killed, rows);
        let (code, _, rows) = invoke(root, &native, "python3");
        assert_eq!(code, 37);
        assert_eq!(rows.last().unwrap()[0], "python3");
        for fault in ["tape.json", "response.out", "response.err"] {
            let (code, stderr, rows) = invoke(root, &native, fault);
            assert_eq!(code, 1);
            assert!(stderr.contains(fault), "{stderr}");
            assert_eq!(rows.len(), 8);
            assert_eq!(rows.last().unwrap()[0], "python3");
        }
        for (args, fault, message) in [
            (&native[..3], "", "$1: unbound variable"),
            (
                &native[..],
                "empty-scratch",
                "CHRONO_NATIVE_SCRATCH: expected",
            ),
            (
                &native[..3],
                "no-scratch",
                "CHRONO_NATIVE_SCRATCH: expected",
            ),
        ] {
            let (code, stderr, rows) = invoke(root, args, fault);
            assert_eq!(code, 1);
            assert!(stderr.contains(message), "{stderr}");
            assert!(rows.is_empty());
        }
        for major in ["5", "3"] {
            let mut args = native;
            args[2] = major;
            for (fault, last) in [
                ("accepted", "python3"),
                ("output", "python3"),
                ("wrong-tail", "tail"),
                ("wrong-call", "cat"),
                ("delivered", "python3"),
            ] {
                let (code, stderr, rows) = invoke(root, &args, fault);
                let bypass = major == "3" && fault != "wrong-call";
                assert_eq!(
                    code,
                    if bypass { 0 } else { 1 },
                    "{major} {fault}: {stderr}"
                );
                if bypass {
                    assert_eq!(rows.last().unwrap()[1][0], "check-compiler-sources");
                    assert_eq!(rows[9][0], "tail");
                    assert_eq!(rows[10][0], "cat");
                } else {
                    assert_eq!(rows.last().unwrap()[0], last, "{major} {fault}");
                }
            }
        }
    }

    fn install(fault: &str, signal: Option<i32>, code: i32, published: bool) {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        fs::create_dir(root.join(".chrono-harness")).unwrap();
        let bin = root.join("bin");
        fs::create_dir(&bin).unwrap();
        let exe = env::current_exe().unwrap();
        match fault {
            "missing" => {}
            "denied" => fs::write(bin.join("mktemp"), b"").unwrap(),
            _ => symlink(&exe, bin.join("mktemp")).unwrap(),
        }
        symlink(&exe, bin.join("ln")).unwrap();
        let log = root.join("calls");
        fs::write(&log, b"").unwrap();
        let mut cmd = Command::new(&exe);
        cmd.arg0("retention-setup")
            .current_dir(&root)
            .env("PATH", &bin)
            .env("CHECK_TEST_LOG", &log)
            .env("CHECK_TEST_FAIL", fault)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let out = if let Some(sig) = signal {
            let (mut channel, peer) = UnixStream::pair().unwrap();
            let fd = Stdio::from(OwnedFd::from(peer));
            if fault == "stop-stage" {
                cmd.stderr(fd);
            } else {
                cmd.stdout(fd);
            }
            let child = cmd.spawn().unwrap();
            drop(cmd);
            let mut ready = [0];
            let waiting = channel.read_exact(&mut ready).is_ok() && ready == *b"!";
            let pid = i32::try_from(child.id()).unwrap();
            // SAFETY: the helper is blocked and this is our own unreaped child.
            let sent = waiting && pid > 1 && unsafe { libc::kill(pid, sig) } == 0;
            if waiting {
                channel.write_all(b"+").unwrap();
            }
            channel.shutdown(std::net::Shutdown::Write).unwrap();
            let result = child.wait_with_output().unwrap();
            let mut extra = Vec::new();
            channel.read_to_end(&mut extra).unwrap();
            assert!(
                sent && extra.is_empty(),
                "{fault} {sig} {extra:?} {result:?}"
            );
            result
        } else {
            cmd.output().unwrap()
        };
        assert_eq!(out.status.code(), Some(code), "{fault} {signal:?} {out:?}");
        assert!(out.stdout.is_empty());
        match fault {
            "missing" | "denied" => assert!(out.stderr.starts_with(b"mktemp: ")),
            "mktemp" => assert_eq!(out.stderr, b"fixture rejected mktemp\n"),
            "ln" => assert_eq!(
                out.stderr,
                b"cannot install .chrono-harness/retention.json\n"
            ),
            _ => assert!(out.stderr.is_empty()),
        }
        let calls = fs::read_to_string(log).unwrap();
        let expected: &[&str] = match fault {
            "missing" | "denied" => &[],
            "mktemp" | "killed" | "stop-stage" => &["mktemp"],
            _ => &["mktemp", "ln"],
        };
        let names: Vec<_> = calls
            .lines()
            .map(|row| {
                let entry: serde_json::Value = serde_json::from_str(row).unwrap();
                entry[0].as_str().unwrap().to_owned()
            })
            .collect();
        assert_eq!(names, expected);
        assert!(!root.join(STAGE).exists());
        assert_eq!(root.join(POLICY).exists(), published);
        if published {
            let policy: serde_json::Value =
                serde_json::from_slice(&fs::read(root.join(POLICY)).unwrap()).unwrap();
            assert_eq!(policy["schema"], "chrono-output-retention/v2");
        }
    }

    fn build_entry() {
        let fields: [&[u8]; 5] = [
            b"./build-release.sh",
            b"crates/pr/Cargo.toml",
            b"chrono-pr",
            b"darwin-arm64",
            b"out \xff3",
        ];
        let check = |input: &[&[u8]], forwarded: &[&[u8]], bash3: bool, code: i32| {
            let out = Command::new(env::current_exe().unwrap())
                .arg0("release-builder")
                .args(input.iter().map(|s| OsStr::from_bytes(s)))
                .output()
                .unwrap();
            assert_eq!(out.status.code(), Some(code), "{input:?} {out:?}");
            let call = serde_json::json!([forwarded, bash3]);
            assert_eq!(out.stdout, format!("{call}\n").as_bytes(), "{input:?}");
            let diagnostic = if forwarded.last() == Some(&b"error".as_slice()) {
                "fixture rejected destination\n"
            } else if code == 2 {
                "fixture expects five build arguments\n"
            } else {
                ""
            };
            assert_eq!(out.stderr, diagnostic.as_bytes());
        };
        let mut args = fields.to_vec();
        args.push(b"3");
        check(&args, &fields, true, 37);
        for other in [b"5".as_slice(), b"03", b"3.2", b"", b"\xff"] {
            args[5] = other;
            check(&args, &fields, false, 0);
        }
        args[4] = b"failed";
        check(&args, &args[..5], false, 126);
        args[4] = b"error";
        check(&args, &args[..5], false, 2);
        check(&[], &[], false, 2);
        check(&[b"3"], &[], true, 2);
        check(&fields, &fields[..4], false, 2);
        args.push(b"3");
        check(&args, &args[..6], true, 2);
    }

    pub fn run() -> ExitCode {
        if env::args_os().next().as_deref() == Some(OsStr::new("release-builder")) {
            super::release_build::main();
            unreachable!();
        }
        if env::args_os().next().as_deref() == Some(OsStr::new("retention-setup")) {
            return super::retention::main();
        }
        if env::args_os().next().as_deref() == Some(OsStr::new("development-check")) {
            return super::launcher::invoke();
        }
        let argv: Vec<_> = env::args().collect();
        let program = name(Path::new(&argv[0]));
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
        command_errors(root);
        expect(root);
        build_entry();
        install("", None, 0, true);
        install("missing", None, 127, false);
        install("denied", None, 126, false);
        install("mktemp", None, 37, false);
        install("killed", None, 1, false);
        install("ln", None, 1, false);
        for signal in [libc::SIGHUP, libc::SIGINT, libc::SIGTERM] {
            install("stop-stage", Some(signal), 1, false);
            install("stop-link", Some(signal), 1, true);
        }
        ExitCode::SUCCESS
    }
}
