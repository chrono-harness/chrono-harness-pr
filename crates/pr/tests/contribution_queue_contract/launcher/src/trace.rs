//! Preserve the public CPython traceback at the Python-to-Rust boundary.
//! Code locations are constructed solely as traceback metadata. The interpreter
//! never evaluates the recorded expressions.
use crate::policy;
use pyo3::{ffi, prelude::*};
use std::ffi::c_void;

pub struct Site {
    pub line: u32,
    pub source: &'static str,
    pub expression: &'static str,
}

extern "C" {
    fn PyFrame_New(
        thread: *mut ffi::PyThreadState,
        code: *mut c_void,
        globals: *mut ffi::PyObject,
        locals: *mut ffi::PyObject,
    ) -> *mut ffi::PyObject;
}
impl Site {
    fn attach(&self, py: Python<'_>, error: &PyErr) -> PyResult<()> {
        let sys = py.import("sys")?;
        let main = sys.getattr("modules")?.get_item("__main__")?;
        let filename = main.getattr("__file__")?;
        let function = policy::traceback_frame(self.line);
        let indent = self.source.len() - self.source.trim_start().len();
        let blocks = indent / 4 - 1;
        let mut snippet = "\n".repeat(self.line as usize - 2 - blocks);
        snippet.push_str(&format!("def {function}():\n"));
        for depth in 0..blocks {
            snippet.push_str(&format!("{}if True:\n", " ".repeat(4 * (depth + 1))));
        }
        snippet.push_str(self.source);
        if self.source.trim_end().ends_with(':') {
            snippet.push_str(" pass");
        }
        let code = py
            .import("builtins")?
            .getattr("compile")?
            .call1((snippet, &filename, "exec"))?
            .getattr("co_consts")?
            .get_item(0)?;
        let globals = main.getattr("__dict__")?;
        let frame = unsafe {
            Bound::<PyAny>::from_owned_ptr_or_err(
                py,
                PyFrame_New(
                    ffi::PyThreadState_Get(),
                    code.as_ptr().cast(),
                    globals.as_ptr(),
                    std::ptr::null_mut(),
                ),
            )?
        };
        let minor: u8 = sys.getattr("version_info")?.getattr("minor")?.extract()?;
        let (read_positions, update_linecache) = policy::traceback_features(minor);
        let mut offset = 0;
        if read_positions {
            let col = self.source.find(self.expression).unwrap_or(0);
            let span = (col, col + self.expression.len());
            for step in py
                .import("dis")?
                .call_method1("get_instructions", (&code,))?
                .try_iter()?
            {
                let step = step?;
                let position = step.getattr("positions")?;
                let instruction_line = position.getattr("lineno")?.extract::<Option<u32>>()?;
                offset = policy::traceback_offset(
                    offset,
                    self.line,
                    instruction_line,
                    span,
                    || {
                        let begin = position.getattr("col_offset")?.extract::<Option<usize>>()?;
                        let end = position
                            .getattr("end_col_offset")?
                            .extract::<Option<usize>>()?;
                        Ok((begin, end))
                    },
                    || step.getattr("offset")?.extract::<i32>(),
                )?;
            }
        }
        let tb = py.import("types")?.getattr("TracebackType")?.call1((
            error.traceback(py),
            frame,
            offset,
            self.line,
        ))?;
        error.value(py).setattr("__traceback__", tb)?;
        if update_linecache {
            let cache = py.import("linecache")?.getattr("cache")?;
            let lines = if let Ok(old) = cache.get_item(&filename) {
                old.get_item(2)?
            } else {
                let lines = vec!["\n"; 96];
                let list = pyo3::types::PyList::new(py, lines)?;
                list.set_item(95, "    sys.exit(main())\n")?;
                list.into_any()
            };
            lines.set_item(self.line as usize - 1, format!("{}\n", self.source))?;
            cache.set_item(&filename, (0, py.None(), lines, &filename))?;
        }
        Ok(())
    }
}

