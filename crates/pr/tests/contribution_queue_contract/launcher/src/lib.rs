mod policy;
mod trace;
use policy::{
    AssertionArgument, CommandArgument, Exception, MockArgument, Platform, Receipt, StderrChannel,
};
use pyo3::{
    exceptions::{PyUnicodeDecodeError, PyValueError},
    prelude::*,
    types::{PyDict, PyList},
};
use trace::Located;
type Obj<'py> = Bound<'py, PyAny>;

const MAC: (&str, &str) = (
    "chrono-pr-macos-aarch64",
    "3bbd32078b550fa0b70b5b2c35f415cc9061c038f8db3c12bbab53741a4ac6f2",
);
const LINUX: (&str, &str) = (
    "chrono-pr-linux-x86_64",
    "922904543af3e7cc2f84be0e8f90623d015896751e126833bd24486ee90824bd",
);

fn options<'py>(py: Python<'py>, options: &[(&str, &Obj<'py>)]) -> PyResult<Bound<'py, PyDict>> {
    let kwargs = PyDict::new(py);
    for (key, value) in options {
        kwargs.set_item(key, value)?;
    }
    Ok(kwargs)
}

fn as_error(py: Python<'_>, failure: &Obj<'_>) -> PyResult<PyErr> {
    let builtins = py.import("builtins")?;
    let kind = failure.get_item("exception").at(py, trace::KIND)?;
    let kind = kind.extract::<String>().unwrap_or_default();
    let exc = match policy::exception(&kind) {
        Exception::Assertion => {
            let tuple = failure.call_method1("get", ("tuple",))?;
            let argument = policy::assertion_argument(
                tuple.is_instance_of::<PyList>(),
                |key| failure.get_item(key).at(py, trace::DETAIL),
                || tuple.is_truthy(),
            )?;
            let value = match argument {
                AssertionArgument::List => builtins.getattr("tuple")?.call1((tuple,))?,
                AssertionArgument::TupleDetail(detail) => {
                    builtins.getattr("tuple")?.call1((detail,))?
                }
                AssertionArgument::Detail(detail) => detail,
            };
            builtins.getattr("AssertionError")?.call1((value,))?
        }
        Exception::Os => {
            let errno = failure.get_item("errno").at(py, trace::ERRNO)?;
            let reason = py.import("os")?.call_method1("strerror", (&errno,))?;
            builtins.getattr("OSError")?.call1((
                errno,
                reason,
                failure.get_item("path").at(py, trace::PATH)?,
            ))?
        }
        Exception::Json => {
            let decoded = py
                .import("json")?
                .call_method1(
                    "loads",
                    (failure.get_item("document").at(py, trace::DOCUMENT)?,),
                )
                .at(py, trace::JSON);
            if let Some(error) =
                policy::json_exception(decoded, |error| error.is_instance_of::<PyValueError>(py))?
            {
                return Ok(error);
            }
            builtins.getattr("RuntimeError")?.call1((failure.str()?,))?
        }
        Exception::Key => builtins
            .getattr("KeyError")?
            .call1((failure.get_item("key").at(py, trace::KEY)?,))?,
        Exception::Value => builtins.getattr("ValueError")?.call1((format!(
            "bad query field: {}",
            failure.get_item("field").at(py, trace::FIELD)?.repr()?
        ),))?,
        Exception::Other => builtins.getattr("RuntimeError")?.call1((failure.str()?,))?,
    };
    Ok(PyErr::from_value(exc))
}

struct Context<'py> {
    py: Python<'py>,
    argv: Bound<'py, PyList>,
    path: Obj<'py>,
    parser: Obj<'py>,
    archive: Obj<'py>,
    fixture: Obj<'py>,
    product: Option<Obj<'py>>,
}
impl<'py> Context<'py> {
    fn new(py: Python<'py>, doc: &Obj<'py>) -> PyResult<Self> {
        let argv = py.import("sys")?.getattr("argv")?.cast_into::<PyList>()?;
        let path = py.import("pathlib")?.getattr("Path")?;
        let entry = path.call1((argv.get_item(0)?,))?;
        let kwargs = options(
            py,
            &[("prog", &entry.getattr("name")?), ("description", doc)],
        )?;
        let parser = py
            .import("argparse")?
            .getattr("ArgumentParser")?
            .call((), Some(&kwargs))?;
        let kw = PyDict::new(py);
        kw.set_item("type", &path)?;
        kw.set_item("help", "path to the independently installed executable")?;
        parser.call_method("add_argument", ("chrono_pr",), Some(&kw))?;
        let first = argv
            .get_item(1)
            .ok()
            .and_then(|v| v.extract::<String>().ok())
            .unwrap_or_default();
        let product = if policy::mock_mode(&first) {
            None
        } else {
            let kw = PyDict::new(py);
            kw.set_item("strict", true)?;
            Some(
                parser
                    .call_method0("parse_args")?
                    .getattr("chrono_pr")?
                    .call_method("resolve", (), Some(&kw))
                    .at(py, trace::PRODUCT)?,
            )
        };
        let archive = entry.call_method0("resolve")?;
        let fixture = archive.call_method1("with_name", ("historical.json",))?;
        Ok(Self {
            py,
            argv,
            path,
            parser,
            archive,
            fixture,
            product,
        })
    }

    fn payload(&self) -> PyResult<Obj<'py>> {
        let py = self.py;
        let system = py.import("platform")?;
        let os: String = system.call_method0("system")?.extract()?;
        let arch: String = system.call_method0("machine")?.extract()?;
        let (name, checksum) = match policy::platform(&os, &arch) {
            Platform::Mac => MAC,
            Platform::Linux => LINUX,
            Platform::Unsupported => {
                return self
                    .parser
                    .call_method1("exit", (1, "no offline verifier for this platform\n"))
            }
        };
        let archive = py
            .import("zipfile")?
            .getattr("ZipFile")?
            .call1((&self.archive,))
            .at(py, trace::ARCHIVE)?;
        let payload = archive.call_method1("read", (name,)).at(py, trace::MEMBER);
        let payload = policy::finish_with_cleanup(payload, || archive.call_method0("close"))?;
        let hash: String = py
            .import("hashlib")?
            .call_method1("sha256", (&payload,))?
            .call_method0("hexdigest")?
            .extract()?;
        if !policy::digest_matches(&hash, checksum) {
            return self.parser.call_method1(
                "exit",
                (1, format!("invalid offline verifier checksum for {name}\n")),
            );
        }
        Ok(payload)
    }

    fn execute(&self, dir: &Obj<'py>, payload: &Obj<'py>) -> PyResult<i64> {
        let py = self.py;
        let directory = self.path.call1((dir,))?;
        let verifier = directory.call_method1("joinpath", ("chrono-pr",))?;
        verifier
            .call_method1("write_bytes", (payload,))
            .at(py, trace::WRITE)?;
        verifier
            .call_method1("chmod", (0o700,))
            .at(py, trace::CHMOD)?;
        let (result, receipt, channel) = policy::launch_command(
            PyList::empty(py),
            &verifier,
            &self.fixture,
            self.product.as_ref(),
            |cmd, argument| {
                match argument {
                    CommandArgument::Text(text) => cmd.append(text)?,
                    CommandArgument::Value(value) => cmd.append(value)?,
                }
                Ok(cmd)
            },
            |name| directory.call_method1("joinpath", (name,)),
            |cmd, argument| {
                match argument {
                    MockArgument::Receipt(receipt) => cmd.append(receipt)?,
                    MockArgument::ForwardFrom(first) => {
                        for item in self.argv.iter().skip(first) {
                            cmd.append(item)?;
                        }
                    }
                }
                Ok(cmd)
            },
            |cmd, channel| {
                let subprocess = py.import("subprocess")?;
                let kwargs = PyDict::new(py);
                match channel {
                    StderrChannel::Capture => {
                        kwargs.set_item("stderr", subprocess.getattr("PIPE")?)?
                    }
                    StderrChannel::Inherit => kwargs.set_item("stderr", py.None())?,
                }
                subprocess
                    .call_method("run", (cmd,), Some(&kwargs))
                    .at(py, trace::RUN)
            },
        )?;
        let stderr = result.getattr("stderr")?;
        match policy::receipt(
            matches!(channel, StderrChannel::Inherit),
            stderr.is_truthy(),
            || receipt.call_method0("exists")?.is_truthy(),
        )? {
            Receipt::File => {
                let failure = py
                    .import("json")?
                    .call_method1("loads", (receipt.call_method0("read_bytes")?,))
                    .at(py, trace::RECEIPT)?;
                return Err(as_error(py, &failure).at(py, trace::MOCK_CALL)?)
                    .at(py, trace::MOCK_RAISE);
            }
            Receipt::Stderr => {
                let decoded = py.import("json")?.call_method1("loads", (&stderr,));
                let failure = policy::stderr_decode_result(decoded, |error| {
                    error.is_instance_of::<PyValueError>(py)
                        || error.is_instance_of::<PyUnicodeDecodeError>(py)
                })?;
                let dictionary = failure.as_ref().filter(|v| v.is_instance_of::<PyDict>());
                if let Some(failure) =
                    policy::stderr_exception(dictionary, |value, key| value.contains(key))?
                {
                    let rebuilt = as_error(py, failure).at(py, trace::ERROR);
                    let (error, raise) =
                        policy::stderr_raise(rebuilt, |key| failure.contains(key))?;
                    if let policy::Raise::Chained = raise {
                        let err = py
                            .import("builtins")?
                            .getattr("AssertionError")?
                            .call1((failure.get_item("case")?,))?;
                        let err = PyErr::from_value(err);
                        err.set_cause(py, Some(error));
                        return Err(err).at(py, trace::CASE);
                    }
                    return Err(error).at(py, trace::PLAIN);
                }
                py.import("sys")?
                    .getattr("stderr")?
                    .getattr("buffer")?
                    .call_method1("write", (&stderr,))?;
            }
            Receipt::None => (),
        }
        Ok(policy::exit_code(result.getattr("returncode")?.extract()?))
    }
}

#[pyfunction]
fn main(py: Python<'_>, doc: &Obj<'_>) -> PyResult<i64> {
    let context = Context::new(py, doc)?;
    let payload = context.payload()?;
    let kwargs = PyDict::new(py);
    kwargs.set_item("prefix", "chrono-pr-verifier-")?;
    let stage = py
        .import("tempfile")?
        .getattr("TemporaryDirectory")?
        .call((), Some(&kwargs))
        .at(py, trace::STAGE)?;
    let out = context.execute(&stage.call_method0("__enter__")?, &payload);
    policy::finish_with_cleanup(out, || stage.call_method0("cleanup"))
}
#[pymodule]
fn chrono_pr_offline(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(main, module)?)?;
    Ok(())
}
