use chrono_host_release::publication::{Commands, Reply};
use pyo3::{
    prelude::*,
    types::{PyBytes, PyDict},
};
use serde_json::Value;

pub struct PublicationCommands<'py, 'a> {
    py: Python<'py>,
    pending_body: Option<Value>,
    caught: &'a mut Option<(PyErr, Option<&'static str>)>,
}

impl<'py, 'a> PublicationCommands<'py, 'a> {
    pub fn new(py: Python<'py>, caught: &'a mut Option<(PyErr, Option<&'static str>)>) -> Self {
        Self {
            py,
            pending_body: None,
            caught,
        }
    }

    fn retain(&mut self, error: PyErr, site: &'static str) -> PyErr {
        *self.caught = Some((error.clone_ref(self.py), Some(site)));
        error
    }

    fn request(&mut self, method: &str, path: &str) -> PyResult<Reply> {
        let py = self.py;
        let urllib = py.import("urllib.request")?;
        let url = format!("https://api.github.com/{path}");
        let kwargs = PyDict::new(py);
        let token = py.import("os")?.getattr("environ")?.get_item("GH_TOKEN")?;
        let headers = PyDict::new(py);
        headers.set_item(
            "Authorization",
            format!("Bearer {}", token.extract::<String>()?),
        )?;
        headers.set_item("Content-Type", "application/json")?;
        headers.set_item("Accept", "application/vnd.github+json")?;
        kwargs.set_item("headers", headers)?;
        if let Some(data) = self.pending_body.take() {
            let json = py.import("json")?;
            let object = json.call_method1("loads", (data.to_string(),))?;
            let bytes = if data == serde_json::json!({"draft":false}) {
                PyBytes::new(py, br#"{"draft":false}"#).into_any()
            } else {
                json.call_method1("dumps", (object,))?
                    .call_method0("encode")?
            };
            kwargs.set_item("data", bytes)?;
            kwargs.set_item("method", method)?;
        }
        let request = urllib.getattr("Request")?.call((url,), Some(&kwargs))?;
        let options = PyDict::new(py);
        options.set_item("timeout", 45)?;
        let opened = urllib.getattr("urlopen")?.call((request,), Some(&options));
        let (status, reason, body) = match opened {
            Ok(handle) => {
                let resource = handle.call_method0("__enter__")?;
                let json = py.import("json")?;
                let read = json.call_method1("load", (&resource,));
                let value = match read {
                    Ok(value) => {
                        handle.call_method1("__exit__", (py.None(), py.None(), py.None()))?;
                        value
                    }
                    Err(error) => {
                        handle.call_method1(
                            "__exit__",
                            (error.get_type(py), error.value(py), error.traceback(py)),
                        )?;
                        return Err(self.retain(error, "request.json"));
                    }
                };
                let text: String = json.call_method1("dumps", (value,))?.extract()?;
                (200, "OK".to_string(), text.into_bytes())
            }
            Err(error) => {
                let expected = py.import("urllib.error")?.getattr("HTTPError")?;
                if !error.value(py).is_instance(&expected)? {
                    return Err(self.retain(error, "request.open"));
                }
                let status = error.value(py).getattr("code")?.extract()?;
                let reason = error.value(py).getattr("reason")?.str()?.extract()?;
                (status, reason, vec![])
            }
        };
        let mut stdout = format!("HTTP/1.1 {status} {reason}\r\n\r\n").into_bytes();
        stdout.extend(body);
        Ok(Reply {
            exit: if status >= 400 { 1 } else { 0 },
            stdout,
        })
    }

    fn gh(&self, program: &str, args: &[String]) -> PyResult<Reply> {
        let py = self.py;
        let sub = py.import("subprocess")?;
        let mut argv = vec![program.to_owned()];
        argv.extend_from_slice(args);
        let options = PyDict::new(py);
        let capture = args.first().is_some_and(|arg| arg == "api");
        if capture {
            options.set_item("stdout", sub.getattr("PIPE")?)?;
        }
        let result = sub.getattr("run")?.call((argv,), Some(&options))?;
        Ok(Reply {
            exit: result.getattr("returncode")?.extract()?,
            stdout: if capture {
                result.getattr("stdout")?.extract()?
            } else {
                vec![]
            },
        })
    }
}

impl Commands for PublicationCommands<'_, '_> {
    fn body(&mut self, value: &Value) -> Result<String, String> {
        self.pending_body = Some(value.clone());
        Ok(String::new())
    }
    fn execute(&mut self, program: &str, args: &[String]) -> Result<Reply, String> {
        let result = if args.len() >= 5
            && args[0] == "api"
            && args[1] == "--method"
            && args[4] == "--include"
        {
            self.request(&args[2], &args[3])
        } else {
            self.gh(program, args)
        };
        result.map_err(|error| {
            if args.first().is_some_and(|v| v == "api") && !args.iter().any(|v| v == "--include") {
                if let Ok(code) = error
                    .value(self.py)
                    .getattr("errno")
                    .and_then(|n| n.extract::<i32>())
                {
                    return format!(
                        "E_RELEASE_PUBLICATION: {}",
                        std::io::Error::from_raw_os_error(code)
                    );
                }
            }
            error.to_string()
        })
    }
}
