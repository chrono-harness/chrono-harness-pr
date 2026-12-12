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

    fn status(s: ExitStatus) -> u8 {
        s.code().unwrap_or_else(|| 128 + s.signal().unwrap_or(0)) as u8
    }
    fn trim_lines(mut b: Vec<u8>) -> OsString {
        while b.last() == Some(&b'\n') {
            b.pop();
        }
        OsString::from_vec(b)
    }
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
        fn fail(&self, line: usize, text: impl std::fmt::Display, code: u8) -> u8 {
            eprintln!("{}: line {line}: {text}", self.entry.to_string_lossy());
            code
        }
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
        fn run(&self, line: usize, c: &mut Command) -> u8 {
            match c.status() {
                Ok(s) => status(s),
                Err(e) => self.error(line, c.get_program(), e, false),
            }
        }
        fn exec(&self, line: usize, c: &mut Command) -> u8 {
            let e = c.exec();
            self.error(line, c.get_program(), e, true)
        }
        fn file(&self, line: usize, p: &Path, create: bool) -> Result<File, u8> {
            let r = if create {
                File::create(p)
            } else {
                File::open(p)
            };
            r.map_err(|e| self.fail(line, format_args!("{}: {}", p.display(), reason(&e)), 1))
        }
        fn capture(&self, line: usize, c: &mut Command) -> (u8, OsString) {
            match c.stdin(Stdio::inherit()).stderr(Stdio::inherit()).output() {
                Ok(o) => (status(o.status), trim_lines(o.stdout)),
                Err(e) => (self.error(line, c.get_program(), e, false), OsString::new()),
            }
        }
    }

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
