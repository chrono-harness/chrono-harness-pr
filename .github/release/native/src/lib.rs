#![allow(unexpected_cfgs)]
mod external_judge;
mod policy;
mod publication_commands;

#[cfg(not(verus_keep_ghost))]
use chrono_host_release::publication::{Commands, Reply};
#[cfg(not(verus_keep_ghost))]
use chrono_host_release::verified_recipe::template_plan::host::{Github, PlanJudge};
#[cfg(not(verus_keep_ghost))]
use pyo3::{exceptions::PyAssertionError, prelude::*, types::PyDict};
#[cfg(not(verus_keep_ghost))]
use serde_json::{Value, json};
#[cfg(not(verus_keep_ghost))]
use std::{collections::VecDeque, path::PathBuf};

#[cfg(not(verus_keep_ghost))]
type Request = (&'static str, Value, Value);

#[cfg(not(verus_keep_ghost))]
struct Judge(VecDeque<Request>);

#[cfg(not(verus_keep_ghost))]
impl Judge {
    // verus-boundary 23d570e0710912b2fb0db78b1ef18e05e25f08aae7f536c185132b688b951774 Compare recorded JSON fixtures with release judge requests.
    fn consume(&mut self, command: &str, request: Value) -> Result<Value, String> {
        let (name, input, output) = self
            .0
            .pop_front()
            .ok_or_else(|| format!("unexpected release command {command}"))?;
        if name != command || input != request {
            return Err(format!(
                "expected {name} {input}, received {command} {request}"
            ));
        }
        Ok(output)
    }
}

#[cfg(not(verus_keep_ghost))]
impl PlanJudge for Judge {
    // verus-boundary 5ab8dd4f1da6b52499f466ea8ff73e650bc549996caa564fa23d99eb11e7df27 Replay the recorded promotion reply.
    fn promotion(&mut self, request: Value) -> Result<Value, String> {
        self.consume("template-promotion-v1", request)
    }
    // verus-boundary 3732d2b0bacb32d3550797d469f0598431071b33ab9d5427c490ab05d0113c6a Replay the recorded run reply.
    fn run(&mut self, request: Value) -> Result<(), String> {
        self.consume("template-run-v1", request).map(|_| ())
    }
}

#[cfg(not(verus_keep_ghost))]
struct Api(VecDeque<(String, Value)>);

#[cfg(not(verus_keep_ghost))]
impl Commands for Api {
    // verus-boundary 7d85de838e340d9d4a4788ce02069ee9466341a6b676c823a1306e0c1ce6ba23 Match gh argv against fixture paths and serialize the reply.
    fn execute(&mut self, program: &str, args: &[String]) -> Result<Reply, String> {
        let (path, response) = self
            .0
            .pop_front()
            .ok_or_else(|| format!("unexpected API request {program} {args:?}"))?;
        if program != "gh" || args != ["api", &path] {
            return Err(format!(
                "expected gh api {path}, received {program} {args:?}"
            ));
        }
        Ok(Reply {
            exit: 0,
            stdout: serde_json::to_vec(&response).map_err(|e| e.to_string())?,
        })
    }
    // verus-boundary 8de1dd92f42d87e620533d8d1be38d4f3704365bfc94ddf67d6e07e7410c24e4 Reject writes in the read-only release fixture.
    fn body(&mut self, value: &Value) -> Result<String, String> {
        Err(format!(
            "release plan unexpectedly attempted to write {value}"
        ))
    }
}

#[cfg(not(verus_keep_ghost))]
#[pyfunction]
// verus-boundary 77db9d0679e06ee8580b4c8dbe2be4a93f9668ccae9a3c7f3618ac0e43f2bcd8 Exercise the installed release recipe against Python file and assertion APIs.
fn verify(py: Python<'_>, test: &Bound<'_, PyAny>, root: PathBuf) -> PyResult<()> {
    let paths = py.import("pathlib")?.getattr("Path")?;
    let json_module = py.import("json")?;
    let data = paths
        .call1((root.join(".chrono-harness/release.json"),))?
        .call_method0("read_text")?;
    let config = json_module.call_method1("loads", (data,))?;
    test.call_method1("assertEqual", (config.get_item("kind")?, "binary"))?;
    test.call_method1("assertEqual", (config.get_item("binary")?, "chrono-pr"))?;
    let build = config.get_item("build")?;
    let launcher: PathBuf = if build.is_instance_of::<PyDict>() {
        let manifest: PathBuf = build.get_item("cargo_manifest")?.extract()?;
        test.call_method1("assertTrue", (root.join(manifest).is_file(),))?;
        ".chrono-harness/build-release.sh".into()
    } else {
        build.extract()?
    };
    let os = py.import("os")?;
    let executable = os.call_method1("access", (root.join(launcher), os.getattr("X_OK")?))?;
    test.call_method1("assertTrue", (executable,))?;
    let workflow: String = config.get_item("check")?.get_item("file")?.extract()?;
    test.call_method1(
        "assertTrue",
        (root.join(".github/workflows").join(&workflow).is_file(),),
    )?;
    let source: Value = serde_json::from_str(
        &json_module
            .call_method1("dumps", (&config,))?
            .extract::<String>()?,
    )
    .map_err(|e| PyAssertionError::new_err(e.to_string()))?;

    let repo = "chrono-harness/chrono-harness-pr";
    let sha = "a".repeat(40);
    let run = json!({"head_sha":sha,"head_branch":"dev","run_number":15});
    let event = json!({"repository":{"full_name":repo},"workflow_run":run});
    let stable = format!("v{}", config.get_item("version")?.extract::<String>()?);
    let comparison = json!({"status":"identical"});
    let mut api = Api(VecDeque::from([
        (
            format!("repos/{repo}/compare/{sha}...dev"),
            comparison.clone(),
        ),
        (
            format!("repos/{repo}/git/matching-refs/tags/{stable}"),
            json!([]),
        ),
    ]));
    let mut judge = Judge(VecDeque::from([
        (
            "template-promotion-v1",
            json!({"kind":"event","repository":repo,"event_name":"workflow_run",
            "event":{"repository":event["repository"],"ref":null,"workflow_run":{"head_branch":"dev"}}}),
            json!("dev"),
        ),
        (
            "template-promotion-v1",
            json!({"kind":"version-policy","config":source}),
            json!(false),
        ),
        (
            "template-run-v1",
            json!({"run":run,"repository":repo,"branch":"dev","workflow":workflow,"sha":sha}),
            json!(null),
        ),
        (
            "template-promotion-v1",
            json!({"kind":"contains","comparison":comparison}),
            json!(null),
        ),
        (
            "template-promotion-v1",
            json!({"kind":"tag","tag":stable,"refs":[]}),
            json!(false),
        ),
    ]));
    let result = Github { commands: &mut api }
        .plan_with_judge(
            repo,
            &event,
            "workflow_run",
            &sha,
            Some(&source),
            &mut judge,
        )
        .map_err(|e| PyAssertionError::new_err(e.to_string()))?;
    let actual = PyDict::new(py);
    for (name, value) in result.fields() {
        actual.set_item(name, value)?;
    }
    let expected = PyDict::new(py);
    expected.set_item("mode", "preview")?;
    expected.set_item("sha", &sha)?;
    expected.set_item("tag", format!("{stable}-alpha.15"))?;
    test.call_method1("assertEqual", (actual, expected))?;
    test.call_method1("assertTrue", (api.0.is_empty() && judge.0.is_empty(),))?;
    Ok(())
}

#[cfg(not(verus_keep_ghost))]
#[pyfunction]
// verus-boundary 3ee8c76f1962739e050ff58400e42725688622c91777b949382ca04387fb3fe0 Invoke host plan or publish with Python objects and attach tracebacks.
fn run(py: Python<'_>, plan: bool, entry: PathBuf, sources: PathBuf) -> PyResult<i32> {
    use chrono_host_release::verified_recipe::{component_cli, template_plan, template_publish};
    let mut judge = external_judge::ExternalJudge { py, caught: None };
    let mut transport_error = None;
    let mut commands = publication_commands::PublicationCommands::new(py, &mut transport_error);
    let result = if plan {
        template_plan::host::run_original(commands, &mut judge)
    } else {
        template_publish::host::run_original(&mut commands, &mut judge)
    };
    let status = component_cli::public_result(result.is_ok());
    if let Err(failure) = result {
        let value = failure.diagnostic();
        if let Some((exception, site)) = judge.caught.or(transport_error) {
            exception
                .value(py)
                .setattr("__traceback__", exception.traceback(py))?;
            let mut sites: Vec<_> = value["frames"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect();
            if sites.last() == Some(&"judge.raise") {
                sites.pop();
            }
            if site == Some("route.output") && sites.last() == Some(&"route.judge") {
                sites.pop();
            }
            if let Some(site) = site {
                sites.push(site);
            }
            release_diagnostics::display_value(
                py,
                &entry,
                Some(&sources),
                value.clone(),
                Some((&exception, &sites)),
            )?;
        } else {
            release_diagnostics::display_value(py, &entry, Some(&sources), value, None)?;
        }
    }
    Ok(status)
}

#[cfg(not(verus_keep_ghost))]
#[pymodule]
// verus-boundary 021df0db871f003cb6a86ccd4437d96f5c837229898940c0229001e84722b525 Register the module with the Python interpreter.
fn pr_release(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(verify, module)?)?;
    module.add_function(wrap_pyfunction!(run, module)?)?;
    Ok(())
}
