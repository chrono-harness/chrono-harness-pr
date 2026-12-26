#![allow(unexpected_cfgs)]
// The registered PR native suite supplies only the external interfaces.
#[cfg(not(all(test, feature = "test-gh")))]
mod external_judge;
#[cfg(not(all(test, feature = "test-gh")))]
mod policy;
#[cfg(not(all(test, feature = "test-gh")))]
mod publication_commands;

#[cfg(all(test, feature = "test-gh"))]
use super::{
    Bound, Github, Method, PyAny, PyAssertionError, PyDict, PyModule, PyResult, Python,
    component_cli, external_judge, policy, publication_commands, release_diagnostics,
    template_plan, template_publish,
};
#[cfg(all(not(verus_keep_ghost), not(all(test, feature = "test-gh"))))]
use chrono_host_release::{
    publication::{Commands, Reply},
    verified_recipe::{
        component_cli,
        template_plan::{
            self,
            host::{Github, PlanJudge},
        },
        template_publish::{self, host::PublishJudge},
    },
};
#[cfg(not(verus_keep_ghost))]
use policy::{Api, Judge};
#[cfg(all(not(verus_keep_ghost), not(all(test, feature = "test-gh"))))]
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
#[cfg_attr(not(all(test, feature = "test-gh")), pyfunction)]
// verus-boundary 106589e237f80ce8b1ef83c6c6e2af9be8126ce39dbd1aa2d9c54f6313f8b7f9 Supply the verified recipe checks and preview with Python objects, files, JSON and Host Release.
pub(crate) fn verify(py: Python<'_>, test: &Bound<'_, PyAny>, root: PathBuf) -> PyResult<()> {
    let paths = py.import("pathlib")?.getattr("Path")?;
    let json_module = py.import("json")?;
    let data = paths
        .call1((root.join(".chrono-harness/release.json"),))?
        .call_method0("read_text")?;
    let config = json_module.call_method1("loads", (data,))?;
    let workflow = policy::recipe(
        |key, expected| {
            test.call_method1("assertEqual", (config.get_item(key)?, expected))
                .map(|_| ())
        },
        || {
            let build = config.get_item("build")?;
            policy::launcher(
                build.is_instance_of::<PyDict>(),
                || {
                    let manifest: PathBuf = build.get_item("cargo_manifest")?.extract()?;
                    test.call_method1("assertTrue", (root.join(manifest).is_file(),))
                        .map(|_| ())
                },
                PathBuf::from,
                || build.extract::<PathBuf>(),
            )
        },
        |launcher| {
            let os = py.import("os")?;
            let executable =
                os.call_method1("access", (root.join(launcher), os.getattr("X_OK")?))?;
            test.call_method1("assertTrue", (executable,)).map(|_| ())
        },
        || {
            let workflow: String = config.get_item("check")?.get_item("file")?.extract()?;
            test.call_method1(
                "assertTrue",
                (root.join(".github/workflows").join(&workflow).is_file(),),
            )?;
            Ok(workflow)
        },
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
#[cfg_attr(not(all(test, feature = "test-gh")), pyfunction)]
// verus-boundary a45ac1fa8107d97237113cc6756bd83f52b3f812a93903480694440f66feb76d Supply host routines and PyO3 operations to the verified dispatch, status and traceback policies.
pub(crate) fn run(py: Python<'_>, plan: bool, entry: PathBuf, sources: PathBuf) -> PyResult<i32> {
    let mut judge = external_judge::ExternalJudge { py, caught: None };
    let mut transport_error = None;
    let commands = publication_commands::PublicationCommands::new(py, &mut transport_error);
    let result = policy::release_call(
        plan,
        commands,
        &mut judge,
        template_plan::host::run_original,
        |mut commands, judge| template_publish::host::run_original(&mut commands, judge),
    );
    policy::release_status(result, component_cli::public_result, |failure| {
        let value = failure.diagnostic();
        policy::with_trace(
            judge.caught,
            transport_error,
            |(exception, _)| {
                exception
                    .value(py)
                    .setattr("__traceback__", exception.traceback(py))
            },
            |cause| match cause {
                Some((exception, site)) => {
                    let frames = value["frames"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(Value::as_str)
                        .collect();
                    let sites = policy::trace_sites(frames, site);
                    release_diagnostics::display_value(
                        py,
                        &entry,
                        Some(&sources),
                        value.clone(),
                        Some((&exception, &sites)),
                    )
                }
                None => release_diagnostics::display_value(py, &entry, Some(&sources), value, None),
            },
        )
    })
}

#[cfg(not(verus_keep_ghost))]
#[cfg_attr(not(all(test, feature = "test-gh")), pymodule)]
// verus-boundary c72e8b2485d06ebf83d0b141bf4466eeb0521610c4044018e7e9e35e0ebb68bf Wrap and add each PyO3 function in the verified registration sequence.
pub(crate) fn pr_release(module: &Bound<'_, PyModule>) -> PyResult<()> {
    policy::register(
        || module.add_function(wrap_pyfunction!(verify, module)?),
        || module.add_function(wrap_pyfunction!(run, module)?),
    )
}
