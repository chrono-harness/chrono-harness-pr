use chrono_host_release::verified_recipe::template_plan::host::PlanJudge;
use pyo3::{prelude::*, types::PyDict};
use serde_json::Value;

pub struct ExternalJudge<'py> {
    pub py: Python<'py>,
    pub caught: Option<(PyErr, Option<&'static str>)>,
}

impl ExternalJudge<'_> {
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
            if code != 0 {
                let stderr: String = child.getattr("stderr")?.call_method0("strip")?.extract()?;
                return Ok(Err(if stderr.is_empty() {
                    format!("{command} exited {code}")
                } else {
                    stderr
                }));
            }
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

impl PlanJudge for ExternalJudge<'_> {
    fn promotion(&mut self, request: Value) -> Result<Value, String> {
        self.invoke("template-promotion-v1", request)
    }

    fn run(&mut self, request: Value) -> Result<(), String> {
        self.invoke("template-run-v1", request).map(|_| ())
    }

    fn other(&mut self, command: &str, request: Value) -> Result<Value, String> {
        self.invoke(command, request)
    }
}

impl chrono_host_release::verified_recipe::template_publish::host::PublishJudge
    for ExternalJudge<'_>
{
    fn judge(&mut self, command: &str, request: Value) -> Result<Value, String> {
        self.invoke(command, request)
    }
}