pub trait Located<T> {
    fn at(self, py: Python<'_>, site: Site) -> PyResult<T>;
}
impl<T> Located<T> for PyResult<T> {
    fn at(self, py: Python<'_>, site: Site) -> PyResult<T> {
        self.map_err(|e| {
            policy::traceback_error(site.attach(py, &e), || {
                PyErr::from_value(e.value(py).clone().into_any())
            })
        })
    }
}

pub const KIND: Site = Site {
    line: 21,
    source: r#"    kind = failure["exception"]"#,
    expression: r#"failure["exception"]"#,
};
pub const DETAIL: Site = Site {
    line: 25,
    source: r#"        detail = failure["detail"]"#,
    expression: r#"failure["detail"]"#,
};
pub const ERRNO: Site = Site {
    line: 28,
    source: r#"        number = failure["errno"]"#,
    expression: r#"failure["errno"]"#,
};
pub const PATH: Site = Site {
    line: 29,
    source: r#"        return OSError(number, os.strerror(number), failure["path"])"#,
    expression: r#"failure["path"]"#,
};
pub const JSON: Site = Site {
    line: 32,
    source: r#"            json.loads(failure["document"])"#,
    expression: r#"json.loads(failure["document"])"#,
};
pub const KEY: Site = Site {
    line: 36,
    source: r#"        return KeyError(failure["key"])"#,
    expression: r#"failure["key"]"#,
};
pub const FIELD: Site = Site {
    line: 38,
    source: r#"        return ValueError("bad query field: %r" % failure["field"])"#,
    expression: r#"failure["field"]"#,
};
pub const PRODUCT: Site = Site {
    line: 49,
    source: r#"        product = parser.parse_args().chrono_pr.resolve(strict=True)"#,
    expression: r#"parser.parse_args().chrono_pr.resolve(strict=True)"#,
};
pub const ARCHIVE: Site = Site {
    line: 66,
    source: r#"    with zipfile.ZipFile(archive) as bundle:"#,
    expression: r#"zipfile.ZipFile(archive)"#,
};
pub const MEMBER: Site = Site {
    line: 67,
    source: r#"        payload = bundle.read(asset)"#,
    expression: r#"bundle.read(asset)"#,
};
pub const STAGE: Site = Site {
    line: 70,
    source: r#"    with tempfile.TemporaryDirectory(prefix="chrono-pr-verifier-") as directory:"#,
    expression: r#"tempfile.TemporaryDirectory(prefix="chrono-pr-verifier-")"#,
};
pub const WRITE: Site = Site {
    line: 72,
    source: r#"        verifier.write_bytes(payload)"#,
    expression: r#"verifier.write_bytes(payload)"#,
};
pub const CHMOD: Site = Site {
    line: 73,
    source: r#"        verifier.chmod(0o700)"#,
    expression: r#"verifier.chmod(0o700)"#,
};
pub const RUN: Site = Site {
    line: 77,
    source: r#"        result = subprocess.run(command, stderr=None if mock else subprocess.PIPE)"#,
    expression: r#"subprocess.run(command, stderr=None if mock else subprocess.PIPE)"#,
};
pub const ERROR: Site = Site {
    line: 84,
    source: r#"                error = exception_from(failure)"#,
    expression: r#"exception_from(failure)"#,
};
pub const CASE: Site = Site {
    line: 86,
    source: r#"                    raise AssertionError(failure["case"]) from error"#,
    expression: r#"raise AssertionError(failure["case"]) from error"#,
};
pub const PLAIN: Site = Site {
    line: 87,
    source: r#"                raise error"#,
    expression: r#"raise error"#,
};
pub const RECEIPT: Site = Site {
    line: 90,
    source: r#"            failure = json.loads(receipt.read_bytes())"#,
    expression: r#"json.loads(receipt.read_bytes())"#,
};
pub const MOCK_RAISE: Site = Site {
    line: 91,
    source: r#"            raise exception_from(failure)"#,
    expression: r#"raise exception_from(failure)"#,
};

pub const MOCK_CALL: Site = Site {
    expression: "exception_from(failure)",
    ..MOCK_RAISE
};
pub const DOCUMENT: Site = Site {
    expression: "failure[\"document\"]",
    ..JSON
};
