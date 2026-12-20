//! OS boundary for the development checks selected in development_check.
#[cfg(not(verus_keep_ghost))]
use verus_builtin_macros::verus;
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;
verus! {
pub fn valid_rejection(status: u8, output_empty: bool, delivered: bool) -> (out: bool)
    ensures out == (status == 1 && output_empty && !delivered),
{ status == 1 && output_empty && !delivered }
}
#[cfg(not(verus_keep_ghost))]
pub use self::system::run;
#[cfg(not(verus_keep_ghost))]
mod system {
    use super::valid_rejection;
    use crate::development_check::{Entry, Progress, Step, after, exit_status, first, public_mode};
    use std::env;
    use std::ffi::{OsStr, OsString};
    use std::fs::{self, File};
    use std::io::{self, Write};
    use std::os::unix::ffi::{OsStrExt, OsStringExt};
    use std::os::unix::process::{CommandExt, ExitStatusExt};
    use std::path::{Path, PathBuf};
    use std::process::{Command, ExitStatus, Stdio};

    const PRODUCT: &str = "crates/pr/Cargo.toml";
    const NATIVE_SCRIPT: &str = ".chrono-harness/native-check.sh";
    const SOURCES: [&str; 10] = [
        "src/offline_contract.rs",
        "src/contribution_queue.rs",
        "src/contribution_queue/evidence.rs",
        "src/contribution_queue/transport.rs",
        "src/verified_snapshot.rs",
        "src/snapshot.rs",
        "src/notification.rs",
        "src/run_watch.rs",
        "src/reminders.rs",
        "src/lib.rs",
    ];
    // This filter is the public request to jq. Its stderr, status and PATH resolution are observable.
    const GRAPH_QUERY: &str = r#"
  all(.packages[];
    if .source == null then .manifest_path == $product
    elif (.source | startswith("registry+")) then true
    elif (.source | startswith("git+")) then
      (.source | test("github\\.com[:/]((chrono-harness/)|(ChronoAIProject/chrono-harness([./?#]|$)))"; "i") | not)
    else false end)
"#;

