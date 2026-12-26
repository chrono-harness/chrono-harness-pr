#![allow(unexpected_cfgs)]
mod external_judge;
mod policy;
mod publication_commands;

#[cfg(not(verus_keep_ghost))]
use chrono_host_release::publication::{Commands, Reply};
#[cfg(not(verus_keep_ghost))]
use chrono_host_release::verified_recipe::template_plan::host::{Github, PlanJudge};
#[cfg(not(verus_keep_ghost))]
use chrono_host_release::verified_recipe::template_publish::host::PublishJudge;
#[cfg(not(verus_keep_ghost))]
use policy::{Api, Judge};
#[cfg(not(verus_keep_ghost))]
use pyo3::{
    exceptions::PyAssertionError,
    prelude::{self, *},
    types::{PyBytes, PyDict},
};
#[cfg(not(verus_keep_ghost))]
use serde_json::{Value, json};
#[cfg(not(verus_keep_ghost))]
use std::path::PathBuf;

#[cfg(not(verus_keep_ghost))]
#[pyfunction]
// verus-boundary 2bb50e133d5750661a349cc8f0fa401bea5e39e229a3ff41741606eed4e34d2b Exercise the installed release recipe against Python file and assertion APIs.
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
    let mut api = Api(Vec::from([
        (
            format!("repos/{repo}/compare/{sha}...dev"),
            comparison.clone(),
        ),
        (
            format!("repos/{repo}/git/matching-refs/tags/{stable}"),
            json!([]),
        ),
    ]));
    let mut judge = Judge(Vec::from([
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
    let (mode, expected_sha, tag) = policy::preview_fields(&sha, &stable);
    expected.set_item("mode", mode)?;
    expected.set_item("sha", expected_sha)?;
    expected.set_item("tag", tag)?;
    let fields = test
        .call_method1("assertEqual", (actual, expected))
        .map(|_| ());
    policy::finish_preview(fields, api.0.len(), judge.0.len(), |empty| {
        test.call_method1("assertTrue", (empty,)).map(|_| ())
    })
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
