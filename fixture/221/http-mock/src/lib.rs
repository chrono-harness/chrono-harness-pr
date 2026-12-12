use pyo3::{
    prelude::*,
    types::{PyBytes, PyDict},
};
use serde_json::json;
use std::{
    env,
    fs::{self, OpenOptions},
    io::Write,
};

#[pyfunction(signature=(_connection,request,**_kwargs))]
fn do_open<'py>(
    py: Python<'py>,
    _connection: &Bound<'py, PyAny>,
    request: &Bound<'py, PyAny>,
    _kwargs: Option<&Bound<'py, PyDict>>,
) -> PyResult<Bound<'py, PyAny>> {
    let url: String = request.getattr("full_url")?.extract()?;
    let method: String = request.call_method0("get_method")?.extract()?;
    let body: Option<Vec<u8>> = request.getattr("data")?.extract()?;
    let token = request
        .call_method1("get_header", ("Authorization",))?
        .extract::<String>()?;
    assert_eq!(token, "Bearer source-mock-only");
    let path = url
        .strip_prefix("https://api.github.com/repos/chrono-harness/chrono-harness-pr/")
        .expect("unexpected release URL");
    let text = body
        .as_deref()
        .map(|v| std::str::from_utf8(v).unwrap())
        .unwrap_or("");
    writeln!(
        OpenOptions::new()
            .append(true)
            .open(env::var("REPLAY_TRACE").unwrap())?,
        "HTTP {method} {path} {text}"
    )?;
    let stage = env::var("REPLAY_STAGE").unwrap();
    let case = env::var("REPLAY_CASE").unwrap();
    if case == "publish-http-net" {
        return Err(PyErr::from_value(
            py.import("urllib.error")?
                .call_method1("URLError", ("connection refused",))?,
        ));
    }
    let (code, reason, result) = if case == "publish-http-json" {
        (200, "OK", json!(null))
    } else if case == "publish-http-error" {
        (403, "Forbidden", json!({"message":"denied"}))
    } else if method == "GET" && path == "releases/tags/v1.2.3" {
        (404, "Not Found", json!({"message":"missing"}))
    } else if method == "GET" && path == "releases?per_page=100&page=1" {
        (200, "OK", json!([]))
    } else if method == "GET" && path == "git/ref/tags/v1.2.3" {
        if std::path::Path::new(&stage).with_extension("tag").is_file() {
            (
                200,
                "OK",
                json!({"object":{"type":"commit","sha":"a".repeat(40)}}),
            )
        } else {
            (404, "Not Found", json!({}))
        }
    } else if method == "POST" && path == "git/refs" {
        fs::write(
            std::path::Path::new(&stage).with_extension("tag"),
            b"created",
        )?;
        (201, "Created", json!({}))
    } else if method == "POST" && path == "releases" {
        fs::write(&stage, b"draft")?;
        (201, "Created", json!({"id":7,"draft":true}))
    } else if method == "GET" && path == "releases/7" {
        (200, "OK", json!({"id":7,"draft":true}))
    } else if method == "PATCH" && path == "releases/7" {
        fs::write(&stage, b"published")?;
        (200, "OK", json!({"id":7,"draft":false}))
    } else {
        panic!("unexpected publication request {method} {path}")
    };
    let bytes = if case == "publish-http-json" {
        "{".to_owned()
    } else {
        result.to_string()
    };
    let io = py
        .import("io")?
        .call_method1("BytesIO", (PyBytes::new(py, bytes.as_bytes()),))?;
    let headers = py.import("email.message")?.call_method0("Message")?;
    let res = py
        .import("urllib.response")?
        .call_method1("addinfourl", (io, headers, url, code))?;
    res.setattr("msg", reason)?;
    Ok(res)
}

#[pymodule]
fn release_http_mock(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(do_open, module)?)?;
    let ty = module
        .py()
        .import("urllib.request")?
        .getattr("AbstractHTTPHandler")?;
    ty.setattr("do_open", module.getattr("do_open")?)?;
    Ok(())
}
