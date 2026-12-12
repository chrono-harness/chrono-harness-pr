use std::{
    env, fs,
    io::{Read, Write},
    os::unix::fs::{symlink, PermissionsExt},
    path::{Path, PathBuf},
    process::{Command, Output},
};

fn controlled(name: &str, args: &[String]) {
    let mut input = String::new();
    if name == "chrono-host-release" {
        std::io::stdin().read_to_string(&mut input).unwrap();
    }
    let tape = env::var("REPLAY_TRACE").unwrap();
    writeln!(
        fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(tape)
            .unwrap(),
        "{name} {args:?} {input}"
    )
    .unwrap();
    match name {
        "cargo" | "cp" | "chrono-pr" => {
            let variable = format!("EXIT_{}", name.replace('-', "_"));
            if name == "cp" && env::var(&variable).is_err() { fs::copy(&args[0], &args[1]).unwrap(); }
            std::process::exit(env::var(variable).ok().and_then(|s|s.parse().ok()).unwrap_or(0));
        }
        "chrono-host-release" => {
            match args.first().map(String::as_str) {
                Some("template-promotion-v1") if env::var("REPLAY_CASE").as_deref() == Ok("plan-bad-judge") => print!("{{"),
                Some("template-promotion-v1") if input.contains("\"kind\": \"event\"") => print!("\"dev\""),
                Some("template-promotion-v1") if input.contains("\"kind\": \"contains\"") => (),
                Some("template-promotion-v1") => print!("false"),
                Some("template-run-v1" | "template-release-v1") => (),
                Some("template-publication-v1") if input.contains("\"kind\": \"state\"") => {
                    if std::path::Path::new(&env::var("REPLAY_STAGE").unwrap()).is_file() {
                        print!("{{\"action\":\"resume\",\"missing\":[]}}")
                    } else { print!("{{\"action\":\"create\",\"create_tag\":true}}") }
                }
                Some("template-publication-v1") => (),
                _ => panic!("unexpected judge {args:?}"),
            }
        }
        "gh" if args[1].contains("/contents/") && env::var("REPLAY_CASE").unwrap_or_default().starts_with("publish-http") =>
            print!("{{\"content\":\"eyJraW5kIjoiY29waWVyIn0=\"}}"),
        "gh" if args[1].contains("/contents/") => print!("{{\"content\":\"eyJraW5kIjoiYmluYXJ5IiwidmVyc2lvbiI6IjEuMi4zIiwiY2hlY2siOnsiZmlsZSI6ImNoZWNrLnltbCJ9fQ==\"}}"),
        "gh" if args[1].contains("/compare/") => print!("{{\"status\":\"identical\"}}"),
        "gh" if args[1].contains("/matching-refs/") => print!("[]"),
        _ => panic!("unexpected {name} {args:?}"),
    }
}

fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for row in fs::read_dir(from).unwrap() {
        let row = row.unwrap();
        let dest = to.join(row.file_name());
        if row.path().is_dir() {
            copy_tree(&row.path(), &dest)
        } else {
            fs::copy(row.path(), dest).unwrap();
        }
    }
}

struct Receipt {
    output: Output,
    log: Vec<u8>,
    github_output: Vec<u8>,
    published: bool,
}

