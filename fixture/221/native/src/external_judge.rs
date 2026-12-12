use chrono_host_release::verified_recipe::template_plan::host::PlanJudge;
use pyo3::{prelude::*, types::PyDict};
use serde_json::Value;

pub struct ExternalJudge<'py>(pub Python<'py>);

impl ExternalJudge<'_> {
    fn invoke(&self, command: &str, input: Value, read_json: bool) -> Result<Value, String> {
        let py = self.0;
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
            let value = json.call_method1("loads", (child.getattr("stdout")?,))?;
            let text: String = json.call_method1("dumps", (value,))?.extract()?;
            Ok(serde_json::from_str(&text).map_err(|e| e.to_string()))
        })();
        result.unwrap_or_else(|error| Err(error.to_string()))
    }
}

impl PlanJudge for ExternalJudge<'_> {
    fn promotion(&mut self, request: Value) -> Result<Value, String> {
        let read_json = !matches!(request["kind"].as_str(), Some("contains" | "adopted"));
        self.invoke("template-promotion-v1", request, read_json)
    }

    fn run(&mut self, request: Value) -> Result<(), String> {
        self.invoke("template-run-v1", request, false).map(|_| ())
    }

    fn other(&mut self, command: &str, request: Value) -> Result<Value, String> {
        let read_json = !matches!(command, "template-acceptance-v1" | "template-release-v1");
        self.invoke(command, request, read_json)
    }
}
