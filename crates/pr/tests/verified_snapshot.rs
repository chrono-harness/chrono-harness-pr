//! PR snapshot classification boundaries are independently exercised in Rust and Verus.
#![allow(unexpected_cfgs)]
#![cfg_attr(verus_keep_ghost, feature(proc_macro_hygiene))]

#[path = "../../../.chrono-harness/setup_check_retention.rs"]
mod retention;

#[cfg(not(verus_keep_ghost))]
#[test]
fn retention_preserves_edits_and_rejects_links_before_staging() {
    use std::{fs, os::unix::fs::symlink};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("retention.json");
    let install = || {
        retention::setup(
            &path,
            |_| panic!("unexpected staging"),
            |_, _| panic!(),
            || false,
        )
    };
    fs::write(&path, "custom data").unwrap();
    assert_eq!(install(), Ok(()));
    assert_eq!(fs::read(&path).unwrap(), b"custom data");
    fs::remove_file(&path).unwrap();
    let target = dir.path().join("other");
    symlink(&target, &path).unwrap();
    assert_eq!(install(), Err(1));
    fs::write(&target, "custom data").unwrap();
    assert_eq!(install(), Err(1));
    fs::remove_file(&path).unwrap();
    fs::create_dir(&path).unwrap();
    assert_eq!(install(), Err(1));
}

#[cfg(not(verus_keep_ghost))]
#[test]
fn retention_stages_once_and_cleans_up_after_competition_or_interruption() {
    use std::{fs, os::unix::fs::PermissionsExt};
    for outcome in ["linked", "competitor", "interrupted", "refused"] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("retention.json");
        let stage = dir.path().join("stage");
        let result = retention::setup(
            &path,
            |parent| {
                assert_eq!(parent, dir.path());
                fs::write(&stage, b"").unwrap();
                fs::set_permissions(&stage, fs::Permissions::from_mode(0o600)).unwrap();
                Ok(stage.clone())
            },
            |source, destination| {
                assert_eq!(source, stage);
                assert_eq!(destination, path);
                assert!(!path.exists());
                match outcome {
                    "linked" => fs::hard_link(source, destination).is_ok(),
                    "competitor" => {
                        fs::write(destination, b"winner").unwrap();
                        false
                    }
                    "refused" => false,
                    _ => panic!("unexpected publication"),
                }
            },
            || outcome == "interrupted",
        );
        assert!(!stage.exists());
        match outcome {
            "linked" => {
                assert_eq!(result, Ok(()));
                assert_eq!(
                    fs::metadata(&path).unwrap().permissions().mode() & 0o777,
                    0o600
                );
                let v: serde_json::Value =
                    serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
                assert_eq!(v["schema"], "chrono-output-retention/v2");
                assert_eq!(v["keep_seconds"], 86400);
            }
            "competitor" => {
                assert_eq!(result, Ok(()));
                assert_eq!(fs::read(path).unwrap(), b"winner");
            }
            _ => {
                assert_eq!(result, Err(1));
                assert!(!path.exists());
            }
        }
    }
}

#[cfg(not(verus_keep_ghost))]
#[test]
fn retention_interruptions_observe_each_phase_and_remove_only_the_stage() {
    use std::{cell::Cell, fs};
    for stop in 1..=3 {
        let dir = tempfile::tempdir().unwrap();
        let policy = dir.path().join("policy");
        let stage = dir.path().join("stage");
        let reads = Cell::new(0);
        let result = retention::setup(
            &policy,
            |_| {
                fs::write(&stage, b"empty").unwrap();
                Ok(stage.clone())
            },
            |src, dst| {
                assert_eq!((stop, reads.get()), (3, 2));
                fs::hard_link(src, dst).unwrap();
                true
            },
            || {
                let n = reads.get() + 1;
                reads.set(n);
                let bytes = fs::read(&stage).unwrap();
                if n == 1 {
                    assert_eq!(bytes, b"empty");
                } else {
                    let data: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
                    assert_eq!(data["keep_seconds"], 86400);
                }
                assert_eq!(policy.exists(), n >= 3);
                n >= stop
            },
        );
        assert_eq!(result, Err(1), "interrupted at observation {stop}");
        assert_eq!(reads.get(), if stop == 3 { 4 } else { stop });
        assert!(!stage.exists());
        assert_eq!(policy.is_file(), stop == 3);
    }
}

#[cfg(not(verus_keep_ghost))]
#[test]
fn retention_stage_and_write_errors_stop_before_publication() {
    use std::{cell::Cell, os::unix::fs::symlink};
    let dir = tempfile::tempdir().unwrap();
    let policy = dir.path().join("policy");
    let stage = dir.path().join("stage");
    let refused = retention::setup(&policy, |_| Err(37), |_, _| panic!(), || panic!());
    assert_eq!(refused, Err(37));
    let reads = Cell::new(0);
    let failed = retention::setup(
        &policy,
        |_| {
            symlink(dir.path().join("missing/target"), &stage).unwrap();
            Ok(stage.clone())
        },
        |_, _| panic!("published despite write error"),
        || {
            reads.set(reads.get() + 1);
            false
        },
    );
    assert_eq!(failed, Err(1));
    assert_eq!(reads.get(), 1);
    assert_eq!(
        stage.symlink_metadata().unwrap_err().kind(),
        std::io::ErrorKind::NotFound
    );
    assert!(!policy.exists());
}

#[cfg(not(verus_keep_ghost))]
#[test]
fn retention_competing_paths_and_cleanup_errors_preserve_the_install_result() {
    use std::{fs, os::unix::fs::symlink};
    for regular in [true, false] {
        for replaced in [true, false] {
            let dir = tempfile::tempdir().unwrap();
            let policy = dir.path().join("policy");
            let winner = dir.path().join("winner");
            let stage = dir.path().join("stage");
            let result = retention::setup(
                &policy,
                |_| Ok(stage.clone()),
                |src, dst| {
                    if regular {
                        fs::write(&winner, b"custom").unwrap();
                    } else {
                        fs::create_dir(&winner).unwrap();
                    }
                    symlink(&winner, dst).unwrap();
                    fs::remove_file(src).unwrap();
                    if replaced {
                        fs::create_dir(src).unwrap();
                    }
                    false
                },
                || false,
            );
            assert_eq!(result, if regular { Ok(()) } else { Err(1) });
            assert_eq!(fs::read_link(&policy).unwrap(), winner);
            if regular {
                assert_eq!(fs::read(&winner).unwrap(), b"custom");
            } else {
                assert!(winner.is_dir());
            }
            assert_eq!(stage.is_dir(), replaced);
        }
    }
}

#[cfg(verus_keep_ghost)]
#[path = "../src/development_check.rs"]
mod check_command;
#[cfg(verus_keep_ghost)]
#[path = "../src/development_command.rs"]
mod check_process;
#[cfg(verus_keep_ghost)]
#[path = "../src/bin/development-check.rs"]
mod checkout_launcher;
#[cfg(verus_keep_ghost)]
#[path = "development_commands.rs"]
mod command_mocks;

#[cfg(verus_keep_ghost)]
#[path = "../../../.github/release/native/src/bin/build-release.rs"]
mod release_build;
#[allow(dead_code)]
#[path = "../../../.github/release/native/src/policy.rs"]
mod release_command_policy;

#[cfg(not(verus_keep_ghost))]
use preview_calls::{Commands, PlanJudge, Reply};

#[cfg(all(not(verus_keep_ghost), feature = "test-gh"))]
#[path = "../../../.github/release/native/src"]
mod extension_calls {
    use super::{Commands, PlanJudge, release_command_policy as policy};
    use serde_json::{Value, json};
    use std::{
        cell::RefCell,
        path::{Path, PathBuf},
    };

    // Compile the actual entrypoints with Rust stand-ins for PyO3 and the two pinned libraries.
    macro_rules! wrap_pyfunction {
        ($name:ident, $module:expr) => {{
            $module
                .0
                .step(concat!("wrap ", stringify!($name)))
                .map(|_| stringify!($name))
        }};
    }
    #[path = "lib.rs"]
    mod entry;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    struct PyErr(&'static str);
    type PyResult<T> = Result<T, PyErr>;
    type Caught = Option<(PyErr, Option<&'static str>)>;
    #[derive(Default)]
    struct Case {
        log: RefCell<Vec<String>>,
        fail: &'static str,
        config: Value,
        error: Option<Value>,
        judge: Caught,
        transport: Caught,
        shown: RefCell<Option<(Value, Option<(PyErr, Vec<String>)>)>>,
    }
    impl Case {
        fn step(&self, name: &str) -> PyResult<()> {
            self.log.borrow_mut().push(name.to_owned());
            if self.fail == name {
                Err(PyErr(self.fail))
            } else {
                Ok(())
            }
        }
        fn run(&self, plan: bool) -> PyResult<i32> {
            entry::run(Python(self), plan, "entry".into(), "sources".into())
        }
    }
    #[derive(Clone, Copy)]
    struct Python<'a>(&'a Case);
    struct Bound<'a, T>(&'a Case, T);
    struct PyModule;
    struct PyAny;
    impl Bound<'_, PyModule> {
        fn add_function(&self, name: &str) -> PyResult<()> {
            self.0.step(&format!("add {name}"))
        }
    }
    #[test]
    fn registration_stops_at_the_first_wrap_or_add_failure() {
        let order = ["wrap verify", "add verify", "wrap run", "add run"];
        for n in 0..=order.len() {
            let fail = order.get(n).copied().unwrap_or("");
            let case = Case {
                fail,
                ..Case::default()
            };
            let result = entry::pr_release(&Bound(&case, PyModule));
            assert_eq!(
                result,
                if fail.is_empty() {
                    Ok(())
                } else {
                    Err(PyErr(fail))
                }
            );
            assert_eq!(*case.log.borrow(), order[..(n + 1).min(order.len())]);
        }
    }

    mod external_judge {
        use super::*;
        pub(super) struct ExternalJudge<'a> {
            pub(super) py: Python<'a>,
            pub(super) caught: Caught,
        }
    }
    mod publication_commands {
        use super::*;
        pub(super) struct PublicationCommands<'a, 'b>(
            pub(super) Python<'a>,
            pub(super) &'b mut Caught,
        );
        impl<'a, 'b> PublicationCommands<'a, 'b> {
            pub(super) fn new(py: Python<'a>, error: &'b mut Caught) -> Self {
                Self(py, error)
            }
        }
    }
    use external_judge::ExternalJudge;
    use publication_commands::PublicationCommands;
    struct Failure(Value);
    impl Failure {
        fn diagnostic(&self) -> Value {
            self.0.clone()
        }
    }
    fn host(
        name: &str,
        commands: &mut PublicationCommands<'_, '_>,
        judge: &mut ExternalJudge<'_>,
    ) -> Result<(), Failure> {
        let case = judge.py.0;
        assert!(std::ptr::eq(case, commands.0.0));
        assert!(judge.caught.is_none() && commands.1.is_none());
        case.step(name).unwrap();
        judge.caught = case.judge;
        *commands.1 = case.transport;
        match &case.error {
            None => Ok(()),
            Some(value) => Err(Failure(value.clone())),
        }
    }
    mod template_plan {
        pub(super) mod host {
            use super::super::*;
            pub(in super::super) fn run_original(
                mut c: PublicationCommands<'_, '_>,
                j: &mut ExternalJudge<'_>,
            ) -> Result<(), Failure> {
                host("plan", &mut c, j)
            }
        }
    }
    mod template_publish {
        pub(super) mod host {
            use super::super::*;
            pub(in super::super) fn run_original(
                c: &mut PublicationCommands<'_, '_>,
                j: &mut ExternalJudge<'_>,
            ) -> Result<(), Failure> {
                host("publish", c, j)
            }
        }
    }
    mod component_cli {
        // Distinct sentinels detect adapters that manufacture a status.
        pub(super) fn public_result(success: bool) -> i32 {
            if success { 40 } else { 41 }
        }
    }
    struct Exception<'a>(Python<'a>, PyErr);
    impl PyErr {
        fn value(self, py: Python<'_>) -> Exception<'_> {
            Exception(py, self)
        }
        fn traceback(self, _: Python<'_>) -> Self {
            self
        }
    }
    impl Exception<'_> {
        fn setattr(&self, key: &str, original: PyErr) -> PyResult<()> {
            assert_eq!((key, original), ("__traceback__", self.1));
            self.0.0.step(original.0)
        }
    }
    mod release_diagnostics {
        use super::*;
        pub(super) fn display_value(
            py: Python<'_>,
            entry: &Path,
            sources: Option<&Path>,
            value: Value,
            cause: Option<(&PyErr, &[&str])>,
        ) -> PyResult<()> {
            assert_eq!(
                (entry, sources),
                (Path::new("entry"), Some(Path::new("sources")))
            );
            let cause =
                cause.map(|(e, frames)| (*e, frames.iter().map(|s| s.to_string()).collect()));
            assert!(py.0.shown.replace(Some((value, cause))).is_none());
            py.0.step("display")
        }
    }
    #[test]
    fn route_output_replaces_the_judge_pair_only_at_the_tail() {
        for (site, frames, expected) in [
            (
                Some("route.output"),
                json!(["event.route", "route.judge", "judge.raise"]),
                vec!["event.route", "route.output"],
            ),
            (
                Some("route.output"),
                json!(["route.judge", 2, "route.judge", false]),
                vec!["route.judge", "route.output"],
            ),
            (
                Some("judge.spawn"),
                json!(["route.judge", "judge.raise"]),
                vec!["route.judge", "judge.spawn"],
            ),
            (
                None,
                json!(["judge.raise", "judge.raise"]),
                vec!["judge.raise"],
            ),
            (None, json!(null), vec![]),
        ] {
            let value = json!({"message":"original","frames":frames});
            let case = Case {
                error: Some(value.clone()),
                judge: Some((PyErr("judge"), site)),
                transport: Some((PyErr("transport"), Some("request.open"))),
                ..Case::default()
            };
            assert_eq!(case.run(true), Ok(41));
            assert_eq!(*case.log.borrow(), ["plan", "judge", "display"]);
            assert_eq!(
                case.shown.into_inner(),
                Some((
                    value,
                    Some((
                        PyErr("judge"),
                        expected.into_iter().map(String::from).collect()
                    ))
                ))
            );
        }
    }
    #[test]
    fn host_status_and_first_python_failure_are_preserved() {
        for (plan, name) in [(true, "plan"), (false, "publish")] {
            let case = Case {
                judge: Some((PyErr("unused"), None)),
                ..Case::default()
            };
            assert_eq!(case.run(plan), Ok(40));
            assert_eq!(*case.log.borrow(), [name]);
        }
        let value = json!({"frames":["start"],"class":"failure"});
        for fail in ["transport", "display", ""] {
            let case = Case {
                error: Some(value.clone()),
                transport: Some((PyErr("transport"), Some("request.open"))),
                fail,
                ..Case::default()
            };
            assert_eq!(
                case.run(false),
                if fail.is_empty() {
                    Ok(41)
                } else {
                    Err(PyErr(fail))
                }
            );
            if fail == "transport" {
                assert_eq!(*case.log.borrow(), ["publish", "transport"]);
                assert!(case.shown.into_inner().is_none());
            } else {
                assert_eq!(*case.log.borrow(), ["publish", "transport", "display"]);
                assert_eq!(
                    case.shown.into_inner(),
                    Some((
                        value.clone(),
                        Some((
                            PyErr("transport"),
                            vec!["start".into(), "request.open".into()]
                        ))
                    ))
                );
            }
        }
        let case = Case {
            error: Some(value.clone()),
            fail: "display",
            ..Case::default()
        };
        assert_eq!(case.run(false), Err(PyErr("display")));
        assert_eq!(*case.log.borrow(), ["publish", "display"]);
        assert_eq!(case.shown.into_inner(), Some((value, None)));
    }

    struct PyAssertionError;
    impl PyAssertionError {
        fn new_err(message: String) -> PyErr {
            assert!(!message.is_empty());
            PyErr("preview")
        }
    }
    struct PyDict(RefCell<Value>);
    impl PyDict {
        fn new(_: Python<'_>) -> Self {
            Self(RefCell::new(json!({})))
        }
        fn set_item(&self, key: &str, value: impl ToString) -> PyResult<()> {
            self.0.borrow_mut()[key] = json!(value.to_string());
            Ok(())
        }
    }
    struct Object<'a>(&'a Case, Value);
    impl<'a> Python<'a> {
        fn import(self, name: &str) -> PyResult<Object<'a>> {
            self.0.step(name)?;
            Ok(Object(self.0, json!(name)))
        }
    }
    impl<'a> Object<'a> {
        fn getattr(&self, name: &str) -> PyResult<Self> {
            assert!(matches!(
                (self.1.as_str(), name),
                (Some("os"), "X_OK") | (Some("pathlib"), "Path")
            ));
            Ok(Self(self.0, json!(name)))
        }
        fn call1(&self, (path,): (PathBuf,)) -> PyResult<Self> {
            assert_eq!(self.1, "Path");
            assert_eq!(
                path,
                Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.chrono-harness/release.json")
            );
            Ok(Self(self.0, json!("config")))
        }
        fn call_method0(&self, key: &str) -> PyResult<Self> {
            assert_eq!((&self.1, key), (&json!("config"), "read_text"));
            Ok(Self(self.0, json!(self.0.config.to_string())))
        }
        fn get_item(&self, key: &str) -> PyResult<Self> {
            self.0.step(key)?;
            Ok(Self(
                self.0,
                self.1.get(key).ok_or(PyErr("missing"))?.clone(),
            ))
        }
        fn extract<T: From<String>>(&self) -> PyResult<T> {
            Ok(T::from(self.1.as_str().ok_or(PyErr("type"))?.to_owned()))
        }
        fn is_instance_of<T: 'static>(&self) -> bool {
            assert_eq!(
                std::any::TypeId::of::<T>(),
                std::any::TypeId::of::<PyDict>()
            );
            self.1.is_object()
        }
    }
    trait Method<A> {
        type Reply;
        fn call_method1(&self, name: &str, args: A) -> PyResult<Self::Reply>;
    }
    impl<'a> Method<(Object<'a>,)> for Object<'a> {
        type Reply = Self;
        fn call_method1(&self, name: &str, (data,): (Object<'a>,)) -> PyResult<Self> {
            assert_eq!((&self.1, name), (&json!("json"), "loads"));
            Ok(Self(
                self.0,
                serde_json::from_str(data.1.as_str().unwrap()).unwrap(),
            ))
        }
    }
    impl<'a> Method<(&Object<'_>,)> for Object<'a> {
        type Reply = Self;
        fn call_method1(&self, name: &str, (data,): (&Object<'_>,)) -> PyResult<Self> {
            assert_eq!((&self.1, name), (&json!("json"), "dumps"));
            self.0.step("dumps")?;
            Ok(Self(self.0, json!(data.1.to_string())))
        }
    }
    impl Method<(PathBuf, Object<'_>)> for Object<'_> {
        type Reply = bool;
        fn call_method1(&self, name: &str, (file, mode): (PathBuf, Object<'_>)) -> PyResult<bool> {
            assert_eq!(
                (&self.1, name, mode.1),
                (&json!("os"), "access", json!("X_OK"))
            );
            let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
            self.0
                .step(file.strip_prefix(root).unwrap().to_str().unwrap())?;
            Ok(file.is_file())
        }
    }
    impl Method<(bool,)> for Bound<'_, PyAny> {
        type Reply = ();
        fn call_method1(&self, name: &str, (ok,): (bool,)) -> PyResult<()> {
            assert_eq!(name, "assertTrue");
            self.0.step("assertTrue")?;
            ok.then_some(()).ok_or(PyErr("false"))
        }
    }
    impl Method<(Object<'_>, &str)> for Bound<'_, PyAny> {
        type Reply = ();
        fn call_method1(&self, name: &str, (field, expected): (Object<'_>, &str)) -> PyResult<()> {
            assert_eq!(name, "assertEqual");
            self.0.step(expected)?;
            (field.1 == expected).then_some(()).ok_or(PyErr("mismatch"))
        }
    }
    impl Method<(PyDict, PyDict)> for Bound<'_, PyAny> {
        type Reply = ();
        fn call_method1(&self, name: &str, (actual, expected): (PyDict, PyDict)) -> PyResult<()> {
            assert_eq!(name, "assertEqual");
            self.0.step("fields")?;
            (actual.0 == expected.0)
                .then_some(())
                .ok_or(PyErr("fields"))
        }
    }

    struct Github<'a> {
        commands: &'a mut policy::Api,
    }
    struct Plan(Vec<(&'static str, String)>);
    impl Plan {
        fn fields(&self) -> &[(&'static str, String)] {
            &self.0
        }
    }
    impl Github<'_> {
        fn plan_with_judge(
            &mut self,
            repo: &str,
            event: &Value,
            name: &str,
            sha: &str,
            config: Option<&Value>,
            judge: &mut policy::Judge,
        ) -> Result<Plan, String> {
            let config = config.unwrap();
            let run = &event["workflow_run"];
            assert_eq!(repo, "chrono-harness/chrono-harness-pr");
            assert_eq!(name, "workflow_run");
            assert_eq!(sha, "a".repeat(40));
            assert_eq!(
                event,
                &json!({"repository":{"full_name":repo},"workflow_run":{"head_sha":sha,"head_branch":"dev","run_number":15}})
            );
            assert_eq!(judge.promotion(json!({"kind":"event","repository":repo,"event_name":name,
                "event":{"repository":event["repository"],"ref":null,"workflow_run":{"head_branch":"dev"}}}))?,"dev");
            assert_eq!(
                judge.promotion(json!({"kind":"version-policy","config":config}))?,
                false
            );
            judge.run(json!({"run":run,"repository":repo,"branch":"dev","workflow":config["check"]["file"],"sha":sha}))?;
            let stable = format!("v{}", config["version"].as_str().unwrap());
            let mut read = |path: String| -> Result<Value, String> {
                let reply = self
                    .commands
                    .execute("gh", &["api".into(), format!("repos/{repo}/{path}")])?;
                assert_eq!(reply.exit, 0);
                Ok(serde_json::from_slice(&reply.stdout).unwrap())
            };
            let comparison = read(format!("compare/{sha}...dev"))?;
            assert_eq!(comparison, json!({"status":"identical"}));
            judge.promotion(json!({"kind":"contains","comparison":comparison}))?;
            let refs = read(format!("git/matching-refs/tags/{stable}"))?;
            assert_eq!(refs, json!([]));
            assert_eq!(
                judge.promotion(json!({"kind":"tag","tag":stable,"refs":refs}))?,
                false
            );
            Ok(Plan(vec![
                ("mode", "preview".into()),
                ("sha", sha.to_owned()),
                ("tag", format!("{stable}-alpha.15")),
            ]))
        }
    }
    #[test]
    fn installed_recipe_and_string_launcher_reach_both_assertions() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        for (build, launcher) in [
            (None, ".chrono-harness/build-release.sh"),
            (Some(json!("check.sh")), "check.sh"),
        ] {
            let mut config: Value =
                serde_json::from_str(include_str!("../../../.chrono-harness/release.json"))
                    .unwrap();
            if let Some(value) = build {
                config["build"] = value;
            } else {
                // #221 replayed the builder on both hosts. #447 ran test_plan.py
                // from the f72d57c7 source package with these four Python inputs.
                for (path, source, expected) in [
                    (
                        launcher,
                        super::shipped_source_builder(),
                        "d96bbf96adea305356d6d4649001530adf5c118aec960c8466840c4f54c1b12e",
                    ),
                    (
                        ".github/release/plan.py",
                        super::shipped_release_plan(),
                        "e3f20bef2c6c28711192d681017a3fa8afe99c00030d100055fcf13b84b21d56",
                    ),
                    (
                        ".github/release/publish.py",
                        super::shipped_release_publish(),
                        "2148d85601337f75cec2d3d25d8118a494655036bdf4597a17341c6dd745ea80",
                    ),
                    (
                        ".github/release/release_command.py",
                        super::shipped_release_command(),
                        "a8c82ee9e7a785dc15f8ed7a304dfb0dc818d191fdde73cd61eb7daeab13678c",
                    ),
                    (
                        ".github/release/test_plan.py",
                        super::shipped_release_test_plan(),
                        "439440ee1c3c6430d711fca4e2d862ad5a6c41d9b9a836bae0528408b1287f6a",
                    ),
                ] {
                    assert_eq!(super::launcher_digest(source), expected, "{path}");
                    assert_eq!(
                        std::fs::read_to_string(root.join(path)).unwrap(),
                        source,
                        "{path}"
                    );
                }
            }
            let case = Case {
                config,
                ..Case::default()
            };
            assert_eq!(
                entry::verify(Python(&case), &Bound(&case, PyAny), root.clone()),
                Ok(())
            );
            let log = case.log.borrow();
            assert!(log.contains(&launcher.to_owned()));
            assert_eq!(
                log.contains(&"cargo_manifest".to_owned()),
                launcher == ".chrono-harness/build-release.sh"
            );
            assert!(log.ends_with(&["fields".into(), "assertTrue".into()]));
        }
    }
    #[test]
    fn wrong_product_or_workflow_never_reaches_the_preview() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        for (key, value, expected, last) in [
            ("kind", json!("copier"), "mismatch", "binary"),
            ("binary", json!("other"), "mismatch", "chrono-pr"),
            ("check", json!({"file":"."}), "false", "assertTrue"),
        ] {
            let mut config: Value =
                serde_json::from_str(include_str!("../../../.chrono-harness/release.json"))
                    .unwrap();
            config[key] = value;
            let case = Case {
                config,
                fail: "dumps",
                ..Case::default()
            };
            assert_eq!(
                entry::verify(Python(&case), &Bound(&case, PyAny), root.clone()),
                Err(PyErr(expected))
            );
            assert_eq!(case.log.borrow().last().unwrap(), last);
        }
    }
    #[test]
    fn earlier_recipe_failure_stops_later_checks() {
        for (build, fail, expected, last) in [
            (
                json!({"cargo_manifest":".github"}),
                "os",
                "false",
                "assertTrue",
            ),
            (json!({}), "os", "missing", "cargo_manifest"),
            (json!(true), "os", "type", "build"),
            (json!(".github"), "check", "false", "assertTrue"),
            (json!("check.sh"), "dumps", "dumps", "dumps"),
            (json!("check.sh"), "fields", "fields", "fields"),
        ] {
            let mut config: Value =
                serde_json::from_str(include_str!("../../../.chrono-harness/release.json"))
                    .unwrap();
            config["build"] = build;
            let case = Case {
                config,
                fail,
                ..Case::default()
            };
            let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
            assert_eq!(
                entry::verify(Python(&case), &Bound(&case, PyAny), root),
                Err(PyErr(expected))
            );
            assert_eq!(case.log.borrow().last().unwrap(), last);
        }
    }
}
#[cfg(not(verus_keep_ghost))]
mod preview_calls {
    use super::release_command_policy::{Api, Judge};
    use serde_json::{Value, json};

    // The extension supplies the Host Release traits. Exercise its implementations here
    // without linking Python or invoking any external program.
    pub(super) trait PlanJudge {
        fn promotion(&mut self, request: Value) -> Result<Value, String>;
        fn run(&mut self, request: Value) -> Result<(), String>;
        fn other(&mut self, _: &str, _: Value) -> Result<Value, String> {
            panic!("unexpected preview call")
        }
    }

    #[derive(Debug)]
    pub(super) struct Reply {
        pub exit: i32,
        pub stdout: Vec<u8>,
    }

    pub(super) trait Commands {
        fn execute(&mut self, program: &str, args: &[String]) -> Result<Reply, String>;
        fn body(&mut self, value: &Value) -> Result<String, String>;
    }

    #[test]
    fn judge_consumes_each_request_once_even_on_mismatch() {
        let promotion = "template-promotion-v1";
        let run = "template-run-v1";
        let mut judge = Judge(
            [
                (promotion, json!("event"), json!("dev")),
                (promotion, json!(2), json!(false)),
                (promotion, json!(3), json!("never")),
                (run, json!(8), json!("never")),
                (run, json!(4), json!("unused")),
                (promotion, json!(5), json!(null)),
                (promotion, json!(6), json!(false)),
            ]
            .into(),
        );
        assert_eq!(judge.promotion(json!("event")), Ok(json!("dev")));
        assert_eq!(
            judge.promotion(json!(9)).unwrap_err(),
            "expected template-promotion-v1 2, received template-promotion-v1 9"
        );
        assert_eq!(
            judge.run(json!(3)).unwrap_err(),
            "expected template-promotion-v1 3, received template-run-v1 3"
        );
        assert_eq!(
            judge.run(json!(7)).unwrap_err(),
            "expected template-run-v1 8, received template-run-v1 7"
        );
        assert_eq!(judge.run(json!(4)), Ok(()));
        assert_eq!(judge.promotion(json!(5)), Ok(json!(null)));
        assert_eq!(judge.promotion(json!(6)), Ok(json!(false)));
        assert!(judge.0.is_empty());
        assert_eq!(
            judge.run(json!(6)).unwrap_err(),
            "unexpected release command template-run-v1"
        );
    }

    #[test]
    fn api_requires_exact_reads_and_never_writes() {
        let args = ["api".to_owned(), "refs".to_owned()];
        for (tool, argv) in [
            ("git", args.to_vec()),
            ("gh", vec![]),
            ("gh", vec!["api".to_owned()]),
            ("gh", vec!["api".to_owned(), "other".to_owned()]),
            ("gh", vec!["bad".to_owned(), "refs".to_owned()]),
            (
                "gh",
                vec!["api".to_owned(), "refs".to_owned(), "--include".to_owned()],
            ),
        ] {
            let mut api = Api([
                ("refs".to_owned(), json!(false)),
                ("compare".to_owned(), json!({"status":"identical"})),
            ]
            .into());
            assert_eq!(
                api.body(&json!([1])).unwrap_err(),
                "release plan unexpectedly attempted to write [1]"
            );
            assert_eq!(api.0.len(), 2);
            assert_eq!(
                api.execute(tool, &argv).unwrap_err(),
                format!("expected gh api refs, received {tool} {argv:?}")
            );
            let reply = api
                .execute("gh", &["api".into(), "compare".into()])
                .unwrap();
            assert_eq!(reply.exit, 0);
            assert_eq!(reply.stdout, br#"{"status":"identical"}"#);
            assert!(api.0.is_empty());
            assert_eq!(
                api.execute("gh", &args).unwrap_err(),
                r#"unexpected API request gh ["api", "refs"]"#
            );
        }
    }

    #[test]
    fn preview_stops_at_the_first_failure() {
        use super::release_command_policy::{api_read, finish_preview, preview_fields};

        let args = ["api".to_owned(), "refs".to_owned()];
        assert_eq!(
            api_read("gh", &args, "tags", || -> Result<(), u8> {
                panic!("encoded an unexpected response")
            }),
            None
        );
        assert_eq!(
            api_read("gh", &args, "refs", || Err::<(), _>(17)),
            Some(Err(17))
        );
        let (mode, sha, tag) = preview_fields("commit", "v0.3.0");
        assert_eq!(
            (mode, sha, tag.as_str()),
            ("preview", "commit", "v0.3.0-alpha.15")
        );
        assert_eq!(
            finish_preview(Err(41), 1, 1, |_| panic!("asserted twice")),
            Err(41)
        );
        for (api, judge, expected) in [(0, 0, true), (1, 0, false), (0, 1, false), (1, 1, false)] {
            let result = finish_preview(Ok(()), api, judge, |empty| {
                assert_eq!(empty, expected);
                Err(42)
            });
            assert_eq!(result, Err(42));
        }
    }
}

#[cfg(not(verus_keep_ghost))]
#[path = "../../../.github/release/native/src"]
mod judge_calls {
    // Exercise the production adapter with a Rust subprocess and JSON double.
    #[path = "external_judge.rs"]
    mod external_judge;
    use super::{PlanJudge, release_command_policy as policy};
    use external_judge::ExternalJudge;
    mod prelude {
        pub(super) use super::{PyErr, PyResult, Python};
    }
    use serde_json::Value;
    use serde_json::json;
    use std::cell::{Cell, RefCell};

    pub(super) trait PublishJudge {
        fn judge(&mut self, command: &str, request: Value) -> Result<Value, String>;
    }

    pub(super) type PyErr = &'static str;
    pub(super) type PyResult<T> = Result<T, PyErr>;

    struct Call {
        command: &'static str,
        input: Value,
        code: PyResult<i32>,
        stdout: Option<&'static str>,
        stderr: Option<&'static str>,
        invoked: Cell<bool>,
        read: Cell<Option<&'static str>>,
    }

    #[derive(Clone, Copy)]
    pub(super) struct Python<'a>(&'a Call);

    pub(super) struct PyDict(RefCell<Value>);

    impl PyDict {
        pub(super) fn new(_: Python<'_>) -> Self {
            Self(RefCell::new(json!({})))
        }

        pub(super) fn set_item(&self, key: &str, value: impl Into<Value>) -> PyResult<()> {
            self.0.borrow_mut()[key] = value.into();
            Ok(())
        }
    }

    pub(super) struct Module<'a>(&'a Call, &'static str);
    pub(super) struct Child<'a>(&'a Call);
    pub(super) struct Text(String);

    impl From<Text> for Value {
        fn from(text: Text) -> Self {
            Self::String(text.0)
        }
    }

    impl Text {
        pub(super) fn call_method0(&self, method: &str) -> PyResult<Self> {
            assert_eq!(method, "strip");
            Ok(Self(self.0.trim().to_owned()))
        }
        pub(super) fn extract<T: std::str::FromStr>(&self) -> PyResult<T> {
            self.0.parse().map_err(|_| "extract")
        }
    }

    impl<'a> Python<'a> {
        pub(super) fn import(self, name: &'static str) -> PyResult<Module<'a>> {
            assert!(matches!(name, "json" | "subprocess"));
            Ok(Module(self.0, name))
        }
    }

    impl<'a> Module<'a> {
        pub(super) fn call_method1(
            &self,
            method: &str,
            (arg,): (impl ToString,),
        ) -> PyResult<Text> {
            assert_eq!(self.1, "json");
            let text = arg.to_string();
            match method {
                "loads" if text == "broken" => Err("bad json"),
                "loads" | "dumps" => Ok(Text(text)),
                _ => panic!("unexpected {method}"),
            }
        }

        pub(super) fn call_method(
            &self,
            method: &str,
            (argv,): (Vec<&str>,),
            options: Option<&PyDict>,
        ) -> PyResult<Child<'a>> {
            assert_eq!((self.1, method), ("subprocess", "run"));
            assert!(!self.0.invoked.replace(true));
            assert_eq!(argv, ["chrono-host-release", self.0.command]);
            assert_eq!(
                *options.unwrap().0.borrow(),
                json!({"input":self.0.input.to_string(), "text":true, "capture_output":true})
            );
            self.0.code?;
            Ok(Child(self.0))
        }
    }

    impl Child<'_> {
        pub(super) fn getattr(&self, key: &'static str) -> PyResult<Text> {
            if key == "returncode" {
                return Ok(Text(self.0.code?.to_string()));
            }
            assert!(self.0.read.replace(Some(key)).is_none());
            let stream = match key {
                "stderr" => self.0.stderr,
                "stdout" => self.0.stdout,
                _ => panic!("unexpected {key}"),
            };
            Ok(Text(stream.ok_or("stream")?.to_owned()))
        }
    }

    impl std::fmt::Display for Text {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str(&self.0)
        }
    }

    fn call(
        command: &'static str,
        input: Value,
        code: PyResult<i32>,
        stdout: Option<&'static str>,
        stderr: Option<&'static str>,
    ) -> Call {
        Call {
            command,
            input,
            code,
            stdout,
            stderr,
            invoked: Cell::new(false),
            read: Cell::new(None),
        }
    }

    impl Call {
        fn adapter(&self) -> ExternalJudge<'_> {
            ExternalJudge {
                py: Python(self),
                caught: None,
            }
        }
        fn check(&self, expected: Option<&str>) {
            assert!(self.invoked.get());
            assert_eq!(self.read.get(), expected);
        }
    }

    #[test]
    fn event_output_is_not_a_spawn_error() {
        let event = json!({"kind":"event","repository":"one/二"});
        for (input, site) in [
            (event.clone(), Some("route.output")),
            (json!({"kind":"tag"}), None),
        ] {
            let c = call(
                "template-promotion-v1",
                input.clone(),
                Ok(0),
                Some("broken"),
                None,
            );
            let mut judge = c.adapter();
            assert_eq!(judge.promotion(input), Err("bad json".into()));
            assert_eq!(judge.caught, Some(("bad json", site)));
            c.check(Some("stdout"));
        }
        let c = call(
            "template-promotion-v1",
            event.clone(),
            Err("spawn"),
            None,
            None,
        );
        let mut judge = c.adapter();
        assert_eq!(judge.promotion(event), Err("spawn".into()));
        assert_eq!(judge.caught, Some(("spawn", Some("judge.spawn"))));
        c.check(None);
    }

    #[test]
    fn judge_failure_prefers_stderr_and_preserves_the_exit() {
        let run = json!({"run":{"head_sha":"sha"}});
        for (code, stderr, message) in [
            (42, "  rejected 二\n", "rejected 二"),
            (-9, " \n", "template-run-v1 exited -9"),
        ] {
            let c = call(
                "template-run-v1",
                run.clone(),
                Ok(code),
                Some("broken"),
                Some(stderr),
            );
            let mut judge = c.adapter();
            assert_eq!(judge.run(run.clone()), Err(message.into()));
            assert_eq!(judge.caught, None);
            c.check(Some("stderr"));
        }
        let event = json!({"kind":"event"});
        let c = call(
            "template-promotion-v1",
            event.clone(),
            Ok(2),
            Some("broken"),
            Some("first"),
        );
        let mut judge = c.adapter();
        judge.caught = Some(("earlier", None));
        assert_eq!(judge.promotion(event), Err("first".into()));
        assert_eq!(judge.caught, Some(("earlier", None)));
        c.check(Some("stderr"));
        let c = call(
            "template-publication-v1",
            json!({"kind":"draft"}),
            Ok(3),
            None,
            None,
        );
        let mut judge = c.adapter();
        assert_eq!(
            judge.judge(c.command, c.input.clone()),
            Err("stream".into())
        );
        assert_eq!(judge.caught, Some(("stream", Some("judge.spawn"))));
        c.check(Some("stderr"));
    }

    #[test]
    fn judges_keep_the_request_and_read_only_consumed_results() {
        let c = call("template-run-v1", json!({"run":15}), Ok(0), None, None);
        assert_eq!(c.adapter().run(c.input.clone()), Ok(()));
        c.check(None);
        for (command, kind, output, expected) in [
            ("template-promotion-v1", "contains", None, Value::Null),
            ("template-promotion-v1", "adopted", None, Value::Null),
            (
                "template-promotion-v1",
                "event",
                Some("\"dev\""),
                json!("dev"),
            ),
            (
                "template-promotion-v1",
                "version-policy",
                Some("false"),
                json!(false),
            ),
            ("template-publication-v1", "ref", None, Value::Null),
            ("template-publication-v1", "checksums", None, Value::Null),
            ("template-publication-v1", "draft", Some("[2]"), json!([2])),
            (
                "template-binary-origins-v1",
                "ref",
                Some("null"),
                Value::Null,
            ),
            ("template-release-v1", "", None, Value::Null),
            ("template-acceptance-v1", "", None, Value::Null),
            ("template-next-version-v1", "contains", Some("3"), json!(3)),
        ] {
            let input = json!({"kind":kind,"data":"a\u{0}二"});
            let c = call(command, input.clone(), Ok(0), output, None);
            let mut judge = c.adapter();
            let result = match command {
                "template-promotion-v1" => judge.promotion(input),
                "template-publication-v1" | "template-binary-origins-v1" => {
                    judge.judge(command, input)
                }
                _ => judge.other(command, input),
            };
            assert_eq!(result, Ok(expected));
            assert_eq!(judge.caught, None);
            c.check(output.map(|_| "stdout"));
        }
        let c = call(
            "template-latest-stable-v1",
            json!([]),
            Ok(0),
            Some("broken"),
            None,
        );
        let mut judge = c.adapter();
        assert_eq!(judge.other(c.command, json!([])), Err("bad json".into()));
        assert_eq!(judge.caught, Some(("bad json", None)));
        c.check(Some("stdout"));
        // Python can round-trip NaN. Rejection by serde is an ordinary error.
        let c = call(
            "template-publication-v1",
            json!({"kind":"draft"}),
            Ok(0),
            Some("NaN"),
            None,
        );
        let mut judge = c.adapter();
        assert_eq!(
            judge.judge(c.command, c.input.clone()),
            Err(serde_json::from_str::<Value>("NaN")
                .unwrap_err()
                .to_string())
        );
        assert_eq!(judge.caught, None);
        c.check(Some("stdout"));
    }
}

#[cfg(not(verus_keep_ghost))]
#[path = "../../../.github/release/native/src"]
mod transport_calls {
    #[path = "publication_commands.rs"]
    mod publication_commands;

    use super::{Commands, Reply, release_command_policy as policy};
    use publication_commands::PublicationCommands;
    use serde_json::{Value, json};
    use std::cell::{Cell, RefCell};

    mod prelude {
        pub(super) use super::{PyErr, PyResult, Python};
    }

    // Model only the Python operations used by the production Commands adapter.
    // Record the requests at the subprocess and urllib boundaries, before failure.
    #[derive(Default)]
    struct Calls {
        seen: RefCell<Vec<Value>>,
        fail: Cell<&'static str>,
        errno: Option<i64>,
        exit_fails: bool,
    }

    #[derive(Debug, PartialEq, Eq, Clone, Copy)]
    pub(super) struct PyErr(&'static str);
    type PyResult<T> = Result<T, PyErr>;

    impl std::fmt::Display for PyErr {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str(self.0)
        }
    }

    impl PyErr {
        fn clone_ref(self, _: Python<'_>) -> Self {
            self
        }
        fn value(self, py: Python<'_>) -> Object<'_> {
            Object(py, json!(self.0))
        }
        fn get_type(self, _: Python<'_>) -> &'static str {
            "kind"
        }
        fn traceback(self, _: Python<'_>) -> &'static str {
            "trace"
        }
    }

    #[derive(Clone, Copy)]
    pub(super) struct Python<'a>(&'a Calls);

    struct Object<'a>(Python<'a>, Value);
    struct PyDict(RefCell<Value>);
    struct PyBytes;

    impl From<Object<'_>> for Value {
        fn from(o: Object<'_>) -> Self {
            o.1
        }
    }

    impl From<PyDict> for Value {
        fn from(d: PyDict) -> Self {
            d.0.into_inner()
        }
    }

    impl PyDict {
        fn new(_: Python<'_>) -> Self {
            Self(RefCell::new(json!({})))
        }
        fn set_item(&self, k: &str, v: impl Into<Value>) -> PyResult<()> {
            self.0.borrow_mut()[k] = v.into();
            Ok(())
        }
    }

    impl PyBytes {
        fn new<'a>(py: Python<'a>, bytes: &[u8]) -> Object<'a> {
            Object(py, json!(bytes))
        }
    }

    impl<'a> Python<'a> {
        #[allow(non_snake_case)]
        fn None(self) -> Value {
            Value::Null
        }
        fn import(self, name: &str) -> PyResult<Object<'a>> {
            assert!(matches!(
                name,
                "os" | "json" | "urllib.request" | "urllib.error" | "subprocess"
            ));
            Ok(Object(self, json!(name)))
        }
        fn record(self, call: Value) {
            self.0.seen.borrow_mut().push(call);
        }
        fn check(self, step: &'static str) -> PyResult<()> {
            if self.0.fail.get() == step {
                self.0.fail.set("");
                Err(PyErr(step))
            } else {
                Ok(())
            }
        }
    }

    impl<'a> Object<'a> {
        fn into_any(self) -> Self {
            self
        }
        fn extract<T: serde::de::DeserializeOwned>(&self) -> PyResult<T> {
            serde_json::from_value(self.1.clone()).map_err(|_| PyErr("extract"))
        }
        fn str(&self) -> PyResult<&Self> {
            Ok(self)
        }
        fn get_item(&self, key: &str) -> PyResult<Self> {
            assert_eq!((&self.1, key), (&json!("environ"), "GH_TOKEN"));
            self.0.check("token")?;
            Ok(Self(self.0, json!("fixture")))
        }
        fn is_instance(&self, class: &Self) -> PyResult<bool> {
            assert_eq!(class.1, "HTTPError");
            Ok(self.1 == "http")
        }
        fn getattr(&self, key: &str) -> PyResult<Self> {
            let py = self.0;
            let v = match (self.1.as_str().unwrap(), key) {
                ("subprocess", "run" | "PIPE")
                | ("os", "environ")
                | ("urllib.request", "Request" | "urlopen")
                | ("urllib.error", "HTTPError") => json!(key),
                ("child", "returncode") => {
                    py.record(json!("returncode"));
                    py.check("returncode")?;
                    json!(-9)
                }
                ("child", "stdout") => {
                    py.record(json!("stdout"));
                    py.check("stdout")?;
                    json!([0, 255])
                }
                ("http", "code") => json!(404),
                ("http", "reason") => json!("Not Found"),
                (err, "errno") => {
                    py.record(json!(["errno", err]));
                    json!(py.0.errno.ok_or(PyErr("no errno"))?)
                }
                pair => panic!("unexpected attribute {pair:?}"),
            };
            Ok(Self(py, v))
        }
        fn call(&self, (arg,): (impl Into<Value>,), options: Option<&PyDict>) -> PyResult<Self> {
            let py = self.0;
            let arg = arg.into();
            py.record(json!([self.1, arg, *options.unwrap().0.borrow()]));
            let v = match self.1.as_str().unwrap() {
                "run" => {
                    py.check("spawn")?;
                    "child"
                }
                "Request" => "request",
                "urlopen" => {
                    py.check("http")?;
                    py.check("open")?;
                    "handle"
                }
                other => panic!("unexpected call {other}"),
            };
            Ok(Self(py, json!(v)))
        }
        fn call_method0(&self, method: &str) -> PyResult<Self> {
            let v = match method {
                "__enter__" => {
                    assert_eq!(self.1, "handle");
                    json!("resource")
                }
                "encode" => json!(self.1.as_str().unwrap().as_bytes()),
                _ => panic!("unexpected {method}"),
            };
            Ok(Self(self.0, v))
        }
        fn call_method1(&self, method: &str, args: impl Arguments) -> PyResult<Self> {
            let py = self.0;
            let v = args.value();
            let out = match (self.1.as_str().unwrap(), method) {
                ("json", "loads") => {
                    py.check("loads")?;
                    serde_json::from_str(v.as_str().unwrap()).unwrap()
                }
                ("json", "load") => {
                    assert_eq!(v, "resource");
                    py.check("load")?;
                    json!({"id":7})
                }
                ("json", "dumps") => {
                    py.record(json!("dumps"));
                    json!(v.to_string())
                }
                ("handle", "__exit__") => {
                    py.record(json!(["exit", v]));
                    if py.0.exit_fails {
                        return Err(PyErr("exit"));
                    }
                    Value::Null
                }
                other => panic!("unexpected {other:?}"),
            };
            Ok(Self(py, out))
        }
    }

    trait Arguments {
        fn value(self) -> Value;
    }
    impl<T: Into<Value>> Arguments for (T,) {
        fn value(self) -> Value {
            self.0.into()
        }
    }
    impl From<&Object<'_>> for Value {
        fn from(o: &Object<'_>) -> Self {
            o.1.clone()
        }
    }
    impl<A: Into<Value>, B: Into<Value>, C: Into<Value>> Arguments for (A, B, C) {
        fn value(self) -> Value {
            Value::Array(vec![self.0.into(), self.1.into(), self.2.into()])
        }
    }

    fn execute(c: &mut impl Commands, tool: &str, argv: &[&str]) -> Result<Reply, String> {
        c.execute(
            tool,
            &argv.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
        )
    }

    #[test]
    fn only_plain_api_errors_try_errno_and_conversion_failure_keeps_the_error() {
        let plain = ["api", "--paginate", "--slurp", "repos/o/r/jobs"];
        let os = format!(
            "E_RELEASE_PUBLICATION: {}",
            std::io::Error::from_raw_os_error(2)
        );
        for (args, errno, read, expected) in [
            (&plain[..], Some(2), true, os.as_str()),
            (&plain, None, true, "spawn"),
            (&plain, Some(i64::MAX), true, "spawn"),
            (&["api", "path", "--include"], Some(2), false, "spawn"),
            (&["release", "upload"], Some(2), false, "spawn"),
        ] {
            let calls = Calls {
                fail: "spawn".into(),
                errno,
                ..Default::default()
            };
            let mut caught = None;
            let mut c = PublicationCommands::new(Python(&calls), &mut caught);
            assert_eq!(execute(&mut c, "gh", args).err().as_deref(), Some(expected));
            assert_eq!(caught, None);
            let trace = calls.seen.borrow();
            assert_eq!(trace.len(), if read { 2 } else { 1 });
            if read {
                assert_eq!(trace[1], json!(["errno", "spawn"]));
            }
        }
    }

    #[test]
    fn api_captures_raw_output_and_other_commands_inherit_stdout() {
        let calls = Calls::default();
        let mut caught = None;
        let mut c = PublicationCommands::new(Python(&calls), &mut caught);
        let r = execute(&mut c, "gh", &["api", "repos/o/r"]).unwrap();
        assert_eq!((r.exit, r.stdout), (-9, vec![0, 255]));
        let r = execute(&mut c, "git", &["push", "origin", "dev"]).unwrap();
        assert_eq!((r.exit, r.stdout), (-9, vec![]));
        assert_eq!(
            *calls.seen.borrow(),
            [
                json!(["run", ["gh","api","repos/o/r"], {"stdout":"PIPE"}]),
                json!("returncode"),
                json!("stdout"),
                json!(["run", ["git", "push", "origin", "dev"], {}]),
                json!("returncode"),
            ]
        );
        assert_eq!(caught, None);
    }

    const PATCH: &[&str] = &[
        "api",
        "--method",
        "PATCH",
        "repos/o/r/releases/7",
        "--include",
        "--input",
        "",
    ];
    const GET: &[&str] = &[
        "api",
        "--method",
        "GET",
        "repos/o/r/releases/8",
        "--include",
    ];

    #[test]
    fn request_consumes_only_the_latest_body_once_and_closes_before_encoding() {
        let calls = Calls::default();
        let mut caught = None;
        let mut c = PublicationCommands::new(Python(&calls), &mut caught);
        assert_eq!(c.body(&json!(null)).unwrap(), "");
        assert_eq!(c.body(&json!({"draft":false})).unwrap(), "");
        let headers = json!({"Authorization":"Bearer fixture", "Content-Type":"application/json",
                             "Accept":"application/vnd.github+json"});
        let open = json!(["urlopen", "request", {"timeout":45}]);
        let close = json!(["exit", [null, null, null]]);
        for args in [PATCH, GET] {
            let reply = execute(&mut c, "gh", args).unwrap();
            assert_eq!(reply.exit, 0);
            assert_eq!(reply.stdout, b"HTTP/1.1 200 OK\r\n\r\n{\"id\":7}");
        }
        assert_eq!(
            *calls.seen.borrow(),
            [
                json!(["Request", "https://api.github.com/repos/o/r/releases/7",
                {"headers":headers,"method":"PATCH","data":br#"{"draft":false}"#.as_slice()}]),
                open.clone(),
                close.clone(),
                json!("dumps"),
                json!(["Request", "https://api.github.com/repos/o/r/releases/8", {"headers":headers}]),
                open,
                close,
                json!("dumps"),
            ]
        );
        c.body(&json!({"name":"二"})).unwrap();
        execute(&mut c, "gh", PATCH).unwrap();
        let trace = calls.seen.borrow();
        assert_eq!(trace[8], "dumps");
        assert_eq!(trace[9][2]["data"], json!("{\"name\":\"二\"}".as_bytes()));
        assert_eq!(caught, None);
    }

    #[test]
    fn failed_header_keeps_the_body_but_failed_encoding_consumes_it() {
        for (fail, preserved) in [("token", true), ("loads", false)] {
            let calls = Calls {
                fail: fail.into(),
                ..Default::default()
            };
            let mut caught = None;
            let mut c = PublicationCommands::new(Python(&calls), &mut caught);
            c.body(&json!({"draft":false})).unwrap();
            assert_eq!(execute(&mut c, "gh", PATCH).err().as_deref(), Some(fail));
            assert!(calls.seen.borrow().is_empty());
            execute(&mut c, "gh", PATCH).unwrap();
            let trace = calls.seen.borrow();
            assert_eq!(trace[0][0], "Request");
            let params = &trace[0][2];
            assert_eq!(params.get("data").is_some(), preserved);
            assert_eq!(params.get("method").is_some(), preserved);
            assert_eq!(caught, None);
        }
    }

    #[test]
    fn child_status_failure_precedes_stdout_for_a_short_api_call() {
        for fail in ["returncode", "stdout"] {
            let calls = Calls {
                fail: fail.into(),
                ..Default::default()
            };
            let mut caught = None;
            let mut c = PublicationCommands::new(Python(&calls), &mut caught);
            let reply = execute(&mut c, "gh", &["api", "--method", "GET", "repos/o/r"]);
            assert_eq!(reply.err().as_deref(), Some(fail));
            let mut expected = vec![
                json!(["run", ["gh", "api", "--method", "GET", "repos/o/r"], {"stdout":"PIPE"}]),
                json!("returncode"),
            ];
            if fail == "stdout" {
                expected.push(json!("stdout"));
            }
            expected.push(json!(["errno", fail]));
            assert_eq!(*calls.seen.borrow(), expected);
            assert_eq!(caught, None);
        }
    }

    #[test]
    fn http_status_and_python_exceptions_have_distinct_receipts() {
        for (fail, exit_fails, expected, site) in [
            ("http", false, None, None),
            ("open", false, Some("open"), Some("request.open")),
            ("load", false, Some("load"), Some("request.json")),
            ("load", true, Some("exit"), None),
            ("", true, Some("exit"), None),
            ("token", false, Some("token"), None),
        ] {
            let calls = Calls {
                fail: fail.into(),
                exit_fails,
                errno: Some(2),
                ..Default::default()
            };
            let mut caught = None;
            let mut c = PublicationCommands::new(Python(&calls), &mut caught);
            let reply = execute(&mut c, "gh", GET);
            if let Some(text) = expected {
                assert_eq!(reply.err().as_deref(), Some(text));
            } else {
                let r = reply.unwrap();
                assert_eq!(r.exit, 1);
                assert_eq!(r.stdout, b"HTTP/1.1 404 Not Found\r\n\r\n");
            }
            assert_eq!(caught, site.map(|s| (PyErr(fail), Some(s))));
            let trace = calls.seen.borrow();
            assert_eq!(
                trace.len(),
                match fail {
                    "token" => 0,
                    "open" | "http" => 2,
                    _ => 3,
                }
            );
            if fail == "load" {
                assert_eq!(trace[2], json!(["exit", ["kind", "load", "trace"]]));
            }
        }
    }
}

#[cfg(verus_keep_ghost)]
verus! {

fn both_exports_propagate_their_original_failure() {
    use release_command_policy::register;
    let second = || -> (r: Result<(),u8>) ensures r == Err::<(),u8>(7u8) { Err(7u8) };
    let first = register(|| -> (r: Result<(),u8>) ensures r == Err::<(),u8>(3u8) { Err(3u8) }, second);
    assert(first == Err::<(),u8>(3u8));
    let last = register(|| -> (r: Result<(),u8>) ensures r == Ok::<(),u8>(()) { Ok(()) }, second);
    assert(last == Err::<(),u8>(7u8));
}

fn preview_launcher_depends_on_the_manifest() {
    use release_command_policy::launcher;
    let path = |s: &'static str| -> (t: u8)
        ensures s@ == ".chrono-harness/build-release.sh"@ ==> t == 7 { 7u8 };
    let direct = || -> (r: Result<u8,u8>) ensures r == Ok::<u8,u8>(9u8) { Ok(9u8) };
    let missing = || -> (r: Result<(),u8>) ensures r == Err::<(),u8>(3u8) { Err(3u8) };
    let failed = launcher(true, missing, path, direct);
    let file = launcher(false, missing, path, direct);
    let built = launcher(true, || -> (r: Result<(),u8>) ensures r.is_ok() { Ok(()) }, path, direct);
    assert(failed == Err::<u8,u8>(3u8));
    assert(file == Ok::<u8,u8>(9u8));
    assert(built == Ok::<u8,u8>(7u8));
}

fn preview_checks_name_and_access_before_workflow() {
    use release_command_policy::recipe;
    let build = || -> (r: Result<u8,u8>) ensures r == Ok::<u8,u8>(5u8) { Ok(5u8) };
    let check = |file: u8| -> (r: Result<(),u8>)
        ensures file == 5 ==> r == Err::<(),u8>(6u8) { Err(6u8) };
    let workflow = || -> (r: Result<u8,u8>) ensures r == Err::<u8,u8>(8u8) { Err(8u8) };
    let access = recipe(
        |k: &'static str, v: &'static str| -> (r: Result<(),u8>)
            ensures ((k@ == "kind"@ && v@ == "binary"@)
                || (k@ == "binary"@ && v@ == "chrono-pr"@)) ==> r.is_ok()
            { Ok(()) },
        build, check, workflow);
    assert(access == Err::<u8,u8>(6u8));
    let earlier = recipe(
        |k: &'static str, v: &'static str| -> (r: Result<(),u8>)
            ensures k@ == "kind"@ ==> r.is_ok(),
                k@ == "binary"@ && v@ == "chrono-pr"@ ==> r == Err::<(),u8>(4u8)
            { if k.to_string() == "kind".to_string() { Ok(()) } else { Err(4u8) } },
        build, check, workflow);
    assert(earlier == Err::<u8,u8>(4u8));
}

fn plan_and_publish_get_the_original_arguments_and_status() {
    use release_command_policy::{release_call, release_status};
    let plan = |c:u8, j:u8| -> (r: Result<(),u8>)
        ensures c == 3 && j == 5 ==> r.is_ok() { Ok(()) };
    let publish = |c:u8, j:u8| -> (r: Result<(),u8>)
        ensures c == 3 && j == 5 ==> r == Err::<(),u8>(9u8) { Err(9u8) };
    let a = release_call(true,3u8,5u8,plan,publish);
    let b = release_call(false,3u8,5u8,plan,publish);
    let code = |ok: bool| -> (s: i32) ensures s == if ok { 40int } else { 41int }
        { if ok { 40i32 } else { 41i32 } };
    let report = |f: u8| -> (r: Result<(),u8>)
        ensures f == 9 ==> r == Err::<(),u8>(13u8) { Err(13u8) };
    let success = release_status(a, code, report);
    let failed = release_status(b, code, report);
    let displayed = release_status(b, code,
        |f: u8| -> (r: Result<(),u8>) ensures f == 9 ==> r.is_ok() { Ok(()) });
    assert(success == Ok::<i32,u8>(40i32));
    assert(failed == Err::<i32,u8>(13u8));
    assert(displayed == Ok::<i32,u8>(41i32));
}

fn traceback_failure_precedes_display_and_judge_precedes_transport() {
    use release_command_policy::with_trace;
    let attach = |t: &u8| -> (r: Result<(),u8>)
        ensures *t == 2 ==> r == Err::<(),u8>(8u8), *t == 3 ==> r.is_ok()
        { if *t == 2 { Err(8u8) } else { Ok(()) } };
    let show = |t: Option<u8>| -> (r: Result<(),u8>)
        ensures t == Some(3u8) ==> r == Err::<(),u8>(9u8), t.is_none() ==> r.is_ok()
        { if t.is_none() { Ok(()) } else { Err(9u8) } };
    let judge = with_trace(Some(2u8), Some(3u8), attach, show);
    let transport = with_trace(None, Some(3u8), attach, show);
    let plain = with_trace(None, None, attach, show);
    assert(judge == Err::<(),u8>(8u8));
    assert(transport == Err::<(),u8>(9u8));
    assert(plain.is_ok());
}

fn route_output_replaces_only_the_final_judge_pair() {
    use release_command_policy::trace_sites;
    let frames = vec!["event.route", "route.judge", "judge.raise"];
    let routed = trace_sites(frames, Some("route.output"));
    assert(routed@ == seq!["event.route", "route.output"]);
    let other = trace_sites(vec!["route.judge", "judge.raise"], Some("judge.spawn"));
    assert(other@ == seq!["route.judge", "judge.spawn"]);
    let plain = trace_sites(vec!["judge.raise", "judge.raise"], None);
    assert(plain@ == seq!["judge.raise"]);
}

fn transport_method_and_endpoint_are_not_interchangeable() {
    use release_command_policy::dispatch;
    let args = vec!["api".to_string(), "--method".to_string(), "PUT".to_string(),
        "repos/r/merge".to_string(), "--include".to_string(), "--input".to_string(), "".to_string()];
    let out = dispatch("gh", &args,
        |method: &String, path: &String| -> (r: Result<u8,u8>)
            ensures method@ == "PUT"@ && path@ == "repos/r/merge"@ ==> r == Ok::<u8,u8>(3u8)
        { Ok(3u8) },
        |_: &str, _: &[String], _: bool| { Err(5u8) });
    assert(out == Ok::<u8,u8>(3u8));
}

fn non_http_include_keeps_original_error() {
    use release_command_policy::{dispatch, transport_reply};
    let args = vec!["api".to_string(), "path".to_string(), "--include".to_string()];
    let out = dispatch("gh", &args, |_: &String, _: &String| { Ok(5u8) },
        |tool: &str, a: &[String], capture: bool| -> (r: Result<u8,u8>)
            ensures tool@ == "gh"@ && a@ == args@ && capture ==> r == Err::<u8,u8>(7u8)
        { Err(7u8) });
    assert(out == Err::<u8,u8>(7u8));
    let reason = transport_reply(&args, out, |_: &u8| { Some(2i32) },
        |_: i32| { "os".to_string() },
        |e: u8| -> (r: String) ensures e == 7 ==> r@ == "original"@
        { "original".to_string() });
    assert(args@[2]@ == "--include"@);
    assert(reason matches Err(s) && s@ == "original"@);
}

fn plain_api_uses_errno_only_when_available() {
    use release_command_policy::transport_reply;
    let args = vec!["api".to_string(), "repos/o/r".to_string()];
    let err = Err::<u8,u8>(9u8);
    let reason = transport_reply(&args, err,
        |e: &u8| -> (n: Option<i32>) ensures *e == 9 ==> n == Some(2i32) { Some(2i32) },
        |n: i32| -> (s: String) ensures n == 2 ==> s@ == "os"@ { "os".to_string() },
        |_: u8| { "other".to_string() });
    assert(reason matches Err(s) && s@ == "E_RELEASE_PUBLICATION: "@ + "os"@);
    let fallback = transport_reply(&args, err,
        |_: &u8| -> (n: Option<i32>) ensures n == None::<i32> { None },
        |_: i32| { "other".to_string() },
        |e: u8| -> (s: String) ensures e == 9 ==> s@ == "original"@ { "original".to_string() });
    assert(fallback matches Err(s) && s@ == "original"@);
}

fn transport_first_errors_and_signed_status() {
    use release_command_policy::{child_reply, close_response, http_exit, open_error};
    let failure = close_response(Err::<u8,u8>(7u8),
        |e: Option<&u8>| -> (r: Result<(),u8>)
            ensures e == Some(&7u8) ==> r == Err::<(),u8>(8u8)
        { Err(8u8) }, |_: &u8, _: &'static str| {});
    assert(failure == Err::<u8,u8>(8u8));
    let other = open_error(6u8, false, |_: u8| { Ok(9u8) }, |_: &u8, _: &'static str| {});
    assert(other == Err::<u8,u8>(6u8));
    let child = child_reply(Err(5u8), true, || { Err(6u8) });
    assert(child == Err::<(i32,Vec<u8>),u8>(5u8));
    let inherited = child_reply(Ok(-9i32), false, || { Err(6u8) });
    assert(inherited matches Ok((code, bytes)) && code == -9 && bytes@.len() == 0);
    let ok = http_exit(399);
    let failed = http_exit(400);
    assert(ok == 0 && failed == 1);
}

fn failed_encoding_still_consumes_body() {
    use release_command_policy::{attach_body, body_bytes};
    let mut pending = Some(11u8);
    let out = attach_body(&mut pending, "PATCH",
        |body: u8, method: &str| -> (r: Result<(),u8>)
            ensures body == 11 && method@ == "PATCH"@ ==> r == Err::<(),u8>(12u8)
        { Err(12u8) });
    assert(out == Err::<(),u8>(12u8) && pending == None::<u8>);
    let bytes = body_bytes(true,
        |s: &'static str| -> (r: u8) ensures s@ == "{\"draft\":false}"@ ==> r == 13 { 13 },
        || { Err(14u8) });
    assert(bytes == Ok::<u8,u8>(13u8));
}

fn judge_exit_precedes_json_and_binds_request() {
    use release_command_policy::invoke_judge;
    let result = invoke_judge("template-promotion-v1", "event", 13u8, 0u8,
        |tool: &'static str, name: &str, request: u8| -> (r: Result<(u8, i32), u8>)
            ensures tool@ == "chrono-host-release"@ && name@ == "template-promotion-v1"@
                ==> r == Ok::<(u8,i32),u8>((request, -7i32))
        { Ok((request, -7)) },
        |child: u8| -> (r: Result<String, u8>)
            ensures r == Err::<String,u8>(child)
        { Err(child) },
        |_: u8| { Ok(Ok(8u8)) },
        |_: &str, _: i32| { "fallback".to_string() });
    assert(result == Err::<Result<u8, String>, _>((13u8, Some("judge.spawn"))));
}

fn judge_output_site_and_ignored_bytes() {
    use release_command_policy::invoke_judge;
    let event = invoke_judge("template-promotion-v1", "event", (), 0u8,
        |_: &str, _: &str, _: ()| -> (r: Result<(u8, i32), u8>)
            ensures r == Ok::<(u8,i32),u8>((15u8, 0i32))
        { Ok((15u8, 0i32)) },
        |_: u8| { Err(6u8) },
        |child: u8| -> (r: Result<Result<u8, String>, u8>)
            ensures r == Err::<Result<u8, String>, u8>(child)
        { Err(child) },
        |_: &str, _: i32| { "fallback".to_string() });
    assert(event == Err::<Result<u8, String>, _>((15u8, Some("route.output"))));
    let ignored = invoke_judge("template-publication-v1", "ref", (), 12u8,
        |_: &str, _: &str, _: ()| -> (r: Result<(u8, i32), u8>)
            ensures r == Ok::<(u8,i32),u8>((15u8, 0i32))
        { Ok((15u8, 0i32)) },
        |_: u8| { Err(6u8) }, |_: u8| { Err(7u8) },
        |_: &str, _: i32| { "fallback".to_string() });
    assert(ignored == Ok::<_,(u8, Option<&'static str>)>(Ok::<u8,String>(12u8)));
}

fn preview_queue_and_command_examples() {
    use release_command_policy::{take_next, preview_command, judge_reply, run_reply};
    let mut queue = vec![9u8, 3u8];
    let first = take_next(&mut queue);
    let second = take_next(&mut queue);
    let end = take_next(&mut queue);
    assert(first == Some(9u8) && second == Some(3u8) && end == None::<u8>);
    let promotion = preview_command(true);
    let run = preview_command(false);
    let ok = judge_reply("template-promotion-v1", promotion, true, 12u8);
    let mismatch = judge_reply("template-run-v1", run, false, 14u8);
    let wrong = judge_reply("template-promotion-v1", run, true, 15u8);
    assert(ok == Some(12u8) && mismatch == None::<u8> && wrong == None::<u8>);
    let failed = run_reply(Err::<u8,u8>(33));
    let passed = run_reply(Ok::<u8,u8>(22));
    assert(failed == Err::<(),u8>(33u8) && passed == Ok::<(),u8>(()));
}

fn preview_reads_and_assertion_order() {
    use release_command_policy::{api_read, reject_write, preview_fields, finish_preview};
    let args = vec!["api".to_string(), "refs".to_string()];
    let encode = || -> (out: Result<u8,u8>) ensures out == Ok::<u8,u8>(7u8), { Ok(7u8) };
    let failed = || -> (out: Result<u8,u8>) ensures out == Err::<u8,u8>(8u8), { Err(8u8) };
    let valid = api_read("gh", args.as_slice(), "refs", encode);
    let failure = api_read("gh", args.as_slice(), "refs", failed);
    let bad = api_read("gh", args.as_slice(), "tags", encode);
    assert(valid == Some(Ok::<(i32,u8),u8>((0i32,7u8))));
    assert(failure == Some(Err::<(i32,u8),u8>(8u8)));
    assert(bad == None::<Result<(i32,u8),u8>>);
    let write = reject_write("[]");
    assert(write is Err);
    let fields = preview_fields("sha", "v1");
    assert(fields.0@ == "preview"@ && fields.1@ == "sha"@ && fields.2@ == "v1"@ + "-alpha.15"@);
    let check = |empty: bool| -> (out: Result<(),u8>)
        ensures out == if empty { Ok::<(),u8>(()) } else { Err::<(),u8>(2u8) },
    { if empty { Ok(()) } else { Err(2u8) } };
    let earlier = finish_preview(Err(1u8), 1, 1, check);
    let reads = finish_preview(Ok(()), 1, 0, check);
    let calls = finish_preview(Ok(()), 0, 1, check);
    let complete = finish_preview(Ok(()), 0, 0, check);
    assert(earlier == Err::<(),u8>(1u8));
    assert(reads == Err::<(),u8>(2u8) && calls == Err::<(),u8>(2u8));
    assert(complete == Ok::<(),u8>(()));
}

}

#[cfg(verus_keep_ghost)]
#[path = "contribution_queue_contract/launcher/src/lib.rs"]
mod offline_launcher;
#[cfg(verus_keep_ghost)]
use offline_launcher::policy as offline_launcher_policy;

#[cfg(verus_keep_ghost)]
#[path = "contribution_queue_contract/contract.rs"]
mod standalone_contract;

#[cfg(verus_keep_ghost)]
#[path = "contribution_queue.rs"]
mod contribution_queue;

#[cfg(verus_keep_ghost)]
#[path = "support/gh.rs"]
mod gh_fixture;

#[cfg(verus_keep_ghost)]
#[path = "workflow_actions.rs"]
mod workflow_actions;

#[cfg(verus_keep_ghost)]
#[path = "lifecycle.rs"]
mod lifecycle;

#[cfg(verus_keep_ghost)]
#[path = "../src/verified_snapshot.rs"]
mod policy;
#[cfg(not(verus_keep_ghost))]
use chrono_pr::verified_snapshot as policy;

#[cfg(not(verus_keep_ghost))]
use verus_builtin_macros::verus;
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;
#[cfg(verus_keep_ghost)]
use vstd::string::StringSliceAdditionalSpecFns;
#[cfg(verus_keep_ghost)]
use vstd::vpanic as panic;

#[allow(dead_code)]
#[path = "../src/main.rs"]
mod publication;

verus! {

#[cfg(verus_keep_ghost)]
fn launcher_passes_the_ordered_arguments_and_stderr_channel_to_run() {
    use offline_launcher_policy::{CommandArgument, MockArgument, StderrChannel, argument_result, launch_command};
    use CommandArgument::{Text, Value};

    // The stand-in list rejects an object in the wrong slot. The mock adapter
    // substitutes for the interpreter's append of the receipt and argv suffix.
    let append = |list: u8, argument: CommandArgument<u8>| -> (next: Result<u8, u8>)
        ensures next == match (list, argument) {
            (0, Value(41)) => Ok(1u8),
            (1, Text(text)) if text@ == "verify-contribution-queue"@ => Ok(2u8),
            (2, Text(text)) if text@ == "--python-errors"@ => Ok(3u8),
            (3, Text(text)) if text@ == "--historical"@ => Ok(4u8),
            (4, Value(57)) => Ok(5u8),
            (5, Value(81)) => Ok(6u8),
            (2, Text(text)) if text@ == "--mock-gh"@ => Ok(7u8),
            _ => Err(90u8),
        },
    {
        match (list, argument) {
            (0, Value(41)) => Ok(1),
            (1, Text(text)) if text.to_string() == "verify-contribution-queue".to_string() => Ok(2),
            (2, Text(text)) if text.to_string() == "--python-errors".to_string() => Ok(3),
            (3, Text(text)) if text.to_string() == "--historical".to_string() => Ok(4),
            (4, Value(57)) => Ok(5),
            (5, Value(81)) => Ok(6),
            (2, Text(text)) if text.to_string() == "--mock-gh".to_string() => Ok(7),
            _ => Err(90),
        }
    };
    let path = |name: &'static str| -> (path: Result<u8, u8>)
        requires name@ == "exception.json"@,
        ensures path == Ok::<u8, u8>(43u8),
    { Ok(43) };
    proof { reveal_with_fuel(argument_result, 5); }
    let normal = launch_command(
        0u8, 41u8, 57u8, Some(81u8), append, path,
        |_: u8, _: MockArgument<'_, u8>| -> Result<u8, u8> requires false, { Err(91) },
        |list: u8, channel: StderrChannel| -> (out: Result<u8, u8>)
            ensures out == if list == 6 && channel is Capture { Ok(17u8) } else { Err(92u8) },
        { if list == 6 && matches!(channel, StderrChannel::Capture) { Ok(17) } else { Err(92) } },
    );
    assert(normal == Ok((17u8, 43u8, StderrChannel::Capture)));

    let mock = launch_command(
        0u8, 41u8, 57u8, None, append, path,
        |list: u8, argument: MockArgument<'_, u8>| -> (next: Result<u8, u8>)
            ensures next == match argument {
                MockArgument::Receipt(path) if list == 7 && *path == 43 => Ok(8u8),
                MockArgument::ForwardFrom(2) if list == 8 => Ok(9u8),
                _ => Err(93u8),
            },
        {
            match argument {
                MockArgument::Receipt(path) if list == 7 && *path == 43 => Ok(8),
                MockArgument::ForwardFrom(2) if list == 8 => Ok(9),
                _ => Err(93),
            }
        },
        |list: u8, channel: StderrChannel| -> (out: Result<u8, u8>)
            ensures out == if list == 9 && channel is Inherit { Ok(19u8) } else { Err(94u8) },
        { if list == 9 && matches!(channel, StderrChannel::Inherit) { Ok(19) } else { Err(94) } },
    );
    assert(mock == Ok((19u8, 43u8, StderrChannel::Inherit)));
}

#[cfg(verus_keep_ghost)]
fn launcher_keeps_the_first_argument_path_or_mock_tail_error() {
    use offline_launcher_policy::{CommandArgument, MockArgument, StderrChannel, argument_result, launch_command};

    let append = |list: u8, argument: CommandArgument<u8>| -> (next: Result<u8, u8>)
        ensures next == match argument {
            CommandArgument::Value(57) => Err(31u8),
            CommandArgument::Value(81) => Err(32u8),
            _ => Ok(list),
        },
    {
        match argument {
            CommandArgument::Value(57) => Err(31),
            CommandArgument::Value(81) => Err(32),
            _ => Ok(list),
        }
    };
    let path = |_: &'static str| -> (path: Result<u8, u8>)
        ensures path == Ok::<u8, u8>(43u8),
    { Ok(43) };
    let run = |_: u8, _: StderrChannel| -> (out: Result<u8, u8>)
        ensures out == Err::<u8, u8>(61u8),
    { Err(61) };
    proof { reveal_with_fuel(argument_result, 5); }
    let arguments = launch_command(
        0u8, 41u8, 57u8, Some(81u8), append, path,
        |_: u8, _: MockArgument<'_, u8>| -> Result<u8, u8> requires false, { Err(91) },
        run,
    );
    assert(arguments == Err(31u8));

    let missing_path = launch_command(
        0u8, 41u8, 57u8, Some(81u8), append,
        |_: &'static str| -> (path: Result<u8, u8>)
            ensures path == Err::<u8, u8>(63u8),
        { Err(63) },
        |_: u8, _: MockArgument<'_, u8>| -> Result<u8, u8> requires false, { Err(91) },
        run,
    );
    assert(missing_path == Err(63u8));

    let bad_receipt = launch_command(
        0u8, 41u8, 57u8, None, append, path,
        |_: u8, argument: MockArgument<'_, u8>| -> (next: Result<u8, u8>)
            requires argument is Receipt,
            ensures next == Err::<u8, u8>(65u8),
        { Err(65) },
        run,
    );
    assert(bad_receipt == Err(65u8));

    let bad_tail = launch_command(
        0u8, 41u8, 57u8, None, append, path,
        |list: u8, argument: MockArgument<'_, u8>| -> (next: Result<u8, u8>)
            ensures next == if argument is Receipt { Ok(list) } else { Err(67u8) },
        { if matches!(argument, MockArgument::Receipt(_)) { Ok(list) } else { Err(67) } },
        run,
    );
    assert(bad_tail == Err(67u8));
}

#[cfg(verus_keep_ghost)]
fn launcher_receipt_queries_only_mock_after_stderr_succeeds() {
    use offline_launcher_policy::{Receipt, receipt};

    let skip_exists = || -> Result<bool, u8> requires false, { Err(23u8) };
    let captured = receipt(false, Ok(true), skip_exists);
    let empty = receipt(false, Ok(false), skip_exists);
    let normal_failure = receipt(false, Err(17u8), skip_exists);
    let mock_failure = receipt(true, Err(19u8), skip_exists);
    assert(captured == Ok(Receipt::Stderr) && empty == Ok(Receipt::None));
    assert(normal_failure == Err(17u8) && mock_failure == Err(19u8));

    let file = receipt(
        true,
        Ok(false),
        || -> (result: Result<bool, u8>) ensures result == Ok::<bool, u8>(true), { Ok(true) },
    );
    let missing = || -> (result: Result<bool, u8>)
        ensures result == Ok::<bool, u8>(false),
    { Ok(false) };
    let no_file = receipt(true, Ok(false), missing);
    // A synthetic nonempty observation must not change the mock receipt source.
    let mock_with_stderr = receipt(true, Ok(true), missing);
    let lookup_failure = receipt(
        true,
        Ok(false),
        || -> (result: Result<bool, u8>) ensures result == Err::<bool, u8>(23u8), { Err(23u8) },
    );
    assert(file == Ok(Receipt::File) && no_file == Ok(Receipt::None));
    assert(mock_with_stderr == Ok(Receipt::None) && lookup_failure == Err(23u8));
}

#[cfg(verus_keep_ghost)]
fn stderr_decode_preserves_values_and_only_recovers_plain_errors() {
    use offline_launcher_policy::{stderr_decode_result, stderr_exception};

    let decoded = stderr_decode_result(Ok(7u8), |_: &u8| -> bool requires false, { false });
    let plain = stderr_decode_result(
        Err::<u8, u8>(17u8),
        |error: &u8| -> (is_plain: bool)
            requires *error == 17u8,
            ensures is_plain,
        { true },
    );
    let unexpected = stderr_decode_result(
        Err::<u8, u8>(19u8),
        |error: &u8| -> (is_plain: bool)
            requires *error == 19u8,
            ensures !is_plain,
        { false },
    );
    assert(decoded == Ok(Some(7u8)));
    assert(plain == Ok(None) && unexpected == Err(19u8));

    let dictionary = match &plain {
        Ok(Some(value)) => Some(value),
        _ => None,
    };
    let passthrough = stderr_exception(
        dictionary,
        |_: &u8, _: &'static str| -> Result<bool, u8> requires false, { Ok(true) },
    );
    assert(passthrough == Ok(None));
}

#[cfg(verus_keep_ghost)]
fn cleanup_failure_wins_and_cleanup_success_keeps_the_saved_result() {
    use offline_launcher_policy::finish_with_cleanup;

    let cleanup_ok = || -> (result: Result<u16, u8>)
        ensures result == Ok::<u16, u8>(29u16),
    { Ok(29u16) };
    let cleanup_error = || -> (result: Result<u16, u8>)
        ensures result == Err::<u16, u8>(23u8),
    { Err(23u8) };

    let both_fail = finish_with_cleanup(Err::<u8, u8>(17u8), cleanup_error);
    let operation_fails = finish_with_cleanup(Err::<u8, u8>(17u8), cleanup_ok);
    let cleanup_fails = finish_with_cleanup(Ok(7u8), cleanup_error);
    let both_succeed = finish_with_cleanup(Ok(7u8), cleanup_ok);
    assert(both_fail == Err(23u8) && operation_fails == Err(17u8));
    assert(cleanup_fails == Err(23u8) && both_succeed == Ok(7u8));
}

#[cfg(verus_keep_ghost)]
fn stderr_reconstructs_only_a_dictionary_with_an_exception_key() {
    use offline_launcher_policy::stderr_exception;

    let non_dictionary = stderr_exception(
        None,
        |_: &u8, _: &'static str| -> Result<bool, u8> requires false, { Ok(true) },
    );
    let read = |dictionary: &u8, key: &'static str| -> (found: Result<bool, u8>)
        requires key == "exception",
        ensures found == Ok::<bool, u8>(*dictionary == 1u8),
    { Ok(*dictionary == 1u8) };
    let ordinary = stderr_exception(Some(&0u8), read);
    let structured = stderr_exception(Some(&1u8), read);
    let failed = stderr_exception(
        Some(&2u8),
        |_: &u8, key: &'static str| -> (found: Result<bool, u8>)
            requires key == "exception",
            ensures found == Err::<bool, u8>(17u8),
        { Err(17u8) },
    );
    assert(non_dictionary == Ok(None) && ordinary == Ok(None));
    assert(structured == Ok(Some(&1u8)) && failed == Err(17u8));
}

#[cfg(verus_keep_ghost)]
fn assertion_list_bypasses_both_detail_and_truthiness() {
    use offline_launcher_policy::{AssertionArgument, assertion_argument};

    let list = assertion_argument(
        true,
        |_: &'static str| -> Result<u8, u8> requires false, { Err(11u8) },
        || -> Result<bool, u8> requires false, { Err(12u8) },
    );
    assert(list == Ok(AssertionArgument::List));
}

#[cfg(verus_keep_ghost)]
fn assertion_detail_has_precedence_over_tuple_truthiness() {
    use offline_launcher_policy::{AssertionArgument, assertion_argument};

    let bad_detail = assertion_argument(
        false,
        |key: &'static str| -> (result: Result<u8, u8>)
            requires key == "detail",
            ensures result == Err::<u8, u8>(11u8),
        { Err(11u8) },
        || -> Result<bool, u8> requires false, { Err(12u8) },
    );
    let detail = |key: &'static str| -> (result: Result<u8, u8>)
        requires key == "detail",
        ensures result == Ok::<u8, u8>(7u8),
    { Ok(7u8) };
    let raw = assertion_argument(false, detail,
        || -> (result: Result<bool, u8>) ensures result == Ok::<bool, u8>(false), { Ok(false) });
    let converted = assertion_argument(false, detail,
        || -> (result: Result<bool, u8>) ensures result == Ok::<bool, u8>(true), { Ok(true) });
    let bad_flag = assertion_argument(false, detail,
        || -> (result: Result<bool, u8>) ensures result == Err::<bool, u8>(12u8), { Err(12u8) });
    assert(bad_detail == Err(11u8) && bad_flag == Err(12u8));
    assert(raw == Ok(AssertionArgument::Detail(7u8)));
    assert(converted == Ok(AssertionArgument::TupleDetail(7u8)));
}

#[cfg(verus_keep_ghost)]
fn stderr_preserves_reconstruction_failure_before_checking_case() {
    use offline_launcher_policy::{Raise, stderr_raise};

    let failed = stderr_raise(Err(17u8),
        |_: &'static str| -> Result<bool, u8> requires false, { Ok(true) });
    let plain = stderr_raise(Ok(7u8),
        |key: &'static str| -> (result: Result<bool, u8>)
            requires key == "case", ensures result == Ok::<bool, u8>(false),
        { Ok(false) });
    let chained = stderr_raise(Ok(7u8),
        |key: &'static str| -> (result: Result<bool, u8>)
            requires key == "case", ensures result == Ok::<bool, u8>(true),
        { Ok(true) });
    let bad_case = stderr_raise(Ok(7u8),
        |key: &'static str| -> (result: Result<bool, u8>)
            requires key == "case", ensures result == Err::<bool, u8>(19u8),
        { Err(19u8) });
    assert(failed == Err(17u8) && bad_case == Err(19u8));
    assert(plain == Ok((7u8, Raise::Plain)) && chained == Ok((7u8, Raise::Chained)));
}

#[cfg(verus_keep_ghost)]
fn json_reconstruction_distinguishes_decoder_and_case_failures() {
    use offline_launcher_policy::{json_exception, stderr_raise};

    let decoded = json_exception(Ok(()), |_: &u8| -> bool requires false, { false });
    let value_error = json_exception(
        Err::<(), u8>(17u8),
        |error: &u8| -> (is_value_error: bool)
            requires *error == 17u8,
            ensures is_value_error,
        { true },
    );
    let other_error = json_exception(
        Err::<(), u8>(19u8),
        |error: &u8| -> (is_value_error: bool)
            requires *error == 19u8,
            ensures !is_value_error,
        { false },
    );
    assert(decoded == Ok(None));
    assert(value_error == Ok(Some(17u8)) && other_error == Err(19u8));

    let rebuilt = match value_error {
        Ok(Some(error)) => Ok(error),
        _ => Err(0u8),
    };
    let failed = match other_error {
        Err(error) => Err(error),
        _ => Ok(0u8),
    };
    let case_error = stderr_raise(rebuilt,
        |key: &'static str| -> (result: Result<bool, u8>)
            requires key == "case",
            ensures result == Err::<bool, u8>(23u8),
        { Err(23u8) });
    let first_error = stderr_raise(failed,
        |_: &'static str| -> Result<bool, u8> requires false, { Ok(true) });
    assert(case_error == Err(23u8) && first_error == Err(19u8));
}

#[cfg(verus_keep_ghost)]
fn launcher_trace_layout_preserves_lines_and_byte_columns() {
    use offline_launcher::trace::{expression_span, layout};

    let block_ending: &[u8] = &[b')', b':'];
    let expression_ending: &[u8] = &[b')'];
    let archive = layout(66, 4, block_ending);
    let case = layout(86, 20, expression_ending);
    let json = layout(32, 12, expression_ending);
    assert(archive matches Some(s) && s.blanks == 64 && s.blocks == 0 && s.colon);
    assert(case matches Some(s) && s.blanks == 80 && s.blocks == 4 && !s.colon);
    assert(json matches Some(s) && s.blanks == 28 && s.blocks == 2 && !s.colon);
    let indent = layout(67, 3, b"x");
    let short = layout(2, 8, b"x");
    assert(indent is None && short is None);
    let span = expression_span(Some(12), 31);
    let missing = expression_span(None, 31);
    let overflow = expression_span(Some(usize::MAX), 1);
    assert(span == Some((12usize, 43usize)) && missing == Some((0usize, 31usize)));
    assert(overflow is None);
}

#[cfg(verus_keep_ghost)]
fn launcher_trace_scan_consumes_the_previous_offset_and_stops_on_error() {
    use offline_launcher::trace::{completed_scan, scan_link, scan_positions, scan_prefix};

    let next = |cursor: u8, previous: i32| -> (step: Result<Option<(u8, i32)>, u8>)
        ensures step == match (cursor, previous) {
            (0, 0) => Ok(Some((1u8, 7i32))),
            (1, 7) => Ok(Some((2u8, 19i32))),
            (2, 19) => Ok(None),
            _ => Err(23u8),
        },
    {
        match (cursor, previous) {
            (0, 0) => Ok(Some((1, 7))),
            (1, 7) => Ok(Some((2, 19))),
            (2, 19) => Ok(None),
            _ => Err(23),
        }
    };
    let normal = scan_positions(0u8, next);
    let failed = scan_positions(1u8, next);
    proof {
        let states = choose|states: Seq<(u8, i32)>| #[trigger] completed_scan(0u8, states, next, normal);
        assert(scan_prefix(0u8, states, next));
        assert(states[0] == (0u8, 0i32));
        if states.len() > 1 {
            assert(scan_link(states, next, 0));
            assert(states[1] == (1u8, 7i32));
        }
        if states.len() > 2 {
            assert(scan_link(states, next, 1));
            assert(states[2] == (2u8, 19i32));
        }
        if states.len() > 3 {
            assert(scan_link(states, next, 2));
            assert(false);
        }
        assert(states.last() == states[states.len() - 1]);
        assert(states.len() == 3);
        assert(normal == Ok(19));
        let stopped = choose|states: Seq<(u8, i32)>| #[trigger] completed_scan(1u8, states, next, failed);
        assert(scan_prefix(1u8, stopped, next));
        assert(stopped[0] == (1u8, 0i32));
        if stopped.len() > 1 {
            assert(scan_link(stopped, next, 0));
            assert(false);
        }
        assert(stopped.len() == 1 && stopped.last() == (1u8, 0i32));
        assert(failed == Err(23u8));
    }
}

#[cfg(verus_keep_ghost)]
fn launcher_trace_display_stops_at_the_first_failed_operation() {
    use offline_launcher::trace::attach_display;
    let no_positions = || -> Result<i32, u8> requires false, { Err(17) };
    let no_cache = || -> Result<(), u8> requires false, { Err(19) };
    let old = attach_display(
        10, no_positions,
        |offset: i32| -> (out: Result<(), u8>) requires offset == 0, ensures out == Ok(()), { Ok(()) },
        no_cache,
    );
    assert(old == Ok(()));
    let positions = || -> (out: Result<i32, u8>) ensures out == Ok(37), { Ok(37) };
    let failed = attach_display(
        13, positions,
        |offset: i32| -> (out: Result<(), u8>) requires offset == 37, ensures out == Err(41u8), { Err(41) },
        no_cache,
    );
    assert(failed == Err(41u8));
    let cached = attach_display(
        13, positions,
        |offset: i32| -> (out: Result<(), u8>) requires offset == 37, ensures out == Ok(()), { Ok(()) },
        || -> (out: Result<(), u8>) ensures out == Err(43u8), { Err(43) },
    );
    assert(cached == Err(43u8));
}

#[cfg(verus_keep_ghost)]
fn launcher_trace_cache_updates_the_selected_lines_and_preserves_write_error() {
    use offline_launcher::trace::update_linecache;

    let source = "        payload = bundle.read(asset)";
    let read = |entry: u8, index: usize| -> (out: Result<u8, u8>)
        requires entry == 17, index == 2,
        ensures out == Ok(23u8),
    { Ok(23) };
    let rebuild = |size: usize, index: usize, text: &'static str| -> (out: Result<u8, u8>)
        requires size == 96, index == 95, text == "    sys.exit(main())\n",
        ensures out == Ok(29u8),
    { Ok(29) };
    let write = |lines: u8, index: usize, text: &str| -> (out: Result<u8, u8>)
        requires index == 66, text == source,
        ensures out == if lines == 23 { Ok(37u8) } else if lines == 29 { Ok(41u8) } else { Err(43u8) },
    { if lines == 23 { Ok(37) } else if lines == 29 { Ok(41) } else { Err(43) } };
    let reused = update_linecache(
        Ok(17u8), 67, source, read,
        |_: usize, _: usize, _: &'static str| -> Result<u8, u8> requires false, { Err(47) },
        write,
        |lines: u8| -> (out: Result<(), u8>) requires lines == 37, ensures out == Ok(()), { Ok(()) },
    );
    let rebuilt = update_linecache(
        Err(53u8), 67, source,
        |_: u8, _: usize| -> Result<u8, u8> requires false, { Err(59) },
        rebuild, write,
        |lines: u8| -> (out: Result<(), u8>) requires lines == 41, ensures out == Ok(()), { Ok(()) },
    );
    let failed = update_linecache(
        Ok(17u8), 67, source, read, rebuild,
        |_: u8, _: usize, _: &str| -> (out: Result<u8, u8>) ensures out == Err(61u8), { Err(61) },
        |_: u8| -> Result<(), u8> requires false, { Err(67) },
    );
    assert(reused == Ok(()) && rebuilt == Ok(()) && failed == Err(61u8));
}

#[cfg(verus_keep_ghost)]
fn launcher_stage_entry_gates_execution_and_cleanup() {
    use offline_launcher::use_stage;

    let creation = use_stage(
        Err::<u8, u8>(17),
        |_: &u8| -> Result<u8, u8> requires false, { Err(19) },
        |_: u8| -> Result<i64, u8> requires false, { Err(23) },
        |_: &u8| -> Result<(), u8> requires false, { Err(29) },
    );
    let entry = use_stage(
        Ok(31u8),
        |stage: &u8| -> (out: Result<u8, u8>) requires *stage == 31, ensures out == Err(37u8), { Err(37) },
        |_: u8| -> Result<i64, u8> requires false, { Err(41) },
        |_: &u8| -> Result<(), u8> requires false, { Err(43) },
    );
    assert(creation == Err(17u8) && entry == Err(37u8));
    let enter = |stage: &u8| -> (out: Result<u8, u8>)
        requires *stage == 31, ensures out == Ok(47u8),
    { Ok(47) };
    let failed = use_stage(
        Ok(31u8), enter,
        |directory: u8| -> (out: Result<i64, u8>) requires directory == 47, ensures out == Err(53u8), { Err(53) },
        |stage: &u8| -> (out: Result<(), u8>) requires *stage == 31, ensures out == Err(59u8), { Err(59) },
    );
    let recovered = use_stage(
        Ok(31u8), enter,
        |directory: u8| -> (out: Result<i64, u8>) requires directory == 47, ensures out == Ok(61), { Ok(61) },
        |stage: &u8| -> (out: Result<(), u8>) requires *stage == 31, ensures out == Ok(()), { Ok(()) },
    );
    assert(failed == Err(59u8) && recovered == Ok(61));
}

#[cfg(verus_keep_ghost)]
fn traceback_frames_and_interpreter_versions_use_the_public_boundaries() {
    use offline_launcher_policy::{traceback_features, traceback_frame};

    let exception = traceback_frame(39);
    let main = traceback_frame(40);
    let before_positions = traceback_features(10);
    let positions = traceback_features(11);
    let before_cache = traceback_features(12);
    let cached = traceback_features(13);
    assert(exception == "exception_from" && main == "main");
    assert(before_positions == (false, false) && positions == (true, false));
    assert(before_cache == (true, false) && cached == (true, true));
}

#[cfg(verus_keep_ghost)]
fn traceback_skips_columns_on_other_lines_and_offsets_on_other_spans(
    line: Option<u32>,
    begin: Option<usize>,
    end: Option<usize>,
)
    requires line != Some(40u32) || (begin, end) != (Some(8usize), Some(12usize)),
{
    use offline_launcher_policy::traceback_offset;

    let result = traceback_offset(
        17, 40, line, (8, 12),
        || -> (result: Result<(Option<usize>, Option<usize>), u8>)
            requires line == Some(40u32),
            ensures result == Ok((begin, end)),
        { Ok((begin, end)) },
        || -> Result<i32, u8> requires false, { Ok(91) },
    );
    assert(result == Ok(17));
}

#[cfg(verus_keep_ghost)]
fn traceback_keeps_the_last_match_and_returns_the_first_read_error() {
    use offline_launcher_policy::traceback_offset;

    let matching = || -> (result: Result<(Option<usize>, Option<usize>), u8>)
        ensures result == Ok((Some(8usize), Some(12usize))),
    { Ok((Some(8usize), Some(12usize))) };
    let first = traceback_offset(
        5, 40, Some(40), (8, 12), matching,
        || -> (result: Result<i32, u8>) ensures result == Ok(17), { Ok(17) },
    );
    assert(first == Ok(17));
    let previous = match first {
        Ok(previous) => previous,
        Err(_) => { assert(false); return; },
    };
    let last = traceback_offset(
        previous, 40, Some(40), (8, 12), matching,
        || -> (result: Result<i32, u8>) ensures result == Ok(29), { Ok(29) },
    );
    let bad_column = traceback_offset(
        previous, 40, Some(40), (8, 12),
        || -> (result: Result<(Option<usize>, Option<usize>), u8>)
            ensures result == Err(21u8),
        { Err(21u8) },
        || -> Result<i32, u8> requires false, { Ok(91) },
    );
    let bad_offset = traceback_offset(
        previous, 40, Some(40), (8, 12), matching,
        || -> (result: Result<i32, u8>) ensures result == Err(22u8), { Err(22u8) },
    );
    assert(last == Ok(29));
    assert(bad_column == Err(21u8) && bad_offset == Err(22u8));
}

#[cfg(verus_keep_ghost)]
fn traceback_metadata_failure_precedes_reissuing_the_original_error() {
    use offline_launcher_policy::traceback_error;

    let failed = traceback_error(Err(21u8), || -> u8 requires false, { 17u8 });
    let original = traceback_error(Ok(()),
        || -> (error: u8) ensures error == 17u8, { 17u8 });
    assert(failed == 21u8 && original == 17u8);
}

#[cfg(verus_keep_ghost)]
fn plain_queue_requires_coverage_before_submitting_the_pin() {
    let send = |s: u8, pin: u64| -> (r: (u8, Result<(), u8>))
        requires s == 2, pin == 42,
        ensures r == (3u8, Err::<(), u8>(9u8)),
    { (3u8, Err(9u8)) };
    let skipped = policy::queue_on_open(1u8, 42u64, true,
        |s: u8| -> (r: (u8, Result<bool, u8>)) requires s == 2, { (s, Ok(true)) }, send);
    assert(skipped == (1u8, Ok::<bool, u8>(false)));
    let failed = policy::queue_on_open(1u8, 42u64, false,
        |s: u8| -> (r: (u8, Result<bool, u8>))
            ensures r == (2u8, Err::<bool, u8>(7u8)), { (2u8, Err(7u8)) }, send);
    assert(failed == (2u8, Err::<bool, u8>(7u8)));
    let missing = policy::queue_on_open(1u8, 42u64, false,
        |s: u8| -> (r: (u8, Result<bool, u8>))
            ensures r == (2u8, Ok::<bool, u8>(false)), { (2u8, Ok(false)) }, send);
    assert(missing == (2u8, Ok::<bool, u8>(false)));
    let covered = |s: u8| -> (r: (u8, Result<bool, u8>))
        requires s == 1,
        ensures r == (2u8, Ok::<bool, u8>(true)),
    { (2u8, Ok(true)) };
    let rejected = policy::queue_on_open(1u8, 42u64, false, covered, send);
    assert(rejected == (3u8, Err::<bool, u8>(9u8)));
    let accepted = policy::queue_on_open(1u8, 42u64, false, covered,
        |s: u8, pin: u64| -> (r: (u8, Result<(), u8>))
            requires s == 2, pin == 42,
            ensures r == (3u8, Ok::<(), u8>(())), { (3u8, Ok(())) });
    assert(accepted == (3u8, Ok::<bool, u8>(true)));
}

#[cfg(verus_keep_ghost)]
fn protected_queue_preserves_both_holds_and_the_request_error(empty: bool, deferred: bool) {
    proof {
        reveal_strlit("CONFLICTING");
        reveal_strlit("MERGEABLE");
        assert("MERGEABLE"@.len() == 9);
        assert("CONFLICTING"@.len() == 11);
    }
    let result = policy::queue_on_watch(1u8, 42u64, true, false, false, empty, deferred,
        "OPEN", "MERGEABLE", policy::AutoMerge::Queue,
        |s: u8, pin: u64| -> (r: (u8, Result<(), u8>))
            requires s == 1, pin == 42, !empty, !deferred,
            ensures r == (2u8, Err::<(), u8>(9u8)), { (2u8, Err(9u8)) });
    if empty || deferred {
        assert(result == (1u8, Ok::<(), u8>(())));
    } else {
        assert(result == (2u8, Err::<(), u8>(9u8)));
    }
}

#[cfg(verus_keep_ghost)]
fn protected_apps_use_the_same_name_and_stop_at_the_first_error() {
    let read = |r: &(&str, bool, Option<i64>)| -> (row: (String, bool, Option<i64>))
        ensures row.0@ == r.0@, row.1 == r.1, row.2 == r.2,
    { (r.0.to_string(), r.1, r.2) };
    let mut rows = Vec::new();
    rows.push(("x", false, Some(15368i64)));
    rows.push(("y", false, Some(123i64)));
    rows.push(("x", false, Some(123i64)));
    rows.push(("z", false, Some(0i64)));
    let conflict = policy::app_bindings(&rows, read);
    let mut invalid = Vec::new();
    invalid.push(("x", false, Some(123i64)));
    invalid.push(("x", false, None));
    let malformed = policy::app_bindings(&invalid, read);
    let mut any = Vec::new();
    any.push(("x", true, None));
    any.push(("x", false, Some(123i64)));
    let restricted = policy::app_bindings(&any, read);
    proof {
        reveal_with_fuel(policy::binding_rows, 4);
        assert(conflict matches Err(e) && e@ == "conflicting required App IDs"@);
        assert(malformed matches Err(e) && e@ == "invalid required App ID"@);
        assert(restricted matches Err(e) && e@ == "conflicting required App IDs"@);
    }
}

#[cfg(verus_keep_ghost)]
fn confirmed_apps_ignore_unrestricted_rows_but_bind_the_last_name(id: i64)
    requires id > 0,
{
    let read = |r: &(&str, i64)| -> (row: (String, bool, Option<i64>))
        ensures row.0@ == r.0@, !row.1, row.2 == Some(r.1),
    { (r.0.to_string(), false, Some(r.1)) };
    let mut rows = Vec::new();
    rows.push(("y", 15368i64));
    rows.push(("x", -1i64));
    rows.push(("y", 15368i64));
    let first = policy::app_bindings(&rows, read);
    let mut last = Vec::new();
    last.push(("y", id));
    let current = policy::app_bindings(&last, read);
    proof {
        reveal_with_fuel(policy::binding_rows, 4);
        assert(first matches Ok(m) && m.deep_view()["y"@] == Some(15368u64)
            && m.deep_view().contains_key("y"@) && m.deep_view().contains_key("x"@)
            && m.deep_view()["x"@] == None);
        assert(current matches Ok(m) && m.deep_view().contains_key("y"@)
            && m.deep_view()["y"@] == Some(id as u64) && !m.deep_view().contains_key("x"@));
    }
    let mut names = Vec::new();
    names.push("x".to_string());
    names.push("y".to_string());
    let before = first.unwrap();
    let after = current.unwrap();
    let same = policy::same_requirements(&names, &before, &names, &after);
    proof {
        if id == 15368 {
            assert forall|i: int| 0 <= i < names.len() implies
                policy::effective_app(before.deep_view(), (#[trigger] names@[i])@)
                    == policy::effective_app(after.deep_view(), names@[i]@) by {
                assert(i == 0 || i == 1);
            }
        } else {
            assert(policy::effective_app(before.deep_view(), names@[1]@)
                != policy::effective_app(after.deep_view(), names@[1]@));
        }
    }
    assert(same == (id == 15368));
}

#[cfg(verus_keep_ghost)]
fn shared_head_must_match_event_revision_and_latest_attempt(merge: &str, other: &str, attempt: u64) {
    use policy::{check_origin, current_run, target_event, LatestCheck, Origin};
    let app = Some(15368u64);
    let shared = check_origin(app, app, false, true, true, true, true);
    let foreign = check_origin(app, Some(17), false, false, false, true, false);
    let status = check_origin(None, None, true, false, false, true, false);
    let target = target_event(42, merge, 42, other, true, true, "pull_request");
    let sibling = target_event(42, merge, 43, merge, true, true, "pull_request");
    let latest = current_run((2,3,attempt),(2,3,2),7,Some(7),true,true);
    let old = current_run((2,3,2),(2,3,2),6,Some(7),true,true);
    let outside = current_run((2,3,2),(2,3,2),6,Some(7),false,true);
    let running = current_run((2,3,2),(2,3,2),7,Some(7),true,false);
    let page = policy::run_page(Some(101),Some(101),100,1);
    let lost = policy::run_page(Some(101),Some(101),100,0);
    assert(shared == Ok::<Origin,&str>(Origin::PullRequest));
    assert(foreign == Ok::<Origin,&str>(Origin::Ignore));
    assert(status == Ok::<Origin,&str>(Origin::Commit));
    assert((target == Ok::<bool,&str>(true)) == (merge@ == other@));
    assert(sibling == Ok::<bool,&str>(false));
    assert((latest == Ok::<_,&str>(Some(LatestCheck::Current))) == (attempt == 2));
    assert(old == Ok::<_,&str>(Some(LatestCheck::Superseded)));
    assert(outside == Ok::<Option<LatestCheck>,&str>(None));
    assert(running == Ok::<_,&str>(Some(LatestCheck::Unresolved)));
    assert(page == Ok::<bool,&str>(false) && lost.is_err());
}

#[cfg(verus_keep_ghost)]
fn only_fresh_target_runs_can_supersede_a_required_job(older: u64, newer: u64, target: bool)
    requires older < newer,
{
    let duplicate = policy::target_sequence(newer, false, target);
    let foreign = policy::target_sequence(newer, true, false);
    let current = policy::target_sequence(newer, true, true);
    assert(duplicate.is_err());
    assert(foreign == Ok::<Option<u64>,&str>(None));
    assert(current == Ok::<Option<u64>,&str>(Some(newer)));
    let first = policy::next_sequence(None, current.unwrap().unwrap());
    let latest = policy::next_sequence(Some(first), older);
    let identity = (200u64, 7u64, 1u64);
    let old = policy::current_run(identity, identity, older, Some(latest), true, true);
    assert(old == Ok::<_,&str>(Some(policy::LatestCheck::Superseded)));
}

#[cfg(verus_keep_ghost)]
fn only_valid_unique_runs_reach_the_suite(target: bool, sequence: u64) {
    let number = || -> (r: Result<u64,&'static str>) ensures r == Ok(sequence),
        { Ok(sequence) };
    let repeated = |_key: (u64,u64)| -> (r: bool) ensures !r, { false };
    let fresh = |key: (u64,u64)| -> (r: bool) ensures r == (key == (7u64, sequence)),
        { key.0 == 7 && key.1 == sequence };
    let missing = || -> (r: Result<(u64,u64),&'static str>) ensures r == Err("missing suite"),
        { Err("missing suite") };
    let identity = || -> (r: Result<(u64,u64),&'static str>) ensures r == Ok((200u64,2u64)),
        { Ok((200u64,2u64)) };
    let invalid = policy::action_event(7, target, Err("bad status"), number, repeated, missing);
    let duplicate = policy::action_event(7, target, Ok("passed"), number, repeated, missing);
    let absent = policy::action_event(7, target, Ok("passed"), number, fresh, missing);
    let current = policy::action_event(7, target, Ok("pending"), number, fresh, identity);
    assert(invalid == Err::<policy::ActionEvent,&str>("bad status"));
    assert(duplicate == Err::<policy::ActionEvent,&str>("duplicate Actions run number"));
    assert(absent == Err::<policy::ActionEvent,&str>("missing suite"));
    assert(current matches Ok(e) && e.target == target && !e.completed
        && e.workflow == 7 && e.sequence == sequence && e.suite == 200 && e.attempt == 2);
}

#[cfg(verus_keep_ghost)]
fn action_page_bounds_and_total_drift() {
    let empty = policy::run_page(Some(0), None, 0, 0);
    let full = policy::run_page(Some(1000), None, 0, 100);
    let end = policy::run_page(Some(1000), Some(1000), 900, 100);
    let over = policy::run_page(Some(1001), None, 0, 100);
    let changed = policy::run_page(Some(202), Some(201), 100, 100);
    assert(empty == Ok::<bool, &str>(false));
    assert(full == Ok::<bool, &str>(true));
    assert(end == Ok::<bool, &str>(false));
    assert(over == Err::<bool, &str>("incomplete Actions runs"));
    assert(changed == Err::<bool, &str>("incomplete Actions runs"));
}

#[cfg(verus_keep_ghost)]
fn indexed_actions_bind_each_row_and_preserve_the_first_bad_id() {
    let id = |row: &(u64, u64)| -> (n: Option<u64>) ensures n == Some(row.0), { Some(row.0) };
    let mut prior = std::collections::BTreeMap::new();
    prior.insert(7u64, (7u64, 31u64));
    let mut rows = Vec::new();
    rows.push((8u64, 42u64));
    rows.push((7u64, 99u64));
    rows.push((0u64, 17u64));
    let duplicate = policy::index_action_rows(prior, rows, id);
    let mut bad = Vec::new();
    bad.push((0u64, 11u64));
    let zero = policy::index_action_rows(std::collections::BTreeMap::new(), bad, id);
    proof {
        reveal_with_fuel(policy::indexed_rows, 3);
        assert(duplicate matches Err(e) && e@ == "duplicate Actions ID"@);
        assert(zero matches Err(e) && e@ == "invalid Actions ID"@);
    }
}

#[cfg(verus_keep_ghost)]
fn listing_preserves_transport_errors_and_checks_the_envelope_before_ids() {
    let id = |row: &u64| -> (n: Option<u64>) ensures n == Some(*row), { Some(*row) };
    let read = |mode: u8, page: usize| -> (reply: policy::ActionPage<u8, u64>)
        ensures
            page == 1 ==> match mode {
                0 => reply matches Err(e) && e@ == "denied"@,
                1 => reply == Ok::<_, String>((mode, None, None)),
                _ => reply matches Ok((_, count, Some(rows))) && rows@ == seq![0u64]
                    && count == Some(2u64),
            },
        {
            if mode == 0 { Err("denied".to_string()) }
            else if mode == 1 { Ok((mode, None, None)) }
            else {
                let mut bad = Vec::new();
                bad.push(0u64);
                Ok((mode, Some(2), Some(bad)))
            }
        };
    let denied = policy::collect_actions(0u8, read, id);
    let missing = policy::collect_actions(1u8, read, id);
    let truncated = policy::collect_actions(2u8, read, id);
    assert(denied matches Err(e) && e@ == "denied"@);
    assert(missing matches Err(e) && e@ == "missing Actions list"@);
    assert(truncated matches Err(e) && e@ == "incomplete Actions runs"@);
}

#[cfg(verus_keep_ghost)]
fn a_complete_action_page_returns_the_original_rows_by_id() {
    let id = |row: &(u64, u64)| -> (n: Option<u64>) ensures n == Some(row.0), { Some(row.0) };
    let read = |_: (), page: usize| -> (reply: policy::ActionPage<(), (u64, u64)>)
        ensures page == 1 ==> (reply matches Ok((_, Some(2), Some(rows)))
            && rows@ =~= seq![(9u64, 17u64), (4u64, 23u64)]),
        {
            let mut rows = Vec::new();
            rows.push((9u64, 17u64));
            rows.push((4u64, 23u64));
            Ok(((), Some(2), Some(rows)))
        };
    let result = policy::collect_actions((), read, id);
    proof {
        reveal_with_fuel(policy::indexed_rows, 3);
        assert(result matches Ok(m) && m@ == Map::empty().insert(9u64,(9u64, 17u64)).insert(4u64,(4u64, 23u64)));
    }
}

#[cfg(verus_keep_ghost)]
fn only_selected_positive_workflows_can_change_the_accumulator() {
    let mut selected = std::collections::BTreeSet::new();
    selected.insert(7u64);
    let workflow = |row: &Option<u64>| -> (id: Option<u64>) ensures id == *row, { *row };
    let apply = |_prior: u64, run: u64, w: u64, _row: &Option<u64>| -> (out: Result<u64, String>)
        ensures out == Ok::<u64, String>(run), { Ok(run) };
    let row = 41u64;
    let missing = policy::visit_action((&row, &None), &selected, workflow, apply, 0);
    let zero = policy::visit_action((&row, &Some(0)), &selected, workflow, apply, 0);
    let skipped = policy::visit_action((&row, &Some(8)), &selected, workflow, apply, 0);
    let accepted = policy::visit_action((&row, &Some(7)), &selected, workflow, apply, 0);
    assert(missing matches Err(e) && e@ == "invalid Actions run ID"@);
    assert(zero matches Err(e) && e@ == "invalid Actions run ID"@);
    assert(skipped == Ok::<u64, String>(0));
    assert(accepted == Ok::<u64, String>(41));
}

#[cfg(verus_keep_ghost)]
fn a_selected_error_precedes_an_invalid_workflow_in_a_later_run() {
    let mut selected = std::collections::BTreeSet::new();
    selected.insert(7u64);
    let mut runs = std::collections::BTreeMap::new();
    runs.insert(501u64, 0u64);
    runs.insert(500u64, 7u64);
    let workflow = |row: &u64| -> (id: Option<u64>) ensures id == Some(*row), { Some(*row) };
    let apply = |_prior: (), _run: u64, _w: u64, _row: &u64| -> (out: Result<(), String>)
        ensures out matches Err(e) && e@ == "bad status"@, { Err("bad status".to_string()) };
    let result = policy::scan_actions(&runs, &selected, (), workflow, apply);
    proof {
        let (rows, states) = choose|rows: Seq<(&u64,&u64)>, states: Seq<()>|
            #[trigger] policy::action_scan(runs@, selected@, workflow, apply, (), rows, states, result);
        assert(rows.len() == 2);
        assert(runs@.contains_key(500u64) && runs@[500u64] == 7);
        assert(runs@.contains_key(501u64) && runs@[501u64] == 0);
        assert(rows.contains((&500u64,&7u64)));
        assert(rows.contains((&501u64,&0u64)));
        let keys = rows.map_values(|kv: (&u64, &u64)| *kv.0);
        assert(vstd::std_specs::btree::increasing_seq(keys));
        assert(keys[0] < keys[1]);
        assert(*rows[0].0 == 500 && *rows[0].1 == 7);
        if states.len() > 1 {
            assert(policy::action_step(rows[0], selected@, workflow, apply, states[0], Ok(states[1])));
            assert(false);
        }
        assert(states.len() == 1);
    }
    assert(result matches Err(e) && e@ == "bad status"@);
}

#[cfg(verus_keep_ghost)]
fn required_names_and_workflows_keep_independent_gaps() {
    use policy::{required_slot, track_job, missing_workflows, LatestCheck::*};
    let mut names = Vec::new();
    names.push("second".to_string());
    names.push("build".to_string());
    let second = required_slot(&names, "second", false);
    let build = required_slot(&names, "build", false);
    let optional = required_slot(&names, "Build", false);
    let empty = required_slot(&names, "Build", true);
    assert(names@[0]@ == "second"@ && names@[1]@ == "build"@);
    assert("second"@ != "build"@ && "Build"@ != "build"@ && "Build"@ != "second"@);
    assert(second == Some(0usize) && build == Some(1usize));
    assert(optional.is_none() && empty == Some(2usize));
    let mut jobs = std::collections::BTreeMap::new();
    let mut gaps = std::collections::BTreeSet::new();
    let first = track_job(&mut jobs, &mut gaps, (0,7), Current, false, 1, false);
    let visible = track_job(&mut jobs, &mut gaps, (1,6), Current, false, 2, true);
    let old = track_job(&mut jobs, &mut gaps, (1,6), Superseded, false, 2, false);
    let missing = track_job(&mut jobs, &mut gaps, (1,7), Superseded, false, 1, false);
    assert(first && visible && !old && !missing && gaps@.is_empty());
    assert(jobs@[(1usize,6u64)] && !jobs@[(1usize,7u64)]);
    missing_workflows(&jobs, &mut gaps);
    assert(gaps@.contains(1usize) && !gaps@.contains(0usize));
}

#[cfg(verus_keep_ghost)]
fn pending_and_absent_rerun_jobs_cannot_be_cleared_by_a_later_success() {
    use policy::{track_job, missing_workflows, needs_attempt_job, LatestCheck::*};
    let mut jobs = std::collections::BTreeMap::new();
    let mut gaps = std::collections::BTreeSet::new();
    let pending = needs_attempt_job(&Unresolved, false, 2);
    let first = needs_attempt_job(&Current, false, 1);
    let rerun = needs_attempt_job(&Current, false, 2);
    let empty = needs_attempt_job(&Current, true, 2);
    assert(!pending && !first && rerun && !empty);
    let a = track_job(&mut jobs, &mut gaps, (0,8), Unresolved, false, 2, false);
    let b = track_job(&mut jobs, &mut gaps, (1,8), Current, false, 2, false);
    let c = track_job(&mut jobs, &mut gaps, (1,8), Current, false, 2, true);
    let d = track_job(&mut jobs, &mut gaps, (2,8), Unresolved, true, 2, false);
    assert(!a && !b && c && d && jobs@[(1usize,8u64)] && !jobs@[(2usize,8u64)]);
    assert(gaps@.contains(0usize) && gaps@.contains(1usize) && !gaps@.contains(2usize));
    missing_workflows(&jobs, &mut gaps);
    assert(gaps@.contains(0usize) && gaps@.contains(1usize) && gaps@.contains(2usize));
}

#[cfg(verus_keep_ghost)]
fn rerun_fields(row: &u64) -> (r: (Option<&str>,Option<&str>,Option<&str>))
    ensures r == (Some("build"), Some("completed"), if *row == 1 { Some("SUCCESS") } else { None }),
{
    (Some("build"), Some("completed"), if *row == 1 { Some("SUCCESS") } else { None })
}

#[cfg(verus_keep_ghost)]
fn only_the_exact_rerun_id_can_contribute_its_fields() {
    use policy::{find_attempt_job, LatestCheck::Current};
    use std::collections::BTreeMap;
    let mut cache = BTreeMap::new();
    let key = (500u64, 2u64);
    let read = |s:(), run:u64, attempt:u64| -> (r: ((), Result<BTreeMap<u64,u64>,String>))
        requires run == 500 && attempt == 2,
        ensures r.1 matches Ok(jobs) && vstd::std_specs::btree::btree_map_inv(&jobs)
            && jobs@ == Map::empty().insert(101u64,1u64).insert(99u64,0u64),
        {
            let mut jobs = BTreeMap::new();
            jobs.insert(101u64, 1u64);
            jobs.insert(99u64, 0u64);
            (s, Ok(jobs))
        };
    let identity = |_: &u64| -> (v: (Option<u64>,Option<u64>,bool))
        ensures v == (Some(500u64),Some(2u64),true), { (Some(500),Some(2),true) };
    let absent = find_attempt_job(&mut cache, key, &Current, false, Some(100), "build", "SUCCESS", (),
        read, identity, rerun_fields).1;
    assert(absent == Ok::<bool,String>(false));
    assert(cache@.contains_key(key));
    let ghost before = cache@;
    // Only the next attempt may issue another request.
    let no_read = |s:(), _run:u64, attempt:u64| -> (r: ((), Result<BTreeMap<u64,u64>,String>))
        requires attempt == 3, { (s, Err("unexpected read".to_string())) };
    let broken = find_attempt_job(&mut cache, key, &Current, false, Some(99), "build", "SUCCESS", (),
        no_read, identity, rerun_fields).1;
    assert(broken matches Err(e) && e@ == "invalid remote field /conclusion"@);
    let found = find_attempt_job(&mut cache, key, &Current, false, Some(101), "build", "SUCCESS", (),
        no_read, identity, rerun_fields).1;
    assert(found == Ok::<bool,String>(true));
    let missing = find_attempt_job(&mut cache, key, &Current, false, None, "build", "SUCCESS", (),
        no_read, identity, rerun_fields).1;
    assert(missing matches Err(e) && e@ == "missing check ID"@);
    assert(cache@ == before);
}

#[cfg(verus_keep_ghost)]
fn failed_reads_precede_a_missing_check_and_keep_the_original_cache() {
    use policy::{find_attempt_job, LatestCheck::*};
    use std::collections::BTreeMap;
    let mut cache = BTreeMap::new();
    cache.insert((500u64, 1u64), BTreeMap::new());
    let ghost before = cache@;
    let denied = |s:(), run:u64, attempt:u64| -> (r: ((), Result<BTreeMap<u64,u64>,String>))
        requires run == 500 && attempt == 2,
        ensures r.1 matches Err(e) && e@ == "page two denied"@,
        { (s, Err("page two denied".to_string())) };
    let identity = |_: &u64| -> (v: (Option<u64>,Option<u64>,bool))
        { (None, None, false) };
    let skip = find_attempt_job(&mut cache, (501,2), &Unresolved, false, None,
        "build", "SUCCESS", (), denied, identity, rerun_fields).1;
    assert(skip == Ok::<bool,String>(false) && cache@ == before);
    let bad = find_attempt_job(&mut cache, (500,2), &Current, false, None,
        "build", "SUCCESS", (), denied, identity, rerun_fields).1;
    assert(bad matches Err(e) && e@ == "page two denied"@);
    assert(cache@ == before);
}

#[cfg(verus_keep_ghost)]
fn invalid_last_job_precedes_target_fields_and_is_never_cached() {
    use policy::{find_attempt_job, LatestCheck::Current};
    use std::collections::BTreeMap;
    let mut cache = BTreeMap::new();
    let key = (500u64, 2u64);
    let read = |s:(), run:u64, attempt:u64| -> (r: ((), Result<BTreeMap<u64,u64>,String>))
        requires run == 500 && attempt == 2,
        ensures r.1 matches Ok(jobs) && vstd::std_specs::btree::btree_map_inv(&jobs)
            && jobs@ == Map::empty().insert(100u64,2u64).insert(101u64,1u64),
        {
            let mut jobs = BTreeMap::new();
            jobs.insert(100u64, attempt);
            jobs.insert(101u64, 1u64);
            (s, Ok(jobs))
        };
    let identity = |a: &u64| -> (r: (Option<u64>,Option<u64>,bool))
        ensures r == (Some(500u64),Some(*a),true), { (Some(500),Some(*a),true) };
    let out = find_attempt_job(&mut cache, key, &Current, false, Some(100), "build", "SUCCESS", (),
        read, identity, rerun_fields).1;
    proof {
        if cache@.contains_key(key) {
            let jobs = cache@[key];
            assert(jobs@ == Map::empty().insert(100u64,2u64).insert(101u64,1u64));
            assert(policy::attempt_scan(jobs@, key, identity, true));
            let (rows, n) = choose|rows: Seq<(&u64,&u64)>, n: int|
                #[trigger] policy::checked_jobs(jobs@, key, identity, rows, n) && n == rows.len();
            assert(jobs@.contains_key(101u64) && jobs@[101u64] == 1);
            assert(rows.contains((&101u64, &1u64)));
            let i = rows.index_of((&101u64, &1u64));
            assert(identity.ensures((rows[i].1,), (Some(500u64),Some(2u64),true)));
            assert(false);
        }
    }
    assert(out matches Err(e) && e@ == "Actions job attempt mismatch"@);
    assert(cache@.is_empty());
}

#[cfg(verus_keep_ghost)]
fn a_missing_job_is_tracked_without_registering_its_source() {
    use policy::{deliver_row, record_action, start_actions, start_delivery, Origin, RequiredRow};
    use std::collections::BTreeMap;
    let (mut events, mut seen) = start_actions();
    let ids = || -> (r: Result<(u64,u64),&'static str>) ensures r == Ok((200u64,2u64)),
        { Ok((200,2)) };
    let number = || -> (r: Result<u64,&'static str>) ensures r == Ok(17u64), { Ok(17) };
    let added = record_action(&mut events, &mut seen, 500, 7, true, Ok("passed"), number, ids);
    assert(added.is_ok());
    let read = |s:u8, run:u64, attempt:u64| -> (r: (u8, Result<BTreeMap<u64,u64>,String>))
        ensures r.0 == if s == 0 && run == 500 && attempt == 2 { 1u8 } else { 2u8 },
            r.1 matches Ok(jobs) && vstd::std_specs::btree::btree_map_inv(&jobs) && jobs@.is_empty(),
        { (if s == 0 && run == 500 && attempt == 2 { 1 } else { 2 }, Ok(BTreeMap::new())) };
    let identity = |_:&u64| -> (r: (Option<u64>,Option<u64>,bool)) { (None,None,false) };
    let row = RequiredRow { slot:3, name:"build", state:"SUCCESS", empty:false,
        origin:Origin::PullRequest, run:Some(500), workflow:Some(7), suite:Some(200),
        attempt:Some(2), check:Some(100) };
    let (d, skip) = deliver_row(&events, &row, start_delivery(0u8), read, identity, rerun_fields);
    assert(skip.is_ok() && d.source == 1 && d.cache@.contains_key((500u64,2u64)));
    assert(d.jobs@.contains_key((3usize,7u64)) && !d.jobs@[(3usize,7u64)]);
    assert(d.checks.unresolved@.contains(3usize));
    assert(d.first@.is_empty() && d.seen@.is_empty() && d.checks.observed@.is_empty());

    // A different, current first attempt for the same name is recorded,
    // without forgetting the first workflow's gap.
    let first = || -> (r: Result<(u64,u64),&'static str>) ensures r == Ok((201u64,1u64)),
        { Ok((201,1)) };
    let other = record_action(&mut events, &mut seen, 501, 8, true, Ok("passed"), number, first);
    assert(other.is_ok());
    let green = RequiredRow { slot:3, name:"build", state:"SUCCESS", empty:false,
        origin:Origin::PullRequest, run:Some(501), workflow:Some(8), suite:Some(201),
        attempt:Some(1), check:Some(101) };
    let (d, kept) = deliver_row(&events, &green, d, read, identity, rerun_fields);
    assert(kept.is_ok() && d.source == 1 && d.jobs@[(3usize,8u64)]);
    assert(d.checks.unresolved@.contains(3usize) && d.checks.observed@[3usize]@ == "SUCCESS"@);
    assert(d.first@[3usize] == Some(8u64) && d.seen@.contains((3usize,201u64)));

    let commit = RequiredRow { slot:4, name:"lint", state:"FAILURE", empty:false,
        origin:Origin::Commit, run:None, workflow:Some(9), suite:Some(202),
        attempt:None, check:Some(102) };
    let (next, ok) = deliver_row(&events, &commit, d, read, identity, rerun_fields);
    assert(ok.is_ok() && next.source == 1 && next.checks.unresolved@.contains(3usize));
    assert(next.checks.observed@[4usize]@ == "FAILURE"@ && next.first@[4usize] == Some(9u64));
    assert(next.seen@.contains((4usize,202u64)) && !next.seen@.contains((3usize,200u64)));
    let (_, rejected) = deliver_row(&events, &commit, next, read, identity, rerun_fields);
    assert(rejected matches Err(e) && e@ == "empty or ambiguous check name"@);
}

#[cfg(verus_keep_ghost)]
fn foreign_run_skips_then_the_job_error_precedes_a_missing_run() {
    use policy::{Delivery, Origin, RequiredRow, record_action, start_actions, start_delivery};
    use std::collections::BTreeMap;
    let (mut events, mut seen) = start_actions();
    let ids = || -> (r: Result<(u64,u64),&'static str>) ensures r == Ok((200u64,2u64)),
        { Ok((200,2)) };
    let a = || -> (r: Result<u64,&'static str>) ensures r == Ok(17u64), { Ok(17) };
    let b = || -> (r: Result<u64,&'static str>) ensures r == Ok(18u64), { Ok(18) };
    let one = record_action(&mut events, &mut seen, 500, 7, false, Ok("passed"), a, ids);
    let other = || -> (r: Result<(u64,u64),&'static str>) ensures r == Ok((201u64,2u64)),
        { Ok((201,2)) };
    let two = record_action(&mut events, &mut seen, 501, 7, true, Ok("passed"), b, other);
    assert(one.is_ok() && two.is_ok());
    let read = |s:u8, run:u64, attempt:u64| -> (r: (u8, Result<BTreeMap<u64,u64>,String>))
        ensures r.1 matches Err(e) && e@ == if s == 0 && run == 501 && attempt == 2 {
            "denied"@
        } else { "unexpected read"@ },
        {
            let error = if s == 0 && run == 501 && attempt == 2 { "denied" } else { "unexpected read" };
            (1, Err(error.to_string()))
        };
    let identity = |_:&u64| -> (r: (Option<u64>,Option<u64>,bool)) { (None,None,false) };
    let mut rows = Vec::new();
    rows.push(RequiredRow { slot:0, name:"build", state:"SUCCESS", empty:false,
        origin:Origin::PullRequest, run:Some(500), workflow:Some(7), suite:Some(200),
        attempt:Some(2), check:Some(100) });
    rows.push(RequiredRow { slot:1, name:"test", state:"SUCCESS", empty:false,
        origin:Origin::PullRequest, run:Some(501), workflow:Some(7), suite:Some(201),
        attempt:Some(2), check:Some(101) });
    rows.push(RequiredRow { slot:2, name:"lint", state:"SUCCESS", empty:false,
        origin:Origin::PullRequest, run:Some(502), workflow:Some(7), suite:Some(202),
        attempt:Some(2), check:Some(102) });
    let start = start_delivery(0u8);
    let out = policy::deliver_required(&events, rows.as_slice(), start, read, identity, rerun_fields);
    proof {
        let (states, last) = choose|states:Seq<Delivery<u8,u64>>,last:Delivery<u8,u64>|
            #[trigger] policy::required_scan(&events, rows@, start, read, identity, rerun_fields,
                states, last, out);
        assert(states.len() > 1);
        assert(policy::required_step(&events, &rows@[0], &states[0], &states[1],
            read, identity, rerun_fields, Ok(())));
        assert(states[1].source == 0 && states[1].jobs@.is_empty() && states[1].cache@.is_empty());
        assert(states[1].checks.observed@.is_empty());
        if states.len() > 2 {
            assert(policy::required_step(&events, &rows@[1], &states[1], &states[2],
                read, identity, rerun_fields, Ok(())));
            assert(false);
        }
        assert(states.len() == 2);
    }
    assert(out matches Err(e) && e@ == "denied"@);
}

#[cfg(verus_keep_ghost)]
fn attempt_job_identity_precedes_missing_conclusion() {
    use policy::rerun_job;
    let absent = rerun_job("build", "SUCCESS", None);
    let name = rerun_job("build", "SUCCESS", Some((Some("Build"), Some("completed"), None)));
    let status = rerun_job("build", "SUCCESS", Some((Some("build"), Some("COMPLETED"), None)));
    let invalid = rerun_job("build", "SUCCESS", Some((Some("build"), Some("completed"), None)));
    assert(absent == Ok::<bool,&str>(false));
    assert(name matches Err(e) && e@ == "Actions job conclusion mismatch"@);
    assert(status matches Err(e) && e@ == "Actions job conclusion mismatch"@);
    assert(invalid matches Err(e) && e@ == "invalid remote field /conclusion"@);
    let valid = rerun_job("build", "SUCCESS", Some((Some("build"), Some("completed"), Some("SucCesS"))));
    let bad = rerun_job("build", "SUCCESS", Some((Some("build"), Some("completed"), Some("succesX"))));
    proof {
        reveal_strlit("SUCCESS"); reveal_strlit("SucCesS"); reveal_strlit("succesX");
        vstd::string::is_ascii_spec_bytes("SUCCESS");
        vstd::string::is_ascii_spec_bytes("SucCesS");
        vstd::string::is_ascii_spec_bytes("succesX");
        let a = "SucCesS".spec_bytes();
        let b = "SUCCESS".spec_bytes();
        assert forall|i:int| 0 <= i < 7 implies
            policy::fold_ascii(#[trigger] a[i]) == policy::fold_ascii(b[i]) by {
            assert(i == 0 || i == 1 || i == 2 || i == 3 || i == 4 || i == 5 || i == 6);
        }
        assert(policy::fold_ascii("succesX".spec_bytes()[6]) != policy::fold_ascii(b[6]));
    }
    assert(valid == Ok::<bool,&str>(true));
    assert(bad matches Err(e) && e@ == "Actions job conclusion mismatch"@);
}

#[cfg(verus_keep_ghost)]
fn only_a_missing_link_allows_the_fork_fallback(base: &str) {
    let row = (Some(42u64), Some("topic"), Some("head"), Some(base));
    let pr = (42u64, "topic", "head", "dev");
    let empty = policy::source_link(0, row, pr);
    let one = policy::source_link(1, row, pr);
    let many = policy::source_link(2, row, pr);
    let malformed = policy::source_link(1, (Some(42), Some("topic"), Some("head"), None), pr);
    let fork = policy::source_association(false, empty, true, false, false);
    let single = policy::source_association(false, one, true, false, false);
    let ambiguous = policy::source_association(false, many, true, false, false);
    let broken = policy::source_association(false, malformed, true, false, false);
    assert(fork && !ambiguous && !broken);
    assert(single == (base@ == "dev"@));
}

#[cfg(verus_keep_ghost)]
fn selected_and_required_runs_share_a_workflow_but_not_a_foreign_maximum() {
    use policy::{record_action, required_run, selected_run_pin, LatestCheck};
    let (mut events, mut seen) = policy::start_actions();
    let high = || -> (r: Result<u64,&'static str>) ensures r == Ok(54u64), { Ok(54) };
    let low = || -> (r: Result<u64,&'static str>) ensures r == Ok(53u64), { Ok(53) };
    let ids = || -> (r: Result<(u64,u64),&'static str>) ensures r == Ok((557u64,2u64)),
        { Ok((557,2)) };
    let absent = required_run(&events, 857, None, None, None);
    let unlisted = selected_run_pin(&events, 857);
    assert(absent matches Err(e) && e@ == "missing Actions run"@);
    assert(unlisted matches Err(e) && e@ == "missing selected Actions run"@);
    let pending = record_action(&mut events, &mut seen, 857, 8, true, Ok("pending"), low, ids);
    let other = record_action(&mut events, &mut seen, 858, 7, true, Ok("passed"), high, ids);
    let foreign = record_action(&mut events, &mut seen, 859, 8, false, Ok("passed"), high, ids);
    assert(pending.is_ok() && other.is_ok() && foreign.is_ok());
    let mismatch = required_run(&events, 859, Some(8), Some(557), Some(1));
    let missing = required_run(&events, 857, Some(8), None, None);
    let check = required_run(&events, 857, Some(8), Some(557), Some(2));
    let selected = selected_run_pin(&events, 857);
    let rejected = selected_run_pin(&events, 859);
    assert(mismatch matches Err(e) && e@ == "Actions suite or attempt mismatch"@);
    assert(missing matches Err(e) && e@ == "invalid suite"@);
    assert(check == Ok::<_,&str>(Some((LatestCheck::Unresolved,8u64,2u64))));
    assert(selected == Ok::<_,&str>((8u64,2u64)));
    assert(rejected matches Err(e) && e@ == "selected Actions run does not belong to the current PR"@);
    let next = || -> (r: Result<u64,&'static str>) ensures r == Ok(55u64), { Ok(55) };
    let newer = record_action(&mut events, &mut seen, 856, 8, true, Ok("passed"), next, ids);
    let old = required_run(&events, 857, Some(8), Some(557), Some(2));
    let stale = selected_run_pin(&events, 857);
    assert(newer.is_ok() && old == Ok::<_,&str>(Some((LatestCheck::Superseded,8u64,2u64))));
    assert(stale matches Err(e) && e@ == "selected Actions run does not belong to the current PR"@);
}

#[cfg(verus_keep_ghost)]
fn explicit_null_allows_status_but_a_missing_conclusion_stops(null: bool, status: bool, head: bool) {
    let fields = |key: &'static str| -> (v: (bool, Option<&'static str>))
        requires key@ == "conclusion"@ || (null && key@ == "status"@)
            || (null && status && key@ == "head_sha"@),
        ensures v == if key@ == "conclusion"@ { (null,None) }
            else if key@ == "status"@ { (false,if status { Some("queued") } else { None }) }
            else { (false,if head { Some("live") } else { None }) },
    {
        if key == "conclusion" { (null,None) }
        else if key == "status" { (false,if status { Some("queued") } else { None }) }
        else { (false,if head { Some("live") } else { None }) }
    };
    let state = policy::action_outcome("live",fields);
    if !null { assert(state == Err::<&str,&str>("invalid remote field /conclusion")); }
    else if !status { assert(state == Err::<&str,&str>("invalid remote field /status")); }
    else if !head { assert(state == Err::<&str,&str>("invalid remote field /head_sha")); }
    else { assert(state matches Ok(label) && label@ == "pending"@); }
}

#[cfg(verus_keep_ghost)]
fn completed_fields_compare_the_observed_head_to_the_expected_head(current: bool) {
    let fields = |key: &'static str| -> (v: (bool, Option<&'static str>))
        ensures v == (false,Some(if key@ == "status"@ { "completed" }
            else if key@ == "conclusion"@ { "success" } else { "observed" })),
    {
        (false,Some(if key == "status" { "completed" }
            else if key == "conclusion" { "success" } else { "observed" }))
    };
    let state = policy::action_outcome(if current { "observed" } else { "different" },fields);
    if current { assert(state matches Ok(s) && s@ == "passed"@); }
    else { assert(state matches Ok(s) && s@ == "stale"@); }
}

#[cfg(verus_keep_ghost)]
fn action_identity_needs_the_suite_before_the_attempt(suite: u64, attempt: u64) {
    let ids = |key: &'static str| -> (v: Option<u64>)
        requires key@ == "check_suite_id"@ || (suite != 0 && key@ == "run_attempt"@),
        ensures v == Some(if key@ == "check_suite_id"@ { suite } else { attempt }),
    { Some(if key == "check_suite_id" { suite } else { attempt }) };
    let pair = policy::action_identity(ids);
    if suite == 0 || attempt == 0 { assert(pair == Err::<(u64,u64),&str>("invalid Actions run ID")); }
    else { assert(pair == Ok::<_,&str>((suite,attempt))); }
    let number = policy::action_number(|key: &'static str| -> (n: Option<u64>)
        requires key@ == "run_number"@, ensures n == Some(attempt), { Some(attempt) });
    if attempt == 0 { assert(number == Err::<u64,&str>("invalid Actions run ID")); }
    else { assert(number == Ok::<u64,&str>(attempt)); }
}

#[cfg(verus_keep_ghost)]
fn selected_row_delivers_only_the_first_error_or_its_own_indexes(stage: u8, target: bool) {
    let (mut events, mut seen) = policy::start_actions();
    let selected = if stage == 0 { Err("source".to_string()) } else { Ok(target) };
    let state = || -> (s: Result<&'static str,&'static str>)
        requires stage > 0,
        ensures s == if stage == 1 { Err("status") } else { Ok("pending") },
    { if stage == 1 { Err("status") } else { Ok("pending") } };
    let number = || -> (n: Result<u64,&'static str>)
        requires stage > 1,
        ensures n == if stage == 2 { Err("sequence") } else { Ok(53u64) },
    { if stage == 2 { Err("sequence") } else { Ok(53) } };
    let identity = || -> (p: Result<(u64,u64),&'static str>)
        requires stage > 2,
        ensures p == if stage == 3 { Err("identity") } else { Ok((557u64,3u64)) },
    { if stage == 3 { Err("identity") } else { Ok((557,3)) } };
    let result = policy::record_observation(&mut events,&mut seen,857,8,selected,state,number,identity);
    if stage < 4 {
        let reason = if stage == 0 { "source" } else if stage == 1 { "status" }
            else if stage == 2 { "sequence" } else { "identity" };
        assert(result matches Err(e) && e@ == reason@);
        assert(seen@.is_empty() && events.runs@.is_empty() && events.latest@.is_empty());
    } else {
        assert(result.is_ok() && seen@.contains((8u64,53u64)) && events.runs@.contains_key(857u64));
        let ghost row = events.runs@[857u64];
        assert(row.sequence == 53 && row.suite == 557 && row.workflow == 8 && row.attempt == 3);
        assert(!row.completed && row.target == target && events.latest@.contains_key(8u64) == target);
        if target { assert(events.latest@[8u64] == 53); }
        let again = policy::record_observation(&mut events,&mut seen,858,8,Ok(true),state,number,
            || -> (p: Result<(u64,u64),&'static str>) requires stage < 4, { Err("too late") });
        assert(again matches Err(e) && e@ == "duplicate Actions run number"@);
        assert(events.runs@[857u64] == row && !events.runs@.contains_key(858u64));
    }
}

#[cfg(verus_keep_ghost)]
fn foreign_numbers_are_reserved_but_do_not_displace_target_runs() {
    let (mut events, mut seen) = policy::start_actions();
    let high = || -> (r: Result<u64,&'static str>) ensures r == Ok(900u64), { Ok(900) };
    let low = || -> (r: Result<u64,&'static str>) ensures r == Ok(500u64), { Ok(500) };
    let identity = || -> (r: Result<(u64,u64),&'static str>) ensures r == Ok((200u64,1u64)),
        { Ok((200,1)) };
    let foreign = policy::record_action(&mut events, &mut seen, 499, 7, false, Ok("passed"), high, identity);
    assert(foreign.is_ok() && !events.runs@[499u64].target && events.latest@.is_empty());
    let current = policy::record_action(&mut events, &mut seen, 500, 7, true, Ok("pending"), low, identity);
    assert(current.is_ok() && events.latest@[7u64] == 500 && !events.runs@[500u64].completed);
    let other = policy::record_action(&mut events, &mut seen, 501, 8, true, Ok("passed"), high, identity);
    assert(other.is_ok() && events.latest@[8u64] == 900 && events.latest@[7u64] == 500);
    let missing = || -> (r: Result<(u64,u64),&'static str>) ensures r == Err("missing attempt"),
        { Err("missing attempt") };
    let duplicate = policy::record_action(&mut events, &mut seen, 502, 7, true, Ok("passed"), high, missing);
    assert(duplicate == Err::<(),&str>("duplicate Actions run number"));
    assert(!events.runs@.contains_key(502u64) && events.latest@[7u64] == 500);
}

#[cfg(verus_keep_ghost)]
fn rejected_actions_publish_nothing_and_later_runs_cannot_lower_the_maximum() {
    let (mut events, mut seen) = policy::start_actions();
    let high = || -> (r: Result<u64,&'static str>) ensures r == Ok(9u64), { Ok(9) };
    let low = || -> (r: Result<u64,&'static str>) ensures r == Ok(8u64), { Ok(8) };
    let identity = || -> (r: Result<(u64,u64),&'static str>) ensures r == Ok((20u64,2u64)),
        { Ok((20,2)) };
    let missing = || -> (r: Result<(u64,u64),&'static str>) ensures r == Err("missing suite"),
        { Err("missing suite") };
    let absent = policy::record_action(&mut events, &mut seen, 1, 7, true, Ok("passed"), high, missing);
    assert(absent == Err::<(),&str>("missing suite") && seen@.is_empty() && events.runs@.is_empty());
    let first = policy::record_action(&mut events, &mut seen, 2, 7, true, Ok("passed"), high, identity);
    let older = policy::record_action(&mut events, &mut seen, 3, 7, true, Ok("passed"), low, identity);
    assert(first.is_ok() && older.is_ok() && events.latest@[7u64] == 9);
    let bad = policy::record_action(&mut events, &mut seen, 4, 7, true, Err("bad status"), high, missing);
    assert(bad == Err::<(),&str>("bad status") && !events.runs@.contains_key(4u64));
}

#[cfg(verus_keep_ghost)]
fn pending_shared_pr_defers_merge_and_terminal_results_skip_extra_runs(
    shared: bool, foreign: bool, listed: bool, requested: bool,
) {
    let missing = policy::required_check_state(None, false, false, false);
    let states = [missing];
    let checks = policy::fold_required_checks(&states);
    let outcome = policy::snapshot_outcome_label(checks);
    let waiting = policy::pending_actions(outcome, true, false, false, false, requested);
    let green = policy::pending_actions("passed", shared, foreign, true, listed, requested);
    let red = policy::pending_actions("failed", shared, foreign, true, listed, requested);
    assert(waiting.0 && waiting.1 == requested);
    assert(!green.0 && !green.1 && !red.0 && !red.1);
}

#[cfg(verus_keep_ghost)]
fn unresolved_target_blocks_a_same_name_success(shared: bool, legacy: bool) {
    let state = policy::required_check_state(Some("SUCCESS"), true, true, legacy);
    let outcome = policy::snapshot_outcome_label(policy::fold_required_checks(&[state]));
    let actions = policy::pending_actions(outcome, shared, false, true, true, false);
    assert(state@ == "MISSING"@ && outcome@ == "pending"@);
    assert(actions.0 && !actions.1);
}

#[cfg(verus_keep_ghost)]
fn reusable_pins_check_the_revision_and_named_version(sha: &str, other: &str) {
    let tag = Some(("refs/tags/v2", "v2"));
    let pinned = policy::workflow_pin(sha, sha, None);
    let wrong = policy::workflow_pin(sha, other, None);
    let named = policy::workflow_pin(sha, "v2", tag);
    let valid = policy::valid_sha_text(sha);
    assert(pinned == valid && named == valid);
    assert(wrong == (valid && sha@ == other@));
}

#[cfg(verus_keep_ghost)]
fn workflow_fields_stop_before_the_next_read(sha:bool, path:bool, owner:bool, absent:bool) {
    use policy::{WorkflowPath, WorkflowRef};
    proof {
        reveal_strlit("sha"); reveal_strlit("path"); reveal_strlit("ref");
        reveal_strlit("w.yml"); reveal_strlit(".yml");
        vstd::string::is_ascii_spec_bytes("w.yml");
        vstd::string::is_ascii_spec_bytes(".yml");
        assert("w.yml".spec_bytes().subrange(1,5) =~= ".yml".spec_bytes());
        assert(policy::workflow_file("w.yml".spec_bytes()));
    }
    let field = |key:&'static str| -> (v:Option<Option<&'static str>>)
        requires key@ == "sha"@ || (sha && key@ == "path"@)
            || (sha && path && owner && key@ == "ref"@),
        ensures v == if key@ == "sha"@ { if sha { Some(Some("oid")) } else { None } }
            else if key@ == "path"@ { if path { Some(Some("file")) } else { Some(None) } }
            else if absent { None } else { Some(None) },
    {
        if policy::same_text(key,"sha") { if sha { Some(Some("oid")) } else { None } }
        else if policy::same_text(key,"path") { if path { Some(Some("file")) } else { Some(None) } }
        else if absent { None } else { Some(None) }
    };
    let split = |_:&'static str, dir:&'static str, sep:&'static str| -> (p:Option<WorkflowPath<'static>>)
        requires dir@ == "/.github/workflows/"@, sep@ == "@"@,
        ensures p == Some(WorkflowPath {owner:"x/y",file:"w.yml",version:"v",valid_owner:owner}),
        { Some(WorkflowPath {owner:"x/y",file:"w.yml",version:"v",valid_owner:owner}) };
    let out = policy::decode_workflow(field,split,|_:&'static str,_:usize| None);
    proof {
        if !sha { assert(out == Err::<WorkflowRef,&str>("invalid remote field /sha")); }
        else if !path { assert(out == Err::<WorkflowRef,&str>("invalid remote field /path")); }
        else if !owner || !absent {
            assert(out == Err::<WorkflowRef,&str>("invalid Actions workflow reference"));
        } else {
            assert(out == Ok::<_,&str>(WorkflowRef::Dependency {oid:"oid",version:"v",named:None}));
        }
    }
}

#[cfg(verus_keep_ghost)]
fn workflow_merge_keeps_noncanonical_evidence(padded:bool) {
    use policy::{WorkflowPath, WorkflowRef};
    proof {
        reveal_strlit("sha"); reveal_strlit("path"); reveal_strlit("ref");
        reveal_strlit("w.yaml"); reveal_strlit(".yaml");
        vstd::string::is_ascii_spec_bytes("w.yaml");
        vstd::string::is_ascii_spec_bytes(".yaml");
        assert("w.yaml".spec_bytes().subrange(1,6) =~= ".yaml".spec_bytes());
        assert(policy::workflow_file("w.yaml".spec_bytes()));
        reveal_strlit("refs/pull/42/merge"); reveal_strlit("refs/pull/042/merge");
        vstd::string::is_ascii_spec_bytes("refs/pull/42/merge");
        vstd::string::is_ascii_spec_bytes("refs/pull/042/merge");
        reveal_strlit("refs/pull/"); reveal_strlit("/merge");
        vstd::string::is_ascii_spec_bytes("refs/pull/");
        vstd::string::is_ascii_spec_bytes("/merge");
        let digits = "refs/pull/42/merge".spec_bytes();
        let zeros = "refs/pull/042/merge".spec_bytes();
        assert(digits.subrange(0,10) =~= "refs/pull/".spec_bytes());
        assert(zeros.subrange(0,10) =~= "refs/pull/".spec_bytes());
        assert(digits.subrange(12,18) =~= "/merge".spec_bytes());
        assert(zeros.subrange(13,19) =~= "/merge".spec_bytes());
        assert(policy::pull_digits(digits) =~= seq![52u8,50u8]);
        assert(policy::pull_digits(zeros) =~= seq![48u8,52u8,50u8]);
        reveal_with_fuel(policy::pr_decimal,4);
        assert(policy::pull_number(digits) == Some((42u64,true)));
        assert(policy::pull_number(zeros) == Some((42u64,false)));
    }
    let reference = if padded { "refs/pull/042/merge" } else { "refs/pull/42/merge" };
    let field = |key:&'static str| -> (v:Option<Option<&'static str>>)
        ensures v == Some(Some(if key@ == "ref"@ { reference } else { "oid" })),
        { Some(Some(if policy::same_text(key,"ref") { reference } else { "oid" })) };
    let split = |_:&'static str,_:&'static str,_:&'static str| -> (p:Option<WorkflowPath<'static>>)
        ensures p == Some(WorkflowPath {owner:"x/y",file:"w.yaml",version:"v",valid_owner:true}),
        { Some(WorkflowPath {owner:"x/y",file:"w.yaml",version:"v",valid_owner:true}) };
    let out = policy::decode_workflow(field,split,|_:&'static str,_:usize| None);
    assert(out == Ok::<_,&str>(WorkflowRef::Merge {
        number:42, oid:"oid", owner:"x/y", version:"v", canonical:!padded }));
}

#[cfg(verus_keep_ghost)]
fn named_workflows_deliver_the_raw_ref_and_suffix(tag:bool, valid:bool, nested:bool) {
    use policy::{WorkflowPath, WorkflowRef};
    let raw = if tag { "refs/tags/v1" } else { "refs/heads/v1" };
    let file = if nested { "a/b.yml" } else { "b.yml" };
    proof {
        reveal_strlit("sha"); reveal_strlit("path"); reveal_strlit("ref");
        reveal_strlit("a/b.yml"); reveal_strlit("b.yml"); reveal_strlit(".yml");
        vstd::string::is_ascii_spec_bytes("a/b.yml");
        vstd::string::is_ascii_spec_bytes("b.yml");
        vstd::string::is_ascii_spec_bytes(".yml");
        reveal_strlit("refs/tags/v1"); reveal_strlit("refs/heads/v1");
        vstd::string::is_ascii_spec_bytes("refs/tags/v1");
        vstd::string::is_ascii_spec_bytes("refs/heads/v1");
        reveal_strlit("refs/tags/"); reveal_strlit("refs/heads/"); reveal_strlit("refs/pull/");
        vstd::string::is_ascii_spec_bytes("refs/tags/");
        vstd::string::is_ascii_spec_bytes("refs/heads/");
        vstd::string::is_ascii_spec_bytes("refs/pull/");
        assert("a/b.yml".spec_bytes()[1] == b'/');
        assert(!policy::workflow_file("a/b.yml".spec_bytes()));
        assert("b.yml".spec_bytes().subrange(1,5) =~= ".yml".spec_bytes());
        assert(policy::workflow_file("b.yml".spec_bytes()));
        assert(raw.spec_bytes().subrange(0,10)[5] != "refs/pull/".spec_bytes()[5]);
        assert(!policy::prefix_at(raw.spec_bytes(),0,"refs/pull/".spec_bytes()));
        if tag { assert(raw.spec_bytes().subrange(0,10) =~= "refs/tags/".spec_bytes()); }
        else {
            assert(raw.spec_bytes().subrange(0,10)[5] != "refs/tags/".spec_bytes()[5]);
            assert(!policy::prefix_at(raw.spec_bytes(),0,"refs/tags/".spec_bytes()));
            assert(raw.spec_bytes().subrange(0,11) =~= "refs/heads/".spec_bytes());
        }
    }
    let field = |key:&'static str| -> (v:Option<Option<&'static str>>)
        requires !nested || key@ != "ref"@,
        ensures v == Some(Some(if key@ == "ref"@ { raw } else { "sha" })),
        { Some(Some(if key == "ref" { raw } else { "sha" })) };
    let split = |_:&'static str,_:&'static str,_:&'static str| -> (p:Option<WorkflowPath<'static>>)
        ensures p == Some(WorkflowPath {owner:"x/y",file,version:"v1",valid_owner:true}),
        { Some(WorkflowPath {owner:"x/y",file,version:"v1",valid_owner:true}) };
    let name = |r:&'static str,i:usize| -> (n:Option<(&'static str,bool)>)
        ensures n == if r@ == raw@ && i == (if tag { 10usize } else { 11usize }) {
            Some(("v1",valid)) } else { None },
        { if r == raw && i == (if tag { 10 } else { 11 }) { Some(("v1",valid)) } else { None } };
    let out = policy::decode_workflow(field,split,name);
    if nested || !valid { assert(out == Err::<WorkflowRef,&str>("invalid Actions workflow reference")); }
    else {
        assert(out == Ok::<_,&str>(WorkflowRef::Dependency {
            oid:"sha", version:"v1", named:Some((raw,"v1")) }));
    }
}

#[cfg(verus_keep_ghost)]
fn a_dependency_preserves_the_first_local_revision_and_the_first_failure<'a>(
    a:&'a str, b:&'a str, bad_before:bool, malformed:bool,
)
    requires policy::sha_format(a.spec_bytes()), policy::sha_format(b.spec_bytes()),
{
    use policy::WorkflowRef;
    let mut rows = Vec::new();
    rows.push(1u8);
    rows.push(2);
    if bad_before { rows.push(0); }
    rows.push(3);
    if malformed { rows.push(0); }
    let read = |k:&u8| -> (r:Result<WorkflowRef<'_>,String>)
        ensures
            if *k == 0 { r matches Err(e) && e@ == "bad field"@ }
            else if *k == 2 { r == Ok::<_,String>(WorkflowRef::Dependency {
                oid:b, version:b, named:None }) }
            else { let oid = if *k == 1 { a } else { b };
                r == Ok::<_,String>(WorkflowRef::Merge { number:42, oid, owner:"x/y", version:oid, canonical:true }) },
    {
        if *k == 0 { Err("bad field".to_string()) }
        else if *k == 2 { Ok(WorkflowRef::Dependency { oid:b, version:b, named:None }) }
        else {
            let oid = if *k == 1 { a } else { b };
            Ok(WorkflowRef::Merge { number:42, oid, owner:"x/y", version:oid, canonical:true })
        }
    };
    let current = || -> (r:Result<&'a str,String>)
        requires !bad_before && !malformed && a@ == b@,
        ensures r == Ok::<_,String>(a),
        { Ok(a) };
    let fallback = || -> (r:Result<bool,String>) ensures r == Ok::<_,String>(false), { Ok(false) };
    proof { reveal_with_fuel(policy::reference_rows, 6); }
    let result = policy::resolve_run_target(Some(rows.as_slice()),read,"x/y",42,current,
        true,true,"pull_request",fallback);
    proof {
        if bad_before {
            assert(result matches Err(e) && e@ == "bad field"@);
        } else if a@ != b@ {
            assert(result matches Err(e) && e@ == "ambiguous Actions merge reference"@);
        } else if malformed {
            assert(result matches Err(e) && e@ == "bad field"@);
        } else {
            assert(result == Ok::<bool,String>(true));
        }
    }
}

#[cfg(verus_keep_ghost)]
fn an_explicit_revision_precedes_even_a_matching_association<'a>(
    actual:&'a str, observed:&'a str, foreign:bool, canonical:bool, local:bool, version:&'a str,
)
    requires policy::sha_format(observed.spec_bytes()),
{
    use policy::WorkflowRef;
    let number = if foreign { 43u64 } else { 42u64 };
    let owner = if local { "x/y" } else { "z/t" };
    let mut rows = Vec::new();
    rows.push(());
    let read = |_:&()| -> (r:Result<WorkflowRef<'_>,String>)
        ensures r == Ok::<_,String>(WorkflowRef::Merge { number, oid:observed, owner, version, canonical }),
        { Ok(WorkflowRef::Merge { number, oid:observed, owner, version, canonical }) };
    let current = || -> (r:Result<&'a str,String>) ensures r == Ok::<_,String>(actual), { Ok(actual) };
    let fallback = || -> (r:Result<bool,String>) ensures r == Ok::<_,String>(true), { Ok(true) };
    proof { reveal_with_fuel(policy::reference_rows, 2); }
    let result = policy::resolve_run_target(Some(rows.as_slice()),read,"x/y",42,current,
        true,true,"pull_request",fallback);
    proof {
        if !local || !canonical || version@ != observed@ {
            assert(result matches Err(e) && e@ == "ambiguous Actions merge reference"@);
        } else if !policy::sha_format(actual.spec_bytes()) {
            assert(result matches Err(e) && e@ == "missing current merge revision"@);
        } else if foreign {
            assert(result == Ok::<bool,String>(false));
        } else if actual@ != observed@ {
            assert(result matches Err(e) && e@ == "Actions merge revision mismatch"@);
        } else {
            assert(result == Ok::<bool,String>(true));
        }
    }
}

#[cfg(verus_keep_ghost)]
fn only_a_complete_dependency_list_admits_the_link<'a>(oid:&'a str, version:&'a str)
    requires policy::sha_format(oid.spec_bytes()),
{
    use policy::WorkflowRef;
    let mut rows = Vec::new();
    rows.push(());
    let read = |_:&()| -> (r:Result<WorkflowRef<'_>,String>)
        ensures r == Ok::<_,String>(WorkflowRef::Dependency { oid, version, named:None }),
        { Ok(WorkflowRef::Dependency { oid, version, named:None }) };
    let current = || -> (r:Result<&'a str,String>) ensures r.is_err(), { Err("revision".to_string()) };
    let fallback = || -> (r:Result<bool,String>)
        requires version@ == oid@,
        ensures r matches Err(e) && e@ == "first link error"@,
        { Err("first link error".to_string()) };
    proof { reveal_with_fuel(policy::reference_rows, 2); }
    let missing = policy::resolve_run_target(None,read,"x/y",42,current,true,true,"pull_request",fallback);
    assert(missing matches Err(e) && e@ == "missing Actions merge evidence"@);
    let result = policy::resolve_run_target(Some(rows.as_slice()),read,"x/y",42,current,
        true,true,"pull_request",fallback);
    proof {
        if version@ == oid@ {
            assert(result matches Err(e) && e@ == "first link error"@);
        } else {
            assert(result matches Err(e) && e@ == "invalid Actions workflow reference"@);
        }
    }
}

#[cfg(verus_keep_ghost)]
fn missing_source_fields_depend_on_repository_identity(local:bool, has_repo:bool) {
    proof { reveal_strlit("a"); reveal_strlit("b"); assert("a"@ != "b"@); }
    let repo = if !has_repo { None } else if local { Some("a") } else { Some("b") };
    let head = policy::run_head_matches(repo,"a","head",
        || -> (h:Option<&'static str>) requires has_repo && local, ensures h == Some("head"), { Some("head") });
    assert(head == (local && has_repo));
    let result = policy::read_run_source(repo,"a","topic",
        || -> (b:Option<&'static str>) requires has_repo && local, ensures b.is_none(), { None },
        || -> (e:Option<&'static str>) requires has_repo && !local, ensures e.is_none(), { None });
    if !has_repo {
        assert(result matches Err(e) && e@ == "invalid remote field /head_repository/full_name"@);
    } else if local {
        assert(result matches Err(e) && e@ == "invalid remote field /head_branch"@);
    } else {
        assert(result matches Err(e) && e@ == "invalid remote field /event"@);
    }
}

#[cfg(verus_keep_ghost)]
fn a_readable_event_retains_the_real_source<'a>(repo:&'a str, branch:&'a str, event:&'a str) {
    let result = policy::read_run_source(Some(repo),"x/y","topic",
        || -> (b:Option<&'a str>) requires repo@ == "x/y"@, ensures b == Some(branch), { Some(branch) },
        || -> (e:Option<&'a str>) ensures e == Some(event), { Some(event) });
    assert(result == Ok::<_,&str>((repo@ == "x/y"@ && branch@ == "topic"@,event)));
}

#[cfg(verus_keep_ghost)]
fn fallback_needs_each_field_before_an_identity_verdict(step:u8) {
    let origin = policy::RunSource { number:42, head:"head", branch:"topic", head_repository:"x/y", actual:None };
    let rows = if step == 0 { None } else { Some((2usize,(None,None,None,None))) };
    let result = policy::source_fallback(&origin,"x/y",true,false,false,false,"push",rows,
        || -> (b:Option<&'static str>) requires step > 0, ensures b.is_some() == (step > 1),
            { if step > 1 { Some("dev") } else { None } },
        || -> (o:Option<&'static str>) requires step > 1, ensures o.is_some() == (step > 2),
            { if step > 2 { Some("bad") } else { None } },
        || -> (c:Option<&'static str>) requires step > 2, ensures c.is_some() == (step > 3),
            { if step > 3 { Some("bad") } else { None } });
    match step {
        0 => assert(result matches Err(e) && e@ == "missing Actions associations"@),
        1 => assert(result matches Err(e) && e@ == "invalid remote field /baseRefName"@),
        2 => assert(result matches Err(e) && e@ == "invalid remote field /createdAt"@),
        3 => assert(result matches Err(e) && e@ == "invalid remote field /created_at"@),
        _ => assert(result matches Err(e) && e@ == "Actions run identity mismatch"@),
    }
}

#[cfg(verus_keep_ghost)]
fn a_unique_link_accepts_the_opening_second_but_not_an_earlier_one<'a>(
    opened:&'a str, created:&'a str, shared:bool, number:u64, first:usize,
)
    requires policy::action_second(opened.spec_bytes()), policy::action_second(created.spec_bytes()),
        first <= 20,
        forall|i:int| 0 <= i < first ==> opened.spec_bytes()[i] == created.spec_bytes()[i],
        first < 20 ==> opened.spec_bytes()[first as int] != created.spec_bytes()[first as int],
{
    let origin = policy::RunSource { number:42, head:"head", branch:"topic", head_repository:"fork", actual:Some("merge") };
    let row = (Some(number),Some("topic"),Some("head"),Some("dev"));
    let result = policy::source_fallback(&origin,"x/y",shared,true,true,true,"pull_request",Some((1,row)),
        || -> (b:Option<&'a str>) ensures b == Some("dev"), { Some("dev") },
        || -> (o:Option<&'a str>) ensures o == Some(opened), { Some(opened) },
        || -> (c:Option<&'a str>) ensures c == Some(created), { Some(created) });
    proof {
        let a = opened.spec_bytes();
        let b = created.spec_bytes();
        if first == 20 || a[first as int] < b[first as int] {
            assert forall|i:int| 0 <= i < 20 && (forall|j:int| 0 <= j < i ==> a[j] == b[j])
                implies a[i] <= b[i] by {
                if i > first { assert(a[first as int] == b[first as int]); }
            }
            assert(policy::not_before(a,b));
            assert(result.is_ok() == (!shared && number == 42));
            assert(result.is_ok() ==> result.unwrap());
        } else {
            assert(policy::not_before(a,b) ==> a[first as int] <= b[first as int]);
            assert(result matches Err(e) && e@ == "missing Actions merge evidence"@);
        }
    }
}

#[cfg(verus_keep_ghost)]
fn empty_links_need_a_unique_fork_or_recorded_merge(shared: bool, fork: bool,
    merged: bool, absent: bool, since_open: bool) {
    let empty = policy::source_association(shared, None, fork, merged, absent);
    let wrong = policy::source_association(shared, Some(false), fork, merged, absent);
    let target = policy::source_event(true, true, true, empty, since_open);
    assert(!wrong);
    assert((target == Ok::<bool,&str>(true)) ==
        (!shared && since_open && (fork || (merged && absent))));
}

#[cfg(verus_keep_ghost)]
fn singleton_source_and_attempt_are_independent_of_the_association(unique: bool, since_open: bool) {
    let origin = policy::check_origin(None, Some(15368), false, true, true, false, true);
    let foreign = policy::source_event(true, true, false, unique, since_open);
    let local = policy::source_event(true, true, true, unique, since_open);
    let old = policy::attempt_job((500,2), (Some(500),Some(1)), true);
    let latest = policy::attempt_job((500,2), (Some(500),Some(2)), true);
    assert(origin == Ok::<policy::Origin,&str>(policy::Origin::PullRequest));
    assert(foreign == Ok::<bool,&str>(false));
    assert((local == Ok::<bool,&str>(true)) == (unique && since_open));
    assert(!old && latest);
}

#[cfg(verus_keep_ghost)]
fn retention_observes_child_and_install_exit_codes() {
    use retention::{link_success, path_len, setup_exit, stage_output};
    let missing = stage_output::<u8>(Err(true));
    let denied = stage_output::<u8>(Err(false));
    let failed = stage_output(Ok((Some(37i32), 5u8)));
    let killed = stage_output(Ok((None, 5u8)));
    let ok = stage_output(Ok((Some(0i32), 5u8)));
    assert(missing == Err::<u8,i32>(127i32) && denied == Err::<u8,i32>(126i32));
    assert(failed == Err::<u8,i32>(37i32) && killed == Err::<u8,i32>(1i32));
    assert(ok == Ok::<u8,i32>(5u8));
    let linked = link_success(Some(0i32));
    let rejected = link_success(Some(37i32));
    let absent = link_success(None);
    assert(linked && !rejected && !absent);
    let raw = path_len(&[255u8,10u8,32u8,13u8,10u8,10u8]);
    let empty = path_len(&[]);
    let blank = path_len(&[10u8,10u8]);
    let stop = setup_exit(Err(1u8));
    let refused = setup_exit(Err(37u8));
    let installed = setup_exit(Ok(()));
    assert(raw == 4 && empty == 0 && blank == 0);
    assert(stop == 1 && refused == 37 && installed == 0);
}

#[cfg(verus_keep_ghost)]
fn retention_stops_at_each_barrier_and_preserves_the_primary_result() {
    use retention::{staged, finish};
    let written = || -> (r:Option<bool>) ensures r == Some(false), { Some(false) };
    let failed = || -> (r:Option<bool>) ensures r == None::<bool>, { None };
    let halted = || -> (r:Option<bool>) ensures r == Some(true), { Some(true) };
    let linked = || -> (r:(bool,bool,bool)) ensures r == (true,false,false), { (true,false,false) };
    let raced = || -> (r:(bool,bool,bool)) ensures r == (false,true,false), { (false,true,false) };
    let refused = || -> (r:(bool,bool,bool)) ensures r == (false,false,false), { (false,false,false) };
    let late = || -> (r:(bool,bool,bool)) ensures r == (true,false,true), { (true,false,true) };
    let stop = || -> (r:bool) ensures r, { true };
    let run = || -> (r:bool) ensures !r, { false };
    let before = staged(true, written, linked, run);
    let error = staged(false, failed, linked, run);
    let after_write = staged(false, halted, linked, run);
    let after_link = staged(false, written, late, stop);
    assert(before == (Err::<(),u8>(1), false));
    assert(error == before && after_write == before && after_link == before);
    let installed = staged(false, written, linked, run);
    let winner = staged(false, written, raced, run);
    assert(installed == (Ok::<(),u8>(()), false) && winner == installed);
    let report = staged(false, written, refused, run);
    let quiet = staged(false, written, refused, stop);
    assert(report == (Err::<(),u8>(1), true) && quiet == before);
    let missing = finish(report.0, Err((true, 8u8)));
    let retained = finish(installed.0, Err((false, 9u8)));
    let both = finish(after_link.0, Err((false, 8u8)));
    assert(missing == (Err::<(),u8>(1), None::<u8>));
    assert(retained == (Ok::<(),u8>(()), Some(9u8)));
    assert(both == (Err::<(),u8>(1), Some(8u8)));
}

#[cfg(verus_keep_ghost)]
fn wait_for_the_observed_pid_before_refreshing_the_original_group() {
    use policy::gh_process::group::wait_round;
    let leader = |pid: i32, group: i32, deadline: u64| -> (r: Result<u8, u8>)
        ensures r == if pid == 7 && group == 7 && deadline == 99 { Ok(5u8) } else { Err(1u8) },
    { if pid == 7 && group == 7 && deadline == 99 { Ok(5u8) } else { Err(1) } };
    let member = |pid: i32, group: i32, deadline: u64| -> (r: Result<u8, u8>)
        ensures r == if pid == 11 && group == 7 && deadline == 99 { Ok(5u8) } else { Err(2u8) },
    { if pid == 11 && group == 7 && deadline == 99 { Ok(5u8) } else { Err(2) } };
    let scan = |observed: u8, group: i32, deadline: u64| -> (r: Result<Option<i32>, u8>)
        ensures r == if observed == 5 && group == 7 && deadline == 99 { Ok(Some(11i32)) } else { Err(3u8) },
    { if observed == 5 && group == 7 && deadline == 99 { Ok(Some(11)) } else { Err(3) } };
    let failed = |_exit: u8, _g: i32, _d: u64| -> (r: Result<Option<i32>, u8>) ensures r == Err(4u8),
    { Err(4) };
    let empty = |_exit: u8, _g: i32, _d: u64| -> (r: Result<Option<i32>, u8>) ensures r == Ok(None::<i32>),
    { Ok(None) };

    let first = wait_round(7, None, 99u64, leader, scan);
    assert(first == Ok::<Option<i32>, u8>(Some(11i32)));
    let next = first.unwrap();
    let done = wait_round(7, next, 99u64, member, empty);
    assert(done == Ok::<Option<i32>, u8>(None));
    let denied = wait_round(7, next, 99u64, member, failed);
    let earlier = wait_round(7, next, 99u64, leader, failed);
    assert(denied == Err::<Option<i32>, u8>(4u8));
    assert(earlier == Err::<Option<i32>, u8>(1u8));
}

#[cfg(verus_keep_ghost)]
fn group_loop_uses_the_next_member_and_stops_on_its_first_error() {
    use policy::gh_process::group::{live_prefix, observed_round, target_at, wait_with};
    let wait = |pid: i32, group: i32, end: u64| -> (r: Result<i32, u8>)
        ensures r == if group == 7 && end == 99 { Ok(pid) } else { Err(1u8) },
    { if group == 7 && end == 99 { Ok(pid) } else { Err(1) } };
    let timeout = |pid: i32, _group: i32, _end: u64| -> (r: Result<i32, u8>)
        ensures r == if pid == 7 { Ok(pid) } else { Err(2u8) },
    { if pid == 7 { Ok(pid) } else { Err(2) } };
    let scan = |exited: i32, group: i32, end: u64| -> (r: Result<Option<i32>, u8>)
        ensures r == if group != 7 || end != 99 { Err(3u8) }
            else if exited == 7 { Ok(Some(11i32)) }
            else if exited == 11 { Ok(None) } else { Err(4u8) },
    { if group != 7 || end != 99 { Err(3) }
        else if exited == 7 { Ok(Some(11)) }
        else if exited == 11 { Ok(None) } else { Err(4) } };
    let refused = |exited: i32, _group: i32, _end: u64| -> (r: Result<Option<i32>, u8>)
        ensures r == if exited == 7 { Ok(Some(11i32)) } else { Err(5u8) },
    { if exited == 7 { Ok(Some(11)) } else { Err(5) } };
    let done = wait_with(7, 99u64, wait, scan);
    proof {
        let p = choose|p: Seq<Result<Option<i32>, u8>>| {
            &&& #[trigger] live_prefix(7, 99u64, wait, scan, p)
            &&& observed_round(7, target_at(p, p.len() as int), 99u64, wait, scan,
                match done { Ok(()) => Ok(None), Err(e) => Err(e) })
        };
        if p.len() > 0 { assert(p[0] == Ok::<Option<i32>, u8>(Some(11i32))); }
        if p.len() > 1 { assert(p[1] == Ok::<Option<i32>, u8>(None)); }
        assert(p.len() == 1 && target_at(p, 1) == Some(11i32));
    }
    assert(done.is_ok());
    let late_wait = wait_with(7, 99u64, timeout, refused);
    assert(late_wait matches Err(2u8));
    let late_scan = wait_with(7, 99u64, wait, refused);
    assert(late_scan matches Err(5u8));
}

#[cfg(verus_keep_ghost)]
fn delayed_exit_keeps_the_timeout_and_denial_together() {
    use policy::gh_process::{Status, capture, reap, receipt};
    let group = |_p: u32, _d: u64| -> (r: Result<(),(bool,String)>)
        ensures r == Ok::<(),(bool,String)>(()), { Ok(()) };
    let call = capture(19, vec![255u8, 0u8], vec![42u8], Err((true, "io".to_string())), 71u64, group);
    assert(call.timed_out && (call.failure matches Some(f) && f@ == "process timed out"@));
    let cancel = |_j: u8| -> (r: (u8, Option<(String, bool, bool)>))
        ensures r.0 == 2 && (r.1 matches Some((s, true, false)) && s@ == "denied"@),
    { (2, Some(("denied".to_string(), true, false))) };
    let ordinary = |_j: u8| -> (r: Result<Status, String>)
        ensures r.is_err(), { Err("unexpected".to_string()) };
    let immediate = |j: u8| -> (r: (u8, Result<Option<Status>, String>))
        ensures j == 2 ==> r == (3u8, Ok::<Option<Status>,String>(None)),
    { (3, Ok(None)) };
    let later = |j: u8, d: u64| -> (r: Result<Status, String>)
        ensures j == 3 && d == 71 ==> r == Ok::<Status,String>((Some(0u32), None)),
    { Ok((Some(0), None)) };
    let status = reap(&call, 1u8, 71u64, true, cancel, ordinary, immediate, later);
    assert(!status.2 && status.0 == Ok::<Status,String>((Some(0u32), None)));
    let empty = |pid: u32| -> (r: Option<String>) ensures pid == 19 ==> r.is_none(), { None };
    let out = receipt(call, status, empty);
    assert(out.child_pid == 19 && out.stdout@ == seq![255u8, 0u8] && out.stderr@ == seq![42u8]);
    assert(out.timed_out && out.exit_code == Some(0u32) && out.signal.is_none());
    assert(out.failure matches Some(m) && m@ == "process timed out"@ + "; "@ + "denied"@);
}

#[cfg(verus_keep_ghost)]
fn group_failure_and_unknown_status_remain_distinct() {
    use policy::gh_process::{capture, receipt};
    let group = |pid: u32, d: u64| -> (r: Result<(),(bool,String)>)
        ensures pid == 7 && d == 91 ==> (r matches Err((false, s)) && s@ == "group"@),
    { Err((false, "group".to_string())) };
    let call = capture(7, vec![], vec![], Ok(()), 91u64, group);
    let live = |_pid: u32| -> (r: Option<String>)
        ensures r matches Some(s) && s@ == "live"@, { Some("live".to_string()) };
    let out = receipt(call, (Err("wait".to_string()), None, false), live);
    assert(!out.timed_out && out.exit_code.is_none() && out.signal.is_none());
    assert(out.failure matches Some(m) && m@ == "group"@ + "; "@ + "wait"@);
}

#[cfg(verus_keep_ghost)]
fn a_later_successful_wait_cannot_erase_a_refused_cancellation() {
    use policy::gh_process::{Call, after_denial, finish_call};
    let late = || -> (r:Result<u32,u8>) ensures r == Ok(0u32), { Ok(0) };
    let failed = || -> (r:Result<u32,u8>) ensures r == Err(2u8), { Err(2) };
    let exited = after_denial(Ok(Some(9u32)), true, true, false, failed);
    assert(exited == (Ok::<u32,u8>(9u32), true));
    let first_error = after_denial(Err(1u8), true, true, false, failed);
    assert(first_error == (Err::<u32,u8>(1u8), false));
    let timeout = after_denial(Ok(None), true, true, false, failed);
    assert(timeout == (Err::<u32,u8>(2u8), false));
    let later = after_denial(Ok(None), true, true, false, late);
    assert(later == (Ok::<u32,u8>(0u32), false));
    let call = Call { child_pid: 1, stdout: vec![], stderr: vec![120u8], exit_code: Some(0),
        signal: None, failure: Some("limit".to_string()), timed_out: false };
    let receipt = finish_call(call, Some("denied".to_string()), later.1, None);
    assert(receipt.failure matches Some(s) && s@ == "limit"@ + "; "@ + "denied"@);
    assert(receipt.exit_code == Some(0) && receipt.stderr@[0] == 120);
}

#[cfg(verus_keep_ghost)]
fn cancellation_cannot_replace_the_original_failure_or_hide_uncertain_cleanup() {
    use policy::gh_process::{Call, finish_call, possible_exit_race};
    let darwin = possible_exit_race(true, true, false);
    assert(darwin);
    let denied = possible_exit_race(false, true, false);
    let other = possible_exit_race(true, false, false);
    let missing = possible_exit_race(false, false, true);
    assert(!denied && !other && missing);
    let over = Call { child_pid: 7, stdout: vec![1u8], stderr: vec![255u8], exit_code: Some(0),
        signal: None, failure: Some("limit".to_string()), timed_out: false };
    let done = finish_call(over, Some("denied".to_string()), darwin, None);
    assert(done.failure matches Some(s) && s@ == "limit"@);
    assert(done.exit_code == Some(0) && done.stderr@[0] == 255 && done.child_pid == 7);
    let pending = Call { child_pid: 8, stdout: vec![], stderr: vec![], exit_code: None,
        signal: None, failure: Some("timeout".to_string()), timed_out: true };
    let unknown = finish_call(pending, Some("denied".to_string()), darwin, Some("wait".to_string()));
    assert(unknown.timed_out && unknown.exit_code.is_none());
    assert(unknown.failure matches Some(s) && s@ == "timeout"@ + "; "@ + "denied"@ + "; "@ + "wait"@);
    let live = Call { child_pid: 9, stdout: vec![], stderr: vec![], exit_code: None,
        signal: Some(9), failure: Some("limit".to_string()), timed_out: false };
    let refused = finish_call(live, Some("denied".to_string()), false, None);
    assert(refused.failure matches Some(s) && s@ == "limit"@ + "; "@ + "denied"@);
}

#[cfg(verus_keep_ghost)]
fn origin_only_decorates_creation_and_preserves_the_complete_body() {
    use policy::{OriginFailure, origin_command, origin_status, origin_window, with_origin};
    let bad = origin_command("producer", " ", None, false, false, true, false);
    assert(bad.is_err());
    let command = origin_command("producer", "a b", Some("/fixture"), false, false, false, false);
    assert(command.is_ok());
    let c = command.unwrap();
    assert(c.env == Some(("PATH", "/fixture")));
    assert(c.argv@[2]@ == "a b"@);
    let expired = origin_window(&c.argv, 0, 50, 4096);
    assert(expired.is_err());
    let capped = origin_window(&c.argv, 51, 50, 4096);
    assert(capped == Ok::<(u64,usize),&str>((50u64,4096usize)));
    let residual = origin_window(&c.argv, 49, 50, 4096);
    assert(residual == Ok::<(u64,usize),&str>((49u64,4096usize)));
    let partial = origin_status(Some(7u8), Some(0), None);
    assert(partial == Err::<(),OriginFailure<u8>>(OriginFailure::Process(7)));
    let stopped = origin_status::<u8>(None, None, Some(15));
    assert(stopped == Err::<(),OriginFailure<u8>>(OriginFailure::Signal(15)));
    let missing = origin_status::<u8>(None, None, None);
    assert(missing == Err::<(),OriginFailure<u8>>(OriginFailure::Missing));
    let wrong = || -> (e:u8) ensures e == 2, { 2 };
    let rejected = policy::bind_origin("header", "Dev", "dev", wrong);
    assert(rejected == Err::<&str,u8>(2));
    let produce = |_:u8| -> (r:Result<String,u8>)
        ensures r matches Ok(s) && s@ == "header"@, { Ok("header".to_string()) };
    let original = with_origin(None, "\nrecord\r\n".to_string(), produce);
    assert(original matches Ok(text) && text@ == "\nrecord\r\n"@);
    let created = with_origin(Some(1), "\nrecord\r\n".to_string(), produce);
    assert(created matches Ok(text) && text@ == "header"@ + "\n\n"@ + "\nrecord\r\n"@);
    let fail = |_:u8| -> (r:Result<String,u8>) ensures r == Err::<String,u8>(3), { Err(3) };
    let refused = with_origin(Some(1), "body".to_string(), fail);
    assert(refused == Err::<String,u8>(3));
}

#[cfg(verus_keep_ghost)]
fn policy_binding_requires_an_authoritative_branch() {
    let repo = policy::git_origin(Some("ssh"), true, "acme/project", true);
    assert(repo == Some("acme/project"));
    let spoofed = policy::git_origin(None, false, "acme/project", true);
    assert(spoofed.is_none());
    let ignored = policy::actions_event(Some("false"), Some(1u8));
    assert(ignored.is_none());
    let remote = || -> (r:Result<&'static str,&'static str>)
        ensures r == Ok::<&str,&str>("dev"),
        { policy::symref(Some("dev"), true, false) };
    let event = policy::event_target(false, Some("other"), true);
    let target = policy::default_branch(Ok(event), remote);
    assert(target == Ok::<&str,&str>("dev"));
    let bad = policy::symref(Some("bad..ref"), false, true);
    assert(bad == Err::<&str,&str>("origin does not advertise a valid default branch"));
    let pinned = policy::policy_timeout(true, false, None);
    assert(pinned == Err::<u64,&str>("pr-policy.json must leave repository and base to the origin binding"));
    let missing = policy::policy_timeout(false, false, None);
    assert(missing == Err::<u64,&str>("invalid pr-policy.json API timeout"));
    let (args, seconds, limit) = policy::git_arguments(policy::GitQuery::Remote("upstream"), 1);
    assert(args@ == seq!["remote", "get-url", "--all", "upstream"] && seconds == 1 && limit == 1048576);
    let status = || -> (e:u8) ensures e == 2, { 2 };
    let decode = || -> (r:Result<u8,u8>) ensures r == Ok::<u8,u8>(3), { Ok(3) };
    let failed = policy::git_output(Some(1u8), Some(9), Some(15), status, decode);
    assert(failed == Err::<u8,u8>(1));
    let signalled = policy::git_output(None, Some(0), Some(15), status, decode);
    assert(signalled == Err::<u8,u8>(2));
    let unrelated = policy::policy_check("a\nb", false, true, false, || false);
    assert(unrelated.is_none());
    let valid = || -> (r:Result<(),u8>) ensures r == Ok::<(),u8>(()), { Ok(()) };
    let occupied = || -> (r:Result<(),(bool,u8)>)
        ensures r == Err::<(),(bool,u8)>((true,2u8)), { Err((true,2)) };
    let winner = policy::install_policy(4, 4, 1u8, valid, occupied);
    assert(winner.is_ok());
    let reject = || -> (r:Result<(),u8>) ensures r == Err::<(),u8>(2), { Err(2) };
    let invalid = policy::install_policy(4, 4, 1u8, reject, occupied);
    assert(invalid == Err::<(),u8>(2));
}


#[cfg_attr(not(verus_keep_ghost), test)]
fn request_identity_and_conflicting_inputs() {
    expect_snapshot_true(matches!(policy::contribution(true, None, 7, false), policy::Contribution::ExcludeOwner));
    expect_snapshot_true(matches!(policy::contribution(false, Some(7), 7, false), policy::Contribution::RejectChanged));
    expect_snapshot_true(matches!(policy::contribution(false, Some(8), 7, true), policy::Contribution::RejectChanged));
    expect_snapshot_true(matches!(policy::contribution(false, Some(7), 7, true), policy::Contribution::Inspect));
    expect_snapshot_true(policy::head_options(true, true).is_err());
    expect_snapshot_true(policy::message_options(false, true, true).is_ok());
    expect_snapshot_true(policy::message_options(false, false, true).is_err());
    expect_snapshot_true(policy::message_options(true, true, false).is_err());
    expect_snapshot_true(policy::message_options(true, false, false).is_ok());
}

#[cfg_attr(not(verus_keep_ghost), test)]
fn queue_rejects_unbound_evidence_and_rechecks_merge_policy() {
    expect_snapshot_true(policy::queue_pending(true, false, false, false, true, false, policy::AutoMerge::Queue));
    expect_snapshot_true(!policy::queue_pending(true, false, false, true, true, false, policy::AutoMerge::Queue));
    expect_snapshot_true(!policy::queue_pending(true, false, true, false, true, false, policy::AutoMerge::Queue));
    let no_rows = policy::receipt_detail("passed", "h", "h", true, &[], false, false);
    expect_snapshot_true(no_rows.is_err());
    expect_snapshot_true(!policy::github_name(&[], policy::NameKind::Login));
    expect_snapshot_true(policy::github_name(&[97,91,93], policy::NameKind::Login));
    expect_snapshot_true(!policy::github_name(&[97,91,93], policy::NameKind::Organization));
    expect_snapshot_true(policy::github_name(&[46,97], policy::NameKind::Project));
    expect_snapshot_true(!policy::github_name(&[46,97], policy::NameKind::RepositoryPart));
    let dirty = policy::queue_rejections(true, Some(false), None, true, true, true, true, true);
    expect_snapshot_true(dirty.conflict && !dirty.unknown);
    let missing = policy::queue_rejections(true, None, None, false, false, true, false, true);
    expect_snapshot_true(missing.unknown && missing.draft && missing.candidate && missing.identity);
    let latest = policy::select_check(&[(9, true), (7, true), (9, true)]);
    expect_snapshot_true(matches!(latest, policy::CheckSelection::Latest(2)));
    let mismatch = policy::select_check(&[(1, false), (2, true)]);
    expect_snapshot_true(matches!(mismatch, policy::CheckSelection::Mismatch));
    let invalid = policy::select_check(&[(0, true)]);
    expect_snapshot_true(matches!(invalid, policy::CheckSelection::Mismatch));
    expect_snapshot_true(matches!(policy::select_check(&[]), policy::CheckSelection::Missing));
    expect_snapshot_true(policy::confirmed_requirements(true, false));
    expect_snapshot_true(!policy::confirmed_requirements(true, true));
    expect_snapshot_true(!policy::confirmed_requirements(false, false));
    expect_snapshot_true(!policy::request_after_green(true, true, false, false));
    expect_snapshot_true(!policy::request_after_green(true, true, true, true));
    expect_snapshot_true(policy::request_after_green(true, true, true, false));
    expect_snapshot_true(!policy::queue_receipt(true, false, true));
    expect_snapshot_true(!policy::queue_receipt(true, true, false));
}

#[cfg_attr(not(verus_keep_ghost), test)]
fn protected_receipt_green_binds_head_and_all_required_states() {
    proof {
        reveal_strlit("passed"); reveal_strlit("head"); reveal_strlit("other");
        reveal_strlit("SUCCESS"); reveal_strlit("SKIPPED"); reveal_strlit("green");
        reveal_strlit("red"); reveal_strlit("stale"); reveal_strlit("closed");
        reveal_strlit("query-unavailable"); reveal_strlit("timeout");
        assert("head"@.len() == 4 && "other"@.len() == 5);
        assert("SUCCESS"@[1] == 'U' && "SKIPPED"@[1] == 'K');
        assert("green"@.len() == 5 && "red"@.len() == 3 && "closed"@.len() == 6);
        assert("stale"@.len() == 5 && "query-unavailable"@.len() == 17 && "timeout"@.len() == 7);
    }
    let neutral = [policy::receipt_state("NEUTRAL", true)];
    let skipped_legacy = [policy::receipt_state("SKIPPED", true)];
    let skipped_strict = [policy::receipt_state("SKIPPED", false)];
    let failure = [policy::receipt_state("FAILURE", true)];
    proof {
        reveal_strlit("NEUTRAL"); reveal_strlit("SKIPPED"); reveal_strlit("FAILURE");
        reveal_strlit("SUCCESS"); reveal_strlit("pending"); reveal_strlit("stale");
        assert(skipped_strict@[0]@ != "SUCCESS"@);
        assert("FAILURE"@[0] == 'F' && "NEUTRAL"@[0] == 'N' && "SKIPPED"@[0] == 'S' && "SUCCESS"@[0] == 'S');
        assert("FAILURE"@ != "NEUTRAL"@ && "FAILURE"@ != "SKIPPED"@);
        assert(failure@[0]@ == "FAILURE"@ && failure@[0]@ != "SUCCESS"@);
    }
    expect_snapshot_true(policy::watch_green("passed","a","a",true,&neutral));
    expect_snapshot_true(policy::watch_green("passed","a","a",true,&skipped_legacy));
    expect_snapshot_true(!policy::watch_green("passed","a","a",true,&skipped_strict));
    expect_snapshot_true(!policy::watch_green("passed","a","a",true,&failure));
    expect_snapshot_true(policy::wait_for_pr(policy::receipt_wait_outcome("stale", true)));
    expect_snapshot_true(!policy::wait_for_pr(policy::receipt_wait_outcome("stale", false)));
    let success = ["SUCCESS","SUCCESS"];
    let skipped = ["SUCCESS","SKIPPED"];
    proof { assert(skipped@[1]@ != "SUCCESS"@); }
    expect_snapshot_true(policy::watch_green("passed","head","head",true,&success));
    expect_snapshot_true(!policy::watch_green("passed","head","other",true,&success));
    expect_snapshot_true(!policy::watch_green("passed","head","head",false,&success));
    expect_snapshot_true(!policy::watch_green("passed","head","head",true,&skipped));
    expect_snapshot_true(policy::watch_receipt_exit("closed") == 4);
    expect_snapshot_true(policy::watch_receipt_exit("query-unavailable") == 69);
    expect_snapshot_true(policy::watch_receipt_exit("timeout") == 124);
}

#[cfg(verus_keep_ghost)]
fn latest_selection_requires_a_complete_empty_observation_on_a_protected_open_pr() {
    proof {
        reveal_strlit("OPEN"); reveal_strlit("MERGED");
        assert("OPEN"@.len() == 4); assert("MERGED"@.len() == 6);
    }
    let current = policy::latest_check(&[7], 7, false, "MERGED", None, false);
    assert(current == Ok(policy::LatestCheck::Current));
    let old = policy::latest_check(&[7], 8, true, "OPEN", Some(1), true);
    assert(old == Ok(policy::LatestCheck::Superseded));
    let wait = policy::latest_check(&[], 7, true, "OPEN", Some(0), true);
    assert(wait == Ok(policy::LatestCheck::Unresolved));
    let merged = policy::latest_check(&[], 7, true, "MERGED", Some(0), true);
    assert(merged == Err("empty latest check set"));
    let unprotected = policy::latest_check(&[], 7, false, "OPEN", None, false);
    assert(unprotected == Err("empty latest check set"));
    let missing = policy::latest_check(&[], 7, true, "OPEN", None, true);
    assert(missing == Err("incomplete empty latest check page"));
    let cursor = policy::latest_check(&[], 7, true, "OPEN", Some(0), false);
    assert(cursor == Err("incomplete empty latest check page"));
}

#[cfg(verus_keep_ghost)]
fn unresolved_names_hide_success_and_preserve_only_independent_policy_failures() {
    proof {
        reveal_strlit("SUCCESS"); reveal_strlit("FAILURE"); reveal_strlit("MISSING");
        reveal_strlit("PENDING"); reveal_strlit("QUEUED"); reveal_strlit("IN_PROGRESS");
        reveal_strlit("WAITING"); reveal_strlit("REQUESTED"); reveal_strlit("EXPECTED");
        reveal_strlit("SKIPPED"); reveal_strlit("NEUTRAL");
        assert("SUCCESS"@[1] == 'U'); assert("FAILURE"@[0] == 'F');
        assert("SKIPPED"@[1] == 'K'); assert("NEUTRAL"@[0] == 'N');
        assert("MISSING"@[0] == 'M'); assert("PENDING"@[0] == 'P');
        assert("QUEUED"@[0] == 'Q'); assert("IN_PROGRESS"@[0] == 'I');
        assert("WAITING"@[0] == 'W'); assert("REQUESTED"@[0] == 'R');
        assert("EXPECTED"@[0] == 'E'); assert("SKIPPED"@[0] == 'S');
        assert("SUCCESS"@[0] == 'S');
    }
    let raw = policy::required_check_state(Some("SKIPPED"), false, false, true);
    assert(raw@ == "SKIPPED"@);
    let green = policy::required_check_state(Some("SUCCESS"), true, false, false);
    assert(green@ == "MISSING"@);
    let same = policy::required_check_state(Some("FAILURE"), true, true, false);
    assert(same@ == "MISSING"@);
    let red = policy::required_check_state(Some("FAILURE"), true, false, true);
    assert(red@ == "FAILURE"@);
    let strict = policy::required_check_state(Some("SKIPPED"), true, false, false);
    assert(strict@ == "SKIPPED"@);
    let legacy = policy::required_check_state(Some("SKIPPED"), true, false, true);
    assert(legacy@ == "MISSING"@);
}

#[cfg(verus_keep_ghost)]
fn a_fork_can_omit_only_the_commit_association() {
    proof { reveal_strlit("a/r"); reveal_strlit("b/r"); reveal_strlit("dev"); reveal_strlit("dst"); }
    let t = policy::Target { number:42, repo:"a/r", head:"live", base:"dev", recorded:"pr", protected:false, auto:true };
    let one = |base:&'static str| -> (a:policy::Association<'static>)
        ensures a.count == Some(1u64), a.more == Some(false), a.rows == Some(1usize),
            a.number == Some(42u64), a.repo == Some("a/r"), a.head == Some("live"), a.base == Some(base),
    {
        policy::Association { count:Some(1), more:Some(false), rows:Some(1), number:Some(42),
            repo:Some("a/r"), head:Some("live"), base:Some(base) }
    };
    let none = || -> (a:policy::Association<'static>)
        ensures a.count == Some(0u64), a.more == Some(false), a.rows == Some(0usize),
    {
        policy::Association { count:Some(0), more:Some(false), rows:Some(0), number:None,
            repo:None, head:None, base:None }
    };
    let exact = policy::shared_head(&t,"a/r",one("dev"),one("dev"));
    let wrong = policy::shared_head(&t,"a/r",one("dev"),one("dst"));
    let absent = policy::shared_head(&t,"a/r",one("dev"),none());
    let fork = policy::shared_head(&t,"b/r",one("dev"),none());
    let branch = policy::shared_head(&t,"b/r",none(),one("dev"));
    assert(!exact && wrong && absent && !fork && branch);
}

#[cfg(verus_keep_ghost)]
fn the_revision_keeps_the_observed_heads_and_the_merge_from_the_same_page(empty_branch:bool) {
    proof { reveal_strlit("base/repo"); reveal_strlit("fork/repo"); }
    let target = policy::Target { number:42, repo:"base/repo", head:"live", base:"dev",
        recorded:"recorded", protected:false, auto:false };
    let source = policy::RunSource { number:42, head:"live", branch:"topic",
        head_repository:"fork/repo", actual:None };
    let page = policy::PageIdentity { created:&3u64, merge:&4u64,
        branch_prs:if empty_branch { &0u64 } else { &1u64 },
        commit_prs:if empty_branch { &1u64 } else { &0u64 } };
    let project = |p:&u64| -> (a:policy::Association<'static>)
        requires *p <= 1,
        ensures a.count == Some(*p), a.rows == Some(*p as usize), a.more == Some(false),
            *p == 1 ==> a.number == Some(42u64) && a.repo == Some("base/repo")
                && a.base == Some("dev") && a.head == Some("live"),
    {
        if *p == 0 {
            policy::Association { count:Some(0), rows:Some(0), more:Some(false),
                number:None, repo:None, base:None, head:None }
        } else {
            policy::Association { count:Some(1), rows:Some(1), more:Some(false),
                number:Some(42), repo:Some("base/repo"), base:Some("dev"), head:Some("live") }
        }
    };
    let text = |p:&u64,k:&'static str| -> (m:Option<&'static str>)
        requires *p == 4, k@ == "/oid"@,
        ensures m == Some("merge"), { Some("merge") };
    let rev = policy::run_revision(&target,&source,&page,project,text);
    assert(rev.shared == empty_branch);
    assert(rev.pr_head == "recorded" && rev.live == "live" && rev.merge == Some("merge"));
}

#[cfg(verus_keep_ghost)]
fn a_fork_needs_a_real_empty_array_and_a_boolean_end<'a>(
    nodes:Option<&'a [u64]>, next:Option<bool>, count:Option<u64>,
)
    requires nodes matches Some(list) ==> list.len() == 0,
{
    proof { reveal_strlit("/totalCount"); reveal_strlit("/pageInfo/hasNextPage"); }
    let rows = |v:&'a u64,k:&'static str| -> (r:Option<&'a [u64]>)
        requires *v == 7, k@ == "nodes"@,
        ensures r == nodes, { nodes };
    let field = |v:&'a u64,k:&'static str| -> (r:Option<&'a u64>)
        ensures r == if *v != 7 { None } else if k@ == "/totalCount"@ { Some(&8u64) }
            else if k@ == "/pageInfo/hasNextPage"@ { Some(&9u64) } else { None },
    {
        if *v != 7 { None } else if policy::same_text(k,"/totalCount") { Some(&8u64) }
        else if policy::same_text(k,"/pageInfo/hasNextPage") { Some(&9u64) } else { None }
    };
    let number = |v:&'a u64| -> (r:Option<u64>)
        ensures r == if *v == 8 { count } else { None }, { if *v == 8 { count } else { None } };
    let flag = |v:&'a u64| -> (r:Option<bool>)
        ensures r == if *v == 9 { next } else { None }, { if *v == 9 { next } else { None } };
    let text = |v:&'a u64,k:&'static str| -> (r:Option<&'a str>)
        ensures r == Some("unexpected"), { Some("unexpected") };
    let link = policy::project_association(&7u64,rows,field,number,flag,text);
    let target = policy::Target { number:42, repo:"r/a", head:"tip", base:"dev",
        recorded:"recorded", protected:false, auto:false };
    proof {
        assert(link.number.is_none() && link.repo.is_none() && link.head.is_none() && link.base.is_none());
        assert(link.count == count && link.more == next);
        assert(link.rows == if nodes.is_some() { Some(0usize) } else { None });
        assert(!link.identifies(&target,false));
        assert(link.identifies(&target,true) ==
            (nodes.is_some() && count == Some(0u64) && next == Some(false)));
    }
}

#[cfg(verus_keep_ghost)]
fn association_fields_belong_to_the_first_row_of_this_connection<'a>(
    list:&'a [u64], id:Option<&'a u64>, repo:Option<&'a str>, head:Option<&'a str>, base:Option<&'a str>,
)
    requires list.len() > 0, list[0] == 2u64,
{
    proof {
        reveal_strlit("/number"); reveal_strlit("/totalCount"); reveal_strlit("/pageInfo/hasNextPage");
        reveal_strlit("/repository/nameWithOwner"); reveal_strlit("/headRefOid"); reveal_strlit("/baseRefName");
    }
    let rows = |v:&'a u64,k:&'static str| -> (r:Option<&'a [u64]>)
        requires *v == 1, k@ == "nodes"@,
        ensures r == Some(list), { Some(list) };
    let field = |v:&'a u64,k:&'static str| -> (r:Option<&'a u64>)
        ensures r == if *v == 2 && k@ == "/number"@ { id } else { None },
        { if *v == 2 && policy::same_text(k,"/number") { id } else { None } };
    let number = |v:&'a u64| -> (r:Option<u64>)
        ensures r == if *v == 0 { None } else { Some(*v) },
        { if *v == 0 { None } else { Some(*v) } };
    let flag = |v:&'a u64| -> (r:Option<bool>) ensures r == Some(false), { Some(false) };
    let text = |v:&'a u64,k:&'static str| -> (r:Option<&'a str>)
        ensures r == if *v != 2 { None } else if k@ == "/repository/nameWithOwner"@ { repo }
            else if k@ == "/headRefOid"@ { head } else if k@ == "/baseRefName"@ { base } else { None },
    {
        if *v != 2 { None } else if policy::same_text(k,"/repository/nameWithOwner") { repo }
        else if policy::same_text(k,"/headRefOid") { head }
        else if policy::same_text(k,"/baseRefName") { base } else { None }
    };
    let link = policy::project_association(&1u64,rows,field,number,flag,text);
    proof {
        assert(link.count.is_none() && link.more.is_none() && link.rows == Some(list.len()));
        assert(link.number == match id { Some(n) if *n != 0 => Some(*n), _ => None });
        assert(link.repo == repo && link.head == head && link.base == base);
    }
}

#[cfg(verus_keep_ghost)]
fn a_required_string_uses_its_own_pointer(path: &'static str, value: Option<&'static str>) {
    let read = |r: &u8, k: &'static str| -> (v: Option<&'static str>)
        requires *r == 7, k == path,
        ensures v == value,
    { value };
    let out = policy::field(&7u8, path, read);
    match value {
        Some(text) => assert(out == Ok::<_, String>(text)),
        None => assert(out matches Err(e) && e@ == "invalid remote field "@ + path@),
    }
}

#[cfg(verus_keep_ghost)]
fn graphql_failures_never_consult_an_untrusted_repository() {
    let forbidden = |r: &u8, k: &'static str| -> Option<&'static str>
        requires *r == 9,
    { None };
    let not_object = policy::repository_response(&7u8, "a/r", false, None, forbidden);
    let malformed = policy::repository_response(&7u8, "a/r", true, Some((false, None)), forbidden);
    let partial = policy::repository_response(&7u8, "a/r", true, Some((false, Some(&[1u8]))), forbidden);
    assert(not_object matches Err(e) && e@ == "GitHub returned errors or a different repository"@);
    assert(malformed matches Err(e) && e@ == "GitHub returned errors or a different repository"@);
    assert(partial matches Err(e) && e@ == "GitHub returned errors or a different repository"@);
}

#[cfg(verus_keep_ghost)]
fn the_repository_name_is_required_only_on_a_clean_envelope() {
    proof { reveal_strlit("a/r"); reveal_strlit("b/r"); }
    let read = |r: &u8, k: &'static str| -> (v: Option<&'static str>)
        requires *r == 7, k == "/data/repository/nameWithOwner",
        ensures v == Some("a/r"),
    { Some("a/r") };
    let absent = policy::repository_response(&7u8, "a/r", true, None, read);
    let null = policy::repository_response(&7u8, "a/r", true, Some((true, None)), read);
    let empty = policy::repository_response(&7u8, "a/r", true, Some((false, Some(&[]))), read);
    assert(absent.is_ok() && null.is_ok() && empty.is_ok());
    let wrong = policy::repository_response(&7u8, "b/r", true, None, read);
    assert(wrong matches Err(e) && e@ == "GitHub returned errors or a different repository"@);
    let no_name = policy::repository_response(&7u8, "a/r", true, None,
        |_: &u8, _: &'static str| -> (v: Option<&'static str>) ensures v.is_none(), { None });
    assert(no_name matches Err(e) && e@ == "invalid remote field "@ + "/data/repository/nameWithOwner"@);
}

#[cfg(verus_keep_ghost)]
fn a_number_mismatch_cannot_authorize_detail_reads() {
    let out = policy::decode_snapshot(&9u8,"base/repo","dev",42,
        |_:&u8,_:&str| -> (v:Result<(),String>) ensures v.is_ok(), { Ok(()) },
        |_:&u8,_:&'static str| -> (pr:&'static u8) ensures *pr == 7, { &7u8 },
        |pr:&u8,_:&'static str| -> (v:Option<u64>) requires *pr == 7, ensures v == Some(43u64), { Some(43) },
        |pr:&u8,_:&'static str| -> Option<&'static str> requires *pr == 7, { None },
        |_:&u8,_:&'static str| -> Option<bool> requires false, { None },
        |_:&u8,_:&'static str| -> Option<bool> requires false, { None },
        |s:&'static str| -> &'static str requires false, { s },
        |_:&str,_:u64| -> String requires false, { String::new() });
    assert(out matches Err(e) && e@ == "PR number, base or head repository mismatch"@);
}

#[cfg(verus_keep_ghost)]
fn a_repository_failure_stops_before_node_selection() {
    let out = policy::decode_snapshot(&9u8,"base/repo","dev",42,
        |raw:&u8,repo:&str| -> (r:Result<(),String>)
            requires *raw == 9, repo == "base/repo",
            ensures r matches Err(e) && e@ == "repository error"@,
        { Err("repository error".to_string()) },
        |_:&u8,_:&'static str| -> &'static u8 requires false, { &0u8 },
        |_:&u8,_:&'static str| -> Option<u64> { None },
        |_:&u8,_:&'static str| -> Option<&'static str> { None },
        |_:&u8,_:&'static str| -> Option<bool> { None },
        |_:&u8,_:&'static str| -> Option<bool> { None },
        |s:&'static str| -> &'static str { s },
        |_:&str,_:u64| -> String { String::new() });
    assert(out matches Err(e) && e@ == "repository error"@);
}

/// The envelope is 9. Only node 7 has an identity and a source. The same
/// call covers the first source, revision and detail errors and delivery.
#[cfg(verus_keep_ghost)]
fn only_the_selected_node_can_deliver_a_snapshot(
    source:&'static str, head:&'static str, base:&'static str, node_id:Option<&'static str>,
    observed:Option<u64>, recorded:Option<&'static str>, draft:Option<bool>,
)
    requires policy::source_name(source.spec_bytes()), policy::sha_format(head.spec_bytes()),
        policy::sha_format(base.spec_bytes()),
{
    proof {
        reveal_strlit("/baseRefName"); reveal_strlit("/headRepository/nameWithOwner");
        reveal_strlit("/baseRefOid"); reveal_strlit("/headRefOid"); reveal_strlit("/mergeable");
        reveal_strlit("/state"); reveal_strlit("/url"); reveal_strlit("/headRefName");
        reveal_strlit("/id"); reveal_strlit("/baseRef/target/oid"); reveal_strlit("/headRef/target/oid");
        reveal_strlit("/mergeCommit/oid"); reveal_strlit("/autoMergeRequest/enabledAt");
        reveal_strlit("CLOSED"); reveal_strlit("OPEN"); reveal_strlit("MERGED");
    }
    let text = |row:&u8,k:&'static str| -> (v:Option<&'static str>)
        ensures v == if *row != 7 { None }
            else if k@ == "/baseRefName"@ { Some("dev") }
            else if k@ == "/headRepository/nameWithOwner"@ { Some(source) }
            else if k@ == "/baseRefOid"@ { Some(base) }
            else if k@ == "/headRefOid"@ { recorded }
            else if k@ == "/mergeable"@ { Some("UNKNOWN") }
            else if k@ == "/state"@ { Some("CLOSED") }
            else if k@ == "/url"@ { Some("url") }
            else if k@ == "/headRefName"@ { Some("topic") }
            else if k@ == "/id"@ { node_id }
            else { None },
    {
        if *row != 7 { None }
        else if policy::same_text(k,"/baseRefName") { Some("dev") }
        else if policy::same_text(k,"/headRepository/nameWithOwner") { Some(source) }
        else if policy::same_text(k,"/baseRefOid") { Some(base) }
        else if policy::same_text(k,"/headRefOid") { recorded }
        else if policy::same_text(k,"/mergeable") { Some("UNKNOWN") }
        else if policy::same_text(k,"/state") { Some("CLOSED") }
        else if policy::same_text(k,"/url") { Some("url") }
        else if policy::same_text(k,"/headRefName") { Some("topic") }
        else if policy::same_text(k,"/id") { node_id }
        else { None }
    };
    let out = policy::decode_snapshot(&9u8,"base/repo","dev",42,
        |_:&u8,_:&str| -> (v:Result<(),String>) ensures v.is_ok(), { Ok(()) },
        |raw:&u8,k:&'static str| -> (v:&'static u8)
            requires *raw == 9, k == "/data/repository/pullRequest", ensures *v == 7, { &7u8 },
        |row:&u8,k:&'static str| -> (n:Option<u64>)
            requires k == "number", ensures n == if *row == 7 { observed } else { None },
        { if *row == 7 { observed } else { None } },
        text,
        |row:&u8,_:&'static str| -> (v:Option<bool>) ensures v == Some(*row == 7), { Some(*row == 7) },
        |row:&u8,_:&'static str| -> (v:Option<bool>) ensures v == if *row == 7 { draft } else { None },
        { if *row == 7 { draft } else { None } },
        |s:&'static str| -> &'static str { s },
        |repo:&str,n:u64| -> (url:String)
            requires repo == "base/repo", n == 42, ensures url@ == "url"@, { "url".to_string() });
    if observed != Some(42u64) {
        assert(out matches Err(e) && e@ == "PR number, base or head repository mismatch"@);
    } else if recorded.is_none() {
        assert(out matches Err(e) && e@ == "invalid remote field /headRefOid"@);
    } else if recorded == Some(head) {
        if draft.is_none() {
            assert(out matches Err(e) && e@ == "invalid draft state"@);
        } else {
            let Ok(pr) = out else { assert(false); return; };
            assert(pr.number == 42 && pr.head_repository@ == source@ && pr.head@ == head@);
            assert(pr.base_oid@ == base@ && pr.state@ == "CLOSED"@ && pr.branch@ == "topic"@);
            assert(pr.draft == draft.unwrap() && !pr.auto_merge_enabled && pr.url@ == "url"@);
            match node_id {
                Some(id) => assert(pr.node_id matches Some(s) && s@ == id@),
                None => assert(pr.node_id.is_none()),
            }
        }
    }
}

#[cfg(verus_keep_ghost)]
fn the_wrong_number_does_not_authorize_a_base_read() {
    let forbidden = |_pr:&u8, k: &'static str| -> Option<&'static str>
        requires false,
    { None };
    let wrong = policy::read_pr_source(&7u8, Some(43), 42, "dev", forbidden);
    let missing = policy::read_pr_source(&7u8, None, 42, "dev", forbidden);
    assert(wrong == Err::<&str, _>("PR number, base or head repository mismatch"));
    assert(missing == wrong);
}

#[cfg(verus_keep_ghost)]
fn a_wrong_or_missing_base_stops_before_the_source_repository() {
    proof { reveal_strlit("dev"); reveal_strlit("main"); }
    let absent = |_pr:&u8, k: &'static str| -> (v: Option<&'static str>)
        requires k == "/baseRefName",
        ensures v.is_none(),
    { None };
    let wrong = |_pr:&u8, k: &'static str| -> (v: Option<&'static str>)
        requires k == "/baseRefName",
        ensures v == Some("main"),
    { Some("main") };
    let lost = policy::read_pr_source(&7u8, Some(42), 42, "dev", absent);
    let mismatch = policy::read_pr_source(&7u8, Some(42), 42, "dev", wrong);
    assert(lost == Err::<&str, _>("invalid remote field /baseRefName"));
    assert(mismatch == Err::<&str, _>("PR number, base or head repository mismatch"));
}

#[cfg(verus_keep_ghost)]
fn a_matching_base_admits_only_its_observed_source(name: &'static str)
    requires policy::source_name(name.spec_bytes()),
{
    proof { reveal_strlit("/baseRefName"); reveal_strlit("/headRepository/nameWithOwner"); }
    let read = |_pr:&u8, k: &'static str| -> (v: Option<&'static str>)
        requires k == "/baseRefName" || k == "/headRepository/nameWithOwner",
        ensures v == Some(if k@ == "/baseRefName"@ { "dev" } else { name }),
    {
        Some(if policy::same_text(k, "/baseRefName") { "dev" } else { name })
    };
    let source = policy::read_pr_source(&7u8, Some(42), 42, "dev", read);
    assert(source == Ok::<_, &str>(name));
}

#[cfg(verus_keep_ghost)]
fn a_missing_mergeability_precedes_bad_base_bytes(bad: &str)
    requires !policy::sha_format(bad.spec_bytes()),
{
    let r = policy::check_revision(policy::RevisionFields {
        base: Some(bad), mergeable: None, head: None, state: None,
        live_base: None, live_head: None,
    });
    assert(r == Err::<policy::CheckedRevision, _>("invalid remote field /mergeable"));
}

#[cfg(verus_keep_ghost)]
fn a_live_tip_cannot_replace_an_invalid_recorded_head(base: &str, bad: &str)
    requires policy::sha_format(base.spec_bytes()), !policy::sha_format(bad.spec_bytes()),
{
    let r = policy::check_revision(policy::RevisionFields {
        base: Some(base), mergeable: Some("MERGEABLE"), head: Some(bad), state: None,
        live_base: Some(base), live_head: Some(base),
    });
    assert(r == Err::<policy::CheckedRevision, _>("invalid PR head SHA"));
}

#[cfg(verus_keep_ghost)]
fn opening_and_closing_select_different_sources(
    base: &str, head: &str, live_base: &str, live_head: &str,
)
    requires policy::sha_format(base.spec_bytes()), policy::sha_format(head.spec_bytes()),
        policy::sha_format(live_base.spec_bytes()), policy::sha_format(live_head.spec_bytes()),
{
    proof { reveal_strlit("OPEN"); reveal_strlit("CLOSED"); }
    let open = policy::check_revision(policy::RevisionFields {
        base: Some(base), mergeable: Some("CONFLICTING"), head: Some(head), state: Some("OPEN"),
        live_base: Some(live_base), live_head: Some(live_head),
    });
    assert(open matches Ok(r) && r.base == live_base && r.head == live_head
        && r.recorded_base == base && r.recorded_head == head && r.state == "OPEN"
        && r.mergeable == "CONFLICTING");
    let closed = policy::check_revision(policy::RevisionFields {
        base: Some(base), mergeable: Some("UNKNOWN"), head: Some(head), state: Some("CLOSED"),
        live_base: None, live_head: None,
    });
    assert(closed matches Ok(r) && r.base == base && r.head == head
        && r.recorded_base == base && r.recorded_head == head && r.state == "CLOSED"
        && r.mergeable == "UNKNOWN");
}

#[cfg(verus_keep_ghost)]
fn each_recorded_and_live_ref_comes_from_its_own_path() {
    let read = |r: &u8, k: &'static str| -> (v: Option<&'static str>)
        requires *r == 7,
        ensures v == Some(k),
    { Some(k) };
    let p = policy::revision_fields(&7u8, read);
    assert(p.base == Some("/baseRefOid") && p.head == Some("/headRefOid"));
    assert(p.live_base == Some("/baseRef/target/oid") && p.live_head == Some("/headRef/target/oid"));
    assert(p.mergeable == Some("/mergeable") && p.state == Some("/state"));
}

#[cfg(verus_keep_ghost)]
fn publishing_a_snapshot_keeps_the_recorded_pair_separate_from_the_live_pair(
    base: &str, head: &str, from: &str, to: &str, source: &str, url: &str, branch: &str,
) {
    let revision = policy::CheckedRevision {
        recorded_base: from, recorded_head: to, base, head, state: "OPEN", mergeable: "UNKNOWN",
    };
    let details = policy::CheckedDetails {
        url, merge_commit: None, auto_merge_enabled: true, branch, draft: false,
    };
    let s = policy::new_snapshot::<u8>(42, Some("node"), source, revision, details);
    assert(s.pr_base_oid@ == from@ && s.pr_head_oid@ == to@);
    assert(s.base_oid@ == base@ && s.head@ == head@ && s.mergeable@ == "UNKNOWN"@);
    assert(s.number == 42);
    assert(s.node_id matches Some(id) && id@ == "node"@);
    assert(s.head_repository@ == source@ && s.state@ == "OPEN"@);
    assert(s.url@ == url@ && s.branch@ == branch@ && !s.draft && s.auto_merge_enabled);
    assert(s.merge_commit.is_none() && s.checks@.len() == 0 && !s.empty_latest && !s.defer_queue);
    assert(s.run_pin.is_none() && s.outcome@ == "pending"@);
}

#[cfg(verus_keep_ghost)]
fn a_terminal_snapshot_keeps_the_recorded_revisions_without_live_refs(
    base: &str, head: &str, merge: &str,
)
    requires policy::sha_format(base.spec_bytes()), policy::sha_format(head.spec_bytes()),
        policy::sha_format(merge.spec_bytes()),
{
    proof { reveal_strlit("MERGED"); reveal_strlit("OPEN"); }
    let checked = policy::check_revision(policy::RevisionFields {
        base: Some(base), mergeable: Some("UNKNOWN"), head: Some(head), state: Some("MERGED"),
        live_base: None, live_head: None,
    });
    let Ok(revision) = checked else { assert(false); return; };
    let details = policy::check_details(policy::PrDetails {
        url: Some("pr"), merge_null: false, merge_oid: Some(merge), queue_null: true,
        enabled_at: None, branch: Some("topic"), draft: Some(false),
    }, "pr", revision.state);
    let Ok(fields) = details else { assert(false); return; };
    let snap = policy::new_snapshot::<u8>(42, None, "a/r", revision, fields);
    assert(snap.node_id.is_none() && !snap.auto_merge_enabled);
    assert(snap.base_oid@ == base@ && snap.head@ == head@);
    assert(snap.merge_commit matches Some(id) && id@ == merge@);
}

#[cfg(verus_keep_ghost)]
fn a_bad_url_precedes_merge_queue_branch_and_draft_errors() {
    use policy::{check_details, PrDetails, CheckedDetails};
    proof { reveal_strlit("OPEN"); reveal_strlit("MERGED"); reveal_strlit("ok"); reveal_strlit("bad"); }
    let broken = |url: Option<&'static str>, merged: bool, queued: bool| -> (v: PrDetails<'static>)
        ensures v.url == url, v.merge_null == !merged, v.queue_null == !queued,
            v.merge_oid.is_none(), v.enabled_at.is_none(), v.branch.is_none(), v.draft.is_none(),
    {
        PrDetails { url, merge_null: !merged, merge_oid: None, queue_null: !queued,
            enabled_at: None, branch: None, draft: None }
    };
    let missing = check_details(broken(None, true, true), "ok", "OPEN");
    assert(missing == Err::<CheckedDetails, _>("invalid remote field /url"));
    let wrong = check_details(broken(Some("bad"), true, true), "ok", "OPEN");
    assert(wrong == Err::<CheckedDetails, _>("PR URL mismatch (only github.com is supported)"));
    let merge = check_details(broken(Some("ok"), true, true), "ok", "OPEN");
    assert(merge == Err::<CheckedDetails, _>("unmerged PR has a merge commit"));
    let queue = check_details(broken(Some("ok"), false, true), "ok", "OPEN");
    assert(queue == Err::<CheckedDetails, _>("invalid auto-merge request state"));
    let both = check_details(broken(Some("ok"), false, false), "ok", "OPEN");
    assert(both == Err::<CheckedDetails, _>("invalid remote field /headRefName"));
}

#[cfg(verus_keep_ghost)]
fn checked_details_keep_the_supplied_branch_and_draft(branch: &str, draft: Option<bool>) {
    proof { reveal_strlit("OPEN"); reveal_strlit("MERGED"); reveal_strlit("now"); }
    let input = policy::PrDetails {
        url: Some("url"), merge_null: true, merge_oid: None,
        queue_null: false, enabled_at: Some("now"), branch: Some(branch), draft,
    };
    let observed = policy::check_details(input, "url", "OPEN");
    match draft {
        None => assert(observed == Err::<policy::CheckedDetails, _>("invalid draft state")),
        Some(flag) => assert(observed matches Ok(x) && x.url == "url" && x.branch == branch
            && x.draft == flag && x.auto_merge_enabled && x.merge_commit.is_none()),
    }
}

#[cfg(verus_keep_ghost)]
fn a_merged_snapshot_keeps_its_commit(oid: &str)
    requires policy::sha_format(oid.spec_bytes()),
{
    let input = policy::PrDetails {
        url: Some("url"), merge_null: false, merge_oid: Some(oid), queue_null: true,
        enabled_at: None, branch: Some("source"), draft: Some(false),
    };
    let observed = policy::check_details(input, "url", "MERGED");
    assert(observed matches Ok(x) && x.merge_commit == Some(oid) && !x.auto_merge_enabled);
}

#[cfg(verus_keep_ghost)]
fn the_same_pr_distinguishes_missing_merge_from_disabled_queue(
    actual:Option<bool>, queued:Option<bool>, draft:bool,
) {
    proof {
        reveal_strlit("mergeCommit"); reveal_strlit("autoMergeRequest");
        reveal_strlit("/url"); reveal_strlit("/headRefName"); reveal_strlit("/mergeCommit/oid");
        reveal_strlit("/autoMergeRequest/enabledAt"); reveal_strlit("MERGED"); reveal_strlit("OPEN");
        reveal_strlit("");
    }
    let text = |p:&u8,k:&'static str| -> (s:Option<&'static str>)
        requires *p == 42,
        ensures s == if k@ == "/url"@ { Some("url") }
            else if k@ == "/headRefName"@ { Some("topic") }
            else if k@ == "/autoMergeRequest/enabledAt"@ { Some("  ") } else { None },
    {
        if policy::same_text(k,"/url") { Some("url") }
        else if policy::same_text(k,"/headRefName") { Some("topic") }
        else if policy::same_text(k,"/autoMergeRequest/enabledAt") { Some("  ") } else { None }
    };
    let fields = policy::detail_fields(&42u8,text,
        |p:&u8,k:&'static str| -> (n:Option<bool>)
            requires *p == 42, k@ == "mergeCommit"@ || k@ == "autoMergeRequest"@,
            ensures n == if k@ == "mergeCommit"@ { actual } else { queued },
            { if policy::same_text(k,"mergeCommit") { actual } else { queued } },
        |p:&u8,k:&'static str| -> (d:Option<bool>)
            requires *p == 42, k@ == "isDraft"@, ensures d == Some(draft), { Some(draft) },
        |s:&str| -> (t:&'static str) requires s@ == "  "@, ensures t == "", { "" });
    assert(fields.merge_oid.is_none() && fields.enabled_at == Some(""));
    let result = policy::check_details(fields,"url","OPEN");
    if actual != Some(true) {
        assert(result matches Err(e) && e@ == "unmerged PR has a merge commit"@);
    } else if queued != Some(true) {
        assert(result matches Err(e) && e@ == "invalid auto-merge request state"@);
    } else {
        assert(result matches Ok(d) && !d.auto_merge_enabled && d.merge_commit.is_none()
            && d.draft == draft && d.branch == "topic");
    }
}

#[cfg(verus_keep_ghost)]
fn a_recorded_merge_only_corroborates_explicit_null<'a>(
    at:&'a str, actual:Option<&'a str>, potential:Option<bool>,
)
    requires policy::action_second(at.spec_bytes()),
{
    let absent = policy::no_potential_merge(&42u8,
        |p:&u8,k:&'static str| -> (v:Option<bool>)
            requires *p == 42, k@ == "potentialMergeCommit"@,
            ensures v == potential, { potential });
    let origin = policy::RunSource { number:42, head:"pin", branch:"topic", head_repository:"same", actual };
    let observed = policy::source_fallback(&origin,"same",false,absent,true,true,"pull_request",
        Some((0usize,(None,None,None,None))),
        || -> (b:Option<&'a str>) ensures b == Some("dev"), { Some("dev") },
        || -> (o:Option<&'a str>) ensures o == Some(at), { Some(at) },
        || -> (c:Option<&'a str>) ensures c == Some(at), { Some(at) });
    assert(policy::not_before(at.spec_bytes(),at.spec_bytes()));
    if actual.is_some() && potential == Some(true) { assert(observed == Ok::<bool,&str>(true)); }
    else { assert(observed matches Err(e) && e@ == "missing Actions merge evidence"@); }
}

#[cfg(verus_keep_ghost)]
fn partial_queue_data_must_not_reach_payload_readers() {
    let errors = [1u8];
    let out = policy::queue_response(&42u8,true,Some((false,Some(&errors[..]))),"id","pin",
        |_:&u8,_:&'static str| -> Option<&'static str> requires false, { None },
        |_:&u8,_:&'static str| -> Option<&'static str> requires false, { None });
    assert(out == Err::<(),&str>("GitHub returned GraphQL errors for auto-merge queue"));
}

#[cfg(verus_keep_ghost)]
fn only_the_pinned_queue_reply_can_supply_a_time<'a>(
    row:&'a u8, id:Option<&'a str>, head:Option<&'a str>, time:Option<&'a str>,
) {
    proof {
        reveal_strlit("/data/enablePullRequestAutoMerge/pullRequest/id");
        reveal_strlit("/data/enablePullRequestAutoMerge/pullRequest/headRefOid");
    }
    let out = policy::queue_response(row,true,None,"wanted","pin",
        |p:&'a u8,k:&'static str| -> (v:Option<&'a str>)
            requires p == row, k@ == "/data/enablePullRequestAutoMerge/pullRequest/id"@
                || k@ == "/data/enablePullRequestAutoMerge/pullRequest/headRefOid"@,
            ensures v == if k@ == "/data/enablePullRequestAutoMerge/pullRequest/id"@ { id } else { head },
            { if policy::same_text(k,"/data/enablePullRequestAutoMerge/pullRequest/id") { id } else { head } },
        |p:&'a u8,k:&'static str| -> (v:Option<&'a str>)
            requires p == row, k@ == "/data/enablePullRequestAutoMerge/pullRequest/autoMergeRequest/enabledAt"@,
                id.is_some(), id.unwrap()@ == "wanted"@, head.is_some(), head.unwrap()@ == "pin"@,
            ensures v == time, { time });
    if id.is_none() || id.unwrap() != "wanted" || head.is_none() || head.unwrap() != "pin" {
        assert(out == Err::<(),&str>("auto-merge queue receipt does not match requested PR and head"));
    } else if time.is_none() {
        assert(out == Err::<(),&str>("invalid remote field /autoMergeRequest/enabledAt"));
    } else if time.unwrap().is_empty() {
        assert(out == Err::<(),&str>("auto-merge queue receipt does not match requested PR and head"));
    } else { assert(out.is_ok()); }
}

#[cfg(verus_keep_ghost)]
fn context_fields_bind_the_pr_branch_and_commit_separately<'a>(
    id:Option<u64>, oid:Option<&'a str>, recorded:Option<&'a str>, base:Option<&'a str>,
) {
    proof {
        reveal_strlit("data"); reveal_strlit("repository"); reveal_strlit("pullRequest");
        reveal_strlit("object"); reveal_strlit("headRef"); reveal_strlit("number");
        reveal_strlit("createdAt"); reveal_strlit("potentialMergeCommit");
        reveal_strlit("associatedPullRequests"); reveal_strlit("/oid");
        reveal_strlit("/headRefOid"); reveal_strlit("/baseRefName");
    }
    let child = |v:&'a u64,k:&'static str| -> (r:&'a u64)
        ensures *r == if *v == 1 && k@ == "data"@ { 2u64 }
            else if *v == 2 && k@ == "repository"@ { 3 }
            else if *v == 3 && k@ == "pullRequest"@ { 4 }
            else if *v == 3 && k@ == "object"@ { 5 }
            else if *v == 4 && k@ == "headRef"@ { 6 }
            else if *v == 4 && k@ == "number"@ { 7 }
            else if *v == 4 && k@ == "createdAt"@ { 8 }
            else if *v == 4 && k@ == "potentialMergeCommit"@ { 9 }
            else if *v == 6 && k@ == "associatedPullRequests"@ { 10 }
            else if *v == 5 && k@ == "associatedPullRequests"@ { 11 } else { 0 },
    {
        if *v == 1 && policy::same_text(k,"data") { &2u64 }
        else if *v == 2 && policy::same_text(k,"repository") { &3u64 }
        else if *v == 3 && policy::same_text(k,"pullRequest") { &4u64 }
        else if *v == 3 && policy::same_text(k,"object") { &5u64 }
        else if *v == 4 && policy::same_text(k,"headRef") { &6u64 }
        else if *v == 4 && policy::same_text(k,"number") { &7u64 }
        else if *v == 4 && policy::same_text(k,"createdAt") { &8u64 }
        else if *v == 4 && policy::same_text(k,"potentialMergeCommit") { &9u64 }
        else if *v == 6 && policy::same_text(k,"associatedPullRequests") { &10u64 }
        else if *v == 5 && policy::same_text(k,"associatedPullRequests") { &11u64 } else { &0u64 }
    };
    let text = |v:&'a u64,k:&'static str| -> (r:Option<&'a str>)
        ensures r == if *v == 5 && k@ == "/oid"@ { oid }
            else if *v == 4 && k@ == "/headRefOid"@ { recorded }
            else if *v == 4 && k@ == "/baseRefName"@ { base } else { None },
    {
        if *v == 5 && policy::same_text(k,"/oid") { oid }
        else if *v == 4 && policy::same_text(k,"/headRefOid") { recorded }
        else if *v == 4 && policy::same_text(k,"/baseRefName") { base } else { None }
    };
    let number = |v:&'a u64| -> (r:Option<u64>)
        ensures r == if *v == 7 { id } else { None },
        { if *v == 7 { id } else { None } };
    let p = policy::project_context_page(&1u64,child,text,number);
    assert(*p.identity.created == 8 && *p.identity.merge == 9);
    assert(*p.identity.branch_prs == 10 && *p.identity.commit_prs == 11);
    assert(p.number == id && p.commit == oid && p.recorded == recorded && p.base == base);
}

#[cfg(verus_keep_ghost)]
fn the_live_revision_and_original_pr_supply_distinct_expectations(
    first:&policy::PrSnapshot<u64>, page:policy::PrSnapshot<u64>,
) {
    let t = policy::Target { number:42, repo:"a/r", head:"live", base:"dev", recorded:"pr", protected:true, auto:false };
    let parse = |row:&u64,r:&str,b:&str,n:u64| -> (out:Result<policy::PrSnapshot<u64>,String>)
        requires *row == 7, r@ == "a/r"@, b@ == "dev"@, n == 42,
        ensures out == Ok(page),
        { Ok(page) };
    let flags = policy::context_eligibility(&7,&t,first,parse);
    assert(flags matches Ok(f)
        && f.state == (page.state@ == first.state@)
        && f.branch == (page.branch@ == first.branch@)
        && f.repo == (page.head_repository@ == first.head_repository@)
        && f.head == (page.head@ == "live"@)
        && f.draft == (page.draft == first.draft)
        && f.mergeable == (page.mergeable@ == first.mergeable@)
        && f.queue == (page.auto_merge_enabled == first.auto_merge_enabled));
    let bad = |_:&u64,_:&str,_:&str,_:u64| -> (out:Result<policy::PrSnapshot<u64>,String>)
        ensures out matches Err(e) && e@ == "parse"@, { Err("parse".to_string()) };
    let failed = policy::context_eligibility(&7,&t,first,bad);
    assert(failed matches Err(e) && e@ == "parse"@);
}

#[cfg(verus_keep_ghost)]
fn context_projection(row:&u64) -> (p:policy::ContextPage<'_,u64>)
    ensures *p.identity.created == 1, *p.identity.merge == 2, *p.identity.branch_prs == 3,
        *p.identity.commit_prs == *row, p.number == Some(42u64), p.commit == Some("live"),
        p.recorded == Some("pr"), p.base == Some("dev"),
{
    policy::ContextPage {
        identity:policy::PageIdentity { created:&1u64, merge:&2u64, branch_prs:&3u64, commit_prs:row },
        commit:Some("live"), recorded:Some("pr"), number:Some(42), base:Some("dev"),
    }
}

#[cfg(verus_keep_ghost)]
fn a_context_read_keeps_the_response_and_stops_at_the_first_error() {
    let t = policy::Target { number:42, repo:"a/r", head:"live", base:"dev", recorded:"pr", protected:false, auto:true };
    let equal = |a:&u64,b:&u64| -> (v:bool) ensures v == (*a == *b), { *a == *b };
    let first = policy::PageIdentity { created:&1u64, merge:&2u64, branch_prs:&3u64, commit_prs:&4u64 };
    let read = |n:u64,h:&str,c:&str| -> (r:Result<u64,String>)
        requires n == 42, h@ == "live"@, c@ == "c2"@,
        ensures r == Ok(4u64), { Ok(4) };
    let eligible = |row:&u64, _: &policy::Target| -> (r:Result<policy::Eligibility,String>)
        ensures r matches Ok(f) && f.state == (*row == 4) && f.head && f.branch && f.repo && f.draft && f.mergeable && f.queue,
    {
        Ok(policy::Eligibility { state:*row == 4, head:true, branch:true, repo:true, draft:true, mergeable:true, queue:true })
    };
    let take = |row:u64,path:&'static str| -> (v:Option<u64>)
        requires path@ == "/data/repository/object/statusCheckRollup/contexts"@,
        ensures v == if row == 4 { Some(71u64) } else { None },
        { if row == 4 { Some(71) } else { None } };
    let good = policy::read_context(&t,&first,"c2",read,context_projection,equal,eligible,take,0);
    assert(good == Ok(71u64));
    let parse = |_:&u64,_:&policy::Target| -> (r:Result<policy::Eligibility,String>)
        ensures r matches Err(e) && e@ == "parse"@, { Err("parse".to_string()) };
    let late = policy::read_context(&t,&first,"c2",read,context_projection,equal,parse,take,0);
    assert(late matches Err(e) && e@ == "parse"@);
    let changed = |_:u64,_:&str,_:&str| -> (r:Result<u64,String>) ensures r == Ok(9u64), { Ok(9) };
    let mismatch = policy::read_context(&t,&first,"c2",changed,context_projection,equal,parse,take,0);
    assert(mismatch matches Err(e) && e@ == "check continuation identity mismatch"@);
    let denied = |_:u64,_:&str,_:&str| -> (r:Result<u64,String>)
        ensures r matches Err(e) && e@ == "denied"@, { Err("denied".to_string()) };
    let bad = policy::read_context(&t,&first,"c2",denied,context_projection,equal,parse,take,0);
    assert(bad matches Err(e) && e@ == "denied"@);
    let ordinary = policy::Target { number:42, repo:"a/r", head:"live", base:"dev", recorded:"pr", protected:false, auto:false };
    let direct = policy::read_context(&ordinary,&first,"c2",read,context_projection,equal,parse,take,0);
    assert(direct == Ok(71u64));
    let missing = |_:u64,_:&'static str| -> (v:Option<u64>) ensures v == None, { None };
    let empty = policy::read_context(&t,&first,"c2",read,context_projection,equal,eligible,missing,13);
    assert(empty == Ok(13u64));
}

#[cfg(verus_keep_ghost)]
fn the_suite_commit_owns_the_repository_and_all_fields_share_one_node<'a>(
    key:Option<&'a str>, id:Option<u64>, oid:Option<&'a str>, repo:Option<&'a str>,
) {
    proof {
        reveal_strlit("data"); reveal_strlit("node"); reveal_strlit("app");
        reveal_strlit("workflowRun"); reveal_strlit("databaseId");
        reveal_strlit("/id"); reveal_strlit("/commit/oid"); reveal_strlit("/commit/repository/nameWithOwner");
    }
    // Distinguish envelope, data, node, App, run and numeric leaf. Any
    // other lookup reaches a decoy, including the envelope repository.
    let child = |v:&'a u64,k:&'static str| -> (r:&'a u64)
        ensures *r == if *v == 1 && k@ == "data"@ { 2u64 }
            else if *v == 2 && k@ == "node"@ { 3 }
            else if *v == 3 && k@ == "app"@ { 4 }
            else if *v == 3 && k@ == "workflowRun"@ { 5 }
            else if *v == 3 && k@ == "databaseId"@ { 6 } else { 0 },
    {
        if *v == 1 && policy::same_text(k,"data") { &2u64 }
        else if *v == 2 && policy::same_text(k,"node") { &3u64 }
        else if *v == 3 && policy::same_text(k,"app") { &4u64 }
        else if *v == 3 && policy::same_text(k,"workflowRun") { &5u64 }
        else if *v == 3 && policy::same_text(k,"databaseId") { &6u64 } else { &0u64 }
    };
    let text = |v:&'a u64,k:&'static str| -> (r:Option<&'a str>)
        ensures r == if *v != 3 { Some("outer") } else if k@ == "/id"@ { key }
            else if k@ == "/commit/oid"@ { oid } else if k@ == "/commit/repository/nameWithOwner"@ { repo } else { None },
    {
        if *v != 3 { Some("outer") } else if policy::same_text(k,"/id") { key }
        else if policy::same_text(k,"/commit/oid") { oid }
        else if policy::same_text(k,"/commit/repository/nameWithOwner") { repo } else { None }
    };
    let number = |v:&'a u64| -> (r:Option<u64>)
        ensures r == if *v == 6 { id } else { None },
        { if *v == 6 { id } else { None } };
    let page = policy::project_suite(&1u64,child,text,number);
    assert(*page.app == 4 && *page.run == 5);
    assert(page.node == key && page.id == id);
    assert(page.commit == oid && page.repo == repo);
}

#[cfg(verus_keep_ghost)]
fn suite_projection(row:&u64) -> (p:policy::SuitePage<'_,u64>)
    ensures *p.app == *row, *p.run == 23, p.node == (if *row == 8 { None } else { Some("node") }),
        p.id == Some(200u64), p.commit == Some("live"), p.repo == Some("a/r"),
{
    policy::SuitePage { app:row, run:&23u64, node:if *row == 8 { None } else { Some("node") },
        id:Some(200), commit:Some("live"), repo:Some("a/r") }
}

#[cfg(verus_keep_ghost)]
fn a_suite_checks_both_sources_before_the_node_and_returns_the_same_page() {
    let t = policy::Target { number:42, repo:"a/r", head:"live", base:"dev", recorded:"pr", protected:false, auto:true };
    let equal = |a:&u64,b:&u64| -> (v:bool) ensures v == (*a == *b), { *a == *b };
    let read = |k:&str,c:&str| -> (r:Result<u64,String>)
        requires k@ == "node"@, c@ == "c1"@,
        ensures r == Ok(7u64), { Ok(7) };
    let same = |row:u64,data:&'static str,node:&'static str,checks:&'static str| -> (r:u64)
        requires row == 7, data@ == "data"@, node@ == "node"@, checks@ == "checkRuns"@,
        ensures r == row, { row };
    let ok = policy::read_suite(&t,200,"node","c1",(&7,&23),read,suite_projection,equal,same);
    assert(ok == Ok(7u64));
    let run = policy::read_suite(&t,200,"node","c1",(&7,&24),read,suite_projection,equal,same);
    assert(run matches Err(e) && e@ == "check suite origin changed"@);
    let changed = |_:&str,_:&str| -> (r:Result<u64,String>) ensures r == Ok(8u64), { Ok(8) };
    let app = policy::read_suite(&t,200,"node","c1",(&7,&23),changed,suite_projection,equal,same);
    assert(app matches Err(e) && e@ == "check suite origin changed"@);
    let node = policy::read_suite(&t,200,"node","c1",(&8,&23),changed,suite_projection,equal,same);
    assert(node matches Err(e) && e@ == "invalid remote field /id"@);
    // The member result differs from the raw reply. A rejected identity
    // cannot call this extractor, whose precondition excludes that reply.
    let take = |row:u64,data:&'static str,node:&'static str,checks:&'static str| -> (r:u64)
        requires row == 7, data@ == "data"@, node@ == "node"@, checks@ == "checkRuns"@,
        ensures r == 101, { 101 };
    let members = policy::read_suite(&t,200,"node","c1",(&7,&23),read,suite_projection,equal,take);
    assert(members == Ok(101u64));
    let denied = |_:&str,_:&str| -> (r:Result<u64,String>) ensures r matches Err(e) && e@ == "denied"@,
        { Err("denied".to_string()) };
    let failed = policy::read_suite(&t,200,"node","c1",(&7,&23),denied,suite_projection,equal,take);
    assert(failed matches Err(e) && e@ == "denied"@);
}

#[cfg(verus_keep_ghost)]
fn repeated_suites_keep_the_first_members_and_each_check_owner() {
    use std::collections::{BTreeMap,BTreeSet};
    let equal = |a:&u64,b:&u64| -> (v:bool) ensures v == (*a == *b), { *a == *b };
    let mut origins = BTreeMap::new();
    let a = policy::register_origin(&mut origins,200,(&7u64,&23u64),equal);
    let b = policy::register_origin(&mut origins,201,(&9u64,&24u64),equal);
    let c = policy::register_origin(&mut origins,200,(&7u64,&23u64),equal);
    let d = policy::register_origin(&mut origins,200,(&8u64,&23u64),equal);
    assert(a.is_ok() && b.is_ok() && c.is_ok() && d == Err("inconsistent check suite origin"));
    let mut ids = BTreeSet::new();
    let first = policy::add_member(&mut ids,Some(100));
    let second = policy::add_member(&mut ids,Some(101));
    let repeated = policy::add_member(&mut ids,Some(100));
    let zero = policy::add_member(&mut ids,Some(0));
    assert(first.is_ok() && second.is_ok() && repeated == Err("duplicate latest check ID"));
    assert(zero == Err("invalid latest check ID") && ids@.contains(100u64) && ids@.contains(101u64));
    let mut owners = BTreeMap::new();
    let mut suites = BTreeMap::new();
    let mut latest = Vec::new();
    latest.push(101u64);
    let bind = policy::bind_members(&mut owners,&mut suites,100,200,Some("first"),latest);
    let old = policy::fresh_check(&owners,Some(100));
    let fresh = policy::fresh_check(&owners,Some(101));
    assert(bind.is_ok() && old == Err("duplicate check ID") && fresh == Ok(101u64));
    let empty = Vec::<u64>::new();
    assert(suites@.contains_key(200u64) && suites@[200u64].1@.len() == 1 && empty@.len() == 0);
    assert(suites@[200u64].1@ != empty@);
    let conflict = policy::bind_members(&mut owners,&mut suites,101,200,None,empty);
    assert(conflict == Err("inconsistent latest check set"));
    assert(suites@[200u64].0 == Some("first") && suites@[200u64].1@[0] == 101u64);
    assert(owners@[100u64] == 200 && owners@[101u64] == 200);
}

#[cfg(verus_keep_ghost)]
fn source_filtering_precedes_validation_and_only_pr_events_request_a_listing() {
    use std::collections::BTreeSet;
    proof { reveal_strlit("pull_request"); reveal_strlit("push"); }
    let mut rows = Vec::new();
    let mut workflows = BTreeSet::new();
    let source = |event:&'static str,attempt:u64| -> (s:policy::CheckSource<'static>)
        ensures s.app == Some(15368u64), !s.status, s.has_run, s.event == Some(event), s.workflow == Some(7u64),
            s.suite == Some(200u64), s.run == Some(500u64), s.attempt == Some(attempt), s.check == Some(100u64),
    {
        policy::CheckSource { app:Some(15368), status:false, has_run:true, event:Some(event), workflow:Some(7),
            suite:Some(200), run:Some(500), attempt:Some(attempt), check:Some(100) }
    };
    let other = policy::select_source(&mut rows,&mut workflows,Some(17),true,source("push",0),1,"a","ok",false);
    let invalid = policy::select_source(&mut rows,&mut workflows,None,true,source("push",0),1,"a","ok",false);
    let ambiguous = policy::select_source(&mut rows,&mut workflows,None,true,source("push",1),1,"a","ok",false);
    assert(other.is_ok() && invalid == Err("inconsistent Actions identity") && ambiguous == Err("ambiguous Actions event"));
    assert(rows@.len() == 0 && workflows@.is_empty());
    let commit = policy::select_source(&mut rows,&mut workflows,None,false,source("push",1),1,"a","ok",false);
    assert(commit.is_ok() && rows@.len() == 1 && rows@[0].origin == policy::Origin::Commit && workflows@.is_empty());
    let pr = policy::select_source(&mut rows,&mut workflows,None,true,source("pull_request",2),3,"b","pending",true);
    assert(pr.is_ok() && rows@.len() == 2 && workflows@.contains(7u64));
    assert(rows@[1].origin == policy::Origin::PullRequest && rows@[1].slot == 3 && rows@[1].empty);
    assert(rows@[1].workflow == Some(7u64) && rows@[1].run == Some(500u64) && rows@[1].attempt == Some(2u64));
    assert(rows@[1].suite == Some(200u64) && rows@[1].check == Some(100u64));
}

#[cfg(verus_keep_ghost)]
fn bad_headers_stop_before_reading_and_a_failed_read_binds_nothing() {
    use std::collections::BTreeMap;
    use policy::{MemberPage,RunInput,evaluate_run};
    let mut owners = BTreeMap::new();
    let mut suites = BTreeMap::new();
    let mut origins = BTreeMap::new();
    let mut cache = BTreeMap::new();
    let equal = |a:&u64,b:&u64| -> (v:bool) ensures v == (*a == *b), { *a == *b };
    let id = |v:&u64| -> (r:Option<u64>) ensures r == Some(*v), { Some(*v) };
    let read = |s:u8,n:u64,k:&str,origin:(&u64,&u64),first:&u64| -> (r:(u8,Result<Vec<u64>,String>))
        requires s == 5, n == 200, k@ == "suite"@, *origin.0 == 9, *origin.1 == 11, *first == 21,
        ensures r.0 == 6, r.1 matches Err(e) && e@ == "denied"@,
        { (6,Err("denied".to_string())) };
    let run = RunInput { check:Some(37), name:Some("gate"), status:Some("QUEUED"), conclusion:None,
        explicit_null:false, commit:Some("stale"), suite:Some(200) };
    let page = MemberPage { key:Some("suite"), origin:(&9u64,&11u64), first:&21u64, more:Some(true),
        rows:None, count:Some(Some(2)), null_cursor:false };
    let bad = MemberPage { key:Some("suite"), origin:(&9u64,&11u64), first:&21u64, more:Some(true),
        rows:None, count:Some(Some(2)), null_cursor:false };
    let (s,early) = evaluate_run(run,bad,"head",true,"OPEN",&mut owners,&mut suites,&mut origins,
        &mut cache,5u8,read,equal,id);
    assert(s == 5 && (early matches Err(e) && e@ == "pending check has a conclusion"@));
    assert(origins@.is_empty() && cache@.is_empty());
    let run = RunInput { check:Some(37), name:Some("gate"), status:Some("QUEUED"), conclusion:None,
        explicit_null:true, commit:Some("head"), suite:Some(200) };
    let (s,result) = evaluate_run(run,page,"head",true,"OPEN",&mut owners,&mut suites,&mut origins,
        &mut cache,5u8,read,equal,id);
    assert(s == 6 && (result matches Err(e) && e@ == "denied"@));
    assert(owners@.is_empty() && suites@.is_empty() && cache@.is_empty());
    assert(*origins@[200u64].1 == 11);
}

#[cfg(verus_keep_ghost)]
fn cached_rows_decide_the_result_but_a_changed_first_page_stops_reuse() {
    use std::collections::BTreeMap;
    use policy::{MemberPage,RunInput,evaluate_run};
    let mut owners = BTreeMap::new();
    let mut suites = BTreeMap::new();
    let mut origins = BTreeMap::new();
    let mut cache = BTreeMap::new();
    let equal = |a:&u64,b:&u64| -> (v:bool) ensures v == (*a == *b), { *a == *b };
    let id = |v:&u64| -> (r:Option<u64>) ensures r == Some(*v), { Some(*v) };
    let read = |_:u8,_:u64,_:&str,_:(&u64,&u64),_:&u64| -> (r:(u8,Result<Vec<u64>,String>))
        ensures r.0 == 99, { (99,Err("unexpected read".to_string())) };
    let mut rows = Vec::new();
    rows.push(37u64);
    cache.insert(200u64,(&21u64,rows));
    let page = MemberPage { key:Some("suite"), origin:(&9u64,&11u64), first:&21u64, more:Some(true),
        rows:None, count:Some(Some(1)), null_cursor:false };
    let run = RunInput { check:Some(37), name:Some("gate"), status:Some("COMPLETED"), conclusion:Some("SUCCESS"),
        explicit_null:false, commit:Some("head"), suite:Some(200) };
    proof {
        reveal_with_fuel(policy::member_scan, 3);
        let rows = cache@[200u64].1@;
        assert(rows[0] == 37);
        assert forall|r:Result<Vec<u64>,String>| #[trigger] policy::members_from(rows,id,r) implies
            r matches Ok(ids) && ids@ == seq![37u64] by {
            match r {
                Err(e) => {
                    let reason = choose|reason:&'static str|
                        #[trigger] policy::member_scan(rows,id,Set::empty(),Err(reason)) && e@ == reason@;
                    assert(false);
                },
                Ok(ids) => {
                    assert(ids@.to_set() == Set::<u64>::empty().insert(37u64));
                    assert(ids@.to_set().contains(ids@[0]));
                    assert(ids@ =~= seq![37u64]);
                },
            }
        }
    }
    let (s,current) = evaluate_run(run,page,"head",true,"OPEN",&mut owners,&mut suites,&mut origins,
        &mut cache,5u8,read,equal,id);
    assert(s == 5);
    assert(current == Ok(Some(("gate","SUCCESS",false))));
    assert(owners@[37u64] == 200 && suites@[200u64].1@ == seq![37u64]);
    let stale = MemberPage { key:Some("suite"), origin:(&9u64,&11u64), first:&22u64, more:Some(true),
        rows:None, count:Some(Some(1)), null_cursor:false };
    let next = RunInput { check:Some(38), name:Some("other"), status:Some("QUEUED"), conclusion:None,
        explicit_null:true, commit:Some("head"), suite:Some(200) };
    let (s,changed) = evaluate_run(next,stale,"head",true,"OPEN",&mut owners,&mut suites,&mut origins,
        &mut cache,s,read,equal,id);
    assert(s == 5 && !owners@.contains_key(38u64));
    assert(changed matches Err(e) && e@ == "inconsistent first check suite page"@);
}

#[cfg(verus_keep_ghost)]
fn a_malformed_total_precedes_row_errors_and_a_duplicate_precedes_a_bad_tail() {
    use std::collections::BTreeMap;
    use policy::{MemberPage,RunInput,evaluate_run};
    let mut owners = BTreeMap::new();
    let mut suites = BTreeMap::new();
    let mut origins = BTreeMap::new();
    let mut cache = BTreeMap::new();
    let equal = |a:&u64,b:&u64| -> (v:bool) ensures v == (*a == *b), { *a == *b };
    let id = |v:&u64| -> (r:Option<u64>) ensures r == Some(*v), { Some(*v) };
    let read = |_:u8,_:u64,_:&str,_:(&u64,&u64),_:&u64| -> (r:(u8,Result<Vec<u64>,String>))
        ensures r.0 == 99, { (99,Err("unexpected read".to_string())) };
    let rows = [37u64,37u64,0u64];
    let page = MemberPage { key:None, origin:(&9u64,&11u64), first:&21u64, more:Some(false),
        rows:Some(&rows), count:Some(None), null_cursor:true };
    let run = RunInput { check:Some(37), name:Some("gate"), status:Some("COMPLETED"), conclusion:Some("SUCCESS"),
        explicit_null:false, commit:Some("head"), suite:Some(200) };
    let (s,count) = evaluate_run(run,page,"head",true,"OPEN",&mut owners,&mut suites,&mut origins,
        &mut cache,5u8,read,equal,id);
    assert(s == 5 && (count matches Err(e) && e@ == "incomplete suite check page"@));
    let next = MemberPage { key:None, origin:(&9u64,&11u64), first:&21u64, more:Some(false),
        rows:Some(&rows), count:None, null_cursor:true };
    let run = RunInput { check:Some(37), name:Some("gate"), status:Some("COMPLETED"), conclusion:Some("SUCCESS"),
        explicit_null:false, commit:Some("head"), suite:Some(200) };
    proof { reveal_with_fuel(policy::member_scan, 3); }
    let (s,duplicate) = evaluate_run(run,next,"head",true,"OPEN",&mut owners,&mut suites,&mut origins,
        &mut cache,s,read,equal,id);
    assert(s == 5 && (duplicate matches Err(e) && e@ == "duplicate latest check ID"@));
    assert(suites@.is_empty() && owners@.is_empty() && cache@.is_empty());
}

#[cfg(verus_keep_ghost)]
fn a_superseded_check_still_binds_its_suite_and_the_sorted_members_from_the_reader() {
    use std::collections::BTreeMap;
    use policy::{MemberPage,RunInput,evaluate_run};
    let mut owners = BTreeMap::new();
    let mut suites = BTreeMap::new();
    let mut origins = BTreeMap::new();
    let mut cache = BTreeMap::new();
    let equal = |a:&u64,b:&u64| -> (v:bool) ensures v == (*a == *b), { *a == *b };
    let id = |v:&u64| -> (r:Option<u64>) ensures r == Some(*v), { Some(*v) };
    let read = |s:u8,n:u64,k:&str,origin:(&u64,&u64),first:&u64| -> (r:(u8,Result<Vec<u64>,String>))
        requires s == 5, n == 200, k@ == "suite"@, *origin.0 == 9, *origin.1 == 11, *first == 21,
        ensures r.0 == 6, r.1 matches Ok(rows) && rows@ == seq![39u64,38u64],
        {
            let mut rows = Vec::new();
            rows.push(39u64);
            rows.push(38u64);
            assert(rows@ =~= seq![39u64,38u64]);
            (6,Ok(rows))
        };
    let run = RunInput { check:Some(37), name:Some("gate"), status:Some("COMPLETED"), conclusion:Some("FAILURE"),
        explicit_null:false, commit:Some("head"), suite:Some(200) };
    let page = MemberPage { key:Some("suite"), origin:(&9u64,&11u64), first:&21u64, more:Some(true),
        rows:None, count:Some(Some(2)), null_cursor:false };
    proof {
        reveal_with_fuel(policy::member_scan, 4);
        let rows = seq![39u64,38u64];
        assert forall|r:Result<Vec<u64>,String>| #[trigger] policy::members_from(rows,id,r) implies
            r matches Ok(ids) && ids@ == seq![38u64,39u64] by {
            match r {
                Err(e) => {
                    let reason = choose|reason:&'static str|
                        #[trigger] policy::member_scan(rows,id,Set::empty(),Err(reason)) && e@ == reason@;
                    assert(false);
                },
                Ok(ids) => {
                    assert(ids@.to_set() == Set::<u64>::empty().insert(39u64).insert(38u64));
                    assert(ids@.to_set().contains(ids@[0]) && ids@.to_set().contains(ids@[1]));
                    assert(vstd::std_specs::btree::increasing_seq(ids@));
                    use vstd::std_specs::cmp::OrdSpec;
                    vstd::std_specs::btree::axiom_increasing_seq_meaning(ids@);
                    assert(ids@.len() == 2);
                    assert(<u64 as OrdSpec>::cmp_spec(&ids@[0],&ids@[1]) is Less);
                    assert(ids@[0] < ids@[1]);
                    assert(ids@ =~= seq![38u64,39u64]);
                },
            }
        }
    }
    let (s,older) = evaluate_run(run,page,"head",true,"OPEN",&mut owners,&mut suites,&mut origins,
        &mut cache,5u8,read,equal,id);
    assert(s == 6 && older == Ok(None));
    assert(*cache@[200u64].0 == 21 && cache@[200u64].1@ == seq![39u64,38u64]);
    assert(owners@[37u64] == 200 && suites@[200u64].1@ == seq![38u64,39u64]);
}

#[cfg(verus_keep_ghost)]
fn the_second_binding_filters_both_kinds_and_only_accepts_its_own_actions_row() {
    use policy::{CheckSource, Origin, deliver_context};
    let read = |r: &(&str, i64)| -> (row: (String, bool, Option<i64>))
        ensures row.0@ == r.0@, !row.1, row.2 == Some(r.1),
        { (r.0.to_string(), false, Some(r.1)) };
    let bindings = [("x",-1i64),("gate",15368i64)];
    let result = policy::app_bindings(&bindings,read);
    proof {
        reveal_strlit("x"); reveal_strlit("gate"); reveal_strlit("pull_request");
        reveal_with_fuel(policy::binding_rows, 3);
        assert(result matches Ok(m) && m.deep_view().contains_key("gate"@)
            && m.deep_view()["gate"@] == Some(15368u64));
    }
    let apps = result.unwrap();
    let names = ["x".to_string(),"gate".to_string(),"gate".to_string()];
    let mut rows = Vec::new();
    let mut ids = std::collections::BTreeSet::new();
    let legacy = CheckSource { app:None, status:true, has_run:false, event:None,
        workflow:None, suite:None, run:None, attempt:None, check:None };
    let status = deliver_context(&mut rows,&mut ids,&names,&apps,true,legacy,Ok(Some(("gate","SUCCESS",false))));
    assert(status.is_ok() && rows@.len() == 0 && ids@.is_empty());
    let wrong = CheckSource { app:Some(17), status:false, has_run:true, event:None,
        workflow:Some(4), suite:None, run:None, attempt:None, check:None };
    let ignored = deliver_context(&mut rows,&mut ids,&names,&apps,true,wrong,Ok(Some(("gate","FAILURE",false))));
    assert(ignored.is_ok() && rows@.len() == 0 && ids@.is_empty());
    let right = CheckSource { app:Some(15368), status:false, has_run:true, event:Some("pull_request"),
        workflow:Some(9), suite:Some(7), run:Some(71), attempt:Some(2), check:Some(22) };
    let accepted = deliver_context(&mut rows,&mut ids,&names,&apps,true,right,Ok(Some(("gate","SUCCESS",false))));
    assert(accepted.is_ok() && rows@.len() == 1 && ids@ == set![9u64]);
    assert(rows@[0].slot == 1 && !rows@[0].empty && rows@[0].name@ == "gate"@ && rows@[0].state@ == "SUCCESS"@);
    assert(rows@[0].origin == Origin::PullRequest && rows@[0].workflow == Some(9u64)
        && rows@[0].suite == Some(7u64) && rows@[0].run == Some(71u64)
        && rows@[0].attempt == Some(2u64) && rows@[0].check == Some(22u64));
}

#[cfg(verus_keep_ghost)]
fn an_unmatched_name_needs_an_empty_suite_and_a_valid_source_to_hold() {
    use policy::{AppBindings, CheckSource, deliver_context};
    let apps = AppBindings::new();
    proof {
        reveal(vstd::std_specs::hash::hash_map_deep_view_impl);
        assert(apps.deep_view() =~= Map::empty());
        reveal_strlit("gate"); reveal_strlit("extra"); reveal_strlit("");
    }
    let names = ["gate".to_string()];
    let mut rows = Vec::new();
    let mut ids = std::collections::BTreeSet::new();
    let missing = || -> (c:CheckSource<'static>) ensures !c.status, c.app.is_none(),
        { CheckSource { app:None, status:false, has_run:false, event:None, workflow:None,
            suite:None, run:None, attempt:None, check:None } };
    let bad = deliver_context(&mut rows,&mut ids,&names,&apps,false,missing(),Ok(Some(("","OK",false))));
    assert(bad matches Err(e) && e@ == "empty or ambiguous check name"@);
    let skip = deliver_context(&mut rows,&mut ids,&names,&apps,false,missing(),Ok(Some(("extra","OK",false))));
    assert(skip.is_ok());
    let rejected = deliver_context(&mut rows,&mut ids,&names,&apps,false,missing(),Ok(Some(("extra","OK",true))));
    assert(rejected matches Err(e) && e@ == "missing required check App"@);
    assert(rows@.len() == 0 && ids@.is_empty());
    let origin = CheckSource { app:Some(8), status:false, has_run:false, event:None, workflow:None,
        suite:Some(7), run:None, attempt:None, check:Some(9) };
    let hold = deliver_context(&mut rows,&mut ids,&names,&apps,false,origin,Ok(Some(("extra","OK",true))));
    assert(hold.is_ok() && rows@.len() == 1 && rows@[0].slot == 1 && rows@[0].empty && ids@.is_empty());
}

#[cfg(verus_keep_ghost)]
fn stale_precedes_closed_and_open_conflict_without_a_check_read() {
    use policy::{RollupInput,Target,open_checks};
    proof { reveal_strlit("live"); reveal_strlit("pin"); }
    let read = |_:u8,_:&Target,_:&u8| -> (r:(u8,Result<Vec<u8>,String>))
        ensures r.0 == 99, { (99,Err("unexpected read".to_string())) };
    let mut outcome = "before";
    let stale = RollupInput { observed:"live", state:"CLOSED", mergeable:"CONFLICTING", allow_conflict:false,
        commit:None, rollup:None, base:None, number:42, repo:"r", head:"pin", recorded:"pin", protected:true, auto:false };
    let (s,r) = open_checks(stale,&mut outcome,1u8,read);
    assert(s == 1 && r == Ok(None) && outcome@ == "stale"@);
    let closed = RollupInput { observed:"pin", state:"CLOSED", mergeable:"CONFLICTING", allow_conflict:true,
        commit:None, rollup:None, base:None, number:42, repo:"r", head:"pin", recorded:"live", protected:false, auto:true };
    let (s,r) = open_checks(closed,&mut outcome,2u8,read);
    assert(s == 2 && r == Ok(None) && outcome@ == "closed"@);
    let conflict = RollupInput { observed:"pin", state:"OPEN", mergeable:"CONFLICTING", allow_conflict:false,
        commit:None, rollup:None, base:None, number:42, repo:"r", head:"pin", recorded:"live", protected:false, auto:true };
    let (s,r) = open_checks(conflict,&mut outcome,3u8,read);
    assert(s == 3 && r == Ok(None) && outcome@ == "conflict"@);
}

#[cfg(verus_keep_ghost)]
fn allowed_conflict_keeps_the_first_invalid_check_field() {
    use policy::{RollupInput,Target,open_checks};
    proof { reveal_strlit("old"); reveal_strlit("pin"); }
    let read = |_:u8,_:&Target,_:&u8| -> (r:(u8,Result<Vec<u8>,String>))
        ensures r.0 == 99, { (99,Err("unexpected read".to_string())) };
    let mut outcome = "unchanged";
    let invalid = RollupInput { observed:"pin", state:"OPEN", mergeable:"CONFLICTING", allow_conflict:true,
        commit:None, rollup:None, base:None, number:42, repo:"r", head:"pin", recorded:"old", protected:false, auto:false };
    let (s,r) = open_checks(invalid,&mut outcome,4u8,read);
    assert(s == 4 && outcome@ == "unchanged"@ && (r matches Err(e) && e@ == "invalid remote field /oid"@));
    let stale_commit = RollupInput { observed:"pin", state:"OPEN", mergeable:"CONFLICTING", allow_conflict:true,
        commit:Some("old"), rollup:None, base:None, number:42, repo:"r", head:"pin", recorded:"old", protected:false, auto:false };
    let (s,r) = open_checks(stale_commit,&mut outcome,5u8,read);
    assert(s == 5 && outcome@ == "unchanged"@ && (r matches Err(e) && e@ == "check commit does not match expected head"@));
    let absent = RollupInput { observed:"pin", state:"OPEN", mergeable:"CONFLICTING", allow_conflict:true,
        commit:Some("pin"), rollup:None, base:None, number:42, repo:"r", head:"pin", recorded:"old", protected:false, auto:false };
    let (s,r) = open_checks(absent,&mut outcome,6u8,read);
    assert(s == 6 && outcome@ == "unchanged"@ && (r matches Err(e) && e@ == "missing check rollup field"@));
    let page = 9u8;
    let no_base = RollupInput { observed:"pin", state:"OPEN", mergeable:"CONFLICTING", allow_conflict:true,
        commit:Some("pin"), rollup:Some((true,&page)), base:None, number:42, repo:"r", head:"pin", recorded:"old", protected:false, auto:false };
    let (s,r) = open_checks(no_base,&mut outcome,7u8,read);
    assert(s == 7 && outcome@ == "unchanged"@ && (r matches Err(e) && e@ == "invalid remote field /baseRefName"@));
}

#[cfg(verus_keep_ghost)]
fn null_rollup_returns_the_bound_target_and_empty_rows_without_reading() {
    use policy::{RollupInput,Target,open_checks};
    let page = 7u8;
    let input = RollupInput { observed:"head", state:"OPEN", mergeable:"MERGEABLE", allow_conflict:false,
        commit:Some("head"), rollup:Some((true,&page)), base:Some("dev"), number:31, repo:"source",
        head:"head", recorded:"record", protected:true, auto:false };
    let mut outcome = "pending";
    let (s,r) = open_checks(input,&mut outcome,4u8,
        |_:u8,_:&Target,_:&u8| -> (reply:(u8,Result<Vec<u8>,String>))
            ensures reply.0 == 99, { (99,Err("unexpected read".to_string())) });
    assert(s == 4 && outcome@ == "pending"@);
    assert(r matches Ok(Some((t,rows))) && rows@.len() == 0 && t.number == 31
        && t.repo@ == "source"@ && t.base@ == "dev"@ && t.head@ == "head"@
        && t.recorded@ == "record"@ && t.protected && !t.auto);
}

#[cfg(verus_keep_ghost)]
fn opening_failures_and_terminal_outcomes_preserve_the_original_pin() {
    use policy::{deliver_rollup, Target};
    let mut pin = Some((7u64,2u64));
    let skip = |s:u8,_:Target,_:Vec<u8>,_:Option<(u64,u64)>| -> (r:Result<Option<(u64,u64)>,String>)
        requires s == 99,
    { Ok(None) };
    let rejected = deliver_rollup((4u8,Err("continuation".to_string())),&mut pin,skip);
    assert(rejected matches Err(e) && e@ == "continuation"@);
    assert(pin == Some((7u64,2u64)));
    let terminal = deliver_rollup((5u8,Ok(None)),&mut pin,skip);
    assert(terminal.is_ok() && pin == Some((7u64,2u64)));
}

#[cfg(verus_keep_ghost)]
fn opened_rows_carry_the_reader_target_and_prior_to_the_same_pin_or_error(
    fail:bool, selected:bool, empty:bool,
) {
    use policy::{deliver_rollup, open_checks, matches_attempt, RollupInput, Target};
    let page = 9u8;
    let input = RollupInput { observed:"head", state:"OPEN", mergeable:"MERGEABLE", allow_conflict:false,
        commit:Some("head"), rollup:Some((empty,&page)), base:Some("dev"), number:31, repo:"source",
        head:"head", recorded:"record", protected:true, auto:false };
    let mut outcome = "pending";
    let opened = open_checks(input,&mut outcome,4u8,
        |s:u8,_:&Target,p:&u8| -> (reply:(u8,Result<Vec<u8>,String>))
            ensures s == 4 && *p == 9 ==> reply.0 == 5 && (reply.1 matches Ok(v) && v@ == seq![9u8,2u8]),
        {
            let mut rows = Vec::new();
            rows.push(*p); rows.push(2u8);
            assert(rows@ =~= seq![*p,2u8]);
            (5,Ok(rows))
        });
    assert(opened.1 matches Ok(Some((t,v))) && t.number == 31 && t.protected && !t.auto);
    if empty {
        assert(opened.0 == 4 && (opened.1 matches Ok(Some((_,v))) && v@ =~= Seq::<u8>::empty()));
    } else {
        assert(opened.0 == 5 && (opened.1 matches Ok(Some((_,v))) && v@ == seq![9u8,2u8]));
    }
    let mut pin = Some((7u64,2u64));
    let finish = |s:u8,t:Target,rows:Vec<u8>,prior:Option<(u64,u64)>|
        -> (r:Result<Option<(u64,u64)>,String>)
        requires
            s == (if empty { 4u8 } else { 5u8 }),
            rows@ == (if empty { Seq::<u8>::empty() } else { seq![9u8,2u8] }),
            t.number == 31 && t.repo@ == "source"@ && t.base@ == "dev"@ && t.head@ == "head"@
                && t.recorded@ == "record"@ && t.protected && !t.auto,
            prior == Some((7u64,2u64)),
        ensures if fail { r matches Err(e) && e@ == "selection"@ }
            else { r == Ok::<_,String>(if selected { Some((8u64,3u64)) } else { prior }) },
    {
        if fail { Err("selection".to_string()) }
        else if selected { Ok(Some((8,3))) } else { Ok(prior) }
    };
    let result = deliver_rollup(opened,&mut pin,finish);
    if fail {
        assert(result matches Err(e) && e@ == "selection"@);
        assert(pin == Some((7u64,2u64)));
    } else {
        assert(result.is_ok());
        let new_attempt = matches_attempt(pin,8,3);
        let previous = matches_attempt(pin,7,2);
        let mixed = matches_attempt(pin,8,2);
        assert(new_attempt == selected && previous != selected && !mixed);
        assert(pin == if selected { Some((8u64,3u64)) } else { Some((7u64,2u64)) });
    }
}

#[cfg(verus_keep_ghost)]
fn an_indexed_run_reaches_the_waiter_only_for_its_own_pr(current:bool, select:bool) {
    use std::collections::{BTreeMap,BTreeSet};
    use policy::{deliver_rollup, matches_attempt, record_action, resolve_pin, Target};
    let target = Target { number:42, repo:"repo", head:"head", base:"dev",
        recorded:"head", protected:false, auto:false };
    let mut pin = None;
    let status = deliver_rollup((857u64,Ok(Some((target,Vec::<u8>::new())))),&mut pin,
        |id:u64,_:Target,_:Vec<u8>,prior:Option<(u64,u64)>| -> (out:Result<Option<(u64,u64)>,String>)
            requires id == 857 && prior.is_none(),
            ensures if !select { out == Ok::<Option<(u64,u64)>,String>(None) }
                else if current { out == Ok::<_,String>(Some((8u64,3u64))) }
                else { out matches Err(e) && e@ == "selected Actions run does not belong to the current PR"@ },
        {
            let (mut events, mut seen) = policy::start_actions();
            let number = || -> (n:Result<u64,&'static str>) ensures n == Ok(53u64), { Ok(53) };
            let ids = || -> (r:Result<(u64,u64),&'static str>) ensures r == Ok((557u64,3u64)), { Ok((557,3)) };
            let inserted = record_action(&mut events,&mut seen,857,8,current,Ok("pending"),number,ids);
            assert(inserted.is_ok());
            let head = "head".to_string();
            let rev = policy::RunRevision { pr_head:&head, live:&head, shared:false, merge:None };
            let choose = || -> (r:Result<u64,String>) ensures r == Ok(id), { Ok(id) };
            let read = |_:u8| -> (r:(u8,Result<BTreeMap<u64,u64>,String>))
                ensures r.0 == 1, r.1.is_err(), { (1, Err("unexpected listing".to_string())) };
            let scan = |_:bool,_:&BTreeSet<u64>,_:&BTreeMap<u64,u64>| -> (r:Result<policy::Events,String>)
                ensures r.is_err(), { Err("unexpected scan".to_string()) };
            let selected = policy::Selection { select, events, listing:None };
            let (n,result) = resolve_pin(selected,prior,choose,&rev,0u8,read,|w:&u64| Some(*w),scan);
            assert(n == 0);
            result
        });
    if !select {
        assert(status.is_ok() && pin.is_none());
    } else if current {
        let same = matches_attempt(pin,8,3);
        let earlier = matches_attempt(pin,8,2);
        let other = matches_attempt(pin,9,3);
        assert(status.is_ok() && same && !earlier && !other);
    } else {
        assert(status matches Err(e) && e@ == "selected Actions run does not belong to the current PR"@);
        assert(pin.is_none());
    }
}

#[cfg(verus_keep_ghost)]
fn check_reader_receives_the_target_and_returns_the_same_rows_or_error(fail:bool) {
    use policy::{RollupInput,Target,open_checks};
    let page = 9u8;
    let input = RollupInput { observed:"head", state:"OPEN", mergeable:"CONFLICTING", allow_conflict:true,
        commit:Some("head"), rollup:Some((false,&page)), base:Some("dev"), number:31, repo:"source",
        head:"head", recorded:"record", protected:false, auto:true };
    let read = |s:u8,t:&Target,p:&u8| -> (r:(u8,Result<Vec<u8>,String>))
        ensures
            r.0 == if s == 4 && *p == 9 && t.number == 31 && t.repo@ == "source"@ && t.base@ == "dev"@
                && t.head@ == "head"@ && t.recorded@ == "record"@ && !t.protected && t.auto { 5u8 } else { 99 },
            if fail { r.1 matches Err(e) && e@ == "cannot read page"@ }
            else { r.1 matches Ok(rows) && rows@ == seq![9u8,2u8] },
        {
            let next = if s == 4 && *p == 9 && t.number == 31 && t.repo == "source" && t.base == "dev"
                && t.head == "head" && t.recorded == "record" && !t.protected && t.auto { 5 } else { 99 };
            let mut rows = Vec::new();
            rows.push(9); rows.push(2);
            assert(rows@ =~= seq![9u8,2u8]);
            if fail { (next,Err("cannot read page".to_string())) } else { (next,Ok(rows)) }
        };
    let mut outcome = "before";
    let (s,r) = open_checks(input,&mut outcome,4u8,read);
    assert(s == 5 && outcome@ == "before"@);
    if fail {
        assert(r matches Err(e) && e@ == "cannot read page"@);
    } else {
        assert(r matches Ok(Some((t,rows))) && rows@ == seq![9u8,2u8] && t.number == 31
            && t.repo@ == "source"@ && t.base@ == "dev"@ && t.head@ == "head"@
            && t.recorded@ == "record"@ && !t.protected && t.auto);
    }
}

#[cfg(verus_keep_ghost)]
fn single_check_pages_reject_bad_counts_and_keep_the_first_error() {
    use policy::{CheckPage,check_pages};
    let read = |_:u8,_:&String| -> (r:(u8,Result<CheckPage<u8>,String>))
        ensures r.0 == 99, { (99,Err("unexpected read".to_string())) };
    let missing = CheckPage { nodes:None, count:Some(None), more:None, cursor:None };
    let (s,err) = check_pages(missing,7u8,read);
    assert(s == 7 && (err matches Err(e) && e@ == "invalid check page nodes"@));
    let flag = CheckPage { nodes:Some(Vec::new()), count:Some(None), more:None, cursor:None };
    let (s,err) = check_pages(flag,7u8,read);
    assert(s == 7 && (err matches Err(e) && e@ == "missing check page information"@));
    let bad = CheckPage { nodes:Some(Vec::new()), count:Some(None), more:Some(false), cursor:None };
    let (s,err) = check_pages(bad,7u8,read);
    assert(s == 7 && (err matches Err(e) && e@ == "incomplete check page"@));
    let mut rows = Vec::new();
    rows.push(8u8); rows.push(3u8);
    let page = CheckPage { nodes:Some(rows), count:None, more:Some(false), cursor:Some("unused".to_string()) };
    let (s,out) = check_pages(page,7u8,read);
    assert(s == 7 && (out matches Ok(r) && r@ == seq![8u8,3u8]));
}

#[cfg(verus_keep_ghost)]
fn ordered_check_rows_survive_three_pages_or_stop_at_the_short_tail(short:bool) {
    use policy::{CheckPage,check_pages};
    proof { reveal_strlit("a"); reveal_strlit("b"); }
    let read = |s:u8,k:&String| -> (r:(u8,Result<CheckPage<u8>,String>))
        ensures
            r.0 == if s == 1 && k@ == "a"@ { 2u8 } else if s == 2 && k@ == "b"@ { 3 } else { 99 },
            r.1 matches Ok(p) && p.nodes.is_some()
                && p.nodes.unwrap()@ == (if s == 1 { seq![4u8,2u8] } else { seq![1u8] })
                && p.more == Some(s == 1) && p.count == Some(Some(if short { 5u64 } else { 4u64 }))
                && p.cursor.is_some() && p.cursor.unwrap()@ == "b"@,
        {
            let next = if s == 1 && k.as_str() == "a" { 2 } else if s == 2 && k.as_str() == "b" { 3 } else { 99 };
            let mut nodes = Vec::new();
            if s == 1 { nodes.push(4); nodes.push(2); } else { nodes.push(1); }
            assert(nodes@ =~= (if s == 1 { seq![4u8,2u8] } else { seq![1u8] }));
            (next,Ok(CheckPage { nodes:Some(nodes), more:Some(s == 1), cursor:Some("b".to_string()),
                count:Some(Some(if short { 5 } else { 4 })) }))
        };
    let mut nodes = Vec::new();
    nodes.push(7u8);
    let page = CheckPage { nodes:Some(nodes), count:Some(Some(if short { 5 } else { 4 })),
        more:Some(true), cursor:Some("a".to_string()) };
    let (s,out) = check_pages(page,1u8,read);
    proof {
        reveal_with_fuel(policy::remaining_pages,4);
        assert(s == 3);
        if short {
            assert(out matches Err(e) && e@ == "incomplete check connection"@);
        } else {
            assert(out matches Ok(r) && r@ == seq![7u8,4u8,2u8,1u8]);
        }
    }
}

#[cfg(verus_keep_ghost)]
fn a_nonadjacent_cursor_repeat_stops_before_another_read() {
    use policy::{CheckPage,check_pages};
    proof { reveal_strlit("a"); reveal_strlit("b"); }
    let read = |s:u8,k:&String| -> (r:(u8,Result<CheckPage<u8>,String>))
        ensures
            r.0 == if s == 1 && k@ == "a"@ { 2u8 } else if s == 2 && k@ == "b"@ { 3 } else { 99 },
            r.1 matches Ok(p) && p.nodes.is_some() && p.nodes.unwrap()@ == seq![3u8]
                && p.more == Some(true) && p.count == Some(Some(4u64))
                && p.cursor.is_some() && p.cursor.unwrap()@ == (if s == 1 { "b"@ } else { "a"@ }),
        {
            let next = if s == 1 && k.as_str() == "a" { 2 } else if s == 2 && k.as_str() == "b" { 3 } else { 99 };
            let mut nodes = Vec::new();
            nodes.push(3);
            let tail = if s == 1 { "b" } else { "a" };
            (next,Ok(CheckPage { nodes:Some(nodes), more:Some(true), cursor:Some(tail.to_string()),
                count:Some(Some(4)) }))
        };
    let mut rows = Vec::new();
    rows.push(2u8);
    let page = CheckPage { nodes:Some(rows), count:Some(Some(4)),
        more:Some(true), cursor:Some("a".to_string()) };
    let (s,out) = check_pages(page,1u8,read);
    proof {
        reveal_with_fuel(policy::remaining_pages,4);
        assert(s == 3 && (out matches Err(e) && e@ == "check page cursor did not advance"@));
    }
}

#[cfg(verus_keep_ghost)]
fn a_read_error_or_changed_total_precedes_bad_nodes_and_page_info(denied:bool) {
    use policy::{CheckPage,check_pages};
    proof { reveal_strlit("c"); }
    let read = |s:u8,k:&String| -> (r:(u8,Result<CheckPage<u8>,String>))
        ensures
            r.0 == if s == 4 && k@ == "c"@ { 5u8 } else { 99 },
            if denied { r.1 matches Err(e) && e@ == "denied"@ }
            else { r.1 matches Ok(p) && p.count == Some(Some(9u64)) && p.nodes.is_none() && p.more.is_none() },
        {
            let next = if s == 4 && k.as_str() == "c" { 5 } else { 99 };
            if denied { (next,Err("denied".to_string())) }
            else { (next,Ok(CheckPage { nodes:None, count:Some(Some(9)), more:None, cursor:None })) }
        };
    let mut rows = Vec::new();
    rows.push(2u8);
    let page = CheckPage { nodes:Some(rows), count:Some(Some(2)),
        more:Some(true), cursor:Some("c".to_string()) };
    let (s,out) = check_pages(page,4u8,read);
    proof {
        reveal_with_fuel(policy::remaining_pages,2);
        assert(s == 5);
        if denied {
            assert(out matches Err(e) && e@ == "denied"@);
        } else {
            assert(out matches Err(e) && e@ == "check page count changed"@);
        }
    }
}

#[cfg(verus_keep_ghost)]
fn member_projection_binds_the_first_page_and_explicit_cursor<'a>(
    suite:&'a u64, page:&'a u64, app:&'a u64, run:&'a u64, members:&'a [u64],
    total:Option<&'a u64>, more:Option<&'a u64>, cursor:Option<&'a u64>,
) {
    proof {
        reveal_strlit("checkRuns"); reveal_strlit("app"); reveal_strlit("workflowRun");
        reveal_strlit("/totalCount"); reveal_strlit("/pageInfo/hasNextPage");
        reveal_strlit("/pageInfo/endCursor");
    }
    let child = |v:&'a u64,k:&'static str| -> (r:&'a u64)
        requires v == suite, k@ == "app"@ || k@ == "workflowRun"@ || k@ == "checkRuns"@,
        ensures r == if k@ == "app"@ { app } else if k@ == "workflowRun"@ { run } else { page },
    {
        if policy::same_text(k,"app") { app }
        else if policy::same_text(k,"workflowRun") { run } else { page }
    };
    let key = |v:&'a u64,k:&'static str| -> (r:Option<&'a str>)
        requires v == suite, k@ == "/id"@,
        ensures r == Some("suite-key"), { Some("suite-key") };
    let rows = |v:&'a u64,k:&'static str| -> (r:Option<&'a [u64]>)
        requires k@ == "nodes"@,
        ensures r == if v == page { Some(members) } else { None },
        { if *v == *page { Some(members) } else { None } };
    let field = |v:&'a u64,k:&'static str| -> (r:Option<&'a u64>)
        ensures r == if v != page { None } else if k@ == "/totalCount"@ { total }
            else if k@ == "/pageInfo/hasNextPage"@ { more }
            else if k@ == "/pageInfo/endCursor"@ { cursor } else { None },
    {
        if *v != *page { None } else if policy::same_text(k,"/totalCount") { total }
        else if policy::same_text(k,"/pageInfo/hasNextPage") { more }
        else if policy::same_text(k,"/pageInfo/endCursor") { cursor } else { None }
    };
    let number = |v:&'a u64| -> (r:Option<u64>)
        ensures r == if *v == 99 { None } else { Some(*v) },
        { if *v == 99 { None } else { Some(*v) } };
    let flag = |v:&'a u64| -> (r:Option<bool>)
        ensures r == if *v > 1 { None } else { Some(*v == 1) },
        { if *v > 1 { None } else { Some(*v == 1) } };
    let null = |v:&'a u64| -> (r:bool) ensures r == (*v == 0), { *v == 0 };
    let p = policy::project_members(suite,child,key,rows,field,number,flag,null);
    proof {
        assert(p.origin == (app,run) && p.first == page && p.rows == Some(members));
        assert(p.key == Some("suite-key"));
        assert(p.count == match total { None => None, Some(v) => Some(if *v == 99 { None } else { Some(*v) }) });
        assert(p.more == match more { Some(v) if *v <= 1 => Some(*v == 1), _ => None });
        assert(p.null_cursor == (cursor matches Some(v) && *v == 0));
        if members.len() == 0 && p.more == Some(false) && p.total() == Some(0u64) {
            assert(policy::latest_result(Seq::empty(),1,true,"OPEN",p.total(),p.null_cursor) ==
                if cursor matches Some(v) && *v == 0 { Ok::<_,&str>(policy::LatestCheck::Unresolved) }
                else { Err::<policy::LatestCheck,_>("incomplete empty latest check page") });
        }
    }
}

#[cfg(verus_keep_ghost)]
fn connection_projection_keeps_type_errors_on_the_correct_page<'a>(
    page:&'a u64, number:&'a u64, flag:&'a u64, valid_count:bool, valid_flag:bool,
) {
    proof {
        reveal_strlit("/totalCount"); reveal_strlit("/pageInfo/hasNextPage");
    }
    let nodes = |v:&'a u64,k:&'static str| -> (r:Option<Vec<u64>>)
        requires v == page, k@ == "nodes"@,
        ensures r.is_some() && r.unwrap()@ == seq![37u64],
        { let mut values = Vec::new(); values.push(37); Some(values) };
    let field = |v:&'a u64,k:&'static str| -> (r:Option<&'a u64>)
        requires v == page, k@ == "/totalCount"@ || k@ == "/pageInfo/hasNextPage"@,
        ensures r == if k@ == "/totalCount"@ { Some(number) } else { Some(flag) },
        { if policy::same_text(k,"/totalCount") { Some(number) } else { Some(flag) } };
    let count = |v:&'a u64| -> (r:Option<u64>)
        ensures r == if valid_count && v == number { Some(1u64) } else { None },
        { if valid_count && *v == *number { Some(1) } else { None } };
    let more = |v:&'a u64| -> (r:Option<bool>)
        ensures r == if valid_flag && v == flag { Some(false) } else { None },
        { if valid_flag && *v == *flag { Some(false) } else { None } };
    let cursor = |v:&'a u64,k:&'static str| -> (r:Option<String>)
        requires v == page, k@ == "/pageInfo/endCursor"@,
        ensures r.is_some() && r.unwrap()@ == "c1"@, { Some("c1".to_string()) };
    let p = policy::project_check_page(page,nodes,field,count,more,cursor);
    proof {
        assert(p.cursor.is_some() && p.cursor.unwrap()@ == "c1"@);
        assert(p.opening() == if !valid_flag { Err::<Option<u64>,_>("missing check page information") }
            else if !valid_count { Err::<Option<u64>,_>("incomplete check page") }
            else { Ok::<_,&str>(None) });
        if !valid_count {
            assert(p.continuation(1) == Err::<Vec<u64>,_>("check page count changed"));
        } else {
            assert(p.continuation(1) matches Ok(rows) && rows@ == seq![37u64]);
        }
    }
}

#[cfg(verus_keep_ghost)]
fn projected_actions_use_the_page_origin_and_a_typed_attempt<'a>(
    node:&'a u64, suite:&'a u64, app:&'a u64, run:&'a u64, flow:&'a u64,
    app_id:Option<u64>, attempt:Option<u64>, conclusion:Option<bool>,
)
    requires *node == 37, *suite == 200, *app == 9, *run == 500, *flow == 7,
{
    use policy::{MemberPage, Origin};
    proof {
        reveal_strlit("checkSuite"); reveal_strlit("workflow");
        reveal_strlit("databaseId"); reveal_strlit("runAttempt");
        reveal_strlit("/event"); reveal_strlit("/status"); reveal_strlit("/commit/oid");
        reveal_strlit("QUEUED"); reveal_strlit("COMPLETED"); reveal_strlit("MISSING");
        reveal_strlit("EXPECTED"); reveal_strlit("pull_request");
    }
    let child = |v:&'a u64,k:&'static str| -> (r:&'a u64)
        ensures r == if *v == 37 && k@ == "checkSuite"@ { suite }
            else if *v == 500 && k@ == "workflow"@ { flow } else { node },
    {
        if *v == 37 && policy::same_text(k,"checkSuite") { suite }
        else if *v == 500 && policy::same_text(k,"workflow") { flow } else { node }
    };
    let text = |v:&'a u64,k:&'static str| -> (r:Option<&'a str>)
        ensures r == if *v == 500 && k@ == "/event"@ { Some("pull_request") }
            else if *v == 37 && k@ == "/status"@ { Some("QUEUED") }
            else if *v == 200 && k@ == "/commit/oid"@ { Some("head") } else { None },
    {
        if *v == 500 && policy::same_text(k,"/event") { Some("pull_request") }
        else if *v == 37 && policy::same_text(k,"/status") { Some("QUEUED") }
        else if *v == 200 && policy::same_text(k,"/commit/oid") { Some("head") } else { None }
    };
    let number = |v:&'a u64,k:&'static str| -> (r:Option<u64>)
        ensures r == if k@ == "databaseId"@ { if *v == 9 { app_id } else { Some(*v) } }
            else if *v == 500 && k@ == "runAttempt"@ { attempt } else { None },
    {
        if policy::same_text(k,"databaseId") { if *v == 9 { app_id } else { Some(*v) } }
        else if *v == 500 && policy::same_text(k,"runAttempt") { attempt } else { None }
    };
    let null = |_:&'a u64| -> (r:bool) ensures !r, { false };
    let field = |v:&'a u64,k:&'static str| -> (r:Option<bool>)
        requires *v == 37, k@ == "conclusion"@,
        ensures r == conclusion, { conclusion };
    let page = |v:&'a u64| -> (p:MemberPage<'a,u64>)
        ensures p.origin == (app,run), p.first == v,
    {
        MemberPage { key:None, origin:(app,run), first:v, more:None, rows:None,
            count:None, null_cursor:false }
    };
    let row = policy::project_context(node,child,text,number,null,field,page);
    proof {
        assert(row.page.first == suite && row.page.origin == (app,run));
        assert(row.run.check == Some(37u64) && row.run.suite == Some(200u64));
        assert(row.run.commit == Some("head") && row.run.conclusion.is_none());
        assert(row.run.state() == if conclusion == Some(true) { Ok::<_,&str>("QUEUED") }
            else { Err::<&str,_>("pending check has a conclusion") });
        let source = row.identity();
        assert(!source.status && source.has_run && source.app == app_id);
        assert(source.workflow == Some(7u64) && source.run == Some(500u64) && source.attempt == attempt);
        assert(source.decision(None,true) ==
            if app_id.is_none() || app_id == Some(0u64) { Err::<Origin,_>("missing required check App") }
            else if app_id != Some(15368u64) || attempt.is_none() || attempt == Some(0u64) {
                Err::<Origin,_>("inconsistent Actions identity")
            } else { Ok::<_,&str>(Origin::PullRequest) });
    }
}

#[cfg(verus_keep_ghost)]
fn projected_status_uses_the_commit_of_that_node<'a>(node:&'a u64, absent:&'a u64)
    requires *node == 1, *absent == 0,
{
    use policy::{MemberPage, Origin};
    proof {
        reveal_strlit("/__typename"); reveal_strlit("/commit/oid");
        reveal_strlit("/state"); reveal_strlit("/context"); reveal_strlit("SUCCESS");
    }
    let child = |_:&'a u64,_:&'static str| -> (r:&'a u64) ensures r == absent, { absent };
    let text = |v:&'a u64,k:&'static str| -> (r:Option<&'a str>)
        ensures r == if *v != 1 { None } else if k@ == "/__typename"@ { Some("StatusContext") }
            else if k@ == "/commit/oid"@ { Some("current") }
            else if k@ == "/state"@ { Some("SUCCESS") }
            else if k@ == "/context"@ { Some("gate") } else { None },
    {
        if *v != 1 { None } else if policy::same_text(k,"/__typename") { Some("StatusContext") }
        else if policy::same_text(k,"/commit/oid") { Some("current") }
        else if policy::same_text(k,"/state") { Some("SUCCESS") }
        else if policy::same_text(k,"/context") { Some("gate") } else { None }
    };
    let number = |_:&'a u64,_:&'static str| -> (r:Option<u64>) ensures r.is_none(), { None };
    let null = |v:&'a u64| -> (r:bool) ensures r == (*v == 0), { *v == 0 };
    let page = |v:&'a u64| -> (p:MemberPage<'a,u64>)
        ensures p.origin == (v,v),
    {
        MemberPage { key:None, origin:(v,v), first:v, more:None, rows:None,
            count:None, null_cursor:false }
    };
    let row = policy::project_context(node,child,text,number,null,|_,_| None,page);
    assert(row.kind == Some("StatusContext") && row.run.commit.is_none());
    assert(row.status.checked("current") == Ok::<_,&str>(("gate","SUCCESS",false)));
    assert(row.legacy && !row.has_run && row.identity().decision(None,false) == Ok::<_,&str>(Origin::Commit));
}

#[cfg(verus_keep_ghost)]
fn a_status_error_stops_the_page_before_the_next_run(stale:bool) {
    use policy::{AppBindings, ContextInput, ContextState, MemberPage, RunInput, StatusInput};
    let apps = AppBindings::new();
    proof {
        reveal(vstd::std_specs::hash::hash_map_deep_view_impl);
        assert(apps.deep_view() =~= Map::empty());
        reveal_strlit("head"); reveal_strlit("other"); reveal_strlit("gate"); reveal_strlit("broken");
        reveal_strlit("SUCCESS"); reveal_strlit("FAILURE"); reveal_strlit("ERROR"); reveal_strlit("PENDING");
        reveal_strlit("EXPECTED"); reveal_strlit("CheckRun"); reveal_strlit("StatusContext");
    }
    let mut names = Vec::new();
    names.push("gate".to_string());
    let mut nodes = Vec::new();
    nodes.push(11u64); nodes.push(12u64); nodes.push(13u64);
    let project = |n:&u64| -> (c:ContextInput<u64>)
        ensures c.kind == if *n == 13 { Some("CheckRun") } else { Some("StatusContext") },
            c.status.commit == if *n == 12 && stale { Some("other") } else { Some("head") },
            c.status.state == if *n == 11 { Some("SUCCESS") } else { Some("broken") },
            c.status.context == if *n == 11 { Some("gate") } else { None },
            c.legacy, !c.has_run, c.app.is_none(),
        { ContextInput {
            kind:if *n == 13 { Some("CheckRun") } else { Some("StatusContext") },
            status:StatusInput { commit:if *n == 12 && stale { Some("other") } else { Some("head") },
                state:if *n == 11 { Some("SUCCESS") } else { Some("broken") },
                context:if *n == 11 { Some("gate") } else { None } },
            run:RunInput { check:Some(*n), name:Some("gate"), status:Some("QUEUED"), conclusion:None,
                explicit_null:true, commit:Some("head"), suite:Some(200) },
            page:MemberPage { key:Some("suite"), origin:(&9u64,&11u64), first:&21u64, more:Some(true),
                rows:None, count:None, null_cursor:false },
            app:None, legacy:true, has_run:false, event:None, workflow:None, run_id:None, attempt:None,
        } };
    let read = |_:u8,_:u64,_:&str,_:(&u64,&u64),_:&u64| -> (r:(u8,Result<Vec<u64>,String>))
        ensures r.0 == 99, { (99,Err("unexpected read".to_string())) };
    let equal = |a:&u64,b:&u64| -> (v:bool) ensures v == (*a == *b), { *a == *b };
    let id = |v:&u64| -> (r:Option<u64>) ensures r == Some(*v), { Some(*v) };
    let start = policy::start_contexts(5u8);
    let out = policy::collect_contexts(nodes.as_slice(),"head",true,"OPEN",names.as_slice(),&apps,true,start,project,read,equal,id);
    proof {
        let (states,last) = choose|states:Seq<ContextState<u64,u8>>,last:ContextState<u64,u8>|
            #[trigger] policy::context_scan(nodes@,"head",true,"OPEN",names@,&apps,true,start,project,read,id,
                states,last,out);
        assert(states.len() > 1);
        assert(policy::projected_step(&nodes@[0],"head",true,"OPEN",names@,&apps,true,
            &states[0],&states[1],project,read,id,Ok(())));
        let first = choose|c:ContextInput<u64>| #[trigger] project.ensures((&nodes@[0],),c)
            && c.step("head",true,"OPEN",names@,&apps,true,&states[0],&states[1],read,id,Ok(()));
        assert(first.status.checked("head") == Ok::<_,&str>(("gate","SUCCESS",false)));
        assert(first.legacy && !first.has_run && first.app.is_none());
        let row = choose|row:policy::CheckDelivery| #[trigger] first.dispatched("head",true,"OPEN",
            &states[0],&states[1],read,id,row) && policy::delivered(states[0].rows@,states[0].workflows@,
                states[1].rows@,states[1].workflows@,names@,&apps,true,first.identity(),row,Ok(()));
        assert(row == Ok::<_,String>(Some(("gate","SUCCESS",false))));
        assert(states[0].rows@.len() == 0);
        assert(policy::effective_app(apps.deep_view(),"gate"@).is_none());
        assert(first.identity().decision(None,true) == Ok::<_,&str>(policy::Origin::Commit));
        assert forall|slot:Option<usize>| #[trigger] policy::slot_result(names@,"gate",false,slot)
            implies slot == Some(0usize) by { assert(names@[0]@ == "gate"@); }
        assert(states[1].rows@.len() == 1 && states[1].rows@[0].state@ == "SUCCESS"@);
        if states.len() > 2 {
            assert(policy::projected_step(&nodes@[1],"head",true,"OPEN",names@,&apps,true,
                &states[1],&states[2],project,read,id,Ok(())));
            assert(false);
        }
        assert(states.len() == 2 && last.source == 5 && last.rows@ == states[1].rows@);
    }
    assert(out matches Err(e) && e@ == if stale { "status commit mismatch"@ } else { "unknown commit status"@ });
}

#[cfg(verus_keep_ghost)]
fn a_current_single_page_run_binds_the_same_check_and_workflow_without_a_read() {
    use policy::{AppBindings, ContextInput, MemberPage, RunInput, StatusInput};
    let apps = AppBindings::new();
    let names = ["gate".to_string()];
    let equal = |a:&u64,b:&u64| -> (v:bool) ensures v == (*a == *b), { *a == *b };
    let id = |v:&u64| -> (r:Option<u64>) ensures r == Some(*v), { Some(*v) };
    let read = |_:u8,_:u64,_:&str,_:(&u64,&u64),_:&u64| -> (r:(u8,Result<Vec<u64>,String>))
        ensures r.0 == 99, { (99,Err("unexpected read".to_string())) };
    let rows = [37u64];
    let input = ContextInput {
        kind:Some("CheckRun"),
        status:StatusInput { commit:None, state:None, context:None },
        run:RunInput { check:Some(37), name:Some("gate"), status:Some("COMPLETED"), conclusion:Some("SUCCESS"),
            explicit_null:false, commit:Some("head"), suite:Some(200) },
        page:MemberPage { key:Some("suite"), origin:(&9u64,&11u64), first:&21u64, more:Some(false),
            rows:Some(&rows), count:Some(Some(1)), null_cursor:true },
        app:Some(15368), legacy:false, has_run:true, event:Some("pull_request"),
        workflow:Some(7), run_id:Some(500), attempt:Some(2),
    };
    proof {
        reveal(vstd::std_specs::hash::hash_map_deep_view_impl);
        assert(apps.deep_view() =~= Map::empty());
        reveal_strlit("gate"); reveal_strlit("pull_request");
        reveal_with_fuel(policy::member_scan, 3);
        let members = rows@;
        assert forall|r:Result<Vec<u64>,String>| #[trigger] policy::members_from(members,id,r) implies
            r matches Ok(ids) && ids@ == seq![37u64] by {
            match r {
                Err(e) => {
                    let reason = choose|reason:&'static str|
                        #[trigger] policy::member_scan(members,id,Set::empty(),Err(reason)) && e@ == reason@;
                    assert(false);
                },
                Ok(ids) => {
                    assert(ids@.to_set() == Set::<u64>::empty().insert(37u64));
                    assert(ids@.to_set().contains(ids@[0]));
                    assert(ids@ =~= seq![37u64]);
                },
            }
        }
    }
    let start = policy::start_contexts(5u8);
    let (next,out) = policy::context_step(input,"head",true,"OPEN",&names,&apps,true,start,read,equal,id);
    assert(next.source == 5 && next.cache@.is_empty());
    assert(next.owners@[37u64] == 200 && next.suites@[200u64].1@ == seq![37u64]);
    proof {
        let row = choose|row:policy::CheckDelivery| #[trigger] input.dispatched("head",true,"OPEN",
            &start,&next,read,id,row) && policy::delivered(start.rows@,start.workflows@,next.rows@,
                next.workflows@,names@,&apps,true,input.identity(),row,out);
        assert(input.run.header(start.owners@,"head") == Ok::<_,&str>((37u64,"gate","SUCCESS",200u64)));
        assert(input.page.key_result(200,&start.suites,&start.cache) == Ok::<_,&str>(None));
        assert(input.page.rows.unwrap()@ == rows@);
        assert(rows@[0] == 37);
        assert(policy::latest_result(rows@,37,true,"OPEN",Some(1u64),true) == Ok::<_,&str>(policy::LatestCheck::Current));
        let loaded = choose|r:(u8,Result<Vec<u64>,String>)| #[trigger] input.page.loaded(200,
            &start.suites,&start.cache,&next.cache,start.source,read,id,r)
            && r.1.is_ok() && input.page.recorded(&start.owners,&start.suites,&next.owners,&next.suites,
                (37u64,"gate","SUCCESS",200u64),true,"OPEN",r.1.unwrap(),row);
        assert(policy::members_from(rows@,id,loaded.1));
        assert(loaded.1.unwrap()@ == rows@);
        assert(loaded.1.unwrap()@[0] == 37);
        assert(row == Ok::<_,String>(Some(("gate","SUCCESS",false))));
        assert(input.identity().decision(None,true) == Ok::<_,&str>(policy::Origin::PullRequest));
        assert forall|slot:Option<usize>| #[trigger] policy::slot_result(names@,"gate",false,slot)
            implies slot == Some(0usize) by { assert(names@[0]@ == "gate"@); }
    }
    assert(out.is_ok() && next.rows@.len() == 1 && next.workflows@ == set![7u64]);
    assert(next.rows@[0].slot == 0 && next.rows@[0].check == Some(37u64)
        && next.rows@[0].suite == Some(200u64) && next.rows@[0].run == Some(500u64)
        && next.rows@[0].attempt == Some(2u64) && next.rows@[0].state@ == "SUCCESS"@);
}

#[cfg(verus_keep_ghost)]
fn suite_identity_survives_changes_in_pagination() {
    proof { reveal_strlit("A"); reveal_strlit("B"); }
    let first = policy::suite_page_key(None, Some("A"), Some(true), None);
    assert(first == Ok(Some("A")));
    let bound = Some(Some("A"));
    let complete = policy::suite_page_key(bound, Some("A"), Some(false), Some(false));
    assert(complete == Ok(None));
    let conflict = policy::suite_page_key(bound, Some("B"), Some(false), Some(false));
    assert(conflict == Err("check suite identity mismatch"));
    let reverse = policy::suite_page_key(bound, Some("B"), Some(true), None);
    assert(reverse == Err("check suite identity mismatch"));
    let changed = policy::suite_page_key(bound, Some("A"), Some(true), Some(false));
    assert(changed == Err("inconsistent first check suite page"));
    let reused = policy::suite_page_key(bound, Some("A"), Some(true), Some(true));
    assert(reused == Ok(Some("A")));
    let missing = policy::suite_page_key(None, None, Some(true), None);
    assert(missing == Err("invalid remote field /id"));
    let lost = policy::suite_page_key(bound, None, Some(false), None);
    assert(lost.is_err());
    let unseen = policy::suite_page_key(Some(None), Some("A"), Some(true), None);
    assert(unseen.is_err());
    let unnamed = policy::suite_page_key(Some(None), None, Some(false), None);
    assert(unnamed == Ok(None));
}

#[cfg_attr(not(verus_keep_ghost), test)]
fn snapshot_binding_and_check_pages_require_complete_facts() {
    expect_snapshot_true(policy::repository_envelope(true, false));
    expect_snapshot_true(!policy::repository_envelope(true, true));
    expect_snapshot_true(!policy::graphql_errors(false, Some(0)));
    expect_snapshot_true(policy::graphql_errors(false, None));
    expect_snapshot_true(!policy::observed_head_is_stale(policy::status_base("dev", None), "dev"));
    expect_snapshot_true(!policy::observed_head_is_stale(policy::status_base("dev", Some("topic")), "topic"));
    expect_snapshot_true(policy::matches_pr_number(Some(42), 42));
    expect_snapshot_true(!policy::matches_pr_number(Some(43), 42));
    expect_snapshot_true(!policy::matches_pr_number(None, 42));
    expect_snapshot_true(policy::head_repository_name(&[97u8, 47, 98]));
    expect_snapshot_true(!policy::head_repository_name(&[97u8, 47]));
    expect_snapshot_true(!policy::head_repository_name(&[47u8, 98]));
    expect_snapshot_true(!policy::head_repository_name(&[97u8, 47, 98, 47, 99]));
    expect_snapshot_true(policy::complete_check_page(Some(false)));
    expect_snapshot_true(!policy::complete_check_page(Some(true)));
    expect_snapshot_true(!policy::complete_check_page(None));
    expect_snapshot_true(policy::page_count_agrees(100, 210, true));
    expect_snapshot_true(!policy::page_count_agrees(0, 210, true));
    expect_snapshot_true(!policy::page_count_agrees(210, 210, true));
    expect_snapshot_true(!policy::page_count_agrees(209, 210, false));
    expect_snapshot_true(policy::page_count_agrees(210, 210, false));
    expect_snapshot_true(policy::canonical_set_equal(&[1, 2], &[1, 2]));
    expect_snapshot_true(!policy::canonical_set_equal(&[1, 2], &[1, 3]));
    expect_snapshot_true(policy::contains_check_id(&[1, 2], 2));
    expect_snapshot_true(!policy::contains_check_id(&[1, 2], 3));
    expect_snapshot_true(policy::latest_members_belong(200, &[Some(200), Some(200)]));
    expect_snapshot_true(!policy::latest_members_belong(200, &[Some(200), None]));
    expect_snapshot_true(!policy::latest_members_belong(200, &[Some(200), Some(201)]));
}

#[cfg_attr(not(verus_keep_ghost), test)]
fn check_adapter_rejects_incomplete_or_ambiguous_facts() {
    proof {
        reveal_strlit("CheckRun"); reveal_strlit("StatusContext");
        reveal_strlit("COMPLETED"); reveal_strlit("QUEUED"); reveal_strlit("EXPECTED");
        reveal_strlit(""); reveal_strlit("check");
        reveal_strlit("MISSING"); reveal_strlit("SUCCESS");
        assert("CheckRun"@[0] == 'C'); assert("StatusContext"@[0] == 'S');
        assert("COMPLETED"@[0] == 'C'); assert("QUEUED"@[0] == 'Q');
        assert("EXPECTED"@[0] == 'E');
        assert("MISSING"@[0] == 'M');
        assert("SUCCESS"@[0] == 'S');
        assert(policy::check_class_spec("QUEUED"@) == policy::CheckClass::Pending);
    }
    expect_snapshot_true(matches!(policy::check_context("CheckRun"), policy::CheckContext::Run));
    expect_snapshot_true(matches!(policy::check_context("StatusContext"), policy::CheckContext::Status));
    expect_snapshot_true(matches!(policy::check_context("QUEUED"), policy::CheckContext::Unknown));
    expect_snapshot_true(policy::new_check_id(None));
    expect_snapshot_true(!policy::new_check_id(Some(9)));
    expect_snapshot_true(!policy::nonempty_latest_ids(&[]));
    expect_snapshot_true(policy::nonempty_latest_ids(&[9]));
    expect_snapshot_true(!policy::nonempty_check_name(""));
    expect_snapshot_true(policy::nonempty_check_name("check"));
    expect_snapshot_true(matches!(policy::check_run_state("COMPLETED", false), policy::CheckRunState::Completed));
    expect_snapshot_true(matches!(policy::check_run_state("QUEUED", true), policy::CheckRunState::Pending));
    expect_snapshot_true(matches!(policy::check_run_state("QUEUED", false), policy::CheckRunState::PendingWithConclusion));
    expect_snapshot_true(matches!(policy::check_run_state("EXPECTED", false), policy::CheckRunState::Unknown));
}

#[cfg_attr(not(verus_keep_ghost), test)]
fn readback_needs_a_full_interval_and_time_for_the_next_query() {
    use policy::{valid_watch_interval, watch_delay};
    expect_snapshot_true(!valid_watch_interval(59));
    expect_snapshot_true(valid_watch_interval(60));
    expect_snapshot_true(valid_watch_interval(3600));
    expect_snapshot_true(!valid_watch_interval(3601));

    let expired = watch_delay(60, Some(0));
    expect_snapshot_true(expired.0 == 0 && !expired.1);
    let partial = watch_delay(90, Some(60_000_000_000));
    expect_snapshot_true(partial.0 == 60_000_000_000 && !partial.1);
    let exact = watch_delay(60, Some(60_000_000_000));
    expect_snapshot_true(exact.0 == 60_000_000_000 && !exact.1);
    let enough = watch_delay(60, Some(60_000_000_001));
    expect_snapshot_true(enough.0 == 60_000_000_000 && enough.1);
    let unlimited = watch_delay(3600, None);
    expect_snapshot_true(unlimited.0 == 3_600_000_000_000 && unlimited.1);
}

#[cfg(verus_keep_ghost)]
fn required_sources_are_scoped_to_the_name_and_remember_every_suite() {
    use policy::{start_required, record_required};
    let (mut checks, mut first, mut seen) = start_required();
    let a = record_required(&mut checks, &mut first, &mut seen, 0, "SUCCESS", Some(7), Some(200), false);
    let b = record_required(&mut checks, &mut first, &mut seen, 0, "SUCCESS", Some(7), Some(201), false);
    let other = record_required(&mut checks, &mut first, &mut seen, 1, "SUCCESS", Some(7), Some(200), false);
    assert(a.is_ok() && b.is_ok() && other.is_ok());
    let duplicate = record_required(&mut checks, &mut first, &mut seen, 0, "SUCCESS", Some(7), Some(200), false);
    assert(duplicate == Err::<(), &str>("empty or ambiguous check name"));
    assert(seen@.contains((0usize, 200u64)) && seen@.contains((0usize, 201u64)));
    assert(seen@.contains((1usize, 200u64)) && !seen@.contains((1usize, 201u64)));
    assert(first@[0usize] == Some(7u64) && checks.observed@[1usize]@ == "SUCCESS"@);
}

#[cfg(verus_keep_ghost)]
fn incompatible_success_preserves_the_original_failure_and_source() {
    use policy::{start_required, record_required};
    let (mut checks, mut first, mut seen) = start_required();
    let failed = record_required(&mut checks, &mut first, &mut seen, 1, "FAILURE", Some(7), Some(200), false);
    let later = record_required(&mut checks, &mut first, &mut seen, 1, "SUCCESS", Some(7), Some(201), false);
    assert(failed.is_ok() && later == Err::<(), &str>("empty or ambiguous check name"));
    assert(!seen@.contains((1usize, 201u64)));
    assert(checks.observed@[1usize]@ == "FAILURE"@);
    let success = record_required(&mut checks, &mut first, &mut seen, 0, "SUCCESS", Some(8), Some(300), false);
    let wrong = record_required(&mut checks, &mut first, &mut seen, 0, "SUCCESS", Some(7), Some(301), false);
    assert(success.is_ok() && wrong.is_err());
    assert(first@[0usize] == Some(8u64) && !seen@.contains((0usize, 301u64)));
}

#[cfg(verus_keep_ghost)]
fn an_empty_suite_records_only_a_gap_and_a_status_has_no_workflow() {
    use policy::{start_required, record_required};
    let (mut checks, mut first, mut seen) = start_required();
    checks.unresolved.insert(1);
    let gap = record_required(&mut checks, &mut first, &mut seen, 0, "SUCCESS", Some(7), Some(200), true);
    assert(gap.is_ok() && checks.empty@.contains(0usize));
    assert(checks.observed@.is_empty() && first@.is_empty() && seen@.is_empty());
    let status = record_required(&mut checks, &mut first, &mut seen, 0, "SUCCESS", None, None, false);
    let again = record_required(&mut checks, &mut first, &mut seen, 0, "SUCCESS", None, None, false);
    assert(status.is_ok() && again.is_err());
    assert(first@.contains_key(0usize) && first@[0usize] == None::<u64> && seen@.is_empty());
    assert(checks.unresolved@.contains(1usize) && checks.raw(0, false)@ == "MISSING"@);
}

#[cfg(verus_keep_ghost)]
fn missing_workflow_precedes_rollup_and_holds_an_unshared_snapshot() {
    use std::collections::BTreeMap;
    let mut names = Vec::new();
    names.push("audit".to_string());
    let mut jobs = BTreeMap::new();
    jobs.insert((0usize,7u64), true);
    jobs.insert((0usize,8u64), false);
    let (mut checks, _, _) = policy::start_required();
    checks.observed.insert(0, "SUCCESS");
    let (events, _) = policy::start_actions();
    let mut rows = Vec::new();
    let mut empty = true;
    let mut outcome = "passed";
    let mut hold = false;
    let decision = policy::finish_required(&names, &jobs, &mut checks, false, "OPEN", "MERGEABLE",
        &mut rows, |_:&String, raw:&str| -> (s:String) ensures s@ == raw@ { raw.to_string() },
        &mut empty, &mut outcome, &mut hold, false, true, events, None::<BTreeMap<u64,u64>>);
    assert(jobs@.contains_key((0usize,8u64)) && !jobs@[(0usize,8u64)]);
    assert(exists|w:u64| jobs@.contains_key((0usize,w)) && !jobs@[(0usize,w)]);
    assert(checks.unresolved@.contains(0usize));
    assert(checks.raw(0, false)@ == "MISSING"@);
    assert(checks.class(0, false) == policy::CheckClass::Pending);
    assert(exists|j:int| 0 <= j < 1 && #[trigger] checks.class(j as usize, false) == policy::CheckClass::Pending) by {
        let j:int = 0;
        assert(checks.class(j as usize, false) == policy::CheckClass::Pending);
    }
    assert(checks.has(1, false, policy::CheckClass::Pending));
    assert(!empty && hold && outcome@ == "pending"@);
    assert(rows@.len() == 1 && rows@[0]@ == "MISSING"@);
    assert(decision matches Ok(s) && !s.select && s.listing.is_none());
}

#[cfg(verus_keep_ghost)]
fn first_unknown_keeps_the_old_outcome_and_deferral() {
    use std::collections::BTreeMap;
    let mut names = Vec::new();
    names.push("first".to_string());
    names.push("second".to_string());
    let (mut checks, _, _) = policy::start_required();
    checks.observed.insert(0, "BAD");
    checks.observed.insert(1, "LATER");
    let (events, _) = policy::start_actions();
    let mut rows = Vec::new();
    let mut empty = true;
    let mut outcome = "initial";
    let mut hold = true;
    let decision = policy::finish_required(&names, &BTreeMap::new(), &mut checks, false,
        "OPEN", "MERGEABLE", &mut rows,
        |_:&String, raw:&str| -> (s:String) ensures s@ == raw@ { raw.to_string() },
        &mut empty, &mut outcome, &mut hold, true, true, events, None::<BTreeMap<u64,u64>>);
    assert(checks.raw(0, false)@ == "BAD"@);
    assert(policy::check_class_spec("BAD"@) == policy::CheckClass::Unknown);
    proof {
        if rows@.len() > 0 { assert(rows@[0]@ == "BAD"@); assert(false); }
    }
    assert(rows@.len() == 0);
    assert(decision matches Err(e) && e@ == "BAD"@);
    assert(!empty && outcome@ == "initial"@ && hold);
}

#[cfg(verus_keep_ghost)]
fn optional_members_precede_revision_and_no_workflow_skips_the_listing() {
    use std::collections::{BTreeMap,BTreeSet};
    let mut suites = BTreeMap::new();
    let mut owners = BTreeMap::new();
    let mut first = Vec::new();
    first.push(100u64);
    suites.insert(200u64, ((),first));
    owners.insert(100u64,200u64);
    let mut last = Vec::new();
    last.push(101u64);
    last.push(102u64);
    suites.insert(201u64, ((),last));
    owners.insert(101u64,201u64);
    let mut keys = BTreeSet::new();
    let head = "live".to_string();
    let rev = policy::RunRevision { pr_head:&head, live:&head, shared:true, merge:None };
    let read = |_:u8| -> (r:(u8,Result<BTreeMap<u64,u64>,String>))
        ensures r.0 == 1, r.1.is_err(), { (1, Err("read".to_string())) };
    let scan = |_:bool,_:&BTreeSet<u64>, _:&BTreeMap<u64,u64>| -> (r:Result<policy::Events,String>)
        ensures r.is_err(), { Err("scan".to_string()) };
    let (n, missing) = policy::initial_runs(&suites,&owners,&keys,&rev,0u8,read,scan);
    assert(suites@.contains_key(201u64) && suites@[201u64].1@[1] == 102u64);
    assert(!policy::members_match(201, suites@[201u64].1@, owners@));
    assert(n == 0 && (missing matches Err(e) && e@ == "latest check missing from complete rollup"@));
    owners.insert(102,200);
    let (n, wrong) = policy::initial_runs(&suites,&owners,&keys,&rev,0u8,read,scan);
    assert(!policy::members_match(201, suites@[201u64].1@, owners@));
    assert(n == 0 && (wrong matches Err(e) && e@ == "latest check missing from complete rollup"@));
    owners.insert(102,201);
    assert(policy::suites_complete(suites@,owners@));
    let (n, empty) = policy::initial_runs(&suites,&owners,&keys,&rev,0u8,read,scan);
    assert(n == 0 && (empty matches Ok((ev,None)) && ev.runs@.is_empty() && ev.latest@.is_empty()));
    keys.insert(7);
    let (n, stale) = policy::initial_runs(&suites,&owners,&keys,&rev,0u8,read,scan);
    assert(n == 0 && (stale matches Err(e) && e@ == "missing current merge revision"@));
    let (events, _) = policy::start_actions();
    let late = policy::Selection { select:true, events, listing:None };
    let choose = || -> (r:Result<u64,String>) ensures r == Ok(857u64), { Ok(857) };
    let (n, failed) = policy::resolve_pin(late,None,choose,&rev,0u8,read,|w:&u64| Some(*w),scan);
    assert(n == 0 && (failed matches Err(e) && e@ == "missing current merge revision"@));
}

#[cfg(verus_keep_ghost)]
fn an_earlier_context_or_inventory_error_cannot_become_a_wake_up_error() {
    use policy::{ContextState, Delivery, Events, evaluate_required, start_contexts};
    use std::collections::{BTreeMap,BTreeSet};
    let head = "current".to_string();
    let rev = policy::RunRevision { pr_head:&head, live:&head, shared:false, merge:None };
    let read = |s:u8| -> (r:(u8,Result<BTreeMap<u64,u64>,String>))
        ensures r.1 matches Err(e) && e@ == if s == 1 { "inventory"@ } else { "wrong source"@ },
    { (2, Err(if s == 1 { "inventory" } else { "wrong source" }.to_string())) };
    let scan = |_:bool,_:&BTreeSet<u64>,_:&BTreeMap<u64,u64>| -> (r:Result<Events,String>)
        ensures r.is_err(), { Err("scan".to_string()) };
    let jobs = |_:u8,_:u64,_:u64| -> (r:(u8,Result<BTreeMap<u64,u64>,String>))
        ensures r.1.is_err(), { (3,Err("jobs".to_string())) };
    let id = |_:&u64| -> (r:(Option<u64>,Option<u64>,bool)) { (None,None,false) };
    let finish = |d:Delivery<u8,u64>,_:Events,m:Option<BTreeMap<u64,u64>>,_:&policy::RunRevision|
        -> (r:Result<Option<(u64,u64)>,String>)
        ensures r matches Err(e) && e@ == if d.source == 1 && m.is_none() { "late"@ } else { "other"@ },
    {
        Err(if d.source == 1 && m.is_none() { "late" } else { "other" }.to_string())
    };

    let bad:Result<ContextState<u64,u8>,String> = Err("context".to_string());
    let first = evaluate_required(bad,&rev,read,scan,jobs,id,rerun_fields,finish);
    assert(first matches Err(e) && e@ == "context"@);

    let mut incomplete = start_contexts::<u64,u8>(1);
    let mut members = Vec::new();
    members.push(100u64);
    incomplete.suites.insert(200,(None,members));
    incomplete.workflows.insert(7);
    assert(incomplete.suites@.contains_key(200u64) && incomplete.suites@[200u64].1@[0] == 100u64);
    assert(!policy::members_match(200,incomplete.suites@[200u64].1@,incomplete.owners@));
    let gap = evaluate_required(Ok(incomplete),&rev,read,scan,jobs,id,rerun_fields,finish);
    assert(gap matches Err(e) && e@ == "latest check missing from complete rollup"@);

    let mut ready = start_contexts::<u64,u8>(1);
    ready.workflows.insert(7);
    let failed = evaluate_required(Ok(ready),&rev,read,scan,jobs,id,rerun_fields,finish);
    assert(failed matches Err(e) && e@ == "inventory"@);
    let empty = start_contexts::<u64,u8>(1);
    let late = evaluate_required(Ok(empty),&rev,read,scan,jobs,id,rerun_fields,finish);
    assert(late matches Err(e) && e@ == "late"@);
}

#[cfg(verus_keep_ghost)]
fn the_listing_reader_reaches_the_job_and_the_same_report(fail:bool) {
    use policy::{Delivery, Events, Origin, RequiredRow};
    use std::collections::{BTreeMap,BTreeSet};
    use vstd::std_specs::btree::{btree_map_inv,btree_set_inv};
    let mut c = policy::start_contexts::<u64,u8>(1);
    c.workflows.insert(7);
    c.rows.push(RequiredRow { slot:0, name:"build", state:"SUCCESS", empty:false,
        origin:Origin::PullRequest, run:Some(500), workflow:Some(7), suite:Some(200),
        attempt:Some(2), check:Some(100) });
    let head = "same".to_string();
    let rev = policy::RunRevision { pr_head:&head, live:&head, shared:false, merge:None };
    let read = |s:u8| -> (r:(u8,Result<BTreeMap<u64,u64>,String>))
        ensures r.0 == if s == 1 { 2u8 } else { 0u8 },
            r.1 matches Ok(m) && btree_map_inv(&m) && m@.contains_key(857u64) && m@[857u64] == 8,
    {
        let mut m = BTreeMap::new();
        m.insert(500,7);
        m.insert(857,8);
        (if s == 1 { 2 } else { 0 }, Ok(m))
    };
    let scan = |_:bool,keys:&BTreeSet<u64>,_:&BTreeMap<u64,u64>| -> (r:Result<Events,String>)
        requires btree_set_inv(keys),
        ensures if keys@.contains(7u64) {
            r matches Ok(ev) && ev.valid() && ev.runs@.contains_key(500u64)
                && ev.runs@[500u64].suite == 200 && ev.runs@[500u64].attempt == 2
                && ev.runs@[500u64].workflow == 7 && ev.runs@[500u64].target
                && ev.runs@[500u64].completed && ev.runs@[500u64].sequence == 17
                && ev.latest@.contains_key(7u64) && ev.latest@[7u64] == 17
        } else { r.is_err() },
    {
        if !keys.contains(&7) { return Err("scan".to_string()); }
        let (mut ev, mut seen) = policy::start_actions();
        let number = || -> (n:Result<u64,&'static str>) ensures n == Ok(17u64), { Ok(17) };
        let ids = || -> (p:Result<(u64,u64),&'static str>) ensures p == Ok((200u64,2u64)), { Ok((200,2)) };
        let added = policy::record_action(&mut ev,&mut seen,500,7,true,Ok("passed"),number,ids);
        assert(added.is_ok());
        Ok(ev)
    };
    let jobs = |s:u8,id:u64,a:u64| -> (r:(u8,Result<BTreeMap<u64,u64>,String>))
        ensures r.0 == if s == 2 && id == 500 && a == 2 { 3u8 } else { 0u8 },
            if fail { r.1 matches Err(e) && e@ == "denied"@ }
            else { r.1 matches Ok(m) && btree_map_inv(&m) && m@.is_empty() },
    {
        let next = if s == 2 && id == 500 && a == 2 { 3 } else { 0 };
        (next, if fail { Err("denied".to_string()) } else { Ok(BTreeMap::new()) })
    };
    let identity = |_:&u64| -> (r:(Option<u64>,Option<u64>,bool)) { (None,None,false) };
    let finish = |d:Delivery<u8,u64>, ev:Events, listing:Option<BTreeMap<u64,u64>>,observed:&policy::RunRevision|
        -> (r:Result<Option<(u64,u64)>,String>)
        requires d.valid(), ev.valid(), listing matches Some(m) ==> btree_map_inv(&m),
        ensures if !observed.shared && d.source == 3 && d.checks.unresolved@.contains(0usize)
            && d.jobs@.contains_key((0usize,7u64)) && !d.jobs@[(0usize,7u64)]
            && (listing matches Some(m) && m@.contains_key(857u64) && m@[857u64] == 8) {
            policy::pinned(&ev,500,r)
        } else { r.is_err() },
    {
        if !observed.shared && d.source == 3 && d.checks.unresolved.contains(&0)
            && d.jobs.get(&(0,7)) == Some(&false) {
            if let Some(m) = listing {
                if m.get(&857) == Some(&8) {
                    return match policy::selected_run_pin(&ev,500) {
                        Ok(pin) => Ok(Some(pin)),
                        Err(e) => Err(e.to_string()),
                    };
                }
            }
        }
        Err("wrong report".to_string())
    };
    let result = policy::evaluate_required(Ok(c),&rev,read,scan,jobs,identity,rerun_fields,finish);
    proof {
        let initial = choose|x:(u8,Result<(Events,Option<BTreeMap<u64,u64>>),String>)|
            #[trigger] policy::initial_observation(&c.suites,&c.owners,&c.workflows,&rev,c.source,read,scan,x)
            && policy::required_delivery(c.rows@,&rev,x,jobs,identity,rerun_fields,finish,result);
        assert(c.workflows@.contains(7u64));
        assert(initial.0 == 2 && initial.1.is_ok());
        let (events,listing) = initial.1.unwrap();
        assert(listing matches Some(m) && m@.contains_key(857u64) && m@[857u64] == 8);
        let (start,states,last,delivery) = choose|s:Delivery<u8,u64>, steps:Seq<Delivery<u8,u64>>,
                end:Delivery<u8,u64>, r:Result<Delivery<u8,u64>,String>|
            #[trigger] policy::required_scan(&events,c.rows@,s,jobs,identity,rerun_fields,steps,end,r)
            && s.source == 2 && s.cache@.is_empty() && s.jobs@.is_empty()
            && s.checks.unresolved@.is_empty()
            && match r {
                Err(e) => result == Err::<Option<(u64,u64)>,String>(e),
                Ok(d) => d.valid() && finish.ensures((d,events,listing,&rev),result),
            };
        assert(policy::run_result(&events,500,Some(7),Some(200),Some(2))
            == Ok::<_,&str>(Some((policy::LatestCheck::Current,7u64,2u64))));
        if states.len() > 1 {
            assert(policy::required_step(&events,&c.rows@[0],&states[0],&states[1],
                jobs,identity,rerun_fields,Ok(())));
            assert(!fail);
            assert(states[1].source == 3 && states[1].checks.unresolved@.contains(0usize));
            assert(states[1].jobs@.contains_key((0usize,7u64)) && !states[1].jobs@[(0usize,7u64)]);
        } else {
            assert(delivery.is_err());
            assert(fail);
        }
    }
    if fail {
        assert(result matches Err(e) && e@ == "denied"@);
    } else {
        assert(result == Ok::<_,String>(Some((7u64,2u64))));
    }
}

#[cfg(verus_keep_ghost)]
fn the_first_bad_conclusion_preserves_the_report_prefix_and_precedes_pin_errors() {
    use std::collections::{BTreeMap,BTreeSet};
    // Raw unknown states are rejected earlier on the API path. Inject them at
    // the report boundary to distinguish its diagnostic from a run ID error.
    let mut d = policy::start_delivery::<u8,u64>(3);
    d.checks.observed.insert(0, "SUCCESS");
    d.checks.observed.insert(1, "BAD");
    d.checks.observed.insert(2, "LATER");
    let mut names = Vec::new();
    names.push("green".to_string());
    names.push("first".to_string());
    names.push("second".to_string());
    let mut rows = Vec::new();
    rows.push("old".to_string());
    let mut empty = true;
    let mut outcome = "initial";
    let mut defer = true;
    let (events, _) = policy::start_actions();
    let head = "head".to_string();
    let rev = policy::RunRevision { pr_head:&head, live:&head, shared:true, merge:None };
    let project = |_:&String, raw:&str| -> (s:String) ensures s@ == raw@ { raw.to_string() };
    let choose = || -> (r:Result<u64,String>) ensures r.is_err(), { Err("bad ID".to_string()) };
    let read = |s:u8| -> (r:(u8,Result<BTreeMap<u64,u64>,String>))
        ensures r.1.is_err(), { (s,Err("late".to_string())) };
    let scan = |_:bool,_:&BTreeSet<u64>,_:&BTreeMap<u64,u64>| -> (r:Result<policy::Events,String>)
        ensures r.is_err(), { Err("scan".to_string()) };
    let prior:Option<(u64,u64)> = None;
    let workflow = |w:&u64| -> (key:Option<u64>) ensures key == Some(*w), { Some(*w) };
    let names = names.as_slice();
    let ghost prefix = rows@;
    let result = policy::report_pin(d,events,None,names,false,"OPEN","MERGEABLE",&mut rows,project,
        &mut empty,&mut outcome,&mut defer,true,prior,choose,&rev,read,workflow,scan);
    proof {
        let (checks,report) = choose|c:policy::RequiredChecks, r:Result<policy::Selection<u64>,&str>|
            #[trigger] policy::required_report(names,&d.jobs,&d.checks,&c,false,"OPEN","MERGEABLE",
                prefix,rows@,project,empty,"initial",outcome,true,defer,rev.shared,true,events,None,r)
            && match r {
                Err(raw) => result matches Err(e) && e@ == "unknown check conclusion "@ + raw@,
                Ok(s) => exists|next:u8| #[trigger] policy::pin_resolution(&s,prior,choose,&rev,d.source,
                    read,workflow,scan,(next,result)),
            };
        assert(checks.raw(0,false)@ == "SUCCESS"@);
        assert(checks.raw(1,false)@ == "BAD"@);
        if rows@.len() > 2 {
            assert(rows@[2]@ == "BAD"@);
            assert(false);
        }
        assert(rows@.len() == 2 && report.is_err());
        assert(rows@.take(1)[0] == rows@[0]);
    }
    assert(rows@.len() == 2);
    assert(rows@[0]@ == "old"@ && rows@[1]@ == "SUCCESS"@);
    assert(!empty && outcome@ == "initial"@ && defer);
    assert(result matches Err(e) && e@ == "unknown check conclusion "@ + "BAD"@);
}

#[cfg(verus_keep_ghost)]
fn a_missing_job_uses_the_original_listing_even_on_an_unshared_head(requested:bool, present:bool) {
    use std::collections::{BTreeMap,BTreeSet};
    let mut d = policy::start_delivery::<u8,u64>(3);
    d.jobs.insert((0usize,7u64),false);
    d.jobs.insert((0usize,8u64),true);
    d.checks.observed.insert(0,"SUCCESS");
    let mut names = Vec::new();
    names.push("audit".to_string());
    let mut rows = Vec::new();
    let mut empty = true;
    let mut outcome = "passed";
    let mut defer = false;
    let (mut events, mut seen) = policy::start_actions();
    let mut listing = BTreeMap::new();
    listing.insert(501u64,8u64);
    if present {
        let number = || -> (n:Result<u64,&'static str>) ensures n == Ok(53u64), { Ok(53) };
        let ids = || -> (r:Result<(u64,u64),&'static str>) ensures r == Ok((557u64,2u64)), { Ok((557,2)) };
        let added = policy::record_action(&mut events,&mut seen,857,7,true,Ok("pending"),number,ids);
        assert(added.is_ok());
        listing.insert(857,7);
    }
    let head = "head".to_string();
    let rev = policy::RunRevision { pr_head:&head, live:&head, shared:false, merge:None };
    let project = |name:&String,raw:&str| -> (row:(String,String))
        ensures row.0@ == name@, row.1@ == raw@, { (name.clone(),raw.to_string()) };
    let choose = || -> (r:Result<u64,String>) ensures r == Ok(857u64), { Ok(857) };
    let read = |s:u8| -> (r:(u8,Result<BTreeMap<u64,u64>,String>))
        ensures r.1 matches Err(e) && e@ == "extra read"@, { (s,Err("extra read".to_string())) };
    let scan = |_:bool,_:&BTreeSet<u64>,_:&BTreeMap<u64,u64>| -> (r:Result<policy::Events,String>)
        ensures r.is_err(), { Err("unexpected scan".to_string()) };
    let prior = Some((8u64,1u64));
    let workflow = |w:&u64| -> (key:Option<u64>) ensures key == Some(*w), { Some(*w) };
    let names = names.as_slice();
    let ghost prefix = rows@;
    let result = policy::report_pin(d,events,Some(listing),names,false,"OPEN","MERGEABLE",
        &mut rows,project,&mut empty,&mut outcome,&mut defer,requested,prior,choose,&rev,read,
        workflow,scan);
    proof {
        let (checks,report) = choose|c:policy::RequiredChecks, r:Result<policy::Selection<u64>,&str>|
            #[trigger] policy::required_report(names,&d.jobs,&d.checks,&c,false,"OPEN","MERGEABLE",
                prefix,rows@,project,empty,"passed",outcome,false,defer,rev.shared,requested,events,Some(listing),r)
            && match r {
                Err(raw) => result matches Err(e) && e@ == "unknown check conclusion "@ + raw@,
                Ok(s) => exists|next:u8| #[trigger] policy::pin_resolution(&s,prior,choose,&rev,d.source,
                    read,workflow,scan,(next,result)),
            };
        assert(d.jobs@.contains_key((0usize,7u64)) && !d.jobs@[(0usize,7u64)]);
        assert(exists|w:u64| d.jobs@.contains_key((0usize,w)) && !d.jobs@[(0usize,w)]);
        assert(checks.unresolved@.contains(0usize) && checks.raw(0,false)@ == "MISSING"@);
        assert(report.is_ok());
        assert(exists|j:int| 0 <= j < 1 && #[trigger] checks.class(j as usize,false) == policy::CheckClass::Pending) by {
            let j:int = 0;
            assert(checks.class(j as usize,false) == policy::CheckClass::Pending);
        }
        assert(checks.has(1,false,policy::CheckClass::Pending));
        assert(!checks.has(1,false,policy::CheckClass::Failed));
        assert(report.unwrap().select == requested);
    }
    assert(!empty && outcome@ == "pending"@ && defer);
    assert(rows@.len() == 1 && rows@[0].0@ == "audit"@ && rows@[0].1@ == "MISSING"@);
    if !requested {
        assert(result == Ok::<_,String>(prior));
    } else if present {
        assert(result == Ok::<_,String>(Some((7u64,2u64))));
    } else {
        assert(result matches Err(e) && e@ == "missing selected Actions workflow"@);
    }
}

#[cfg(verus_keep_ghost)]
fn only_a_selected_pending_report_can_use_the_job_readers_next_state(pending:bool,merge:&str)
    requires policy::sha_format(merge.spec_bytes()),
{
    use std::collections::{BTreeMap,BTreeSet};
    let mut d = policy::start_delivery::<u8,u64>(3);
    d.checks.observed.insert(0,if pending { "IN_PROGRESS" } else { "SUCCESS" });
    let mut names = Vec::new();
    names.push("audit".to_string());
    let (events, _) = policy::start_actions();
    let head = "head".to_string();
    let rev = policy::RunRevision { pr_head:&head, live:&head, shared:true,
        merge:Some(merge) };
    let mut rows = Vec::new();
    let mut empty = true;
    let mut outcome = "initial";
    let mut defer = false;
    let choose = || -> (r:Result<u64,String>) ensures r == Ok(857u64), { Ok(857) };
    let read = |s:u8| -> (r:(u8,Result<BTreeMap<u64,u64>,String>))
        ensures r.1 matches Err(e) && e@ == if s == 3 { "denied"@ } else { "wrong source"@ },
        { (4,Err(if s == 3 { "denied" } else { "wrong source" }.to_string())) };
    let scan = |_:bool,_:&BTreeSet<u64>,_:&BTreeMap<u64,u64>| -> (r:Result<policy::Events,String>)
        ensures r.is_err(), { Err("scan".to_string()) };
    let project = |_:&String,raw:&str| -> (s:String) ensures s@ == raw@ { raw.to_string() };
    let prior:Option<(u64,u64)> = None;
    let workflow = |w:&u64| -> (key:Option<u64>) ensures key == Some(*w), { Some(*w) };
    let names = names.as_slice();
    let ghost prefix = rows@;
    let result = policy::report_pin(d,events,None,names,false,"OPEN","MERGEABLE",
        &mut rows,project,
        &mut empty,&mut outcome,&mut defer,true,prior,choose,&rev,read,workflow,scan);
    proof {
        let (checks,report) = choose|c:policy::RequiredChecks, r:Result<policy::Selection<u64>,&str>|
            #[trigger] policy::required_report(names,&d.jobs,&d.checks,&c,false,"OPEN","MERGEABLE",
                prefix,rows@,project,empty,"initial",outcome,false,defer,rev.shared,true,events,None,r)
            && match r {
                Err(raw) => result matches Err(e) && e@ == "unknown check conclusion "@ + raw@,
                Ok(s) => exists|next:u8| #[trigger] policy::pin_resolution(&s,prior,choose,&rev,d.source,
                    read,workflow,scan,(next,result)),
            };
        assert(checks.raw(0,false)@ == if pending { "IN_PROGRESS"@ } else { "SUCCESS"@ });
        assert(report.is_ok());
        assert(!checks.has(1,false,policy::CheckClass::Failed));
        if pending {
            assert(exists|j:int| 0 <= j < 1 && #[trigger] checks.class(j as usize,false) == policy::CheckClass::Pending) by {
                let j:int = 0;
                assert(checks.class(j as usize,false) == policy::CheckClass::Pending);
            }
        }
        assert(checks.has(1,false,policy::CheckClass::Pending) == pending);
        assert(report.unwrap().select == pending);
        assert(rev.current());
    }
    assert(!empty && rows@.len() == 1 && defer == pending);
    if pending {
        assert(outcome@ == "pending"@ && rows@[0]@ == "IN_PROGRESS"@);
        assert(result matches Err(e) && e@ == "denied"@);
    } else {
        assert(outcome@ == "passed"@ && rows@[0]@ == "SUCCESS"@);
        assert(result == Ok::<_,String>(None));
    }
}

#[cfg(verus_keep_ghost)]
fn required_and_selected_scans_observe_one_sharing_decision(shared:bool, cached:bool, merge:&str)
    requires policy::sha_format(merge.spec_bytes()),
{
    use std::collections::{BTreeMap,BTreeSet};
    use vstd::std_specs::btree::btree_map_inv;
    let rev = policy::RunRevision { pr_head:"head", live:"head", shared, merge:Some(merge) };
    let read = |_:u8| -> (r:(u8,Result<BTreeMap<u64,u64>,String>))
        ensures r.0 == 1, r.1 matches Ok(m) && btree_map_inv(&m) && m@.contains_key(857u64) && m@[857u64] == 8,
    {
        let mut rows = BTreeMap::new();
        rows.insert(857,8);
        (1,Ok(rows))
    };
    let scan = |flag:bool,_:&BTreeSet<u64>,_:&BTreeMap<u64,u64>| -> (r:Result<policy::Events,String>)
        ensures r matches Err(e) && e@ == if flag { "shared"@ } else { "unique"@ },
        { Err(if flag { "shared" } else { "unique" }.to_string()) };
    let mut keys = BTreeSet::new();
    keys.insert(7u64);
    let suites = BTreeMap::<u64,((),Vec<u64>)>::new();
    let (n, first) = policy::initial_runs(&suites,&BTreeMap::new(),&keys,&rev,0u8,read,scan);
    assert(n == 1 && (first matches Err(e) && e@ == if shared { "shared"@ } else { "unique"@ }));

    let mut rows = BTreeMap::new();
    rows.insert(857u64,8u64);
    let (events,_) = policy::start_actions();
    let s = policy::Selection { select:true, events, listing:if cached { Some(rows) } else { None } };
    let choose = || -> (r:Result<u64,String>) ensures r == Ok(857u64), { Ok(857) };
    let workflow = |w:&u64| -> (r:Option<u64>) ensures r == Some(*w), { Some(*w) };
    let (n, pin) = policy::resolve_pin(s,None,choose,&rev,0u8,read,workflow,scan);
    assert(n == if cached { 0u8 } else { 1u8 });
    assert(pin matches Err(e) && e@ == if shared { "shared"@ } else { "unique"@ });
}

#[cfg(verus_keep_ghost)]
fn initial_listing_delivers_the_scanned_rows_and_keeps_the_first_error() {
    use std::collections::{BTreeMap,BTreeSet};
    use vstd::std_specs::btree::{btree_map_inv,btree_set_inv};
    let suites = BTreeMap::<u64,((),Vec<u64>)>::new();
    let owners = BTreeMap::new();
    let mut keys = BTreeSet::new();
    keys.insert(7u64);
    let head = "same".to_string();
    let rev = policy::RunRevision { pr_head:&head, live:&head, shared:false, merge:None };
    let read = |source:u8| -> (r:(u8,Result<BTreeMap<u64,u64>,String>))
        ensures r.0 == 2, if source == 1 {
            r.1 matches Ok(m) && btree_map_inv(&m) && m@.contains_key(500u64) && m@[500u64] == 7
                && m@.contains_key(857u64) && m@[857u64] == 8 && m@.len() == 2
        } else { r.1 matches Err(e) && e@ == "read"@ },
    {
        if source != 1 { return (2,Err("read".to_string())); }
        let mut rows = BTreeMap::new();
        rows.insert(500,7);
        rows.insert(857,8);
        (2,Ok(rows))
    };
    let scan = |_:bool,selected:&BTreeSet<u64>, rows:&BTreeMap<u64,u64>| -> (r:Result<policy::Events,String>)
        requires btree_set_inv(selected), btree_map_inv(rows),
        ensures if selected@.len() == 1 && selected@.contains(7u64)
            && rows@.len() == 2 && rows@.contains_key(500u64) && rows@[500u64] == 7 {
            r matches Ok(ev) && ev.valid() && ev.runs@.contains_key(500u64)
                && ev.runs@[500u64].suite == 200 && ev.latest@.contains_key(7u64) && ev.latest@[7u64] == 17
        } else { r matches Err(e) && e@ == "scan"@ },
    {
        if selected.len() != 1 || !selected.contains(&7) || rows.len() != 2 || rows.get(&500) != Some(&7) {
            return Err("scan".to_string());
        }
        let (mut ev, mut seen) = policy::start_actions();
        let number = || -> (r:Result<u64,&'static str>) ensures r == Ok(17u64), { Ok(17) };
        let ids = || -> (r:Result<(u64,u64),&'static str>) ensures r == Ok((200u64,2u64)), { Ok((200,2)) };
        let added = policy::record_action(&mut ev,&mut seen,500,7,true,Ok("passed"),number,ids);
        assert(added.is_ok());
        Ok(ev)
    };
    let (n, success) = policy::initial_runs(&suites,&owners,&keys,&rev,1u8,read,scan);
    assert(n == 2 && (success matches Ok((ev,Some(m))) && ev.runs@.contains_key(500u64)
        && ev.runs@[500u64].suite == 200 && ev.latest@[7u64] == 17
        && m@.len() == 2 && m@[500u64] == 7 && m@[857u64] == 8));
    keys.insert(8);
    let (n, first) = policy::initial_runs(&suites,&owners,&keys,&rev,0u8,read,scan);
    assert(n == 2 && (first matches Err(e) && e@ == "read"@));
    let (n, second) = policy::initial_runs(&suites,&owners,&keys,&rev,1u8,read,scan);
    assert(n == 2 && (second matches Err(e) && e@ == "scan"@));
}

#[cfg(verus_keep_ghost)]
fn selecting_an_indexed_foreign_run_cannot_fall_back_to_a_second_listing() {
    use std::collections::{BTreeMap, BTreeSet};
    let (mut events, mut seen) = policy::start_actions();
    let number = || -> (n:Result<u64,&'static str>) ensures n == Ok(53u64), { Ok(53) };
    let ids = || -> (r:Result<(u64,u64),&'static str>) ensures r == Ok((557u64,2u64)),
        { Ok((557,2)) };
    let inserted = policy::record_action(&mut events, &mut seen, 857, 8, false, Ok("passed"), number, ids);
    assert(inserted.is_ok());
    let head = "head".to_string();
    let rev = policy::RunRevision { pr_head:&head, live:&head, shared:false, merge:None };
    let choose = || -> (r:Result<u64,String>) ensures r == Ok(857u64), { Ok(857) };
    let read = |_:u8| -> (r:(u8,Result<BTreeMap<u64,u64>,String>))
        ensures r.0 == 1, r.1.is_err(), { (1, Err("late read".to_string())) };
    let scan = |_:bool,_:&BTreeSet<u64>, _:&BTreeMap<u64,u64>| -> (r:Result<policy::Events,String>)
        ensures r.is_err(), { Err("late scan".to_string()) };
    let selection = policy::Selection { select:true, events, listing:None };
    let (reads, result) = policy::resolve_pin(selection, None, choose, &rev, 0u8, read, |w:&u64| Some(*w), scan);
    assert(reads == 0);
    assert(result matches Err(e) && e@ == "selected Actions run does not belong to the current PR"@);
}

#[cfg(verus_keep_ghost)]
fn absent_and_zero_workflows_fail_at_different_stages() {
    use std::collections::{BTreeMap, BTreeSet};
    let head = "head".to_string();
    let rev = policy::RunRevision { pr_head:&head, live:&head, shared:false, merge:None };
    let choose = || -> (r:Result<u64,String>) ensures r == Ok(857u64), { Ok(857) };
    let read = |_:u8| -> (r:(u8,Result<BTreeMap<u64,u64>,String>))
        ensures r.0 == 1, r.1 matches Err(e) && e@ == "read"@, { (1, Err("read".to_string())) };
    let workflow = |w:&u64| -> (r:Option<u64>) ensures r == Some(*w), { Some(*w) };
    let scan = |_:bool,keys:&BTreeSet<u64>, rows:&BTreeMap<u64,u64>| -> (r:Result<policy::Events,String>)
        requires vstd::std_specs::btree::btree_set_inv(keys), vstd::std_specs::btree::btree_map_inv(rows),
        ensures r matches Err(e) && e@ == (if keys@.len() == 1 && keys@.contains(0u64)
            && rows@.contains_key(500u64) && rows@[500u64] == 7 { "zero"@ } else { "wrong scan"@ }),
    {
        if keys.len() == 1 && keys.contains(&0) && rows.get(&500) == Some(&7) {
            Err("zero".to_string())
        } else {
            Err("wrong scan".to_string())
        }
    };
    let (events, _) = policy::start_actions();
    let choice = policy::Selection { select:true, events, listing:None };
    let (reads, failed) = policy::resolve_pin(choice, None, choose, &rev, 0u8, read, workflow, scan);
    assert(reads == 1 && (failed matches Err(e) && e@ == "read"@));
    let (events, _) = policy::start_actions();
    let mut rows = BTreeMap::new();
    rows.insert(500,7);
    let missing = policy::Selection { select:true, events, listing:Some(rows) };
    let (reads, absent) = policy::resolve_pin(missing, None, choose, &rev, 0u8, read, workflow, scan);
    assert(reads == 0 && (absent matches Err(e) && e@ == "missing selected Actions workflow"@));
    let (events, _) = policy::start_actions();
    let mut rows = BTreeMap::new();
    rows.insert(500,7);
    rows.insert(857,0);
    let zero = policy::Selection { select:true, events, listing:Some(rows) };
    let (reads, present) = policy::resolve_pin(zero, None, choose, &rev, 0u8, read, workflow, scan);
    assert(reads == 0 && (present matches Err(e) && e@ == "zero"@));
}

#[cfg(verus_keep_ghost)]
fn required_rows_preserve_order_and_failure_after_a_gap() {
    use policy::{RequiredChecks, required_rollup};
    let mut names = Vec::new();
    names.push("first".to_string());
    names.push("second".to_string());
    names.push("last".to_string());
    let mut checks = RequiredChecks {
        observed: std::collections::BTreeMap::new(),
        empty: std::collections::BTreeSet::new(),
        unresolved: std::collections::BTreeSet::new(),
    };
    checks.observed.insert(2, "ERROR");
    checks.observed.insert(0, "SUCCESS");
    checks.observed.insert(1, "SUCCESS");
    checks.unresolved.insert(0);
    let mut rows = Vec::new();
    let (empty, outcome) = required_rollup(&names, &checks, false, "OPEN", "UNKNOWN", &mut rows,
        |name: &String, raw: &str| -> (r: (String, String))
            ensures r.0@ == name@, r.1@ == raw@,
        { (name.clone(), raw.to_string()) });
    assert(checks.class(2, false) == policy::CheckClass::Failed);
    assert(exists|j: int| 0 <= j < 3 && #[trigger] checks.class(j as usize, false) == policy::CheckClass::Failed) by {
        let j: int = 2;
        assert(checks.class(j as usize, false) == policy::CheckClass::Failed);
    }
    assert(!empty);
    assert(outcome matches Ok(s) && s@ == "failed"@);
    assert(rows@.len() == 3);
    assert(rows@[0].0@ == "first"@ && rows@[0].1@ == "MISSING"@);
    assert(rows@[1].0@ == "second"@ && rows@[1].1@ == "SUCCESS"@);
    assert(rows@[2].0@ == "last"@ && rows@[2].1@ == "ERROR"@);
}

#[cfg(verus_keep_ghost)]
fn a_legacy_success_still_projects_the_raw_conclusion() {
    use policy::{RequiredChecks, required_rollup};
    let mut names = Vec::new();
    names.push("audit".to_string());
    let mut checks = RequiredChecks {
        observed: std::collections::BTreeMap::new(),
        empty: std::collections::BTreeSet::new(),
        unresolved: std::collections::BTreeSet::new(),
    };
    checks.observed.insert(0, "SKIPPED");
    let mut rows = Vec::new();
    let render = |_: &String, raw: &str| -> (s: String) ensures s@ == raw@ { raw.to_string() };
    let (_, legacy) = required_rollup(&names, &checks, true, "OPEN", "MERGEABLE", &mut rows, render);
    assert(rows@.len() == 1 && rows@[0]@ == "SKIPPED"@);
    let (_, strict) = required_rollup(&names, &checks, false, "OPEN", "MERGEABLE", &mut rows, render);
    assert(checks.class(0, false) == policy::CheckClass::Failed);
    assert(checks.has(1, false, policy::CheckClass::Failed));
    assert(rows@.len() == 2 && rows@[0]@ == "SKIPPED"@ && rows@[1]@ == "SKIPPED"@);
    let (_, unknown) = required_rollup(&names, &checks, true, "OPEN", "UNKNOWN", &mut rows, render);
    assert(legacy matches Ok(s) && s@ == "passed"@);
    assert(strict matches Ok(s) && s@ == "failed"@);
    assert(unknown matches Ok(s) && s@ == "unknown"@);
    assert(rows@.len() == 3 && rows@[0]@ == "SKIPPED"@ && rows@[2]@ == "SKIPPED"@);
}

#[cfg(verus_keep_ghost)]
fn unknown_conclusion_stops_at_the_first_unencodable_row() {
    use policy::{RequiredChecks, required_rollup};
    let mut names = Vec::new();
    names.push("a".to_string());
    names.push("b".to_string());
    names.push("c".to_string());
    let mut checks = RequiredChecks {
        observed: std::collections::BTreeMap::new(),
        empty: std::collections::BTreeSet::new(),
        unresolved: std::collections::BTreeSet::new(),
    };
    checks.observed.insert(1, "BAD");
    checks.observed.insert(2, "LATER");
    let mut rows = Vec::new();
    let (_, outcome) = required_rollup(&names, &checks, false, "OPEN", "MERGEABLE", &mut rows,
        |_: &String, raw: &str| -> (s: String) ensures s@ == raw@ { raw.to_string() });
    assert(policy::check_class_spec("BAD"@) == policy::CheckClass::Unknown);
    proof {
        if rows@.len() > 1 { assert(rows@[1]@ == "BAD"@); assert(false); }
    }
    assert(outcome matches Err(e) && e@ == "BAD"@);
    assert(rows@.len() == 1 && rows@[0]@ == "MISSING"@);
}

#[cfg_attr(not(verus_keep_ghost), test)]
fn required_checks_settle_only_from_compatible_latest_facts() {
    proof {
        reveal_strlit("SUCCESS"); reveal_strlit("SKIPPED"); reveal_strlit("PENDING");
        reveal_strlit("ERROR"); reveal_strlit("WAITING"); reveal_strlit("EXPECTED");
        reveal_strlit("MISSING"); reveal_strlit("FAILURE"); reveal_strlit("OPEN");
        reveal_strlit("MERGED"); reveal_strlit("UNKNOWN");
        reveal_strlit("QUEUED"); reveal_strlit("IN_PROGRESS"); reveal_strlit("REQUESTED");
        assert("OPEN"@.len() == 4); assert("MERGED"@.len() == 6);
        assert("SKIPPED"@.len() == 7); assert("ERROR"@.len() == 5);
        assert("REQUESTED"@.len() == 9); assert("IN_PROGRESS"@.len() == 11);
        assert("QUEUED"@.len() == 6);
        assert("SUCCESS"@[0] == 'S'); assert("SKIPPED"@[1] == 'K');
        assert("SUCCESS"@[1] == 'U'); assert("PENDING"@[0] == 'P');
        assert("MISSING"@[0] == 'M'); assert("WAITING"@[0] == 'W');
        assert("EXPECTED"@[0] == 'E'); assert("FAILURE"@[0] == 'F');
    }
    expect_snapshot_true(policy::supported_run_conclusion("SKIPPED"));
    expect_snapshot_true(!policy::supported_run_conclusion("PENDING"));
    expect_snapshot_true(!policy::supported_run_conclusion("ERROR"));
    expect_snapshot_true(policy::pending_check_status("WAITING"));
    expect_snapshot_true(!policy::pending_check_status("EXPECTED"));
    expect_snapshot_true(policy::supported_commit_status("EXPECTED"));
    expect_snapshot_true(!policy::supported_commit_status("WAITING"));
    expect_snapshot_true(policy::compatible_required_success("SUCCESS", "SUCCESS", Some(7), Some(7), true));
    expect_snapshot_true(!policy::compatible_required_success("SUCCESS", "SUCCESS", Some(7), Some(8), true));
    expect_snapshot_true(!policy::compatible_required_success("SUCCESS", "SUCCESS", None, None, true));
    expect_snapshot_true(!policy::compatible_required_success("SUCCESS", "SUCCESS", Some(7), Some(7), false));
    expect_snapshot_true(!policy::compatible_required_success("SUCCESS", "FAILURE", Some(7), Some(7), true));
    expect_snapshot_true(matches!(policy::fold_required_checks(&["SUCCESS", policy::missing_check_state(None)]),
        policy::SnapshotOutcome::Pending));
    let failed: &[&str] = &["MISSING", "FAILURE"];
    proof {
        assert(failed@[1]@ == "FAILURE"@);
        assert(policy::check_class_spec(failed@[1]@) == policy::CheckClass::Failed);
    }
    expect_snapshot_true(matches!(policy::fold_required_checks(failed), policy::SnapshotOutcome::Failed));
    let passed = policy::fold_required_checks(&["SUCCESS", "SUCCESS"]);
    expect_snapshot_true(matches!(passed, policy::SnapshotOutcome::Passed));
    expect_snapshot_true(matches!(policy::snapshot_mergeability("OPEN", "UNKNOWN", passed),
        policy::SnapshotOutcome::Unknown));
    expect_snapshot_true(matches!(policy::snapshot_mergeability("MERGED", "UNKNOWN", policy::SnapshotOutcome::Passed),
        policy::SnapshotOutcome::Passed));
}

#[cfg_attr(not(verus_keep_ghost), test)]
fn only_verified_progress_ends_an_ordinary_wait() {
    proof {
        reveal_strlit("pending"); reveal_strlit("passed"); reveal_strlit("unknown");
        reveal_strlit("UNKNOWN"); reveal_strlit("MERGEABLE");
        assert("pending"@.len() == 7); assert("passed"@.len() == 6);
        assert("pending"@[0] == 'p'); assert("unknown"@[0] == 'u');
        assert("UNKNOWN"@.len() == 7); assert("MERGEABLE"@.len() == 9);
    }
    expect_snapshot_true(policy::wait_for_pr("pending"));
    expect_snapshot_true(!policy::wait_for_pr("unknown"));
    expect_snapshot_true(!policy::finish_pr_wait("pending", false, "UNKNOWN", "UNKNOWN"));
    expect_snapshot_true(policy::finish_pr_wait("pending", false, "UNKNOWN", "MERGEABLE"));
    expect_snapshot_true(policy::finish_pr_wait("pending", true, "UNKNOWN", "UNKNOWN"));
    expect_snapshot_true(policy::finish_pr_wait("passed", false, "MERGEABLE", "MERGEABLE"));
    expect_snapshot_true(!policy::finish_watch_mode(true, "pending", true, true));
    expect_snapshot_true(policy::finish_watch_mode(false, "pending", true, false));
    proof { reveal_strlit("failed"); reveal_strlit("pending"); }
    expect_snapshot_true(policy::finish_watch_mode(true, "failed", false, false));
}

#[cfg(verus_keep_ghost)]
fn credential_masks_preserve_a_nonmatching_tail_and_skip_empty_keys() {
    let mut bytes = vec![97u8, 97, 97, 255];
    proof {
        reveal_strlit("aa");
        reveal_strlit("");
        assert("aa".spec_bytes() == seq![97u8, 97]) by {
            vstd::string::is_ascii_spec_bytes("aa");
            assert("aa".spec_bytes() =~= seq![97u8, 97]);
        }
        vstd::string::is_ascii_spec_bytes("");
    }
    policy::mask_credentials(&mut bytes, "", "aa");
    proof {
        let key = seq![97u8, 97];
        reveal_with_fuel(policy::masked, 4);
        let original = seq![97u8, 97, 97, 255];
        let tail = seq![97u8, 255];
        assert(policy::prefix_at(original, 0, key));
        assert(original.skip(2) =~= tail);
        assert(!policy::prefix_at(tail, 0, key));
        assert(tail.drop_first() =~= seq![255u8]);
        assert(policy::masked(seq![255u8], key) =~= seq![255u8]);
        assert(policy::masked(tail, key) =~= tail);
        assert(bytes@ =~= "[REDACTED]".spec_bytes() + tail);
    }
}

#[cfg(verus_keep_ghost)]
fn procfs_rechecks_membership_before_waiting_with_the_original_deadline() {
    use policy::gh_process::group::procfs::recheck;
    let wait = |pid: i32, group: i32, end: u64, event: i16| -> (r: Result<(), (bool, u8)>)
        ensures r == if pid == 11 && group == 7 && end == 92 && event == 16 {
            Err((true, 5u8))
        } else { Err((false, 9u8)) },
    {
        if pid == 11 && group == 7 && end == 92 && event == 16 {
            Err((true, 5))
        } else { Err((false, 9)) }
    };
    let moved = recheck(12, 7, Some(8), true, 92, 16, wait);
    let unknown = recheck(12, 7, None, false, 92, 16, wait);
    let live = recheck(12, 7, Some(7), false, 92, 16, wait);
    let timed_out = recheck(11, 7, Some(7), true, 92, 16, wait);
    let denied = recheck(12, 7, Some(7), true, 92, 16, wait);
    assert(moved == Ok::<bool, u8>(false) && unknown == moved && timed_out == moved);
    assert(live == Ok::<bool, u8>(true) && denied matches Err(9u8));
}

#[cfg(verus_keep_ghost)]
fn procfs_distinguishes_disappearance_from_lookup_and_read_errors() {
    use policy::gh_process::group::procfs::visit;
    let member = |p: i32, g: i32| -> (r: Result<bool, u8>)
        ensures r == if p == 9 { Err(3u8) } else { Ok(p != 10 && g == 7) },
    { if p == 9 { Err(3) } else { Ok(p != 10 && g == 7) } };
    let read = |path: i32, p: i32| -> (r: Result<bool, (bool, u8)>)
        ensures r == if path == 12 { Err((true, 2u8)) }
            else if path == 13 { Err((false, 5u8)) } else { Ok(path == p) },
    { if path == 12 { Err((true, 2)) } else if path == 13 { Err((false, 5)) } else { Ok(path == p) } };
    let bad = visit(Err(8), 7, member, read);
    let other = visit(Ok((None, 13)), 7, member, read);
    let leader = visit(Ok((Some(7), 7)), 7, member, read);
    let lookup = visit(Ok((Some(9), 13)), 7, member, read);
    let moved = visit(Ok((Some(10), 10)), 7, member, read);
    let gone = visit(Ok((Some(11), 12)), 7, member, read);
    let denied = visit(Ok((Some(11), 13)), 7, member, read);
    let found = visit(Ok((Some(11), 11)), 7, member, read);
    assert(bad == Some(Err::<i32, u8>(8u8)) && lookup == Some(Err::<i32, u8>(3u8)));
    assert(other.is_none() && leader.is_none() && moved.is_none() && gone.is_none());
    assert(denied == Some(Err::<i32, u8>(5u8)) && found == Some(Ok::<i32, u8>(11i32)));
}

#[cfg(verus_keep_ghost)]
fn darwin_process_list_and_record_boundaries() {
    use policy::gh_process::group::darwin::{List, list_window, live_record};
    let failed = list_window(0, 12);
    let full = list_window(12, 12);
    let ready = list_window(12, 24);
    assert(failed matches List::Failed);
    assert(full matches List::Retry);
    assert(ready matches List::Records(3usize));
    let gone = || -> (r: (Option<i32>, u8)) ensures r == (Some(3i32), 7u8),
        { (Some(3), 7) };
    let denied = || -> (r: (Option<i32>, u8)) ensures r == (None, 9u8),
        { (None, 9) };
    let absent = live_record(3, 4, 7, 7, 1, 5, 3, gone);
    let error = live_record(0, 4, 7, 7, 1, 5, 3, denied);
    let moved = live_record(4, 4, 8, 7, 1, 5, 3, denied);
    let zombie = live_record(4, 4, 7, 7, 5, 5, 3, denied);
    let live = live_record(4, 4, 7, 7, 1, 5, 3, denied);
    assert(absent == Ok::<bool, u8>(false) && moved == absent && zombie == moved);
    assert(error matches Err(9u8));
    assert(live == Ok::<bool, u8>(true));
}

#[cfg(verus_keep_ghost)]
fn darwin_preserves_the_first_live_member_or_error() {
    use policy::gh_process::group::darwin::first_member;
    let read = |p: i32| -> (r: Result<bool, u8>)
        ensures r == if p == 11 { Ok(false) } else if p == 12 { Ok(true) } else { Err(4u8) },
    { if p == 11 { Ok(false) } else if p == 12 { Ok(true) } else { Err(4) } };
    let found = first_member(&[7i32, 11, 12, 13], 7, read);
    let error = first_member(&[7i32, 13, 12], 7, read);
    let empty = first_member(&[7i32, 11], 7, read);
    assert(found == Ok::<Option<i32>, u8>(Some(12i32)));
    assert(error matches Err(4u8));
    assert(empty == Ok::<Option<i32>, u8>(None));
}

#[cfg(verus_keep_ghost)]
fn kqueue_creation_and_registration_have_distinct_errors() {
    use policy::gh_process::group::kqueue::subscribe;
    let register = |fd: &u32, pid: i32| -> (r: Result<(), (Option<i32>, u8)>)
        ensures r == if *fd == 19 && pid == 11 { Ok(()) } else { Err((Some(3i32), 3u8)) },
    { if *fd == 19 && pid == 11 { Ok(()) } else { Err((Some(3), 3)) } };
    let failed = subscribe(Err(3u8), 11, register);
    let absent = subscribe(Ok(19u32), 12, register);
    let armed = subscribe(Ok(19u32), 11, register);
    assert(failed == Err::<u32, _>((None, 3u8)));
    assert(absent == Err::<u32, _>((Some(3i32), 3u8)));
    assert(armed == Ok::<u32, (Option<i32>, u8)>(19u32));
}

#[cfg(verus_keep_ghost)]
fn kqueue_keeps_subsecond_precision_and_stops_at_the_first_failure() {
    use policy::gh_process::group::kqueue::wait_until;
    let clock = |deadline: u64| -> (r: Result<(u64, u32), u8>)
        ensures r == if deadline == 0 { Err(43u8) } else { Ok((deadline, 17u32)) },
    { if deadline == 0 { Err(43) } else { Ok((deadline, 17)) } };
    let wait = |s: u64, ns: u32| -> (r: Result<i32, (bool, u8)>)
        ensures r == if ns != 17 { Err((false, 10u8)) } else if s == 1 { Ok(1i32) }
            else if s == 2 { Ok(0i32) } else { Err((false, 8u8)) },
    {
        if ns != 17 { Err((false, 10)) } else if s == 1 { Ok(1) }
        else if s == 2 { Ok(0) } else { Err((false, 8)) }
    };
    let expired = wait_until(0u64, 9u8, clock, wait);
    let observed = wait_until(1u64, 9u8, clock, wait);
    let timed_out = wait_until(2u64, 9u8, clock, wait);
    let failed = wait_until(3u64, 9u8, clock, wait);
    assert(expired matches Err(43u8));
    assert(observed.is_ok());
    assert(timed_out matches Err(9u8));
    assert(failed matches Err(8u8));
}

#[cfg(verus_keep_ghost)]
fn pidfd_open_and_membership_gate_the_original_descriptor() {
    use policy::gh_process::group::with_subscription;
    let member = |pid: i32, group: i32| -> (r: Result<bool, u8>)
        ensures r == if group != 7 { Err(6u8) } else { Ok(pid == 11) },
    { if group != 7 { Err(6) } else { Ok(pid == 11) } };
    let wait = |fd: u32| -> (r: Result<(), u8>)
        ensures r == if fd == 19 { Err(9u8) } else { Ok(()) },
    { if fd == 19 { Err(9) } else { Ok(()) } };
    let gone = with_subscription(11, 7, Err((Some(3), 4u8)), 3, member, wait);
    let denied = with_subscription(11, 7, Err((None, 5u8)), 3, member, wait);
    let moved = with_subscription(12, 7, Ok(19u32), 3, member, wait);
    let failed = with_subscription(11, 8, Ok(19u32), 3, member, wait);
    let waited = with_subscription(11, 7, Ok(19u32), 3, member, wait);
    assert(gone.is_ok() && moved.is_ok());
    assert(denied matches Err(5u8));
    assert(failed matches Err(6u8));
    assert(waited matches Err(9u8));
}

#[cfg(verus_keep_ghost)]
fn pidfd_poll_preserves_timeout_error_and_event_identity() {
    use policy::gh_process::group::pidfd::{poll_millis, poll_until, PollFailure};
    let a = poll_millis(0);
    let b = poll_millis(2147483646);
    let c = poll_millis(u128::MAX);
    assert(a == 1 && b == i32::MAX && c == i32::MAX);
    let remaining = |end: u64| -> (r: Result<u128, u8>)
        ensures r == if end == 99 { Ok(5u128) } else { Err(7u8) },
    { if end == 99 { Ok(5) } else { Err(7) } };
    let poll = |event: i16, ms: i32| -> (r: Result<(i32, i16), (Option<i32>, u8)>)
        ensures r == if ms != 6 { Err((None, 1u8)) }
            else if event == 8 { Err((Some(5i32), 2u8)) }
            else if event == 4 { Ok((0i32, 16i16)) }
            else { Ok((1i32, 1i16)) },
    {
        if ms != 6 { Err((None, 1)) }
        else if event == 8 { Err((Some(5), 2)) }
        else if event == 4 { Ok((0, 16)) }
        else { Ok((1, 1)) }
    };
    let expired = poll_until(0u64, 1, 16, 4, remaining, poll);
    let failed = poll_until(99u64, 8, 16, 4, remaining, poll);
    let timeout = poll_until(99u64, 4, 16, 4, remaining, poll);
    let wrong = poll_until(99u64, 16, 16, 4, remaining, poll);
    let exit = poll_until(99u64, 1, 16, 4, remaining, poll);
    assert((1i16 & (16i16 | 16i16)) == 0i16) by(bit_vector);
    assert((1i16 & (1i16 | 16i16)) == 1i16) by(bit_vector);
    assert(expired matches Err(PollFailure::System(7u8)));
    assert(failed matches Err(PollFailure::System(2u8)));
    assert(timeout matches Err(PollFailure::Timeout));
    assert(wrong matches Err(PollFailure::Unexpected));
    assert(exit.is_ok());
}

#[cfg_attr(not(verus_keep_ghost), test)]
fn group_exit_requires_observed_absence_or_the_requested_pidfd_event() {
    if !policy::confirmed_absent(-1, true) { panic!(); }
    if policy::confirmed_absent(-1, false) { panic!(); }
    if policy::confirmed_absent(0, true) { panic!(); }
    proof {
        assert((1i16 & (1i16 | 16i16)) == 1i16) by(bit_vector);
        assert((16i16 & (1i16 | 16i16)) == 16i16) by(bit_vector);
        assert((24i16 & (16i16 | 16i16)) == 16i16) by(bit_vector);
        assert((1i16 & (16i16 | 16i16)) == 0i16) by(bit_vector);
        assert((8i16 & (1i16 | 16i16)) == 0i16) by(bit_vector);
    }
    // IN=1, ERR=8, HUP=16. POLLIN can describe an exited, unreaped child.
    if !policy::observed_pidfd_event(1, 1, 1, 16) { panic!(); }
    if !policy::observed_pidfd_event(1, 16, 1, 16) { panic!(); }
    if !policy::observed_pidfd_event(1, 24, 16, 16) { panic!(); }
    if policy::observed_pidfd_event(1, 1, 16, 16) { panic!(); }
    if policy::observed_pidfd_event(1, 8, 1, 16) { panic!(); }
    if policy::observed_pidfd_event(0, 16, 16, 16) { panic!(); }
    if policy::observed_pidfd_event(-1, 16, 16, 16) { panic!(); }
}

#[cfg_attr(not(verus_keep_ghost), test)]
fn gh_output_keeps_previous_bytes_and_only_the_accepted_prefix() {
    let mut out = vec![3u8];
    if policy::append_output(&mut out, &[0xffu8, 2u8, 0u8], 3) != Some(2) { panic!(); }
    if out.len() != 3 || out[0] != 3 || out[1] != 255 || out[2] != 2 { panic!(); }
    if policy::append_output(&mut out, &[7u8], 3).is_some() { panic!(); }
    if policy::append_output(&mut out, &[], 3) != Some(0) { panic!(); }
    if out.len() != 3 || out[0] != 3 || out[1] != 255 || out[2] != 2 { panic!(); }
}


#[cfg(verus_keep_ghost)]
fn one_observation_must_pass_decoding_and_member_inspection() {
    let decode = |b: &[u8]| -> (r: Result<usize, String>)
        ensures r == Ok::<usize, String>(b.len()),
    { Ok(b.len()) };
    let unique = |_: &[u8]| -> (r: Result<Option<String>, String>)
        ensures r == Ok::<Option<String>, String>(None),
    { Ok(None) };
    let duplicate = |_: &[u8]| -> (r: Result<Option<String>, String>)
        ensures r matches Ok(Some(k)) && k@ == "login"@,
    { Ok(Some("login".to_string())) };
    let ok = policy::checked_response(&[1, 2], decode, unique);
    assert(ok == Ok::<usize, String>(2));
    let repeated = policy::checked_response(&[1, 2], decode, duplicate);
    assert(repeated matches Err(e) && e@ == "duplicate JSON member "@ + "login"@);
    let invalid = policy::checked_response(&[], |_: &[u8]| -> (r: Result<usize, String>)
        ensures r matches Err(e) && e@ == "bad number"@,
    { Err("bad number".to_string()) }, duplicate);
    assert(invalid matches Err(e) && e@ == "bad number"@);
    let bad_syntax = policy::checked_response(&[], decode, |_: &[u8]| -> (r: Result<Option<String>, String>)
        ensures r matches Err(e) && e@ == "bad syntax"@,
    { Err("bad syntax".to_string()) });
    assert(bad_syntax matches Err(e) && e@ == "bad syntax"@);
}

#[cfg(verus_keep_ghost)]
fn queue_transport_failure_precedes_status_and_json() {
    use policy::{GetFailure, queue_get};
    let read = |b: &[u8]| -> (r: Result<usize, String>)
        ensures r == Ok::<usize, String>(b.len()),
    { Ok(b.len()) };
    let ok = queue_get(false, false, Some(0), None, &[1, 2], read);
    assert(ok matches Ok(2));
    let timeout = queue_get(true, false, Some(0), None, &[], read);
    assert(timeout matches Err(GetFailure::Unavailable));
    let failure = queue_get(false, true, Some(1), None, &[], read);
    assert(failure matches Err(GetFailure::Unavailable));
    let nonzero = queue_get(false, false, Some(9), None, &[], read);
    assert(nonzero matches Err(GetFailure::Nonzero(9)));
    let signal = queue_get(false, false, None, Some(15), &[], read);
    assert(signal matches Err(GetFailure::Signal(15)));
    let missing = queue_get(false, false, None, None, &[], read);
    assert(missing matches Err(GetFailure::MissingStatus));
    let malformed = queue_get(false, false, Some(0), None, &[], |_: &[u8]| -> (r: Result<usize, String>)
        ensures r.is_err(),
    { Err("ambiguous".to_string()) });
    assert(malformed matches Err(GetFailure::InvalidJson));
}

#[cfg(verus_keep_ghost)]
fn command_limits_distinguish_api_watch_and_helper_expiration() {
    use policy::gh_process::{command_plan, launch_window};
    let wait = command_plan(&["run".to_string(), "watch".to_string()], false, 70, 10);
    let api = command_plan(&["run".to_string(), "view".to_string()], false, 70, 10);
    let short = command_plan(&[], false, 1, 10);
    let expired = command_plan(&[], false, 0, 10);
    let unlimited = command_plan(&[], true, 0, 10);
    let last_tick = launch_window(1);
    let exhausted = launch_window(0);
    assert(wait.is_ok() && wait.unwrap().timeout_ns == 70 && wait.unwrap().ignore_body);
    assert(api.is_ok() && api.unwrap().timeout_ns == 10 && !api.unwrap().ignore_body);
    assert(short.is_ok() && short.unwrap().timeout_ns == 1);
    assert(expired.is_err() && unlimited.is_ok() && unlimited.unwrap().timeout_ns == 10);
    assert(last_tick == Ok::<u64, &'static str>(1) && exhausted.is_err());
}

#[cfg(verus_keep_ghost)]
fn source_plan_distinguishes_first_binding_and_both_prior_fields() {
    use policy::{snapshot_plan, SnapshotPlan};
    proof {
        reveal_strlit("OPEN"); reveal_strlit("MERGED");
        reveal_strlit("live"); reveal_strlit("old");
        reveal_strlit("repo"); reveal_strlit("fork");
        reveal_strlit("topic"); reveal_strlit("other");
        assert("OPEN"@ != "MERGED"@ && "live"@ != "old"@);
        assert("repo"@ != "fork"@ && "topic"@ != "other"@);
    }
    let valid = |name:&str| -> (ok:bool) ensures name@ == "topic"@ ==> ok, { true };
    let invalid = |name:&str| -> (ok:bool) ensures name@ == "topic"@ ==> !ok, { false };
    let prior = Some(("fork","other"));
    let plain = snapshot_plan("MERGED",false,"live","old","repo","topic",prior,invalid);
    assert(plain matches Ok(p) && !p.active && !p.protected && !p.bind);
    let stale = snapshot_plan("OPEN",true,"live","old","repo","topic",prior,invalid);
    assert(stale == Err::<SnapshotPlan,&str>("recorded PR head does not match live head"));
    let bad = snapshot_plan("OPEN",true,"live","live","repo","topic",prior,invalid);
    assert(bad == Err::<SnapshotPlan,&str>("invalid PR head branch"));
    let repo = snapshot_plan("OPEN",true,"live","live","repo","topic",Some(("fork","topic")),valid);
    let name = snapshot_plan("OPEN",true,"live","live","repo","topic",Some(("repo","other")),valid);
    assert(repo == Err::<SnapshotPlan,&str>("PR head branch mismatch") && name == repo);
    let first = snapshot_plan("OPEN",true,"live","live","repo","topic",None,valid);
    let again = snapshot_plan("OPEN",true,"live","live","repo","topic",Some(("repo","topic")),valid);
    assert(first matches Ok(p) && p.active && p.protected && p.bind);
    assert(again matches Ok(p) && p.active && p.protected && !p.bind);
}

#[cfg(verus_keep_ghost)]
fn snapshot_publication_keeps_the_reader_state_and_checked_value(
    active:bool, protected:bool, prior:bool, fail:bool,
) {
    use policy::{deliver_snapshot, snapshot_plan};
    proof {
        reveal_strlit("OPEN"); reveal_strlit("MERGED"); reveal_strlit("old"); reveal_strlit("pin");
        assert("OPEN"@ != "MERGED"@ && "old"@ != "pin"@);
    }
    let state = if active { "OPEN" } else { "MERGED" };
    let source = if prior { Some(("repo","topic")) } else { None };
    let valid = |_:&str| -> (ok:bool) ensures ok, { true };
    let plan = snapshot_plan(state,protected,"pin","pin","repo","topic",source,valid);
    let read = |s:u8,t:u8,p:bool| -> (r:(u8,u8,Result<(),String>))
        ensures s == 1 && t == 7 && p == protected ==> r.0 == 2 && r.1 == 9
            && if fail { r.2 matches Err(e) && e@ == "rollup"@ } else { r.2.is_ok() },
    {
        (2,9,if fail { Err("rollup".to_string()) } else { Ok(()) })
    };
    let retire = |s:u8,n:u64| -> (r:u8) ensures s == 2 && n == 42 ==> r == 3, { 3 };
    let identify = |s:u8,t:&u8| -> (r:u8)
        ensures *t == 9 && s == (if active { 2u8 } else { 3 }) ==> r == 4, { 4 };
    let bind = |s:u8,t:&u8| -> (r:u8) ensures s == 4 && *t == 9 ==> r == 5, { 5 };
    let publish = |s:u8,t:&u8| -> (r:u8)
        ensures *t == 9 && s == (if protected && !prior { 5u8 } else { 4 }) ==> r == 6, { 6 };

    let (s,r) = deliver_snapshot(1u8,7u8,42,plan,read,retire,identify,bind,publish);
    if fail {
        assert(r matches Err(e) && e@ == "rollup"@);
        assert(s == if active { 2u8 } else { 4 });
    } else {
        assert(s == 6 && r == Ok::<u8,String>(9));
    }

    let mismatch = snapshot_plan("OPEN",true,"pin","old","repo","topic",None,valid);
    let (s,r) = deliver_snapshot(1u8,7u8,42,mismatch,read,retire,identify,bind,publish);
    assert(s == 1 && (r matches Err(e) && e@ == "recorded PR head does not match live head"@));
}

#[cfg(verus_keep_ghost)]
fn receipt_requires_matching_order_and_merges_only_once(open: bool, ready: bool, queued: bool, request: bool) {
    use policy::{WatchInput, WatchFields, WatchVerdict};
    proof {
        reveal_strlit("a"); reveal_strlit("b"); reveal_strlit("SUCCESS");
        assert("a"@ != "b"@);
    }
    let required = ["a".to_string(),"b".to_string()];
    let names = ["a","b"];
    let states = ["SUCCESS","SUCCESS"];
    let mut input = WatchInput { outcome:"passed", names:&names, states:&states, required:&required,
        observed:"pin", deadline:false, legacy:false, requested:request, open, ready, queued };
    let render = |f:WatchFields| -> (s:String)
        ensures f == WatchFields::Plain ==> s@.len() == 0,
    { String::new() };
    let r = input.verdict("pin",render);
    if request && open && ready && !queued {
        assert(r == Ok::<WatchVerdict,&str>(WatchVerdict::Merge("pin")));
    } else {
        assert(r matches Ok(WatchVerdict::Reply(l,b)) && l@ == "green"@ && b@.len() == 0);
    }
    let wrong = ["b","a"];
    input.names = &wrong;
    let blocked = input.verdict("pin",render);
    assert(blocked == Err::<WatchVerdict,&str>("incomplete terminal evidence"));
}

#[cfg(verus_keep_ghost)]
fn receipt_failure_names_the_first_effective_red_and_its_raw_state() {
    use policy::{WatchInput, WatchFields, WatchVerdict};
    proof {
        reveal_strlit("failed"); reveal_strlit("passed"); reveal_strlit("closed");
        reveal_strlit("conflict"); reveal_strlit("NEUTRAL"); reveal_strlit("SUCCESS");
        reveal_strlit("SKIPPED"); reveal_strlit("ERROR"); reveal_strlit("FAILURE");
        assert("failed"@ != "passed"@ && "failed"@ != "closed"@);
        assert("ERROR"@ != "NEUTRAL"@ && "ERROR"@ != "SKIPPED"@);
    }
    let names = ["a","b","c"];
    let required = ["a".to_string(),"b".to_string(),"c".to_string()];
    let states = ["NEUTRAL","ERROR","FAILURE"];
    let input = WatchInput { outcome:"failed", names:&names, states:&states, required:&required,
        observed:"pin", deadline:false, legacy:true, requested:true, open:true, ready:true, queued:false };
    proof {
        reveal_strlit("MISSING"); reveal_strlit("QUEUED"); reveal_strlit("IN_PROGRESS");
        reveal_strlit("WAITING"); reveal_strlit("REQUESTED"); reveal_strlit("PENDING");
        reveal_strlit("EXPECTED");
        assert(!input.failed(0) && input.failed(1));
        assert forall|i:int| 0 <= i < 3 && (#[trigger] input.failed(i))
            && (forall|j:int| 0 <= j < i ==> !(#[trigger] input.failed(j))) implies i == 1 by {}
    }
    let r = input.verdict("pin", |f:WatchFields| -> (s:String)
        ensures f == WatchFields::Failed("b","ERROR") ==> s@ == "second"@,
    { "second".to_string() });
    assert(r matches Ok(WatchVerdict::Reply(l,b)) && l@ == "red"@ && b@ == "second"@);
}

#[cfg(verus_keep_ghost)]
fn receipt_deadlines_distinguish_the_observed_head_from_row_counts() {
    use policy::{WatchInput, WatchFields, WatchVerdict};
    proof {
        reveal_strlit("pin"); reveal_strlit("new"); reveal_strlit("timeout");
        reveal_strlit("passed"); reveal_strlit("closed"); reveal_strlit("conflict");
        reveal_strlit("failed"); reveal_strlit("SUCCESS"); reveal_strlit("MISSING");
        reveal_strlit("QUEUED"); reveal_strlit("PENDING");
        assert("pin"@ != "new"@ && "MISSING"@ != "SUCCESS"@);
        reveal_with_fuel(policy::pending_prefix,4);
    }
    let names = ["a","b","c"];
    let required = ["a".to_string(),"b".to_string(),"c".to_string()];
    let states = ["MISSING","QUEUED","MISSING"];
    let mut input = WatchInput { outcome:"timeout", names:&names, states:&states, required:&required,
        observed:"pin", deadline:true, legacy:false, requested:true, open:true, ready:true, queued:false };
    let counts = input.verdict("pin", |f:WatchFields| -> (s:String)
        ensures f == WatchFields::TimedOut(1,2) ==> s@ == "counts"@,
    { "counts".to_string() });
    assert(counts matches Ok(WatchVerdict::Reply(l,b)) && l@ == "timeout"@ && b@ == "counts"@);
    input.observed = "new";
    input.legacy = true;
    let expiry = input.verdict("pin", |f:WatchFields| -> (s:String)
        ensures f == WatchFields::Observed("new") ==> s@ == "changed"@,
    { "changed".to_string() });
    assert(expiry matches Ok(WatchVerdict::Reply(l,b)) && l@ == "timeout"@ && b@ == "changed"@);
}

#[cfg(verus_keep_ghost)]
fn protected_delivery_binds_the_number_pin_and_first_error(fail: bool) {
    use policy::{WatchVerdict, finish_watch};
    let number = || -> (r:Result<u64,String>) ensures r == Ok(42u64), { Ok(42) };
    let send = |s:u8,n:u64,pin:&str| -> (r:(u8,Result<(),String>))
        ensures s == 3 && n == 42 && pin@ == "head"@ ==> r.0 == 4
            && if fail { r.1 matches Err(e) && e@ == "exit 23"@ } else { r.1 == Ok(()) },
    {
        if fail { (4,Err("exit 23".to_string())) } else { (4,Ok(())) }
    };
    let mut step = "required-set";
    let (s,r) = finish_watch(3u8,&mut step,Ok(WatchVerdict::Merge("head")),number,send);
    assert(s == 4 && step@ == "auto-merge"@);
    if fail { assert(r matches Err(e) && e@ == "exit 23"@); }
    else { assert(r matches Ok((label,body)) && label@ == "green"@ && body@.len() == 0); }
    step = "snapshot";
    let (s,r) = finish_watch(3u8,&mut step,Err("first".to_string()),number,send);
    assert(s == 3 && step@ == "snapshot"@ && (r matches Err(e) && e@ == "first"@));
    let (s,r) = finish_watch(3u8,&mut step,Ok(WatchVerdict::Reply("red","line".to_string())),number,send);
    assert(s == 3 && step@ == "snapshot"@ && (r matches Ok((l,b)) && l@ == "red"@ && b@ == "line"@));
    let invalid = || -> (r:Result<u64,String>) ensures r matches Err(e) && e@ == "bad id"@,
        { Err("bad id".to_string()) };
    let (s,r) = finish_watch(3u8,&mut step,Ok(WatchVerdict::Merge("head")),invalid,send);
    assert(s == 3 && step@ == "auto-merge"@ && (r matches Err(e) && e@ == "bad id"@));
}

#[cfg(verus_keep_ghost)]
fn terminal_receipts_do_not_merge_even_when_requested() {
    use policy::{WatchInput, WatchFields, WatchVerdict};
    proof {
        reveal_strlit("passed"); reveal_strlit("closed"); reveal_strlit("conflict");
        reveal_strlit("pin"); reveal_strlit("live"); reveal_strlit("stale");
        assert("closed"@ != "passed"@ && "live"@ != "pin"@);
    }
    let mut input = WatchInput { outcome:"closed", names:&[], states:&[], required:&[],
        observed:"pin", deadline:false, legacy:false, requested:true, open:true, ready:true, queued:false };
    let render = |f:WatchFields| -> (s:String)
        ensures f == WatchFields::Plain ==> s@.len() == 0,
            f == WatchFields::Conflict ==> s@ == "conflicting"@,
            f == WatchFields::Observed("live") ==> s@ == "live"@,
    {
        match f {
            WatchFields::Conflict => "conflicting".to_string(),
            WatchFields::Observed(head) => head.to_string(),
            _ => String::new(),
        }
    };
    let closed = input.verdict("pin",render);
    assert(closed matches Ok(WatchVerdict::Reply(l,b)) && l@ == "closed"@ && b@.len() == 0);
    input.outcome = "conflict";
    let conflict = input.verdict("pin",render);
    assert(conflict matches Ok(WatchVerdict::Reply(l,b)) && l@ == "red"@ && b@ == "conflicting"@);
    input.observed = "live";
    input.outcome = "stale";
    let stale = input.verdict("pin",render);
    assert(stale matches Ok(WatchVerdict::Reply(l,b)) && l@ == "stale"@ && b@ == "live"@);
    input.outcome = "passed";
    let wrong = input.verdict("pin",render);
    assert(wrong == Err::<WatchVerdict,&str>("head mismatch"));
}

#[cfg(verus_keep_ghost)]
fn protected_wait_and_first_failed_context() {
    use policy::{Readback, after_readback, first_failed_check};
    let protected = after_readback(false, true, true, "stale", true, true, "A", "B");
    let changed = after_readback(false, false, false, "pending", true, false, "A", "A");
    let failed = first_failed_check(&["SUCCESS", "PENDING", "CANCELLED", "FAILURE"]);
    assert(protected == Readback::Continue && changed == Readback::Changed);
    assert(failed == Some(2usize));
}

#[cfg(verus_keep_ghost)]
fn terminal_rows_require_count_order_and_disjoint_timeout_counts() {
    let mut required = Vec::new();
    required.push("build".to_string());
    required.push("test".to_string());
    let matched = policy::complete_rows(&["build", "test"], 2, &required);
    let reversed = policy::complete_rows(&["test", "build"], 2, &required);
    let incomplete = policy::complete_rows(&["build", "test"], 1, &required);
    assert(matched && !reversed && !incomplete);
    let mixed = policy::timeout_counts(&["MISSING", "SUCCESS", "MISSING", "QUEUED"]);
    let settled = policy::timeout_counts(&["FAILURE", "SUCCESS"]);
    proof { reveal_with_fuel(policy::pending_prefix, 5); }
    assert(mixed == Ok::<(usize, usize), &'static str>((1usize, 2usize)));
    assert(settled.is_err());
}

#[cfg(verus_keep_ghost)]
fn protected_receipts_distinguish_drift_from_expiry() {
    use policy::{receipt_label, watch_receipt_exit, ReceiptDetail};
    let stale = receipt_label(&ReceiptDetail::Stale);
    let expired = receipt_label(&ReceiptDetail::LegacyDeadline);
    let failed = receipt_label(&ReceiptDetail::Failure);
    let green = receipt_label(&ReceiptDetail::Green);
    let stale_code = watch_receipt_exit(stale);
    let expired_code = watch_receipt_exit(expired);
    let failed_code = watch_receipt_exit(failed);
    let green_code = watch_receipt_exit(green);
    assert(stale_code == 4 && expired_code == 124 && failed_code == 1 && green_code == 0);
}

#[cfg(verus_keep_ghost)]
fn checked_run_keeps_the_trigger_attempt_and_every_complete_job(
    raw: policy::client::run_watch::Run, id: u64, url: &str, n: u64,
)
    requires raw.attempt == n, raw.database_id == id, raw.url@ == url@,
{
    use policy::client::run_watch::checked_jobs;
    let result = checked_jobs(id,Some(n),url,true,raw);
    if let Ok(run) = result {
        assert(run.attempt == n && run.database_id == id && run.workflow_database_id != 0);
        assert(run.event == raw.event && run.head_sha == raw.head_sha && run.head_branch == raw.head_branch);
        assert(run.jobs.len() == raw.jobs.len());
        proof {
            raw.jobs@.to_multiset_ensures();
            run.jobs@.to_multiset_ensures();
            assert forall|i:int| 0 <= i < raw.jobs.len() implies
                run.jobs@.to_multiset().count(#[trigger] raw.jobs@[i]) ==
                    raw.jobs@.to_multiset().count(raw.jobs@[i]) > 0 by {
                assert(raw.jobs@.contains(raw.jobs@[i]));
            }
        }
        assert forall|i:int| 0 < i < run.jobs.len() implies
            run.jobs@[i-1].id() < (#[trigger] run.jobs@[i]).id() by {
            assert(policy::client::run_watch::ordered_at(run.jobs@,i));
        }
    }
}

#[cfg(verus_keep_ghost)]
fn a_different_attempt_precedes_any_job_error(
    raw: policy::client::run_watch::Run, id: u64, url: &str,
)
    requires raw.attempt == 8,
{
    let result = policy::client::run_watch::checked_jobs(id,Some(7),url,true,raw);
    assert(result matches Err(e) && e@ == "GitHub returned a different or invalid workflow run"@);
}

#[cfg(verus_keep_ghost)]
fn both_watch_modes_bind_the_selected_snapshot<'a>(head: &'a str, pr: &'a policy::PrSnapshot<u8>) {
    use policy::client::run_watch::{Target, binding};
    let one = binding(Target::PullRequest(head,pr));
    let two = binding(Target::<u8>::Standalone(Some(head)));
    let three = binding(Target::<u8>::Standalone(None));
    assert(one.0 == Some(head) && one.1.unwrap()@ == pr.branch@ && one.2 == pr.run_pin);
    assert(two == (Some(head),None::<&str>,None::<(u64,u64)>));
    assert(three == (None::<&str>,None::<&str>,None::<(u64,u64)>));
}

#[cfg(verus_keep_ghost)]
fn a_rejected_pin_has_no_receipt_and_precedes_an_unrelated_event(
    run: &policy::client::run_watch::Run, head: &str, branch: &str,
)
    requires run.workflow_database_id == 9, run.attempt == 3, run.event@ == "push"@,
{
    use policy::client::run_watch::record;
    let bad = record(Some((8,3)),run,head,Some(branch));
    assert(bad.run.is_none() && bad.observed.is_none() && bad.outcome.is_none());
    assert(bad.result matches Err(e) && e@ == "selected Actions workflow or attempt changed"@);
    let attempt = record(Some((9,2)),run,head,None);
    assert(attempt.run.is_none() && attempt.result.is_err());
    let trigger = record(Some((9,3)),run,head,Some(branch));
    proof { reveal_strlit("pull_request"); reveal_strlit("push"); }
    assert(trigger.run == Some(run) && trigger.observed.is_none() && trigger.outcome.is_none());
    assert(trigger.result matches Err(e) && e@ == "Actions run does not match the pull request event, branch and head"@);
}

#[cfg(verus_keep_ghost)]
fn only_the_standalone_run_replaces_the_top_level_outcome(
    run: &policy::client::run_watch::Run, head: &str, branch: &str,
)
    requires run.event@ == "pull_request"@, run.head_branch@ == branch@, run.head_sha@ == head@,
        run.status@ == "completed"@, run.conclusion@ == "failure"@,
{
    use policy::client::run_watch::record;
    let own = record(None,run,head,None);
    let pr = record(None,run,head,Some(branch));
    proof { reveal_strlit("failure"); reveal_strlit("success"); }
    assert(own.run == Some(run) && own.observed.unwrap()@ == head@ && own.outcome.unwrap()@ == "failed"@);
    assert(pr.run == Some(run) && pr.observed.is_none() && pr.outcome.is_none());
    assert(pr.result matches Ok(s) && s@ == "failed"@);
}

#[cfg(verus_keep_ghost)]
fn an_unlisted_readback_keeps_the_original_workflow(
    initial:&policy::client::run_watch::Run, last:policy::client::run_watch::Run, pr:bool,
)
    requires initial.database_id == 857, initial.workflow_database_id == 89, initial.attempt == 7,
        initial.status@ == "queued"@, initial.conclusion@ == ""@, initial.head_sha@ == "sha"@,
        initial.event@ == "pull_request"@, initial.head_branch@ == "topic"@,
        last.database_id == 857, last.attempt == 7, last.workflow_database_id == 90,
{
    use policy::client::run_watch::{Run,observe_attempt};
    let publish = |s:u8,h:&str,r:&Run,v:Option<&str>,o:Option<&'static str>| -> (n:u8)
        ensures s == 0 && h@ == "sha"@ && r == initial &&
            (if pr { v.is_none() && o.is_none() } else {
                (v matches Some(t) && t@ == "sha"@) && (o matches Some(t) && t@ == "pending"@)
            }) ==> n == 1,
    { 1 };
    let wait = |s:u8,id:u64| -> (r:(u8,Result<(),String>))
        ensures s == 1 && id == 857 ==> r.0 == 2 && r.1.is_ok(),
    { (2,Ok(())) };
    let read = |s:u8,id:u64,n:Option<u64>| -> (r:(u8,Result<Run,String>))
        ensures s == 2 && id == 857 && n == Some(7u64) ==> r.0 == 3 && r.1 == Ok::<Run,String>(last),
    { (3,Ok(last)) };
    let target = if pr { (Some("sha"),Some("topic"),None) } else { (None,None,None) };
    let (s,r) = observe_attempt(0u8,initial,target,publish,wait,read);
    proof { reveal_strlit("queued"); reveal_strlit("completed"); }
    assert(s == 3);
    assert(r matches Err(e) && e@ == "selected Actions workflow or attempt changed"@);
}

#[cfg(verus_keep_ghost)]
fn first_pin_and_wait_errors_stop_before_readback(
    initial:&policy::client::run_watch::Run, different:bool,
)
    requires initial.workflow_database_id == 89, initial.attempt == 7,
        initial.status@ == "queued"@, initial.conclusion@ == ""@, initial.head_sha@ == "sha"@,
        initial.event@ == "pull_request"@, initial.head_branch@ == "topic"@,
{
    use policy::client::run_watch::{Run,observe_attempt};
    let publish = |_:u8,_:&str,_:&Run,_:Option<&str>,_:Option<&'static str>| -> (n:u8)
        ensures n == 1,
    { 1 };
    let wait = |s:u8,_:u64| -> (r:(u8,Result<(),String>))
        ensures s == 1 ==> r.0 == 2 && (r.1 matches Err(e) && e@ == "wake failed"@),
    { (2,Err("wake failed".to_owned())) };
    let read = |_:u8,_:u64,_:Option<u64>| -> (r:(u8,Result<Run,String>))
        ensures r.0 == 3,
    { (3,Err("unexpected read".to_owned())) };
    let pin = if different { Some((90,7)) } else { Some((89,7)) };
    let (s,r) = observe_attempt(0u8,initial,(Some("sha"),Some("topic"),pin),publish,wait,read);
    proof { reveal_strlit("queued"); reveal_strlit("completed"); }
    if different {
        assert(s == 0 && (r matches Err(e) && e@ == "selected Actions workflow or attempt changed"@));
    } else {
        assert(s == 2 && (r matches Err(e) && e@ == "wake failed"@));
    }
}

#[cfg(verus_keep_ghost)]
fn matching_readback_publishes_terminal_jobs_only_after_the_wake(
    first:&policy::client::run_watch::Run, last:policy::client::run_watch::Run,
)
    requires first.status@ == "in_progress"@, first.conclusion@ == ""@,
        first.workflow_database_id == 89, first.attempt == 7, first.database_id == 857,
        last.workflow_database_id == 89, last.attempt == 7, last.database_id == 857,
        last.status@ == "completed"@, last.conclusion@ == "failure"@, last.head_sha == first.head_sha,
{
    use policy::client::run_watch::{Run,observe_attempt};
    let jobs: Ghost<Seq<policy::client::run_watch::Job>> = Ghost(last.jobs@);
    let publish = |s:u8,h:&str,r:&Run,v:Option<&str>,o:Option<&'static str>| -> (n:u8)
        ensures s == 0 ==> n == 1,
            s == 3 && r.jobs@ == jobs@ && r.conclusion@ == "failure"@ && h@ == first.head_sha@
                && (v matches Some(x) && x@ == first.head_sha@)
                && (o matches Some(x) && x@ == "failed"@) ==> n == 4,
    { if s == 0 { 1 } else { 4 } };
    let wait = |s:u8,id:u64| -> (r:(u8,Result<(),String>))
        ensures s == 1 && id == 857 ==> r.0 == 2 && r.1.is_ok(),
    { (2,Ok(())) };
    let read = |s:u8,id:u64,n:Option<u64>| -> (r:(u8,Result<Run,String>))
        ensures s == 2 && id == 857 && n == Some(7u64) ==> r.0 == 3 && r.1 == Ok::<Run,String>(last),
    { (3,Ok(last)) };
    let (s,r) = observe_attempt(0u8,first,(None,None,None),publish,wait,read);
    proof {
        reveal_strlit("in_progress"); reveal_strlit("completed"); reveal_strlit("pending");
        reveal_strlit("success"); reveal_strlit("failure"); reveal_strlit("failed");
    }
    assert(s == 4 && r.is_ok());
}

#[cfg(verus_keep_ghost)]
fn run_ids_disallow_a_sign_even_when_rust_decodes_the_value() {
    use policy::client::run_watch::run_number;
    let plus = run_number(&[b'+', b'7'], Some(7));
    let zero = run_number(&[b'0'], Some(0));
    let valid = run_number(&[b'0', b'7'], Some(7));
    assert(plus.is_none() && zero.is_none() && valid == Some(7u64));
}

#[cfg(verus_keep_ghost)]
fn run_header_requires_a_trigger(url: &str, head: &str, trigger: &str)
    requires policy::sha_format(head.spec_bytes()), trigger@.len() > 0,
{
    use policy::client::run_watch::valid_run_header;
    proof { reveal_strlit(""); }
    let ok = valid_run_header(3,3,9,1,url,url,trigger,true,head);
    let empty = valid_run_header(3,3,9,1,url,url,"",true,head);
    assert(ok && !empty);
}

#[cfg(verus_keep_ghost)]
fn readback_checks_identity_and_the_full_job_list(
    url: &str, head: &str, jobs: &[policy::client::run_watch::Job], id: u64,
)
    requires policy::sha_format(head.spec_bytes()),
{
    use policy::client::run_watch::{valid_run_header, valid_job_ids};
    proof { reveal_strlit("push"); assert("push"@.len() == 4); }
    let ok = valid_run_header(id,id,1,1,url,url,"push",true,head);
    let missing_attempt = valid_run_header(id,id,1,0,url,url,"push",true,head);
    let missing_workflow = valid_run_header(id,id,0,1,url,url,"push",true,head);
    let bad_branch = valid_run_header(id,id,1,1,url,url,"push",false,head);
    assert(ok && !missing_attempt && !missing_workflow && !bad_branch);
    let accepted = valid_job_ids(jobs);
    assert forall|i: int| 0 < i < jobs.len() && accepted implies
        jobs@[i-1].id() < (#[trigger] jobs@[i]).id() by {
        assert(policy::client::run_watch::ordered_at(jobs@, i));
    }
    if accepted && jobs.len() > 0 { assert(policy::client::run_watch::ordered_at(jobs@, 0)); }
    assert(jobs.len() > 0 && jobs@[0].id() == 0 ==> !accepted);
    assert(jobs.len() == 0 ==> accepted);
}


#[cfg(verus_keep_ghost)]
fn local_reminder_opens_only_the_authorized_store(head: &str) {
    use policy::reminders::{opens_database, reminder_change, visible_reminders, ReminderChange};
    expect_snapshot_true(visible_reminders(0) == 0);
    expect_snapshot_true(visible_reminders(3) == 3);
    expect_snapshot_true(visible_reminders(4) == 3);
    expect_snapshot_true(!opens_database(false, false));
    expect_snapshot_true(opens_database(false, true));
    expect_snapshot_true(opens_database(true, false));
    expect_snapshot_true(opens_database(true, true));
    let kept = reminder_change(Some(head));
    match kept {
        ReminderChange::RememberFirst(value) => { assert(value@ == head@); },
        ReminderChange::Remove => { expect_snapshot_true(false); },
    }
    expect_snapshot_true(matches!(reminder_change(None), ReminderChange::Remove));
}


#[cfg(verus_keep_ghost)]
fn configuration_overrides_and_deadlines_follow_the_command() {
    use policy::{ClientAction, ConfigSource, config_source, client_settings, client_budget, request_limits};
    let missing = || -> (absent: bool) ensures absent, { true };
    expect_snapshot_true(matches!(config_source(false, &ClientAction::Open, false, missing), ConfigSource::Reject));
    expect_snapshot_true(matches!(config_source(true, &ClientAction::Open, true, missing), ConfigSource::Read));
    expect_snapshot_true(matches!(config_source(true, &ClientAction::Open, false, missing), ConfigSource::Initialize));
    expect_snapshot_true(matches!(config_source(true, &ClientAction::RunWatch, false, missing), ConfigSource::Read));
    let status = client_settings(&ClientAction::Snapshot(true), None);
    assert(status.host && status.bind_base && !status.overrides && !status.waiting);
    let merge = client_settings(&ClientAction::MergeWatch, Some(false));
    assert(!merge.host && !merge.bind_base && merge.overrides && merge.waiting);
    let open = client_settings(&ClientAction::Open, Some(true));
    assert(open.host && open.bind_base && open.overrides && !open.waiting);
    let watch = client_settings(&ClientAction::Snapshot(false), None);
    assert(watch.overrides && watch.waiting && watch.bind_base);
    expect_snapshot_true(client_budget(status.waiting, 23, 3) == 12);
    expect_snapshot_true(client_budget(merge.waiting, 23, 3) == 23);
    let both = request_limits(5, 7, Err(1u8), Err(2u8));
    assert(both == Err::<(u64,u64),&str>("invalid watch timeout"));
    let selected = request_limits::<u8>(5, 7, Ok(None), Ok(Some(11)));
    assert(selected == Ok::<(u64,u64),&str>((5,11)));
}

#[cfg(verus_keep_ghost)]
fn one_byte_probe_distinguishes_a_full_file_from_a_truncated_prefix() {
    use policy::{bounded_file, host_path};
    let read = |n: u64| -> (r:Result<Vec<u8>,u8>)
        ensures n == 3 ==> (r matches Ok(v) && v.len() == 3),
    { Ok(vec![0u8, 1u8, 2u8]) };
    let too_long = bounded_file(2, read, 9u8);
    assert(too_long == Err::<Vec<u8>,u8>(9));
    let bad = |_: u64| -> (r:Result<Vec<u8>,u8>) ensures r == Err::<Vec<u8>,u8>(7), { Err(7) };
    let failed = bounded_file(2, bad, 9u8);
    assert(failed == Err::<Vec<u8>,u8>(7));
    let path = host_path(Err(7u8), 9u8);
    assert(path == Err::<(),u8>(7));
    let redirected = host_path(Ok(false), 9u8);
    assert(redirected == Err::<(),u8>(9));
}

#[cfg(verus_keep_ghost)]
fn helper_precedence_and_rejection_use_the_observed_reply() {
    use policy::{credentials, Credentials, helper_success, graphic_token};
    expect_snapshot_true(matches!(credentials::<u8>(None, true, true), Credentials::Inherit));
    expect_snapshot_true(matches!(credentials(Some(1u8), false, false), Credentials::Local));
    let create = credentials(Some(2u8), true, true);
    assert(create == Credentials::Refresh(2u8, "GH_TOKEN"));
    let query = credentials(Some(3u8), false, true);
    assert(query == Credentials::Refresh(3u8, "GITHUB_TOKEN"));
    expect_snapshot_true(!helper_success(None, false, false));
    expect_snapshot_true(!helper_success(Some(0), false, true));
    expect_snapshot_true(!helper_success(Some(0), true, false));
    expect_snapshot_true(helper_success(Some(0), false, false));
    expect_snapshot_true(graphic_token(&[33,126]));
    expect_snapshot_true(!graphic_token(&[33,127]));
    expect_snapshot_true(!graphic_token(&[32,126]));
    expect_snapshot_true(!graphic_token(&[]));
}

#[cfg(verus_keep_ghost)]
fn a_message_separator_does_not_consume_any_part_of_the_body() {
    use policy::body_start;
    let pair: &[u8] = &[13,10,13,10];
    expect_snapshot_true(matches!(body_start(true, pair, false, false), Ok(2)));
    expect_snapshot_true(matches!(body_start(false, pair, false, false), Ok(0)));
    expect_snapshot_true(matches!(body_start(true, &[10,10], false, false), Ok(1)));
    expect_snapshot_true(matches!(body_start(true, &[13], false, false), Ok(0)));
    expect_snapshot_true(body_start(true, &[], true, false).is_err());
    expect_snapshot_true(body_start(false, &[], false, true).is_err());
}

#[cfg(verus_keep_ghost)]
fn verifier_and_mock_exit_before_ordinary_commands() {
    use publication::offline;
    let check = || -> (r: Result<(),u8>) ensures r == Err::<(),u8>(7), { Err(7) };
    let replay = || -> (r: Result<u8,u8>) ensures r == Ok::<u8,u8>(33), { Ok(33) };
    let absent = offline(false, true, 3, check, replay);
    assert(absent.is_none());
    let missing = offline(true, true, 2, check, replay);
    assert(missing == Some((1u8, Some(7u8))));
    let ordinary = offline(true, false, 3, check, replay);
    assert(ordinary == Some((1u8, Some(7u8))));
    let played = offline(true, true, 3, check, replay);
    assert(played == Some((33u8, None::<u8>)));
}

#[cfg(verus_keep_ghost)]
fn publication_retains_the_first_failure_and_progress() {
    use publication::{Progress, publish_step, final_output, finish};
    let zero = || -> (e:u8) ensures e == 7, { 7 };
    let flush = || -> (r:Result<(),u8>) ensures r == Err::<(),u8>(9), { Err(9) };
    let short = publish_step(12, 4, Ok(2), zero, flush);
    assert(short == Progress::<u8>::Continue(6));
    let retry = publish_step(12, 6, Err((true, 4)), zero, flush);
    assert(retry == Progress::<u8>::Continue(6));
    let stopped = publish_step(12, 6, Ok(0), zero, flush);
    assert(stopped == Progress::<u8>::Complete(6, Err(7)));
    let last = publish_step(12, 6, Ok(6), zero, flush);
    assert(last == Progress::<u8>::Complete(12, Err(9)));
    let empty = || -> (r:(usize, Result<(),u8>)) ensures r == (0usize, Ok::<(),u8>(())), { (0, Ok(())) };
    let (total, done, status) = final_output(Some((3, 1, 32)), 0, empty);
    let (code, event) = finish(4, total, done, status);
    assert(code == 2);
    assert(event matches Some(f) && f.business == 4 && f.total == 3 && f.written == 1 && f.error == 32);
    let (len, published, result) = final_output(None, 0, empty);
    let (ok, none) = finish(69, len, published, result);
    assert(ok == 69 && none.is_none());
}

#[cfg(verus_keep_ghost)]
fn cli_setup_and_local_reminder_boundaries() {
    use policy::client::{cli_route, CliRoute, setup, Setup, show_hint, receipt_with_hint, CliOutput};
    use policy::reminders::{store, Store, list_root, Root, list_result};
    expect_snapshot_true(matches!(cli_route("-h", 1), CliRoute::Help));
    expect_snapshot_true(matches!(cli_route("-h", 2), CliRoute::PullRequest));
    expect_snapshot_true(matches!(cli_route("contribution-queue", 3), CliRoute::Queue(1)));
    expect_snapshot_true(matches!(cli_route("pr-reminders", 1), CliRoute::Reminders));
    expect_snapshot_true(matches!(cli_route("run-watch", 3), CliRoute::Run));
    expect_snapshot_true(matches!(setup::<u8,u8>(Err(8), true), Setup::Unavailable));
    expect_snapshot_true(matches!(setup::<u8,u8>(Err(8), false), Setup::JsonError(8)));
    expect_snapshot_true(show_hint("pr-merge-watch", false));
    expect_snapshot_true(!show_hint("pr-open", true));
    expect_snapshot_true(!show_hint("run-watch", false));
    let response = receipt_with_hint(Some(CliOutput {
        exit_code: 69, stdout: "receipt".to_string(), stderr: "first".to_string(),
    }), "hint");
    assert(response matches Some(o) && o.exit_code == 69 && o.stdout@ == "receipt"@
        && o.stderr@ == "first"@ + "hint"@);
    expect_snapshot_true(matches!(list_root(3, false), Root::Invalid));
    expect_snapshot_true(matches!(list_root(3, true), Root::Explicit));
    expect_snapshot_true(matches!(store(false, false, true), Store::Reject));
    expect_snapshot_true(matches!(store(true, true, false), Store::Reject));
    expect_snapshot_true(matches!(store(true, false, false), Store::Existing));
    let (code, error) = list_result::<u8,u8>(Err(11));
    assert(code == 2 && error == Err::<u8,u8>(11));
}
#[cfg_attr(not(verus_keep_ghost), test)]
fn stdout_write_boundaries() {
    use publication::{WriteStep, write_step, publication_exit};
    expect_snapshot_true(matches!(write_step::<u8>(0, 0, Ok(0)), WriteStep::Flush));
    expect_snapshot_true(matches!(write_step::<u8>(12, 4, Ok(0)), WriteStep::WriteZero));
    expect_snapshot_true(matches!(write_step::<u8>(12, 4, Ok(2)), WriteStep::Advance(6)));
    expect_snapshot_true(matches!(write_step::<u8>(12, 4, Ok(8)), WriteStep::Flush));
    expect_snapshot_true(matches!(write_step::<u8>(usize::MAX, usize::MAX - 1, Ok(1)), WriteStep::Flush));
    expect_snapshot_true(matches!(write_step::<u8>(12, 4, Err((true, 8))), WriteStep::Retry));
    expect_snapshot_true(matches!(write_step::<u8>(12, 4, Err((false, 9))), WriteStep::Failed(9)));
    expect_snapshot_true(publication_exit(4, true) == 4);
    expect_snapshot_true(publication_exit(4, false) == 2);
}

#[cfg_attr(not(verus_keep_ghost), test)]
fn gh_completion_retains_errors_and_selects_only_successful_replies() {
    use policy::{CommandReply::*, command_reply};
    expect_snapshot_true(matches!(command_reply(Some(37u16), Some(0), None, true), TransportFailure(error) if error == 37));
    expect_snapshot_true(matches!(command_reply(Some(41u16), None, Some(15), false), TransportFailure(error) if error == 41));
    expect_snapshot_true(matches!(command_reply::<u16>(None, None, Some(9), true), Signal(signal) if signal == 9));
    expect_snapshot_true(matches!(command_reply::<u16>(None, None, None, false), MissingStatus));
    expect_snapshot_true(matches!(command_reply::<u16>(None, Some(1), None, true), Nonzero(code) if code == 1));
    expect_snapshot_true(matches!(command_reply::<u16>(None, Some(u32::MAX), None, false), Nonzero(code) if code == u32::MAX));
    expect_snapshot_true(matches!(command_reply::<u16>(None, Some(0), None, true), CreationUrl));
    expect_snapshot_true(matches!(command_reply::<u16>(None, Some(0), None, false), Json));
}

fn same_run_label(actual: &str, expected: &str) -> (equal: bool)
    ensures equal == (actual@ == expected@),
{ actual.to_string() == expected.to_string() }

#[cfg_attr(not(verus_keep_ghost), test)]
fn run_snapshot_outcome_priorities() {
    expect_snapshot_true(same_run_label(policy::run_watch_outcome(true,true,true), "stale"));
    expect_snapshot_true(same_run_label(policy::run_watch_outcome(false,true,true), "passed"));
    expect_snapshot_true(same_run_label(policy::run_watch_outcome(false,true,false), "failed"));
    expect_snapshot_true(same_run_label(policy::run_watch_outcome(false,false,false), "pending"));
}

#[cfg_attr(not(verus_keep_ghost), test)]
fn branch_rejects_a_lock_component_even_before_another_segment() {
    let name: &[u8] = &[b'x', b'.', b'l', b'o', b'c', b'k', b'/', b'y'];
    proof {
        assert(name@.subrange(1, 6) =~= policy::LOCK_SUFFIX@);
        assert(!policy::branch_byte(name@, 5));
    }
    expect_snapshot_true(!policy::valid_branch(name, false));
    let reserved: &[u8] = &[b'@'];
    let short: &[u8] = &[b'x'];
    proof {
        assert(!policy::branch_byte(reserved@, 0));
        assert forall|i: int| 0 <= i < short.len() implies policy::branch_byte(short@, i) by {
            assert(i == 0);
        }
    }
    expect_snapshot_true(!policy::valid_branch(reserved, false));
    expect_snapshot_true(!policy::valid_branch(short, true));
    expect_snapshot_true(policy::valid_branch(short, false));
}

#[cfg(verus_keep_ghost)]
fn an_unqualified_list_uses_only_the_number() {
    proof { reveal_with_fuel(policy::candidate_rows,2); }
    let rows: &'static [u8] = &[11u8];
    let choice = policy::select_open(Some(rows), None, "topic",
        |_:&u8,_:&'static str| -> Option<&'static str> requires false, { None },
        |_:&u8,key:&'static str| -> (n:Option<u64>) requires key == "number",
            ensures n == Some(17u64), { Some(17) });
    assert(choice == Ok::<_,&str>(policy::OpenCandidate::Reuse(17)));
}

#[cfg(verus_keep_ghost)]
fn a_later_fork_does_not_replace_the_selected_number() {
    proof {
        reveal_strlit("/headRepositoryOwner/login"); reveal_strlit("/headRefName");
        reveal_strlit("mine"); reveal_strlit("other"); reveal_strlit("topic");
        reveal_with_fuel(policy::candidate_rows,3);
    }
    let text = |row:&u8,k:&'static str| -> (v:Option<&'static str>)
        ensures v == Some(if k@ == "/headRefName"@ { "topic" } else if *row == 1 { "mine" } else { "other" }),
    {
        Some(if policy::same_text(k,"/headRefName") { "topic" } else if *row == 1 { "mine" } else { "other" })
    };
    let rows: &'static [u8] = &[1u8,2u8];
    let choice = policy::select_open(Some(rows),Some("mine"),"topic",text,
        |row:&u8,_:&'static str| -> (n:Option<u64>) requires *row == 1, ensures n == Some(if *row == 1 { 42u64 } else { 43u64 }),
            { Some(if *row == 1 { 42 } else { 43 }) });
    assert(choice == Ok::<_,&str>(policy::OpenCandidate::Reuse(42)));
}

#[cfg(verus_keep_ghost)]
fn a_malformed_tail_wins_over_prior_ambiguity() {
    proof {
        reveal_strlit("/headRepositoryOwner/login"); reveal_strlit("/headRefName");
        reveal_strlit("mine"); reveal_strlit("other");
        reveal_with_fuel(policy::candidate_rows,4);
    }
    let rows: &'static [u8] = &[1u8,1u8,2u8];
    let result = policy::select_open(Some(rows),Some("mine"),"mine",
        |row:&u8,k:&'static str| -> (v:Option<&'static str>)
            ensures v == if *row == 1 { Some("mine") }
                else if k@ == "/headRepositoryOwner/login"@ { Some("other") } else { None },
        {
            if *row == 1 { Some("mine") }
            else if policy::same_text(k,"/headRepositoryOwner/login") { Some("other") } else { None }
        },
        |_:&u8,_:&'static str| -> Option<u64> { None });
    assert(result == Err::<policy::OpenCandidate,_>("invalid remote field /headRefName"));
}

#[cfg_attr(not(verus_keep_ghost), test)]
fn opening_requires_one_valid_candidate_or_an_empty_list() {
    expect_snapshot_true(matches!(policy::open_candidate(0, None), Ok(policy::OpenCandidate::Create)));
    expect_snapshot_true(matches!(policy::open_candidate(1, Some(1)), Ok(policy::OpenCandidate::Reuse(1))));
    expect_snapshot_true(matches!(policy::open_candidate(1, Some(2147483647)), Ok(policy::OpenCandidate::Reuse(2147483647))));
    expect_snapshot_true(matches!(policy::open_candidate(1, Some(0)), Err(_)));
    expect_snapshot_true(matches!(policy::open_candidate(1, Some(2147483648)), Err(_)));
    expect_snapshot_true(matches!(policy::open_candidate(1, None), Err(_)));
    expect_snapshot_true(matches!(policy::open_candidate(2, Some(42)), Err(_)));
}

#[cfg_attr(not(verus_keep_ghost), test)]
fn creation_receipt_requires_the_configured_repository_and_decimal_suffix() {
    // https://github.com/o/r/pull/042
    let url: &[u8] = &[
        104, 116, 116, 112, 115, 58, 47, 47, 103, 105, 116, 104, 117, 98, 46, 99, 111,
        109, 47, 111, 47, 114, 47, 112, 117, 108, 108, 47, 48, 52, 50,
    ];
    let repository: &[u8] = &[111, 47, 114];
    let fork: &[u8] = &[111, 47, 115];
    let signed: &[u8] = &[43, 52, 50];
    let maximum: &[u8] = &[50, 49, 52, 55, 52, 56, 51, 54, 52, 55];
    let too_large: &[u8] = &[50, 49, 52, 55, 52, 56, 51, 54, 52, 56];
    proof {
        let host_end = 19int;
        let repo_end = 22int;
        let number_start = 28int;
        assert(policy::GITHUB_URL@.len() == host_end);
        assert(policy::PULL_PATH@.len() == 6);
        assert(url@.subrange(0, host_end) =~= policy::GITHUB_URL@);
        assert(url@.subrange(host_end, repo_end) =~= repository@);
        assert(url@.subrange(repo_end, number_start) =~= policy::PULL_PATH@);
        assert(fork@[2] == 115 && url@[21] == 114);
        assert(url@.skip(number_start) =~= seq![48u8, 52u8, 50u8]);
        assert(policy::pr_decimal(url@.skip(number_start)) == 42) by {
            reveal_with_fuel(policy::pr_decimal, 4);
        }
        assert(policy::creation_number_spec(url@, repository@) == Some(42u64));
        assert(policy::creation_number_spec(url@, fork@) == None::<u64>);
        assert(policy::pr_decimal(signed@) == 2147483648) by {
            reveal_with_fuel(policy::pr_decimal, 4);
        }
        assert(policy::pr_decimal(maximum@) == 2147483647) by {
            reveal_with_fuel(policy::pr_decimal, 11);
        }
        assert(policy::pr_decimal(too_large@) == 2147483648) by {
            reveal_with_fuel(policy::pr_decimal, 11);
        }
        assert(signed@.skip(0) =~= signed@);
        assert(maximum@.skip(0) =~= maximum@);
        assert(too_large@.skip(0) =~= too_large@);
    }
    expect_snapshot_true(matches!(policy::creation_number(Some(url), repository), Ok(42)));
    expect_snapshot_true(matches!(policy::creation_number(Some(url), fork), Err(_)));
    expect_snapshot_true(matches!(policy::creation_number(None, repository), Err(_)));
    expect_snapshot_true(matches!(policy::parse_pr_number(signed, 0), None));
    expect_snapshot_true(matches!(policy::parse_pr_number(maximum, 0), Some(2147483647)));
    expect_snapshot_true(matches!(policy::parse_pr_number(too_large, 0), None));
}

#[cfg_attr(not(verus_keep_ghost), test)]
fn open_readback_checks_identity_before_preserving_a_stale_snapshot() {
    proof {
        reveal_strlit("a"); reveal_strlit("b");
        reveal_strlit("passed"); reveal_strlit("closed"); reveal_strlit("stale");
        reveal_strlit("OPEN"); reveal_strlit("MERGED");
        assert("a"@[0] == 'a'); assert("b"@[0] == 'b');
        assert("passed"@[0] == 'p'); assert("closed"@[0] == 'c');
        assert("stale"@[0] == 's');
        assert("OPEN"@.len() == 4); assert("MERGED"@.len() == 6);
    }
    proof {
        reveal_strlit("conflict");
        assert("conflict"@.len() == 8);
    }
    expect_snapshot_true(matches!(policy::accept_open_readback("a","a","a","a","conflict","OPEN",false,false), Ok(false)));
    expect_snapshot_true(policy::open_conflict("OPEN", "CONFLICTING", false));
    expect_snapshot_true(!policy::open_conflict("OPEN", "CONFLICTING", true));
    expect_snapshot_true(matches!(policy::accept_open_readback("a","b","a","a","stale","MERGED",true,false), Err(_)));
    expect_snapshot_true(matches!(policy::accept_open_readback("a","a","b","a","closed","MERGED",true,false), Err(_)));
    expect_snapshot_true(matches!(policy::accept_open_readback("a","a","a","a","stale","OPEN",true,false), Ok(false)));
    expect_snapshot_true(matches!(policy::accept_open_readback("a","a","a","a","closed","MERGED",true,false), Ok(false)));
    expect_snapshot_true(matches!(policy::accept_open_readback("a","a","a","a","passed","MERGED",true,false), Err(_)));
    expect_snapshot_true(matches!(policy::accept_open_readback("a","a","a","a","passed","OPEN",true,false), Err(_)));
    expect_snapshot_true(matches!(policy::accept_open_readback("a","a","a","a","passed","OPEN",true,true), Ok(true)));
}

#[cfg_attr(not(verus_keep_ghost), test)]
fn conflicting_base_change_keeps_failure_exit() {
    expect_snapshot_true(!policy::report_base_change("OPEN", "h", "h", "base", "next", "conflict"));
    expect_snapshot_true(!policy::report_base_change("OPEN", "h", "h", "base", "next", "failed"));
    proof {
        reveal_strlit("opened"); reveal_strlit("existing"); reveal_strlit("passed");
        reveal_strlit("failed"); reveal_strlit("closed"); reveal_strlit("conflict");
        reveal_strlit("changed"); reveal_strlit("pending"); reveal_strlit("stale");
        assert("conflict"@[0] == 'c'); assert("existing"@[0] == 'e');
        assert("changed"@[0] == 'c'); assert("conflict"@.len() == 8);
        assert("changed"@.len() == 7); assert("opened"@.len() == 6);
        assert("existing"@.len() == 8); assert("passed"@.len() == 6);
        assert("failed"@.len() == 6); assert("closed"@.len() == 6);
        assert("pending"@.len() == 7); assert("stale"@.len() == 5);
    }
    expect_snapshot_true(policy::outcome_exit("conflict") == 1);
    expect_snapshot_true(policy::outcome_exit("changed") == 3);
    expect_snapshot_true(policy::outcome_exit("stale") == 4);
}

#[cfg(verus_keep_ghost)]
fn merge_readback_preserves_deadline_and_history_boundaries() {
    expect_snapshot_true(policy::wait_charge(60, 0) == 60);
    expect_snapshot_true(policy::wait_charge(60, 59) == 1);
    expect_snapshot_true(policy::wait_charge(60, 60) == 0);
    expect_snapshot_true(policy::wait_charge(60, u128::MAX) == 0);
    expect_snapshot_true(policy::readback_step(false, false, 0, 70, 0).is_none());
    expect_snapshot_true(policy::readback_step(true, false, 70, 70, 0).is_none());
    expect_snapshot_true(policy::readback_step(true, false, 71, 70, 0).is_none());
    expect_snapshot_true(matches!(policy::readback_step(true, false, 69, 70, 0), Some((1,1))));
    expect_snapshot_true(matches!(policy::readback_step(true, true, 70, 0, u64::MAX),
        Some((u64::MAX,1))));
}

#[cfg(verus_keep_ghost)]
fn only_one_matching_remote_can_authorize_a_sync() {
    proof { reveal_strlit(""); reveal_strlit("updated"); }
    let schema = Some("chrono-worktree-config/v3");
    expect_snapshot_true(matches!(policy::sync_remote(schema, Some(Some(false)), None), Ok(None)));
    expect_snapshot_true(policy::sync_remote(schema, Some(None), Some(("origin", true))).is_err());
    expect_snapshot_true(policy::sync_remote(schema, None, Some(("origin", true))).is_ok());
    expect_snapshot_true(policy::sync_program(true, true, Some("tool")).is_none());
    expect_snapshot_true(policy::sync_program(false, false, None).is_none());
    expect_snapshot_true(policy::sync_program(true, false, None).is_some());
    expect_snapshot_true(policy::sync_report(None, Some("clean")).is_err());
    expect_snapshot_true(policy::sync_report(Some("updated"), Some("")).is_err());
}

#[cfg_attr(not(verus_keep_ghost), test)]
fn waiting_for_a_merge_observes_open_closed_merged_and_replaced_heads() {
    let pending = policy::merge_observation(false, true, false);
    let closed = policy::merge_observation(false, false, false);
    let merged = policy::merge_observation(false, false, true);
    let stale = policy::merge_observation(true, false, true);
    proof {
        reveal_strlit("opened"); reveal_strlit("existing"); reveal_strlit("passed");
        reveal_strlit("failed"); reveal_strlit("closed"); reveal_strlit("conflict");
        reveal_strlit("pending"); reveal_strlit("changed"); reveal_strlit("stale");
        assert("opened"@[0] == 'o'); assert("existing"@[0] == 'e');
        assert("passed"@[1] == 'a'); assert("pending"@[1] == 'e');
        assert("closed"@[1] == 'l'); assert("changed"@[1] == 'h');
        assert("conflict"@[1] == 'o'); assert("failed"@[0] == 'f');
        assert("stale"@[0] == 's');
    }
    expect_snapshot_true(policy::outcome_exit(pending) == 3);
    expect_snapshot_true(policy::outcome_exit(closed) == 1);
    expect_snapshot_true(policy::outcome_exit(merged) == 0);
    expect_snapshot_true(policy::outcome_exit(stale) == 4);
    proof {
        reveal_strlit("dev"); reveal_strlit("topic");
        assert("dev"@[0] == 'd'); assert("topic"@[0] == 't');
    }
    expect_snapshot_true(policy::sync_after_merge(merged, "dev", "dev", true, false));
    expect_snapshot_true(!policy::sync_after_merge(stale, "dev", "dev", true, false));
    expect_snapshot_true(!policy::sync_after_merge(pending, "dev", "dev", true, false));
    expect_snapshot_true(!policy::sync_after_merge(closed, "dev", "dev", true, false));
    expect_snapshot_true(!policy::sync_after_merge(merged, "topic", "dev", true, false));
    expect_snapshot_true(!policy::sync_after_merge(merged, "dev", "dev", false, false));
    expect_snapshot_true(!policy::sync_after_merge(merged, "dev", "dev", true, true));
}

#[cfg_attr(not(verus_keep_ghost), test)]
fn reminders_end_at_the_recorded_second() {
    let deadline = policy::reminder_deadline(1_000);
    expect_snapshot_true(matches!(deadline, Some(2_593_000)));
    expect_snapshot_true(!policy::reminder_expired(2_593_000, 2_592_999));
    expect_snapshot_true(policy::reminder_expired(2_593_000, 2_593_000));
    expect_snapshot_true(policy::reminder_expired(2_593_000, 2_593_001));
    expect_snapshot_true(matches!(policy::reminder_deadline(i64::MAX), None));
}

#[cfg_attr(not(verus_keep_ghost), test)]
fn snapshot_outcome_priority_is_proved() {
    let stale = policy::snapshot_outcome(true, true, true, true);
    let closed = policy::snapshot_outcome(false, true, true, true);
    let failed = policy::snapshot_outcome(false, false, true, true);
    let pending = policy::snapshot_outcome(false, false, false, true);
    let passed = policy::snapshot_outcome(false, false, false, false);
    assert(matches!(stale, policy::SnapshotOutcome::Stale));
    assert(matches!(closed, policy::SnapshotOutcome::Closed));
    assert(matches!(failed, policy::SnapshotOutcome::Failed));
    assert(matches!(pending, policy::SnapshotOutcome::Pending));
    assert(matches!(passed, policy::SnapshotOutcome::Passed));
}

#[cfg_attr(not(verus_keep_ghost), test)]
fn snapshot_input_boundaries_are_proved() {
    let valid = [48u8; 40];
    let uppercase = [65u8; 40];
    let short = [48u8; 39];
    expect_snapshot_true(policy::valid_sha(&valid));
    assert(uppercase@[0] == 65);
    assert(!policy::sha_byte(uppercase@[0]));
    expect_snapshot_true(!policy::valid_sha(&uppercase));
    expect_snapshot_true(!policy::valid_sha(&short));
    expect_snapshot_true(policy::valid_pr_state("OPEN"));
    expect_snapshot_true(policy::valid_pr_state("CLOSED"));
    expect_snapshot_true(policy::valid_pr_state("MERGED"));
    proof {
        reveal_strlit("MERGED");
        reveal_strlit("OPEN");
        assert("MERGED"@.len() != "OPEN"@.len());
        assert("MERGED"@ != "OPEN"@);
    }
    expect_snapshot_true(policy::pull_request_merged("MERGED"));
    expect_snapshot_true(!policy::pull_request_merged("OPEN"));
    expect_snapshot_true(policy::record_pr_observation(false, false));
    expect_snapshot_true(policy::record_pr_observation(false, true));
    expect_snapshot_true(policy::record_pr_observation(true, true));
    expect_snapshot_true(!policy::record_pr_observation(true, false));
}

fn snapshot_branch_oid_expectations(
    pr_base: &str, pr_head: &str, live_base: &str, live_head: &str, invalid: &str,
)
    requires
        policy::sha_format(live_base.spec_bytes()),
        policy::sha_format(live_head.spec_bytes()),
        !policy::sha_format(invalid.spec_bytes()),
{
    proof {
        reveal_strlit("OPEN");
        reveal_strlit("CLOSED");
        reveal_strlit("MERGED");
        assert("CLOSED"@.len() != "OPEN"@.len());
        assert("MERGED"@.len() != "OPEN"@.len());
    }
    let open = policy::snapshot_branch_oids("OPEN", pr_base, pr_head, Some(live_base), Some(live_head));
    expect_branch_oids(open, live_base, live_head);
    let closed = policy::snapshot_branch_oids("CLOSED", pr_base, pr_head, Some(live_base), Some(live_head));
    expect_branch_oids(closed, pr_base, pr_head);
    let merged = policy::snapshot_branch_oids("MERGED", pr_base, pr_head, None, Some(invalid));
    expect_branch_oids(merged, pr_base, pr_head);

    let no_refs = policy::snapshot_branch_oids("OPEN", pr_base, pr_head, None, None);
    expect_branch_oid_error(no_refs, "invalid remote field /baseRef/target/oid");
    let no_head = policy::snapshot_branch_oids("OPEN", pr_base, pr_head, Some(invalid), None);
    expect_branch_oid_error(no_head, "invalid remote field /headRef/target/oid");
    let malformed_head = policy::snapshot_branch_oids("OPEN", pr_base, pr_head, Some(live_base), Some(invalid));
    expect_branch_oid_error(malformed_head, "invalid live branch SHA");
}

fn expect_branch_oids(actual: Result<(&str, &str), &str>, expected_base: &str, expected_head: &str)
    requires match actual {
        Ok((base, head)) => base@ == expected_base@ && head@ == expected_head@,
        Err(_) => false,
    },
{
    match actual {
        Ok((base, head)) => {
            expect_snapshot_true(!policy::observed_head_is_stale(base, expected_base));
            expect_snapshot_true(!policy::observed_head_is_stale(head, expected_head));
        },
        Err(_) => panic!(),
    }
}

fn expect_branch_oid_error(actual: Result<(&str, &str), &str>, expected: &str)
    requires match actual { Ok(_) => false, Err(error) => error@ == expected@ },
{
    match actual {
        Ok(_) => panic!(),
        Err(error) => expect_snapshot_true(!policy::observed_head_is_stale(error, expected)),
    }
}

fn expect_snapshot_true(actual: bool)
    requires actual,
{
    if !actual {
        panic!();
    }
}

}

#[cfg(not(verus_keep_ghost))]
#[test]
fn snapshot_branch_oids_use_the_expected_github_fields() {
    snapshot_branch_oid_expectations(
        "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
        "cccccccccccccccccccccccccccccccccccccccc",
        "dddddddddddddddddddddddddddddddddddddddd",
        "invalid",
    );
}

#[cfg(not(verus_keep_ghost))]
#[test]
fn rust_snapshot_classification_covers_all_provider_states() {
    use chrono_pr::verified_snapshot::{
        CheckClass, SnapshotOutcome, check_class_label, classify_check, snapshot_outcome,
        snapshot_outcome_label,
    };

    for state in ["SUCCESS"] {
        assert_eq!(classify_check(state), CheckClass::Passed);
    }
    for state in [
        "MISSING",
        "QUEUED",
        "IN_PROGRESS",
        "WAITING",
        "REQUESTED",
        "PENDING",
        "EXPECTED",
    ] {
        assert_eq!(classify_check(state), CheckClass::Pending, "{state}");
    }
    for state in [
        "FAILURE",
        "ERROR",
        "CANCELLED",
        "TIMED_OUT",
        "ACTION_REQUIRED",
        "STARTUP_FAILURE",
        "STALE",
        "NEUTRAL",
        "SKIPPED",
    ] {
        assert_eq!(classify_check(state), CheckClass::Failed, "{state}");
    }
    for state in ["success", "unknown", ""] {
        assert_eq!(classify_check(state), CheckClass::Unknown, "{state:?}");
    }
    assert_eq!(check_class_label(CheckClass::Passed), "passed");
    assert_eq!(check_class_label(CheckClass::Pending), "pending");
    assert_eq!(check_class_label(CheckClass::Failed), "failed");
    assert_eq!(check_class_label(CheckClass::Unknown), "unknown");
    for (flags, expected) in [
        ((true, true, true, true), SnapshotOutcome::Stale),
        ((false, true, true, true), SnapshotOutcome::Closed),
        ((false, false, true, true), SnapshotOutcome::Failed),
        ((false, false, false, true), SnapshotOutcome::Pending),
        ((false, false, false, false), SnapshotOutcome::Passed),
    ] {
        assert_eq!(
            snapshot_outcome(flags.0, flags.1, flags.2, flags.3),
            expected
        );
    }
    assert_eq!(snapshot_outcome_label(SnapshotOutcome::Stale), "stale");
    assert_eq!(snapshot_outcome_label(SnapshotOutcome::Closed), "closed");
    assert_eq!(snapshot_outcome_label(SnapshotOutcome::Failed), "failed");
    assert_eq!(snapshot_outcome_label(SnapshotOutcome::Pending), "pending");
    assert_eq!(snapshot_outcome_label(SnapshotOutcome::Passed), "passed");
}

#[cfg(not(verus_keep_ghost))]
#[test]
fn rust_snapshot_input_validation_covers_provider_boundaries() {
    use chrono_pr::verified_snapshot::{valid_pr_state, valid_sha_text};

    assert!(valid_sha_text("0123456789abcdef0123456789abcdef01234567"));
    assert!(!valid_sha_text("0123456789ABCDEF0123456789abcdef01234567"));
    assert!(!valid_sha_text("0123456789abcdef0123456789abcdef0123456"));
    for state in ["OPEN", "CLOSED", "MERGED"] {
        assert!(valid_pr_state(state), "{state}");
    }
    for state in ["open", "UNKNOWN", ""] {
        assert!(!valid_pr_state(state), "{state:?}");
    }
}

verus! {
fn shipped_source_builder() -> (source: &'static str) {
    include_str!("../../../.chrono-harness/build-release.sh")
}

fn shipped_release_plan() -> (source: &'static str) {
    include_str!("../../../.github/release/plan.py")
}

fn shipped_release_publish() -> (source: &'static str) {
    include_str!("../../../.github/release/publish.py")
}

fn shipped_release_command() -> (source: &'static str) {
    include_str!("../../../.github/release/release_command.py")
}

fn shipped_release_test_plan() -> (source: &'static str) {
    include_str!("../../../.github/release/test_plan.py")
}

fn shipped_offline_archive() -> &'static [u8] {
    include_bytes!("contribution_queue_contract/contract.py")
}

fn shipped_offline_entry() -> &'static str {
    include_str!("contribution_queue_contract/launcher/__main__.py")
}

fn shipped_offline_build_script() -> &'static str {
    include_str!("contribution_queue_contract/launcher/build.rs")
}

fn shipped_check_launchers() -> &'static str {
    concat!(include_str!("../../../check.sh"), "\0", include_str!("../../../.chrono-harness/native-check.sh"))
}

// Bind the independently tested sh adapter to the exact producer dispatch.
// serde_json and sha2 supply the configuration fields and SHA-256 observation.
fn linked_scratch_binding(directory: &String, program: &String, no_args: bool,
    digest: &String) -> (ok: bool)
    ensures ok == (directory@ == "target/native-checks"@
               && program@ == ".chrono-harness/maintain-linked.sh"@
               && no_args
               && digest@ == "7ec799a3178be0d8fae49e60a25c99a4f32a5e7650e76a75278cc3c68de42a44"@)
{
    *directory == "target/native-checks".to_string()
        && *program == ".chrono-harness/maintain-linked.sh".to_string()
        && no_args
        && *digest == "7ec799a3178be0d8fae49e60a25c99a4f32a5e7650e76a75278cc3c68de42a44".to_string()
}

fn linked_scratch_adapter() -> &'static str {
    include_str!("../../../.chrono-harness/maintain-linked.sh")
}
}

#[cfg(not(verus_keep_ghost))]
#[test]
fn worker_selects_the_exercised_linked_scratch_adapter() {
    use sha2::{Digest, Sha256};
    let config: serde_json::Value =
        serde_json::from_str(include_str!("../../../.chrono-harness/worktree.json")).unwrap();
    let op = &config["linked_scratch_maintenance"];
    let directory = op["directory"].as_str().unwrap().to_owned();
    let program = op["program"].as_str().unwrap().to_owned();
    let no_args = op["args"].as_array().unwrap().is_empty();
    let digest = Sha256::digest(linked_scratch_adapter().as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    assert!(linked_scratch_binding(
        &directory, &program, no_args, &digest
    ));
    assert!(!linked_scratch_binding(
        &directory, &program, false, &digest
    ));
    assert!(!linked_scratch_binding(
        &directory,
        &program,
        no_args,
        &String::new()
    ));
    assert!(!linked_scratch_binding(
        &program, &program, no_args, &digest
    ));
    assert!(!linked_scratch_binding(
        &directory, &directory, no_args, &digest
    ));
}

#[cfg(not(verus_keep_ghost))]
fn launcher_digest(source: impl AsRef<[u8]>) -> String {
    use sha2::{Digest, Sha256};

    Sha256::digest(source)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

#[cfg(not(verus_keep_ghost))]
fn assert_offline_input(path: &str, source: &[u8], expected: &str) {
    let suite =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/contribution_queue_contract");
    assert_eq!(launcher_digest(source), expected, "{path}: replayed input");
    let deployed = std::fs::read(suite.join(path)).unwrap();
    assert!(
        deployed == source,
        "{path}: deployed bytes differ from compiled input"
    );
}

// #454 ran this archive on both hosts. The entry digest is from its __main__.py member.
#[cfg(not(verus_keep_ghost))]
#[test]
fn offline_archive_matches_the_dual_platform_replay() {
    assert_offline_input(
        "contract.py",
        shipped_offline_archive(),
        "d33a5d8baecd282e2c1ed5a6f7be1df1cea6f5c8ee99f38bcb44840c65e60aa6",
    );
}

#[cfg(not(verus_keep_ghost))]
#[test]
fn offline_entry_matches_the_replayed_archive_member() {
    assert_offline_input(
        "launcher/__main__.py",
        shipped_offline_entry().as_bytes(),
        "fb259c863e231c0fbee4586481f785fc1f1ea7e52b9534e4753c6f1fd4fdf5ad",
    );
}

// #437 recorded this input in the Cargo dep-info for the macOS ABI replay.
#[cfg(not(verus_keep_ghost))]
#[test]
fn offline_build_script_matches_the_macos_abi_replay() {
    assert_offline_input(
        "launcher/build.rs",
        shipped_offline_build_script().as_bytes(),
        "3b5ffaa2ad13f9e123361072e282733b8ab5398e48d24575e9c7ae8d769494a7",
    );
}

// The packaged old/new command replay records this exact pair on both registered runners.
#[cfg(not(verus_keep_ghost))]
#[test]
fn deployed_check_launchers_match_the_replayed_pair() {
    assert_eq!(
        launcher_digest(shipped_check_launchers()),
        "0fecdc395a18b7609cd73911e66e673917b6053469fdef719fa1060a3404b3d5"
    );
}

#[cfg(verus_keep_ghost)]
verus! {
fn first_marker_wins(text: &[u8], first: usize, second: usize)
    requires
        first < second,
        policy::prefix_at(text@, first as int, " (os error ".spec_bytes()),
        policy::prefix_at(text@, second as int, " (os error ".spec_bytes()),
        forall|i: int| 0 <= i < first ==> !(#[trigger] policy::prefix_at(text@, i, " (os error ".spec_bytes())),
{
    let end = policy::reason_end(text);
    assert(end == first && end < second);
}

fn public_check_failures_and_source() {
    use check_command::{route, after_install, check_source, Entry};
    let worker = route(true, &[51u8], 0, false, false);
    let scratch = route(false, &[48u8,51u8], 1, true, false);
    let local = route(false, &[], 0, false, false);
    let usage = route(false, &[53u8], 2, false, true);
    assert(worker.0 && worker.1 is None);
    assert(!scratch.0 && scratch.1 == Some(Entry::Scratch));
    assert(!local.0 && local.1 == Some(Entry::Local));
    assert(!usage.0 && usage.1 == Some(Entry::Usage));
    let absent = || -> (o: Option<u8>) ensures o is None, { None };
    let present = || -> (o: Option<u8>) ensures o == Some(42u8), { Some(42u8) };
    let check = |path: u8| -> (code: u8) ensures code == path, { path };
    let stopped = after_install(37, absent, check);
    let missing = after_install(0, absent, check);
    let checked = after_install(0, present, check);
    assert(stopped == Ok::<u8,u8>(37));
    assert(missing == Err::<u8,u8>(1));
    assert(checked == Ok::<u8,u8>(42));
    let default = check_source(None, false, 7u8);
    let empty = check_source(Some(0u8), true, 7u8);
    let explicit = check_source(Some(8u8), false, 7u8);
    assert(default == 7 && empty == 7 && explicit == 8);
}

fn child_exit_and_command_failure_checkpoints() {
    use check_process::{child_status, command_failure};
    let normal = child_status(Some(37), Some(9));
    let signal = child_status(None, Some(9));
    let unknown = child_status(None, None);
    assert(normal == 37 && signal == 137 && unknown == 128);

    let name: &[u8] = &[99u8, 255u8];
    let file: &[u8] = &[46u8, 47u8, 99u8];
    assert(!name@.contains(47u8));
    assert(file@[1] == 47u8);
    let bare = command_failure(name, true, false, true);
    let replace = command_failure(name, true, true, true);
    let path = command_failure(file, true, false, true);
    let legacy = command_failure(file, true, true, true);
    let denied = command_failure(name, false, true, false);
    assert(bare.0 is Command && bare.1 == 127);
    assert(replace.0 is Exec && replace.1 == 127);
    assert(path.0 is Path && path.1 == 127);
    assert(legacy.0 is FromCwd && legacy.1 == 1);
    assert(denied.0 is FromCwd && denied.1 == 126);
}

fn native_command_inputs_and_receipt_checkpoints() {
    use check_command::{checked_output, native_inputs, Missing};
    use check_process::{child_environment, portable_receipt};
    let a = native_inputs(None::<u8>, None);
    let b = native_inputs(Some(7u8), None);
    let c = native_inputs(Some(7u8), Some(true));
    assert(a matches Err(Missing::Scratch));
    assert(b matches Err(Missing::Mode));
    assert(c == Ok::<(u8,bool),Missing>((7u8,true)));
    let linux = child_environment(true, false, 7u8);
    let offline = child_environment(false, true, 7u8);
    assert(linux == (None::<u8>, None::<&str>));
    assert(offline == (Some(7u8), Some("true")));
    let rejected = checked_output(37, 8u8);
    let selected = checked_output(0, 7u8);
    assert(rejected == Err::<u8,u8>(1) && selected == Ok::<u8,u8>(7));
    let yes = || -> (r:bool) ensures r, { true };
    let no = || -> (r:bool) ensures !r, { false };
    let valid = portable_receipt(false, 1, true, no, yes, yes);
    let sent = portable_receipt(false, 1, true, yes, yes, yes);
    let output = portable_receipt(false, 1, false, no, yes, yes);
    let tail = portable_receipt(false, 1, true, no, no, yes);
    let calls = portable_receipt(false, 1, true, no, yes, no);
    let legacy = portable_receipt(true, 0, false, yes, no, yes);
    let legacy_calls = portable_receipt(true, 0, false, yes, no, no);
    assert(valid == 0 && sent == 1 && output == 1 && tail == 1 && calls == 1);
    assert(legacy == 0 && legacy_calls == 1);
}

#[cfg(verus_keep_ghost)]
fn build_launcher_forwards_the_prefix_and_only_recognizes_major_three() {
    use release_build::{build, outcome};
    let three: &[u8] = &[51u8];
    let longer: &[u8] = &[51u8, 50u8];
    let bytes = |s: &u8| -> (b: &[u8])
        ensures b == if *s == 6 { three } else { longer },
    { if *s == 6 { three } else { longer } };
    let run = |args: &[u8], old: bool| -> (r: Result<i32, u8>)
        ensures r == if args.len() != 5 { Err(if old { 7u8 } else { 8u8 }) }
            else if args@[0] != 1 || args@[1] != 2 || args@[2] != 3
                || args@[3] != 4 || args@[4] != 5 { Err(9u8) }
            else { Ok(if old { 37i32 } else { 0i32 }) },
    {
        if args.len() != 5 { Err(if old { 7 } else { 8 }) }
        else if args[0] != 1 || args[1] != 2 || args[2] != 3
            || args[3] != 4 || args[4] != 5 { Err(9) }
        else { Ok(if old { 37 } else { 0 }) }
    };
    let old = outcome(build(&[1u8,2,3,4,5,6], bytes, run));
    let other = outcome(build(&[1u8,2,3,4,5,7], bytes, run));
    let missing = outcome(build(&[], bytes, run));
    let short = outcome(build(&[6u8], bytes, run));
    assert(old == (37i32, None::<u8>) && other == (0i32, None::<u8>));
    assert(missing == (2i32, Some(8u8)) && short == (2i32, Some(7u8)));
}

fn launcher_rejects_incomplete_or_unknown_invocations_and_forwards_the_suffix() {
    use checkout_launcher::dispatch;
    let run = |kind: &u8, entry: &u8, major: &u8, rest: &[u8]| -> (code: u8)
        ensures code == if *kind != 1 || *entry != 2 || *major != 3 { 99u8 }
            else if rest.len() == 0 { 0u8 }
            else if rest.len() == 2 && rest@[0] == 4 && rest@[1] == 5 { 37u8 }
            else { 98u8 },
    {
        if *kind != 1 || *entry != 2 || *major != 3 { 99 }
        else if rest.is_empty() { 0 }
        else if rest.len() == 2 && rest[0] == 4 && rest[1] == 5 { 37 }
        else { 98 }
    };
    let short = dispatch(&[1u8, 2], true, false, run);
    let invalid = dispatch(&[1u8, 2, 3], false, false, run);
    let public = dispatch(&[1u8, 2, 3], false, true, run);
    let native = dispatch(&[1u8, 2, 3, 4, 5], true, false, run);
    assert(short == 2 && invalid == 2 && public == 0 && native == 37);
}

fn native_check_modes_and_first_failure_are_preserved() {
    use self::check_command::{Entry, Progress, Step};
    let launcher = checkout_launcher::supported(true, false);
    let unknown = checkout_launcher::supported(false, false);
    let observed = command_mocks::was_final_failure(false, true);
    assert(launcher && !unknown && observed);
    let observed_2 = check_command::public_mode(0, false, false);
    assert(observed_2 == Entry::Local);
    let observed_3 = check_command::public_mode(1, false, true);
    assert(observed_3 == Entry::Scratch);
    let observed_4 = check_command::public_mode(1, true, false);
    assert(observed_4 == Entry::Scratch);
    let observed_5 = check_command::public_mode(2, true, false);
    assert(observed_5 == Entry::Usage);
    let observed_6 = check_command::first(true);
    assert(observed_6 == Step::Linux);
    let observed_7 = check_command::first(false);
    assert(observed_7 == Step::Metadata);
    let observed_8 = check_command::after(true, Step::Linux, 0);
    assert(observed_8 == Progress::Advance(Step::Portable));
    let observed_9 = check_command::after(true, Step::Portable, 0);
    assert(observed_9 == Progress::Advance(Step::Done));
    let observed_10 = check_command::after(false, Step::Portable, 0);
    assert(observed_10 == Progress::Advance(Step::Test));
    let observed_11 = check_command::after(false, Step::Test, 37);
    assert(observed_11 == Progress::Stop(37));
    let observed_12 = check_command::exit_status(41, true);
    assert(observed_12 == 1);
    let observed_13 = check_command::exit_status(41, false);
    assert(observed_13 == 41);
    let observed_14 = check_process::valid_rejection(0,true,false);
    assert(!observed_14);
    let observed_15 = check_process::valid_rejection(1,true,true);
    assert(!observed_15);
    let observed_16 = check_process::valid_rejection(1,true,false);
    assert(observed_16);
}
}