fn main() {
    let arguments: Vec<String> = env::args().collect();
    let name = Path::new(&arguments[0])
        .file_name()
        .unwrap()
        .to_str()
        .unwrap();
    if name != "replay" {
        controlled(name, &arguments[1..]);
        return;
    }
    let python = &arguments[1];
    let suite = PathBuf::from(&arguments[2]);
    let checkout = PathBuf::from(&arguments[3]);
    let work = suite.join("cwd");
    let bin = suite.join("bin");
    fs::create_dir_all(&bin).unwrap();
    let exe = env::current_exe().unwrap();
    for item in ["cargo", "cp", "gh", "chrono-host-release"] {
        symlink(&exe, bin.join(item)).unwrap();
    }
    let commit = "a".repeat(40);
    let event = format!("{{\"repository\":{{\"full_name\":\"chrono-harness/chrono-harness-pr\"}},\"workflow_run\":{{\"head_sha\":\"{commit}\",\"head_branch\":\"dev\",\"run_number\":15}}}}");
    let cases = [
        "plan-no-repo",
        "plan-no-event",
        "plan-invalid-json",
        "plan-bad-judge",
        "plan-preview",
        "plan-missing-judge",
        "plan-missing-gh",
        "plan-invalid-tmp",
        "publish-invalid-tmp",
        "publish-no-repo",
        "publish-no-mode",
        "publish-bad-sha",
        "publish-http-net",
        "publish-http-json",
        "publish-http-error",
        "publish-http-create",
        "publish-http-token",
        "build-no-platform",
        "build-no-dest",
        "build-no-target",
        "build-empty-target",
        "build-denied-executable",
        "build-directory-executable",
        "build-missing-directory",
        "build-cargo-error",
        "build-help-error",
        "build-copy-error",
        "build-success",
        "unittest",
    ];
    for case in cases {
        let mut sides = Vec::new();
        for side in ["old", "new"] {
            if work.exists() {
                fs::remove_dir_all(&work).unwrap();
            }
            copy_tree(&suite.join(side), &work);
            let harness = work.join(".chrono-harness");
            fs::create_dir_all(&harness).unwrap();
            let launcher = harness.join("build-release.sh");
            fs::set_permissions(&launcher, fs::Permissions::from_mode(0o755)).unwrap();
            let cfg = fs::read_to_string(checkout.join(".chrono-harness/release.json")).unwrap();
            if side == "old" {
                let text = format!("{{\"kind\":\"binary\",\"binary\":\"chrono-pr\",\"build\":\".chrono-harness/build-release.sh\",\"version\":\"1.2.3\",\"check\":{{\"file\":\"check.yml\"}}}}");
                fs::write(harness.join("release.json"), text).unwrap();
            } else {
                fs::write(harness.join("release.json"), cfg).unwrap();
            }
            fs::create_dir_all(work.join(".github/workflows")).unwrap();
            fs::write(work.join(".github/workflows/check.yml"), "").unwrap();
            fs::create_dir_all(work.join("crates/pr")).unwrap();
            fs::write(work.join("crates/pr/Cargo.toml"), "").unwrap();
            let target = work.join("target space");
            fs::create_dir_all(target.join("release")).unwrap();
            let built = target.join("release/chrono-pr");
            match case {
                "build-denied-executable" => fs::write(&built, b"not executable").unwrap(),
                "build-directory-executable" => fs::create_dir(&built).unwrap(),
                _ => symlink(&exe, &built).unwrap(),
            }
            fs::create_dir(work.join("dest space")).unwrap();
            let output_file = work.join("output");
            fs::write(&output_file, b"previous\n").unwrap();
            let trace = work.join("trace");
            fs::write(&trace, b"").unwrap();
            let event_file = work.join("event");
            fs::write(
                &event_file,
                if case == "plan-invalid-json" {
                    "{"
                } else {
                    &event
                },
            )
            .unwrap();
            let mut cmd;
            if case.starts_with("build") {
                cmd = Command::new("/bin/bash");
                cmd.arg(".chrono-harness/build-release.sh");
                if case != "build-no-platform" {
                    cmd.arg("the-platform");
                }
                if case != "build-no-platform" && case != "build-no-dest" {
                    cmd.arg(if case == "build-missing-directory" { "missing destination" } else { "dest space" });
                }
            } else {
                cmd = Command::new(python);
                cmd.arg("-B");
                if case == "unittest" {
                    cmd.args([
                        ".github/release/test_plan.py",
                        "ReleasePlan.test_dev_check_selects_the_host_binary_preview",
                    ]);
                } else if case.starts_with("plan") {
                    cmd.arg(".github/release/plan.py");
                } else {
                    cmd.arg(".github/release/publish.py");
                }
            }
            cmd.current_dir(&work)
                .env_clear()
                .env("PATH", &bin)
                .env("CARGO_TARGET_DIR", target)
                .env("REPLAY_TRACE", &trace)
                .env("REPLAY_CASE",case)
                .env("GITHUB_OUTPUT", &output_file);
            if case == "build-no-target" {
                cmd.env_remove("CARGO_TARGET_DIR");
            }
            if case == "build-empty-target" {
                cmd.env("CARGO_TARGET_DIR", "");
            }
            if case == "build-missing-directory" {
                cmd.env("EXIT_cp","37");
            }
            if !case.ends_with("no-repo") {
                cmd.env("GITHUB_REPOSITORY", "chrono-harness/chrono-harness-pr");
            }
            if matches!(
                case,
                "plan-preview" | "plan-bad-judge" | "plan-invalid-json" | "plan-missing-judge"
            ) {
                cmd.env("GITHUB_EVENT_PATH", &event_file)
                    .env("GITHUB_EVENT_NAME", "workflow_run")
                    .env("GITHUB_SHA", &commit);
            }
            if case.starts_with("publish-http") {
                cmd.env("PYTHONPATH", &arguments[4])
                    .env("REPLAY_CASE", case)
                    .env("REPLAY_STAGE", work.join("stage"))
                    .env("MODE", "preview")
                    .env("TAG", "v1.2.3")
                    .env("SOURCE_SHA", &commit)
                    .env("DIST", work.join("dist"))
                    .env("LANDING", "ignored-by-original");
                if case != "publish-http-token" {
                    cmd.env("GH_TOKEN", "source-mock-only");
                }
            }
            if case == "publish-bad-sha" {
                cmd.env("MODE", "stable")
                    .env("TAG", "v1.2.3")
                    .env("SOURCE_SHA", "bad");
            }
            for (which, var) in [
                ("build-cargo-error", "EXIT_cargo"),
                ("build-help-error", "EXIT_chrono_pr"),
                ("build-copy-error", "EXIT_cp"),
            ] {
                if which == case {
                    cmd.env(var, "37");
                }
            }
            if case == "plan-invalid-tmp" || case == "publish-invalid-tmp" {
                cmd.env("TMPDIR", &output_file);
                if case == "plan-invalid-tmp" {
                    cmd.env("GITHUB_EVENT_PATH", &event_file)
                        .env("GITHUB_EVENT_NAME", "workflow_run")
                        .env("GITHUB_SHA", &commit);
                } else {
                    cmd.env_remove("GITHUB_REPOSITORY");
                }
            }
            if case == "plan-missing-gh" {
                let judges = work.join("judges");
                fs::create_dir(&judges).unwrap();
                symlink(&exe, judges.join("chrono-host-release")).unwrap();
                cmd.env("PATH", judges)
                    .env("GITHUB_EVENT_PATH", &event_file)
                    .env("GITHUB_EVENT_NAME", "workflow_run")
                    .env("GITHUB_SHA", &commit);
            }
            if case == "plan-missing-judge" {
                cmd.env("PATH", work.join("empty-path"));
            }
            let output = cmd.output().unwrap();
            assert!(!work.join("missing destination").exists(), "{side} created the caller directory");
            sides.push(Receipt {
                output,
                log: fs::read(trace).unwrap(),
                github_output: fs::read(output_file).unwrap(),
                published: work.join("dest space/chrono-pr-the-platform").is_file(),
            });
        }
        let [old, new]: [Receipt; 2] = sides.try_into().ok().unwrap();
        let same_stderr = if case == "unittest" {
            let o = String::from_utf8_lossy(&old.output.stderr);
            let n = String::from_utf8_lossy(&new.output.stderr);
            o.contains("Ran 1 test")
                && n.contains("Ran 1 test")
                && o.ends_with("OK\n")
                && n.ends_with("OK\n")
        } else {
            old.output.stderr == new.output.stderr
        };
        let same = old.output.status == new.output.status
            && old.output.stdout == new.output.stdout
            && same_stderr
            && old.log == new.log
            && old.github_output == new.github_output
            && old.published == new.published;
        if !same {
            eprintln!(
                "{case}\nold {:?}\n{}\nnew {:?}\n{}\nold trace {}\nnew trace {}",
                old.output.status,
                String::from_utf8_lossy(&old.output.stderr),
                new.output.status,
                String::from_utf8_lossy(&new.output.stderr),
                String::from_utf8_lossy(&old.log),
                String::from_utf8_lossy(&new.log)
            );
            std::process::exit(1);
        }
        if matches!(
            case,
            "plan-preview"
                | "build-success"
                | "unittest"
                | "publish-http-create"
                | "plan-invalid-tmp"
        ) {
            assert!(new.output.status.success(), "{case}");
        }
        println!("{case}: matched {:?}", new.output.status.code());
    }
}
