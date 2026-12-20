#![allow(unexpected_cfgs)]
#[cfg(not(verus_keep_ghost))]
use chrono_host_release::publication::{Commands, Reply};
#[cfg(not(verus_keep_ghost))]
use pyo3::{
    prelude::*,
    types::{PyBytes, PyDict},
};
#[cfg(not(verus_keep_ghost))]
use serde_json::Value;

#[cfg(not(verus_keep_ghost))]
pub struct PublicationCommands<'py, 'a> {
    py: Python<'py>,
    pending_body: Option<Value>,
    caught: &'a mut Option<(PyErr, Option<&'static str>)>,
}

#[cfg(not(verus_keep_ghost))]
impl<'py, 'a> PublicationCommands<'py, 'a> {
    // verus-boundary dc81d6bfc0e0ee51cbc95b96a90766552fd5a297e3c7e5d2f975cb60d80caa07 Borrow the Python interpreter and exception storage.
    pub fn new(py: Python<'py>, caught: &'a mut Option<(PyErr, Option<&'static str>)>) -> Self {
        Self {
            py,
            pending_body: None,
            caught,
        }
    }

    // verus-boundary 7de3c2b71daa6cbc1fb39f19db4730b03b9af911ea13ed733cf9fa02aa311524 Retain a Python exception with its traceback site.
    fn retain(&mut self, error: PyErr, site: &'static str) -> PyErr {
        *self.caught = Some((error.clone_ref(self.py), Some(site)));
        error
    }

    // verus-boundary 4a1f418f319dd1f1155b982bde502dc5e65c1b8ab285731b595b54574a7e2288 Use urllib and serialize the HTTP response with http_exit.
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
            exit: crate::policy::http_exit(status),
            stdout,
        })
    }

    // verus-boundary 7e976709f8a0a5b4f6a9c12916df323e4d1af7b06751e370cee56224dc1c66a5 Forward argv to Python subprocess and capture API output.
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

#[cfg(not(verus_keep_ghost))]
impl Commands for PublicationCommands<'_, '_> {
    // verus-boundary 2270f66f1a91a79f10461eec006736698c258c06b84cbd2991112ca8a78c1d46 Store the pending JSON payload for the HTTP transport.
    fn body(&mut self, value: &Value) -> Result<String, String> {
        self.pending_body = Some(value.clone());
        Ok(String::new())
    }
    // verus-boundary 31e8cdcf25d39323754e9519076e7479d266dc7f012265192b4ad98e15aa122f Execute the transport selected by publication_http and convert OS errors.
    fn execute(&mut self, program: &str, args: &[String]) -> Result<Reply, String> {
        let result = if crate::policy::publication_http(args) {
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