    // verus-boundary 178fb5fb76c8c090df2809eb4883e80e7458de1dfd6a27f6d89f1f4e89384233 Read the native child exit or signal.
    fn status(s: ExitStatus) -> u8 {
        s.code().unwrap_or_else(|| 128 + s.signal().unwrap_or(0)) as u8
    }
    // verus-boundary 22c9a3f4b39463f909cae239b11f79eaf9e3a1730358e14e937057c32d40e72c Trim captured command bytes into an OS string.
    fn trim_lines(mut b: Vec<u8>) -> OsString {
        while b.last() == Some(&b'\n') {
            b.pop();
        }
        OsString::from_vec(b)
    }
    // verus-boundary cdd6a75ad323273dd3091a048de6743d575d560e32b61c9f52520f131af86782 Render the OS error text used by the shell interface.
    fn reason(e: &io::Error) -> String {
        e.to_string()
            .split(" (os error ")
            .next()
            .unwrap_or("")
            .to_owned()
    }
    struct Site<'a> {
        entry: &'a OsStr,
        legacy: bool,
    }
    impl Site<'_> {
        // verus-boundary 847c2346aad3697d227f567276881d76df220e4be19b1690f1e916ad77b488df Print diagnostics with script line numbers.
        fn fail(&self, line: usize, text: impl std::fmt::Display, code: u8) -> u8 {
            eprintln!("{}: line {line}: {text}", self.entry.to_string_lossy());
            code
        }
        // verus-boundary 5bbb0b9334bd0981fe4bacaef1cbee77f33a2422a633c7a956740109206ac3d5 Map OS lookup and execution errors to shell diagnostics.
        fn error(&self, line: usize, name: &OsStr, e: io::Error, exec: bool) -> u8 {
            let search = !name.as_bytes().contains(&b'/');
            let missing = e.kind() == io::ErrorKind::NotFound;
            if search && missing {
                return if exec {
                    self.fail(
                        line,
                        format_args!("exec: {}: not found", name.to_string_lossy()),
                        127,
                    )
                } else {
                    self.fail(
                        line,
                        format_args!("{}: command not found", name.to_string_lossy()),
                        127,
                    )
                };
            }
            let file = if exec {
                env::current_dir().unwrap_or_default().join(name)
            } else {
                PathBuf::from(name)
            };
            self.fail(
                line,
                format_args!("{}: {}", file.display(), reason(&e)),
                if exec && self.legacy {
                    1
                } else if missing {
                    127
                } else {
                    126
                },
            )
        }
        // verus-boundary 7ef23f4828c11e9c6ee9e80aac921a78ee9760b4478de261b28817dbf9bce86c Spawn a native command and read its exit status.
        fn run(&self, line: usize, c: &mut Command) -> u8 {
            match c.status() {
                Ok(s) => status(s),
                Err(e) => self.error(line, c.get_program(), e, false),
            }
        }
        // verus-boundary 736d260ff86b0c7d5555420eeb839770ae6b766f2eca843574fa83a7b86e8563 Replace the process image or report the exec error.
        fn exec(&self, line: usize, c: &mut Command) -> u8 {
            let e = c.exec();
            self.error(line, c.get_program(), e, true)
        }
        // verus-boundary 2ed311582ee100a255aef3e5b35215f43cc2173cadccc53724d720e1a6ea4576 Create or open the requested file descriptor.
        fn file(&self, line: usize, p: &Path, create: bool) -> Result<File, u8> {
            let r = if create {
                File::create(p)
            } else {
                File::open(p)
            };
            r.map_err(|e| self.fail(line, format_args!("{}: {}", p.display(), reason(&e)), 1))
        }
        // verus-boundary 79866afcdf9dec766e73ce68fa57c32e90885780d1a0c018a2ee8da3151b0f1d Collect command output and its process status.
        fn capture(&self, line: usize, c: &mut Command) -> (u8, OsString) {
            match c.stdin(Stdio::inherit()).stderr(Stdio::inherit()).output() {
                Ok(o) => (status(o.status), trim_lines(o.stdout)),
                Err(e) => (self.error(line, c.get_program(), e, false), OsString::new()),
            }
        }
    }

    // verus-boundary b895fa89885d51388f27a7fb098301a0bb6fab42d1dde5afac470d92a2c8e25a Decode shell argv for public_mode and dispatch the selected executable.
    pub fn run(kind: &OsStr, entry: &OsStr, major: &OsStr, args: &[OsString]) -> u8 {
        let site = Site {
            entry,
            legacy: major == "3",
        };
        if kind == "native" {
            return native(&site, args);
        }
        let native = args.first().is_some_and(|s| s == "--native");
        let linux = args.first().is_some_and(|s| s == "--linux-process-group");
        match public_mode(args.len(), native, linux) {
            Entry::Usage => {
                eprintln!("usage: ./check.sh [--native|--linux-process-group]");
                2
            }
            Entry::Scratch => site.exec(
                12,
                Command::new("chrono-host-bootstrap")
                    .args(["native-scratch", "run", "/bin/bash", NATIVE_SCRIPT])
                    .arg(&args[0]),
            ),
            Entry::Local => {
                let rc = site.run(
                    5,
                    Command::new("/bin/sh").arg(".chrono-harness/ci/install.sh"),
                );
                if rc != 0 {
                    return rc;
                }
                let mut path = env::var_os("PWD").unwrap_or_default();
                path.push("/.chrono-harness/bin:");
                match env::var_os("PATH") {
                    Some(old) => path.push(old),
                    None => return site.fail(6, "PATH: unbound variable", 1),
                }
                let source = env::var_os("CHRONO_CHECK_SOURCE")
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| "local".into());
                site.exec(
                    8,
                    Command::new(".chrono-harness/bin/chrono-harness")
                        .arg("check")
                        .env("PATH", path)
                        .env("CHRONO_CHECK_SOURCE", source),
                )
            }
        }
    }

    struct Native<'a> {
        site: &'a Site<'a>,
        scratch: PathBuf,
        target: PathBuf,
        pwd: PathBuf,
        linux: bool,
        offline: bool,
        stem: OsString,
    }
    impl Native<'_> {
        // verus-boundary 9722a8f60be1ed994e028d3020ca889b303a9e4c9295ed71e035defd9aae5044 Set host paths and offline environment on a child command.
        fn cmd(&self, n: impl AsRef<OsStr>) -> Command {
            let mut c = Command::new(n);
            c.env_remove("RUSTUP_TOOLCHAIN")
                .env("CARGO_TARGET_DIR", &self.target);
            if !self.linux {
                c.env("TMPDIR", &self.scratch);
            }
            if self.offline {
                c.env("CARGO_NET_OFFLINE", "true");
            }
            c
        }
        // verus-boundary 8c06d988da49dc856c540cbebdd47bdec2167d10c5ae9bc69097fcd71f2beea0 Run the portable fixture and check its filesystem receipt with valid_rejection.
        fn portable(&self) -> u8 {
            let offline = self.scratch.join("offline-contract");
            let suite = self.pwd.join("crates/pr/tests/contribution_queue_contract");
            let site = self.site;
            let rc = site.run(10, self.cmd("mkdir").arg(&offline));
            if rc != 0 {
                return rc;
            }
            let mut dir = offline.as_os_str().to_os_string();
            dir.push("/");
            let rc = site.run(
                11,
                self.cmd("cp")
                    .arg(suite.join("contract.py"))
                    .arg(suite.join("historical.json"))
                    .arg(dir),
            );
            if rc != 0 {
                return rc;
            }
            let rc = site.run(
                12,
                self.cmd("python3")
                    .args(["-I", "-B"])
                    .arg(offline.join("contract.py"))
                    .arg(self.target.join("debug/chrono-pr"))
                    .current_dir(&self.scratch)
                    .env("PWD", &self.scratch),
            );
            if rc != 0 {
                return rc;
            }
            let tape = offline.join("tape.json");
            match site
                .file(15, &tape, true)
                .and_then(|mut f| f.write_all(b"[]\n").map_err(|e| site.fail(15, e, 1)))
            {
                Ok(()) => {}
                Err(rc) => return rc,
            }
            let stream = |line, n: &str, create| site.file(line, &offline.join(n), create);
            let stdout = match stream(17, "response.out", true) {
                Ok(f) => f,
                Err(rc) => return rc,
            };
            let stderr = match stream(17, "response.err", true) {
                Ok(f) => f,
                Err(rc) => return rc,
            };
            let rc = site.run(
                17,
                self.cmd("python3")
                    .args(["-I", "-B", "contract.py", "--mock-gh", "unrecorded"])
                    .current_dir(&offline)
                    .env("PWD", &offline)
                    .stdin(Stdio::null())
                    .stdout(stdout)
                    .stderr(stderr),
            );
            let empty = fs::metadata(offline.join("response.out")).map_or(true, |m| m.len() == 0);
            if !site.legacy && !valid_rejection(rc, empty, offline.join("delivered.jsonl").exists())
            {
                return 1;
            }
            let (_rc, last) = site.capture(
                19,
                self.cmd("tail")
                    .args(["-n", "1", "response.err"])
                    .current_dir(&offline)
                    .env("PWD", &offline),
            );
            if !site.legacy && last != "AssertionError: ('unexpected request', ['unrecorded'])" {
                return 1;
            }
            let (_rc, calls) = site.capture(
                20,
                self.cmd("cat")
                    .arg("calls.jsonl")
                    .current_dir(&offline)
                    .env("PWD", &offline),
            );
            u8::from(calls != r#"{"args": ["unrecorded"], "stdin": ""}"#)
        }
        // verus-boundary 515162fbf87072e91530e3c42ed29c9b9498b4d58e1a6b9c0e481c90f4949f82 Execute the selected development_check step with actual processes and files.
        fn step(&mut self, step: Step) -> u8 {
            let s = self.site;
            let deps = self.scratch.join("dependencies.json");
            let build = self.scratch.join("build.jsonl");
            let exe = self.target.join("debug/chrono-pr");
            match step {
                Step::Linux => s.run(
                    25,
                    self.cmd("cargo").args([
                        "test",
                        "--locked",
                        "--features",
                        "test-gh",
                        "--manifest-path",
                        PRODUCT,
                        "--test",
                        "lifecycle",
                        "quiet_descendant",
                    ]),
                ),
                Step::Metadata => match s.file(33, &deps, true) {
                    Ok(f) => s.run(
                        33,
                        self.cmd("cargo")
                            .args([
                                "metadata",
                                "--locked",
                                "--all-features",
                                "--manifest-path",
                                PRODUCT,
                                "--format-version",
                                "1",
                            ])
                            .stdout(f),
                    ),
                    Err(rc) => rc,
                },
                Step::Graph => {
                    let rc = s.run(
                        34,
                        self.cmd("jq")
                            .args(["-e", "--arg", "product"])
                            .arg(env::current_dir().unwrap_or_default().join(PRODUCT))
                            .arg(GRAPH_QUERY)
                            .arg(deps)
                            .stdout(Stdio::null()),
                    );
                    if rc != 0 {
                        eprintln!("unexpected source in the product or test dependency graph")
                    } else {
                        self.offline = true;
                    }
                    exit_status(rc, true)
                }
                Step::Format => s.run(
                    43,
                    self.cmd("cargo")
                        .args(["fmt", "--check", "--manifest-path", PRODUCT]),
                ),
                Step::Build => match s.file(45, &build, true) {
                    Ok(f) => s.run(
                        45,
                        self.cmd("cargo")
                            .args([
                                "build",
                                "--locked",
                                "--message-format=json-render-diagnostics",
                                "--manifest-path",
                                PRODUCT,
                            ])
                            .stdout(f),
                    ),
                    Err(rc) => rc,
                },
                Step::Product => s.run(
                    46,
                    self.cmd(&exe).arg("verify-contribution-queue").arg(&exe),
                ),
                Step::Portable => self.portable(),
                Step::Test => s.run(
                    48,
                    self.cmd("cargo").args([
                        "test",
                        "--locked",
                        "--features",
                        "test-gh",
                        "--manifest-path",
                        PRODUCT,
                        "--",
                        "--test-threads=2",
                    ]),
                ),
                Step::Select => {
                    let (rc, stem) = s.capture(
                        56,
                        self.cmd("chrono-host-bootstrap")
                            .arg("select-native-cargo-library")
                            .arg(env::current_dir().unwrap_or_default().join(PRODUCT))
                            .arg(build),
                    );
                    if rc != 0 {
                        eprintln!("E_VERUS_COVERAGE: native library was not identified");
                    } else {
                        self.stem = stem;
                    }
                    exit_status(rc, true)
                }
                Step::Sources => {
                    let rc = s.run(
                        58,
                        self.cmd("chrono-host-bootstrap")
                            .args(["check-compiler-sources", "native"])
                            .arg(&self.stem)
                            .args(SOURCES),
                    );
                    if rc != 0 {
                        eprintln!("E_VERUS_COVERAGE: native library differs from required sources");
                    }
                    exit_status(rc, true)
                }
                Step::Done => 0,
            }
        }
    }

    // verus-boundary 76149a11c4e7bfc49f9fea4ade5c8b4dbc8c30e654fb5c8c7f9b1512765f0b1a Allocate the scratch tree and run steps selected by first and after.
    fn native(site: &Site<'_>, args: &[OsString]) -> u8 {
        let Some(scratch) = env::var_os("CHRONO_NATIVE_SCRATCH")
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
        else {
            return site.fail(
                5,
                "CHRONO_NATIVE_SCRATCH: expected the directory allocated by chrono-host-bootstrap",
                1,
            );
        };
        let Some(mode) = args.first() else {
            return site.fail(23, "$1: unbound variable", 1);
        };
        let linux = mode == "--linux-process-group";
        let target = scratch.join("cargo");
        let pwd = env::var_os("PWD")
            .map(PathBuf::from)
            .unwrap_or_else(|| env::current_dir().unwrap_or_default());
        let mut worker = Native {
            site,
            scratch,
            target,
            pwd,
            linux,
            offline: false,
            stem: OsString::new(),
        };
        let mut step = first(linux);
        while step != Step::Done {
            match after(linux, step, worker.step(step)) {
                Progress::Stop(code) => return code,
                Progress::Advance(next) => step = next,
            }
        }
        0
    }
}
