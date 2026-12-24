//! OS boundary for the development checks selected in development_check.
#[cfg(not(verus_keep_ghost))]
use verus_builtin_macros::verus;
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;
verus! {
pub fn valid_rejection(status: u8, output_empty: bool, delivered: bool) -> (out: bool)
    ensures out == (status == 1 && output_empty && !delivered),
{ status == 1 && output_empty && !delivered }

/// An exit takes precedence. Keep the low byte even for a synthetic observation.
pub(crate) fn child_status(code: Option<u8>, signal: Option<u8>) -> (out: u8)
    ensures out == match code {
        Some(n) => n,
        None => match signal {
            Some(n) => if n < 128 { (128 + n) as u8 } else { (n - 128) as u8 },
            None => 128u8,
        },
    },
{
    if let Some(n) = code {
        return n;
    }
    let n = match signal { Some(s) => s, None => 0 };
    128u8.wrapping_add(n)
}

pub(crate) enum Diagnostic { Command, Exec, Path, FromCwd }

/// A missing bare name wins even over the Bash 3 exec fallback.
pub(crate) fn command_failure(name: &[u8], missing: bool, exec: bool, legacy: bool)
    -> (out: (Diagnostic, u8))
    ensures
        if missing && !name@.contains(47u8) {
            out.1 == 127 && (if exec { out.0 is Exec } else { out.0 is Command })
        } else {
            (if exec { out.0 is FromCwd } else { out.0 is Path })
                && out.1 == (if exec && legacy { 1u8 } else if missing { 127u8 } else { 126u8 })
        },
{
    if missing {
        let mut i = 0;
        while i < name.len() && name[i] != b'/'
            invariant i <= name.len(),
                forall|j: int| 0 <= j < i ==> #[trigger] name@[j] != 47u8,
            decreases name.len() - i,
        {
            i += 1;
        }
        if i == name.len() {
            return (if exec { Diagnostic::Exec } else { Diagnostic::Command }, 127);
        }
        assert(name@.contains(47u8));
    }
    let code = if exec && legacy { 1 } else if missing { 127 } else { 126 };
    (if exec { Diagnostic::FromCwd } else { Diagnostic::Path }, code)
}

/// None leaves the inherited variable untouched. Only the full native check
/// redirects temporary files. Cargo goes offline after the graph is accepted.
pub(crate) fn child_environment<T>(linux: bool, offline: bool, scratch: T)
    -> (vars: (Option<T>, Option<&'static str>))
    ensures vars.0 == if linux { None } else { Some(scratch) },
        vars.1 == if offline { Some("true") } else { None },
{
    (if linux { None } else { Some(scratch) }, if offline { Some("true") } else { None })
}

/// Bash 3 still captures the last line and checks the call record. A modern
/// shell stops on a bad rejection before reading either subsequent receipt.
pub(crate) fn portable_receipt<D: FnOnce() -> bool, T: FnOnce() -> bool, C: FnOnce() -> bool>(
    legacy: bool, status: u8, empty: bool, delivered: D, tail: T, calls: C,
) -> (code: u8)
    requires delivered.requires(()), tail.requires(()), calls.requires(()),
    ensures if legacy { code <= 1 && calls.ensures((), code == 0) }
        else { exists|sent:bool| #[trigger] delivered.ensures((), sent)
            && if status != 1 || !empty || sent { code == 1 }
            else { exists|expected:bool| #[trigger] tail.ensures((), expected)
                && if !expected { code == 1 }
                   else { code <= 1 && calls.ensures((), code == 0) }
            }
        },
{
    if !legacy && !valid_rejection(status, empty, delivered()) {
        return 1;
    }
    let expected = tail();
    if !legacy && !expected {
        return 1;
    }
    if calls() { 0 } else { 1 }
}
}
#[cfg(not(verus_keep_ghost))]
pub use self::system::run;
#[cfg(not(verus_keep_ghost))]
mod system {
    use super::{Diagnostic, child_environment, child_status, command_failure, portable_receipt};
    use crate::development_check::{
        Entry, Missing, Progress, Step, after, after_install, check_source, checked_output,
        exit_status, first, native_inputs, route,
    };
    use std::env;
    use std::ffi::{OsStr, OsString};
    use std::fs::{self, File};
    use std::io::{self, Write};
    use std::os::unix::ffi::{OsStrExt, OsStringExt};
    #[cfg(not(test))]
    use std::os::unix::process::CommandExt;
    use std::os::unix::process::ExitStatusExt;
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

    // verus-boundary e4408595f0f034e385493d2ab998562a0bf9c6646a1d5a6beb4f27a85eff0583 Pass the low bytes of the OS exit and signal observations to child_status.
    fn status(s: ExitStatus) -> u8 {
        child_status(s.code().map(|n| n as u8), s.signal().map(|n| n as u8))
    }
    // verus-boundary 22c9a3f4b39463f909cae239b11f79eaf9e3a1730358e14e937057c32d40e72c Trim captured command bytes into an OS string.
    fn trim_lines(mut b: Vec<u8>) -> OsString {
        while b.last() == Some(&b'\n') {
            b.pop();
        }
        OsString::from_vec(b)
    }
    // verus-boundary 33c04b56fa770e621fbc21afad5d2fe34870ff36eb052d9f7a035a9613fca4a9 Render the OS error and truncate at the verified first marker.
    fn reason(e: &io::Error) -> String {
        let mut text = e.to_string();
        // A match begins with ASCII space, always a UTF-8 boundary.
        text.truncate(crate::verified_snapshot::reason_end(text.as_bytes()));
        text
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
        // verus-boundary e5ce4266eb2721cd479baa136a9b428aa73189687a65557999e3e357d0fc06ac Render the diagnostic and return the status selected by command_failure.
        fn error(&self, line: usize, name: &OsStr, e: io::Error, exec: bool) -> u8 {
            let (diagnostic, code) = command_failure(
                name.as_bytes(),
                e.kind() == io::ErrorKind::NotFound,
                exec,
                self.legacy,
            );
            let file = match diagnostic {
                Diagnostic::Command => {
                    return self.fail(
                        line,
                        format_args!("{}: command not found", name.to_string_lossy()),
                        code,
                    );
                }
                Diagnostic::Exec => {
                    return self.fail(
                        line,
                        format_args!("exec: {}: not found", name.to_string_lossy()),
                        code,
                    );
                }
                Diagnostic::FromCwd => env::current_dir().unwrap_or_default().join(name),
                Diagnostic::Path => PathBuf::from(name),
            };
            self.fail(
                line,
                format_args!("{}: {}", file.display(), reason(&e)),
                code,
            )
        }
        // verus-boundary 421a7ead295eeba3913af2b8a4f9bd85834b0c269dd3e9104147a0c03df2b5c1 Spawn a native command and read its exit status.
        fn run(&self, line: usize, c: &mut Command) -> u8 {
            #[cfg(not(test))]
            let result = c.status();
            #[cfg(test)]
            let result = tests::install(c);
            match result {
                Ok(s) => status(s),
                Err(e) => self.error(line, c.get_program(), e, false),
            }
        }
        // verus-boundary 1f870836db2d923fa7f0b1ee0a4f7d555d26016b607bba0958a8838bbafd73c3 Replace the process image or report the exec error.
        fn exec(&self, line: usize, c: &mut Command) -> u8 {
            #[cfg(not(test))]
            let e = c.exec();
            #[cfg(test)]
            let e = tests::check(c);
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

    // verus-boundary a7ccdf170c492aa370728587ae000a00289a1a2b4ec69dbdfc3abf5f15cfeea3 Project OS arguments and environment for route, after_install and check_source.
    pub fn run(kind: &OsStr, entry: &OsStr, major: &OsStr, args: &[OsString]) -> u8 {
        let (legacy, mode) = route(
            kind == "native",
            major.as_bytes(),
            args.len(),
            args.first().is_some_and(|s| s == "--native"),
            args.first().is_some_and(|s| s == "--linux-process-group"),
        );
        let site = Site { entry, legacy };
        match mode {
            None => native(&site, args),
            Some(Entry::Usage) => {
                eprintln!("usage: ./check.sh [--native|--linux-process-group]");
                2
            }
            Some(Entry::Scratch) => site.exec(
                12,
                Command::new("chrono-host-bootstrap")
                    .args(["native-scratch", "run", "/bin/bash", NATIVE_SCRIPT])
                    .arg(&args[0]),
            ),
            Some(Entry::Local) => {
                let rc = site.run(
                    5,
                    Command::new("/bin/sh").arg(".chrono-harness/ci/install.sh"),
                );
                after_install(
                    rc,
                    || {
                        let mut path = env::var_os("PWD").unwrap_or_default();
                        path.push("/.chrono-harness/bin:");
                        path.push(env::var_os("PATH")?);
                        Some(path)
                    },
                    |path| {
                        let value = env::var_os("CHRONO_CHECK_SOURCE");
                        let source = check_source(
                            value.as_deref(),
                            value.as_ref().is_some_and(|s| s.is_empty()),
                            OsStr::new("local"),
                        );
                        site.exec(
                            8,
                            Command::new(".chrono-harness/bin/chrono-harness")
                                .arg("check")
                                .env("PATH", path)
                                .env("CHRONO_CHECK_SOURCE", source),
                        )
                    },
                )
                .unwrap_or_else(|code| site.fail(6, "PATH: unbound variable", code))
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
        // verus-boundary ca34bbaabbc00d324df90ee188a79ed57929b711dd3468e0d488b40af21dddb8 Apply child_environment and set the fixed toolchain and target overrides.
        fn cmd(&self, n: impl AsRef<OsStr>) -> Command {
            let mut c = Command::new(n);
            c.env_remove("RUSTUP_TOOLCHAIN")
                .env("CARGO_TARGET_DIR", &self.target);
            let (tmp, offline) = child_environment(self.linux, self.offline, &self.scratch);
            if let Some(dir) = tmp {
                c.env("TMPDIR", dir);
            }
            if let Some(value) = offline {
                c.env("CARGO_NET_OFFLINE", value);
            }
            c
        }
        // verus-boundary aca68143f8a29edcc8dac5011486151fefdb5a30a6321d81db90edbde0a3192d Run the portable fixture and pass its file and command observations to portable_receipt.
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
            portable_receipt(
                site.legacy,
                rc,
                empty,
                || offline.join("delivered.jsonl").exists(),
                || {
                    let (_rc, last) = site.capture(
                        19,
                        self.cmd("tail")
                            .args(["-n", "1", "response.err"])
                            .current_dir(&offline)
                            .env("PWD", &offline),
                    );
                    last == "AssertionError: ('unexpected request', ['unrecorded'])"
                },
                || {
                    let (_rc, calls) = site.capture(
                        20,
                        self.cmd("cat")
                            .arg("calls.jsonl")
                            .current_dir(&offline)
                            .env("PWD", &offline),
                    );
                    calls == r#"{"args": ["unrecorded"], "stdin": ""}"#
                },
            )
        }
        // verus-boundary e0ba924e340b5b5cf6f4ab547234113331e6567a976dfce9240469a9517268f3 Execute the selected development_check step and consume checked_output from the graph and library tools.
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
                    match checked_output(rc, true) {
                        Ok(offline) => {
                            self.offline = offline;
                            0
                        }
                        Err(code) => {
                            eprintln!("unexpected source in the product or test dependency graph");
                            code
                        }
                    }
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
                    match checked_output(rc, stem) {
                        Ok(stem) => {
                            self.stem = stem;
                            0
                        }
                        Err(code) => {
                            eprintln!("E_VERUS_COVERAGE: native library was not identified");
                            code
                        }
                    }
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

    // verus-boundary 1dc7c719b072b4331c9efe755d17220c4c92ef9dc8cfe0099a182d6d17b1a747 Apply native_inputs to the assigned path and mode, then follow first and after.
    fn native(site: &Site<'_>, args: &[OsString]) -> u8 {
        let scratch = env::var_os("CHRONO_NATIVE_SCRATCH")
            .filter(|s| !s.is_empty())
            .map(PathBuf::from);
        let mode = args.first().map(|arg| arg == "--linux-process-group");
        let (scratch, linux) = match native_inputs(scratch, mode) {
            Ok(inputs) => inputs,
            Err(Missing::Scratch) => return site.fail(
                5,
                "CHRONO_NATIVE_SCRATCH: expected the directory allocated by chrono-host-bootstrap",
                1,
            ),
            Err(Missing::Mode) => return site.fail(23, "$1: unbound variable", 1),
        };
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

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn first_os_marker_delimits_the_reason() {
            for (message, expected) in [
                ("", ""),
                ("plain", "plain"),
                ("é\0雪 (os error 1) (os error 2)", "é\0雪"),
                (" (os error ", ""),
                (" (os error  (os error x", ""),
                ("雪 (os error ", "雪"),
                ("x (os error", "x (os error"),
                ("x (OS error 1)", "x (OS error 1)"),
                ("🦀\0尾", "🦀\0尾"),
            ] {
                assert_eq!(reason(&io::Error::other(message)), expected, "{message:?}");
            }
        }

        pub(super) fn install(cmd: &Command) -> io::Result<ExitStatus> {
            assert_eq!(cmd.get_current_dir(), None);
            assert_eq!(cmd.get_program(), "/bin/sh");
            assert_eq!(
                cmd.get_args().collect::<Vec<_>>(),
                [".chrono-harness/ci/install.sh"]
            );
            assert_eq!(cmd.get_envs().count(), 0);
            println!("installer");
            if env::var("CASE").unwrap() == "error" {
                return Err(io::Error::other("雪\0detail (os error 2) (os error 3)"));
            }
            let code = if env::var("CASE").unwrap() == "stop" {
                37
            } else {
                0
            };
            Ok(ExitStatus::from_raw(code << 8))
        }

        pub(super) fn check(cmd: &Command) -> io::Error {
            assert_eq!(cmd.get_current_dir(), None);
            assert_eq!(cmd.get_program(), ".chrono-harness/bin/chrono-harness");
            assert_eq!(cmd.get_args().collect::<Vec<_>>(), ["check"]);
            let vars = cmd.get_envs().collect::<std::collections::BTreeMap<_, _>>();
            assert_eq!(vars.len(), 2);
            let (path, source) = match env::var("CASE").unwrap().as_str() {
                "raw" => (
                    b"p\xff/.chrono-harness/bin:o\xfe".as_slice(),
                    b"s\xff".as_slice(),
                ),
                "empty" => (b"/.chrono-harness/bin:".as_slice(), b"local".as_slice()),
                _ => (b"p/.chrono-harness/bin:old".as_slice(), b"local".as_slice()),
            };
            assert_eq!(vars[OsStr::new("PATH")].unwrap().as_bytes(), path);
            assert_eq!(
                vars[OsStr::new("CHRONO_CHECK_SOURCE")].unwrap().as_bytes(),
                source
            );
            println!("checker");
            match env::var("CASE").unwrap().as_str() {
                "success" => std::process::exit(0),
                "failed-check" => std::process::exit(42),
                _ => io::Error::from_raw_os_error(libc::ENOENT),
            }
        }

        #[test]
        fn public_local_first_failure() {
            if let Ok(major) = env::var("PR_TEST_LOCAL_MAJOR") {
                let code = run(
                    OsStr::new("public"),
                    OsStr::new("driver"),
                    OsStr::new(&major),
                    &[],
                );
                std::process::exit(i32::from(code));
            }
            let root = tempfile::tempdir().unwrap();
            let missing = format!(
                "driver: line 8: {}/.chrono-harness/bin/chrono-harness: No such file or directory\n",
                root.path().canonicalize().unwrap().display()
            );
            for (case, major, code, stderr, checked) in [
                ("stop", "5", 37, "", false),
                (
                    "error",
                    "3",
                    126,
                    "driver: line 5: /bin/sh: 雪\0detail\n",
                    false,
                ),
                (
                    "no-path",
                    "3",
                    1,
                    "driver: line 6: PATH: unbound variable\n",
                    false,
                ),
                ("default", "5", 127, missing.as_str(), true),
                ("empty", "3", 1, missing.as_str(), true),
                ("raw", "03", 127, missing.as_str(), true),
                ("success", "3", 0, "", true),
                ("failed-check", "5", 42, "", true),
            ] {
                let mut cmd = Command::new(env::current_exe().unwrap());
                cmd.args([
                    "--exact",
                    "development_command::system::tests::public_local_first_failure",
                    "--nocapture",
                ])
                .current_dir(root.path())
                .env_clear()
                .env("PR_TEST_LOCAL_MAJOR", major)
                .env("CASE", case);
                match case {
                    "default" | "success" | "failed-check" => {
                        cmd.env("PWD", "p").env("PATH", "old");
                    }
                    "empty" => {
                        cmd.env("PATH", "").env("CHRONO_CHECK_SOURCE", "");
                    }
                    "raw" => {
                        cmd.env("PWD", OsStr::from_bytes(b"p\xff"))
                            .env("PATH", OsStr::from_bytes(b"o\xfe"))
                            .env("CHRONO_CHECK_SOURCE", OsStr::from_bytes(b"s\xff"));
                    }
                    _ => {}
                }
                let out = cmd.output().unwrap();
                assert_eq!(out.status.code(), Some(code), "{case}: {out:?}");
                assert_eq!(out.stderr, stderr.as_bytes(), "{case}");
                let stdout = String::from_utf8(out.stdout).unwrap();
                if checked {
                    assert!(
                        stdout.ends_with("installer\nchecker\n"),
                        "{case}: {stdout:?}"
                    );
                }
                assert_eq!(stdout.matches("installer").count(), 1, "{case}");
                assert_eq!(
                    stdout.matches("checker").count(),
                    usize::from(checked),
                    "{case}"
                );
            }
        }
    }
}
