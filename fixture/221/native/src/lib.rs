mod external_judge;
mod policy;
mod publication_commands;

use chrono_host_release::publication::{Commands, Reply};
use chrono_host_release::verified_recipe::template_plan::host::{Github, PlanJudge};
use pyo3::{exceptions::PyAssertionError, prelude::*, types::PyDict};
use serde_json::{Value, json};
use std::{collections::VecDeque, path::PathBuf};

type Request = (&'static str, Value, Value);

struct Judge(VecDeque<Request>);

impl Judge {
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

impl PlanJudge for Judge {
    fn promotion(&mut self, request: Value) -> Result<Value, String> {
        self.consume("template-promotion-v1", request)
    }
    fn run(&mut self, request: Value) -> Result<(), String> {
        self.consume("template-run-v1", request).map(|_| ())
    }
}

struct Api(VecDeque<(String, Value)>);

impl Commands for Api {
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
    fn body(&mut self, value: &Value) -> Result<String, String> {
        Err(format!(
            "release plan unexpectedly attempted to write {value}"
        ))
    }
}

#[pyfunction]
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

#[pyfunction]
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

#[pymodule]
fn pr_release(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(verify, module)?)?;
    module.add_function(wrap_pyfunction!(run, module)?)?;
    Ok(())
}
