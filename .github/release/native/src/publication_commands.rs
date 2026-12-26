#![allow(unexpected_cfgs)]
#[cfg(not(verus_keep_ghost))]
use super::{Commands, PyBytes, PyDict, Reply, policy, prelude::*};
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

    // verus-boundary a12d3d4ccae90e44ef0fb58e6acbf45d90d4035ad532f4a580022df6e243eb64 Retain a Python exception with its traceback site.
    fn retain(&mut self, error: &PyErr, site: &'static str) {
        *self.caught = Some((error.clone_ref(self.py), Some(site)));
    }

    // verus-boundary ffbcf29a31904d30b6ba2d444e7565bd6dfc138ada1c0511d6374d3322104b14 Supply urllib and JSON operations, the HTTPError observation and the context manager to the verified response policies.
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
        policy::attach_body(&mut self.pending_body, method, |data, method| {
            let json = py.import("json")?;
            let object = json.call_method1("loads", (data.to_string(),))?;
            let bytes = policy::body_bytes(
                data == serde_json::json!({"draft":false}),
                |text| PyBytes::new(py, text.as_bytes()).into_any(),
                || {
                    json.call_method1("dumps", (object,))?
                        .call_method0("encode")
                },
            )?;
            kwargs.set_item("data", bytes)?;
            kwargs.set_item("method", method)
        })?;
        let request = urllib.getattr("Request")?.call((url,), Some(&kwargs))?;
        let options = PyDict::new(py);
        options.set_item("timeout", 45)?;
        let opened = urllib.getattr("urlopen")?.call((request,), Some(&options));
        let (status, reason, body) = match opened {
            Ok(handle) => {
                let resource = handle.call_method0("__enter__")?;
                let json = py.import("json")?;
                let read = json.call_method1("load", (&resource,));
                let value = policy::close_response(
                    read,
                    |original| {
                        match original {
                            None => {
                                handle.call_method1("__exit__", (py.None(), py.None(), py.None()))
                            }
                            Some(error) => handle.call_method1(
                                "__exit__",
                                (error.get_type(py), error.value(py), error.traceback(py)),
                            ),
                        }
                        .map(|_| ())
                    },
                    |error, site| self.retain(error, site),
                )?;
                let text: String = json.call_method1("dumps", (value,))?.extract()?;
                (200, "OK".to_string(), text.into_bytes())
            }
            Err(error) => {
                let expected = py.import("urllib.error")?.getattr("HTTPError")?;
                let http = error.value(py).is_instance(&expected)?;
                policy::open_error(
                    error,
                    http,
                    |error| {
                        let status = error.value(py).getattr("code")?.extract()?;
                        let reason = error.value(py).getattr("reason")?.str()?.extract()?;
                        Ok((status, reason, vec![]))
                    },
                    |error, site| self.retain(error, site),
                )?
            }
        };
        let mut stdout = format!("HTTP/1.1 {status} {reason}\r\n\r\n").into_bytes();
        stdout.extend(body);
        Ok(Reply {
            exit: policy::http_exit(status),
            stdout,
        })
    }

    // verus-boundary 90e97976432185081ec6e08efbd543a16766d90f5a9b1646ec9605251f48b117 Apply the verified capture flag to subprocess.run and project its status and output through child_reply.
    fn gh(py: Python<'py>, program: &str, args: &[String], capture: bool) -> PyResult<Reply> {
        let sub = py.import("subprocess")?;
        let mut argv = vec![program.to_owned()];
        argv.extend_from_slice(args);
        let options = PyDict::new(py);
        if capture {
            options.set_item("stdout", sub.getattr("PIPE")?)?;
        }
        let result = sub.getattr("run")?.call((argv,), Some(&options))?;
        let code = result
            .getattr("returncode")
            .and_then(|value| value.extract());
        let (exit, stdout) =
            policy::child_reply(code, capture, || result.getattr("stdout")?.extract())?;
        Ok(Reply { exit, stdout })
    }
}

#[cfg(not(verus_keep_ghost))]
impl Commands for PublicationCommands<'_, '_> {
    // verus-boundary 2270f66f1a91a79f10461eec006736698c258c06b84cbd2991112ca8a78c1d46 Store the pending JSON payload for the HTTP transport.
    fn body(&mut self, value: &Value) -> Result<String, String> {
        self.pending_body = Some(value.clone());
        Ok(String::new())
    }
    // verus-boundary 707367224300271e15ecff2b26629f3c59f31a31e75f8d96c451859b84645520 Supply original arguments, both Python transports, errno lookup and native error formatting to the verified policies.
    fn execute(&mut self, program: &str, args: &[String]) -> Result<Reply, String> {
        let py = self.py;
        let result = policy::dispatch(
            program,
            args,
            |method, path| self.request(method, path),
            |tool, argv, capture| Self::gh(py, tool, argv, capture),
        );
        policy::transport_reply(
            args,
            result,
            |error| {
                error
                    .value(py)
                    .getattr("errno")
                    .and_then(|n| n.extract::<i32>())
                    .ok()
            },
            |code| std::io::Error::from_raw_os_error(code).to_string(),
            |error| error.to_string(),
        )
    }
}
