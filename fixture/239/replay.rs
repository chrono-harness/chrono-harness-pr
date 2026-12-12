use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::Command;

fn tree(root: &Path, path: &Path, entries: &mut Vec<(PathBuf, Vec<u8>)>) {
    let mut children: Vec<_> = fs::read_dir(path)
        .unwrap()
        .map(|r| r.unwrap().path())
        .collect();
    children.sort();
    for child in children {
        let m = fs::symlink_metadata(&child).unwrap();
        let key = child.strip_prefix(root).unwrap().to_owned();
        let value = if m.is_symlink() {
            fs::read_link(&child)
                .unwrap()
                .as_os_str()
                .as_encoded_bytes()
                .to_vec()
        } else if m.is_file() {
            fs::read(&child).unwrap()
        } else {
            Vec::new()
        };
        entries.push((key, value));
        if m.is_dir() {
            tree(root, &child, entries)
        }
    }
}
fn put(path: &Path, bytes: &[u8]) {
    fs::write(path, bytes).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap()
}
struct Case<'a> {
    public: bool,
    args: &'a [&'a str],
    failure: &'a str,
    missing_scratch: bool,
}
fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let [candidate, original, mock, root] = args.as_slice() else {
        panic!("candidate original mock root")
    };
    let home = Path::new(root);
    fs::create_dir(home).unwrap();
    let mock = Path::new(mock).canonicalize().unwrap();
    fs::create_dir_all(home.join(".chrono-harness/ci")).unwrap();
    fs::create_dir_all(home.join(".chrono-harness/bin")).unwrap();
    let bin = home.join("bin");
    fs::create_dir(&bin).unwrap();
    for name in [
        "cargo",
        "jq",
        "mkdir",
        "cp",
        "tail",
        "cat",
        "python3",
        "chrono-host-bootstrap",
        "install-probe",
    ] {
        symlink(&mock, bin.join(name)).unwrap()
    }
    symlink(&mock, home.join(".chrono-harness/bin/chrono-harness")).unwrap();
    put(
        &home.join(".chrono-harness/ci/install.sh"),
        b"#!/bin/sh\nexec install-probe\n",
    );
    let suite = home.join("crates/pr/tests/contribution_queue_contract");
    fs::create_dir_all(&suite).unwrap();
    for f in ["contract.py", "historical.json"] {
        fs::write(suite.join(f), f).unwrap();
    }
    symlink("/usr/bin/dirname", bin.join("dirname")).unwrap();
    let path = &bin;
    let foreign = home.join("caller");
    fs::create_dir(&foreign).unwrap();
    let source = Path::new(candidate);
    symlink(
        source.join(".chrono-harness/check").canonicalize().unwrap(),
        home.join(".chrono-harness/check"),
    )
    .unwrap();
    let mut cases = Vec::new();
    for argv in [
        vec![],
        vec!["--native"],
        vec!["--linux-process-group"],
        vec!["bad"],
        vec!["--native", "extra"],
    ] {
        cases.push((true, argv, "", false));
    }
    for fail in ["install-probe", "chrono-harness"] {
        cases.push((true, vec![], fail, false))
    }
    cases.push((true, vec!["--native"], "chrono-host-bootstrap", false));
    for (mode, failures) in [
        (
            "--native",
            vec![
                "",
                "metadata",
                "jq",
                "fmt",
                "build",
                "verify-contribution-queue",
                "mkdir",
                "cp",
                "python3",
                "test",
                "select-native-cargo-library",
                "check-compiler-sources",
            ],
        ),
        (
            "--linux-process-group",
            vec!["", "test", "mkdir", "cp", "python3"],
        ),
    ] {
        for fail in failures {
            cases.push((false, vec![mode], fail, false))
        }
    }
    cases.push((false, vec!["other", "extra"], "", false));
    cases.push((false, vec![], "", false));
    cases.push((false, vec!["--native"], "", true));
    for (public, argv) in [
        (true, vec![]),
        (true, vec!["--linux-process-group"]),
        (true, vec!["bad"]),
        (false, vec!["--native"]),
        (false, vec!["--linux-process-group"]),
    ] {
        cases.push((public, argv, "foreign", false));
    }
    for absent in [
        "missing.cargo",
        "missing.jq",
        "missing.python3",
        "missing.mkdir",
        "missing.cp",
        "missing.tail",
        "missing.cat",
        "missing.chrono-host-bootstrap",
    ] {
        cases.push((false, vec!["--native"], absent, false));
    }
    for (index, (public, args, failure, missing_scratch)) in cases.iter().enumerate() {
        let case = Case {
            public: *public,
            args,
            failure,
            missing_scratch: *missing_scratch,
        };
        let scratch = home.join("scratch");
        let log = home.join("log");
        let away = *failure == "foreign";
        let missing = failure.strip_prefix("missing.");
        if let Some(program) = missing {
            fs::remove_file(bin.join(program)).unwrap();
        }
        let run = |from: &OsString| {
            if scratch.exists() {
                fs::remove_dir_all(&scratch).unwrap()
            }
            fs::create_dir_all(&scratch).unwrap();
            fs::write(&log, "").unwrap();
            for script in ["check.sh", ".chrono-harness/native-check.sh"] {
                put(
                    &home.join(script),
                    &fs::read(Path::new(from).join(script)).unwrap(),
                );
            }
            let entry = if case.public {
                "./check.sh"
            } else {
                ".chrono-harness/native-check.sh"
            };
            let mut cmd = Command::new(
                std::env::var_os("REPLAY_BASH").unwrap_or_else(|| OsString::from("/bin/bash")),
            );
            let cwd = if away { &foreign } else { home };
            let script = if away {
                home.join(entry)
            } else {
                PathBuf::from(entry)
            };
            cmd.current_dir(cwd)
                .arg(script)
                .args(case.args)
                .env("PWD", cwd)
                .env("PATH", &path)
                .env("CHRONO_NATIVE_SCRATCH", &scratch)
                .env("CHECK_TEST_LOG", &log)
                .env("CHECK_TEST_FAIL", case.failure)
                .env_remove("CARGO_NET_OFFLINE")
                .env("RUSTUP_TOOLCHAIN", "fixture-present");
            if case.missing_scratch {
                cmd.env_remove("CHRONO_NATIVE_SCRATCH");
            }
            let output = cmd.output().unwrap();
            let mut files = Vec::new();
            tree(&scratch, &scratch, &mut files);
            (
                output.status.code(),
                output.stdout,
                output.stderr,
                fs::read_to_string(&log).unwrap(),
                files,
            )
        };
        let old = run(original);
        let new = run(candidate);
        if let Some(program) = missing {
            symlink(&mock, bin.join(program)).unwrap()
        }
        assert_eq!(
            old.0,
            new.0,
            "case {index} status; stderr {:?} {:?}",
            String::from_utf8_lossy(&old.2),
            String::from_utf8_lossy(&new.2)
        );
        assert_eq!(
            String::from_utf8_lossy(&old.1),
            String::from_utf8_lossy(&new.1),
            "case {index} stdout"
        );
        assert_eq!(
            String::from_utf8_lossy(&old.2),
            String::from_utf8_lossy(&new.2),
            "case {index} stderr"
        );
        assert_eq!(old.3, new.3, "case {index} command/environment trace");
        assert_eq!(old.4, new.4, "case {index} files");
        println!(
            "{} {:?} fail={failure:?} missing-scratch={missing_scratch} code={:?} calls={} files={}",
            if *public { "public" } else { "native" },
            args,
            old.0,
            old.3.lines().count(),
            old.4.len()
        );
    }
    println!("matched {} cases", cases.len());
}
