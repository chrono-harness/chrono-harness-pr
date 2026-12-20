#![allow(unexpected_cfgs)]
#[cfg(not(verus_keep_ghost))]
use chrono_host_release::verified_recipe::template_plan::host::PlanJudge;
#[cfg(not(verus_keep_ghost))]
use pyo3::{prelude::*, types::PyDict};
#[cfg(not(verus_keep_ghost))]
use serde_json::Value;

#[cfg(not(verus_keep_ghost))]
pub struct ExternalJudge<'py> {
    pub py: Python<'py>,
    pub caught: Option<(PyErr, Option<&'static str>)>,
}

#[cfg(not(verus_keep_ghost))]
impl ExternalJudge<'_> {
    // verus-boundary 977dce08b8541bdde293320312f382a7073830a26138c8fb2b86127d0727e3be Run the Python subprocess and decode the output selected by judge_result and read_judge_output.
    fn invoke(&mut self, command: &str, input: Value) -> Result<Value, String> {
        let read_json =
            crate::policy::read_judge_output(command, input["kind"].as_str().unwrap_or(""));
        let py = self.py;
        let mut site = Some("judge.spawn");
        let result = (|| -> PyResult<Result<Value, String>> {
            let json = py.import("json")?;
            let request = json.call_method1("loads", (input.to_string(),))?;
            let options = PyDict::new(py);
            options.set_item("input", json.call_method1("dumps", (&request,))?)?;
            options.set_item("text", true)?;
            options.set_item("capture_output", true)?;
            let child = py.import("subprocess")?.call_method(
                "run",
                (vec!["chrono-host-release", command],),
                Some(&options),
            )?;
            let code: i32 = child.getattr("returncode")?.extract()?;
            let Some(read_json) = crate::policy::judge_result(code, read_json) else {
                let stderr: String = child.getattr("stderr")?.call_method0("strip")?.extract()?;
                return Ok(Err(if stderr.is_empty() {
                    format!("{command} exited {code}")
                } else {
                    stderr
                }));
            };
            if !read_json {
                return Ok(Ok(Value::Null));
            }
            // JSON decoding belongs to the caller of the original judge function.
            site = if command == "template-promotion-v1" && input["kind"] == "event" {
                Some("route.output")
            } else {
                None
            };
            let value = json.call_method1("loads", (child.getattr("stdout")?,))?;
            let text: String = json.call_method1("dumps", (value,))?.extract()?;
            Ok(serde_json::from_str(&text).map_err(|e| e.to_string()))
        })();
        result.unwrap_or_else(|error| {
            let message = error.to_string();
            self.caught = Some((error, site));
            Err(message)
        })
    }
}

#[cfg(not(verus_keep_ghost))]
impl PlanJudge for ExternalJudge<'_> {
    // verus-boundary 3bec58adb1664aa17ef45c64409e796f95a9bb51deb5983ddc03f79c396b19e6 Encode the promotion request for the external judge.
    fn promotion(&mut self, request: Value) -> Result<Value, String> {
        self.invoke("template-promotion-v1", request)
    }

    // verus-boundary fa1c5740daacaea306e3870f05b4a73b22c24cba8baa2ef055aa1e6993eec4ab Submit the template run request through PyO3.
    fn run(&mut self, request: Value) -> Result<(), String> {
        self.invoke("template-run-v1", request).map(|_| ())
    }

    // verus-boundary ff0885e8c21bef7a655f15d4e8f786f5d6147aee1b07c3cc8155de284ad7cc63 Forward a JSON request to the release component.
    fn other(&mut self, command: &str, request: Value) -> Result<Value, String> {
        self.invoke(command, request)
    }
}

#[cfg(not(verus_keep_ghost))]
impl chrono_host_release::verified_recipe::template_publish::host::PublishJudge
    for ExternalJudge<'_>
{
    // verus-boundary e768d0f647c8149e71767f99bbded8801ea18cd22bca26d44c1ef18bfb64659e Pass the publication request through the Python process adapter.
    fn judge(&mut self, command: &str, request: Value) -> Result<Value, String> {
        self.invoke(command, request)
    }
}
