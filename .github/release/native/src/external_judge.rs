#![allow(unexpected_cfgs)]
#[cfg(not(verus_keep_ghost))]
use super::{PlanJudge, PublishJudge, PyDict, policy, prelude::*};
#[cfg(not(verus_keep_ghost))]
use serde_json::Value;

#[cfg(not(verus_keep_ghost))]
pub struct ExternalJudge<'py> {
    pub py: Python<'py>,
    pub caught: Option<(PyErr, Option<&'static str>)>,
}

#[cfg(not(verus_keep_ghost))]
impl ExternalJudge<'_> {
    // verus-boundary d3fe368dbbbc3d7e19cfce5828ff9ba2a98fc4fa9b6cdb90b4eb0712d688ecf4 Supply PyO3 process, JSON and strip operations to invoke_judge and retain its original exception and site.
    fn invoke(&mut self, command: &str, input: Value) -> Result<Value, String> {
        let py = self.py;
        let result = policy::invoke_judge(
            command,
            input["kind"].as_str().unwrap_or(""),
            &input,
            Value::Null,
            |program, command, input| -> PyResult<_> {
                let json = py.import("json")?;
                let request = json.call_method1("loads", (input.to_string(),))?;
                let options = PyDict::new(py);
                options.set_item("input", json.call_method1("dumps", (&request,))?)?;
                options.set_item("text", true)?;
                options.set_item("capture_output", true)?;
                let child = py.import("subprocess")?.call_method(
                    "run",
                    (vec![program, command],),
                    Some(&options),
                )?;
                let code = child.getattr("returncode")?.extract()?;
                Ok(((json, child), code))
            },
            |(_, child)| child.getattr("stderr")?.call_method0("strip")?.extract(),
            |(json, child)| {
                let value = json.call_method1("loads", (child.getattr("stdout")?,))?;
                let text: String = json.call_method1("dumps", (value,))?.extract()?;
                Ok(serde_json::from_str(&text).map_err(|e| e.to_string()))
            },
            |command, code| format!("{command} exited {code}"),
        );
        result.unwrap_or_else(|(error, site)| {
            let message = error.to_string();
            self.caught = Some((error, site));
            Err(message)
        })
    }
}

#[cfg(not(verus_keep_ghost))]
impl PlanJudge for ExternalJudge<'_> {
    // verus-boundary 0ba1cbad9a0caae08df1cef0d8d59aa60b6a0332de9c204ea5393749b844dcba Encode the promotion request for the external judge.
    fn promotion(&mut self, request: Value) -> Result<Value, String> {
        self.invoke(policy::preview_command(true), request)
    }

    // verus-boundary bd0a2ca9230b334c465d17655d2840811e0f1fc733f788e2d60c62d1873a7799 Submit the template run request through PyO3.
    fn run(&mut self, request: Value) -> Result<(), String> {
        policy::run_reply(self.invoke(policy::preview_command(false), request))
    }

    // verus-boundary ff0885e8c21bef7a655f15d4e8f786f5d6147aee1b07c3cc8155de284ad7cc63 Forward a JSON request to the release component.
    fn other(&mut self, command: &str, request: Value) -> Result<Value, String> {
        self.invoke(command, request)
    }
}

#[cfg(not(verus_keep_ghost))]
impl PublishJudge for ExternalJudge<'_> {
    // verus-boundary e768d0f647c8149e71767f99bbded8801ea18cd22bca26d44c1ef18bfb64659e Pass the publication request through the Python process adapter.
    fn judge(&mut self, command: &str, request: Value) -> Result<Value, String> {
        self.invoke(command, request)
    }
}
