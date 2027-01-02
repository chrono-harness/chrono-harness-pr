//! Preserve the public CPython traceback at the Python-to-Rust boundary.
//! Code locations are constructed solely as traceback metadata. The interpreter
//! never evaluates the recorded expressions.
use super::policy;
#[cfg(not(verus_keep_ghost))]
use pyo3::{ffi, prelude::*};
#[cfg(not(verus_keep_ghost))]
use std::ffi::c_void;
#[cfg(not(verus_keep_ghost))]
use verus_builtin_macros::verus;
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

verus! {

pub struct Site {
    pub line: u32,
    pub source: &'static str,
    pub expression: &'static str,
}

pub struct Layout {
    pub blanks: usize,
    pub blocks: usize,
    pub colon: bool,
}

/// The adapter observes Rust's leading and trailing whitespace trimming.
/// Blank lines put the original source on the requested one-based line.
pub fn layout(line: u32, indent: usize, trimmed_end: &[u8]) -> (out: Option<Layout>)
    ensures
        out.is_some() == (indent >= 4 && line >= 2 && line as int - 1 >= indent as int / 4),
        out matches Some(site) ==> {
            &&& site.blocks == indent as int / 4 - 1
            &&& site.blanks + 2 + site.blocks == line as int
            &&& 4 * (site.blocks + 1) <= indent
            &&& site.colon == (trimmed_end@.len() > 0 && trimmed_end@.last() == b':')
        },
{
    if indent < 4 || line < 2 { return None; }
    let blocks = indent / 4 - 1;
    let line = line as usize;
    if blocks > line - 2 { return None; }
    let len = trimmed_end.len();
    Some(Layout {
        blanks: line - 2 - blocks,
        blocks,
        colon: len > 0 && trimmed_end[len - 1] == b':',
    })
}

/// A missing expression uses column zero. Width is measured in UTF-8 bytes,
/// the same units as CPython instruction columns.
pub fn expression_span(found: Option<usize>, width: usize) -> (span: Option<(usize, usize)>)
    ensures {
        let start = found.unwrap_or(0);
        match span {
            Some((col, end)) => col == start && end == start as int + width,
            None => start as int + width > usize::MAX,
        }
    },
{
    let start = found.unwrap_or(0);
    if width > usize::MAX - start { None }
    else { Some((start, start + width)) }
}

#[verifier::prophetic]
pub open spec fn scan_advanced<S, E, N>(
    before: (S, i32), next: N, after: (S, i32),
) -> bool
    where N: Fn(S, i32) -> Result<Option<(S, i32)>, E>,
{
    next.ensures(before, Ok(Some(after)))
}

#[verifier::prophetic]
pub open spec fn scan_link<S, E, N>(states: Seq<(S, i32)>, next: N, i: int) -> bool
    where N: Fn(S, i32) -> Result<Option<(S, i32)>, E>,
{
    scan_advanced(states[i], next, states[i + 1])
}

#[verifier::prophetic]
pub open spec fn scan_prefix<S, E, N>(
    start: S, states: Seq<(S, i32)>, next: N,
) -> bool
    where N: Fn(S, i32) -> Result<Option<(S, i32)>, E>,
{
    &&& states.len() > 0
    &&& states[0] == (start, 0i32)
    &&& forall|i: int| 0 <= i < states.len() - 1 ==>
        #[trigger] scan_link(states, next, i)
}

#[verifier::prophetic]
pub open spec fn completed_scan<S, E, N>(
    start: S, states: Seq<(S, i32)>, next: N, result: Result<i32, E>,
) -> bool
    where N: Fn(S, i32) -> Result<Option<(S, i32)>, E>,
{
    scan_prefix(start, states, next)
    && match result {
        Ok(offset) => offset == states.last().1 && next.ensures(states.last(), Ok(None)),
        Err(error) => next.ensures(states.last(), Err(error)),
    }
}

/// Consume each observation with the previous offset. Exhaustion returns the
/// last offset. An iterator or instruction error ends the same scan.
#[verifier::exec_allows_no_decreases_clause]
pub fn scan_positions<S, E, N>(start: S, next: N) -> (result: Result<i32, E>)
    where N: Fn(S, i32) -> Result<Option<(S, i32)>, E>,
    requires forall|iterator: S, offset: i32| next.requires((iterator, offset)),
    ensures exists|states: Seq<(S, i32)>| #[trigger] completed_scan(start, states, next, result),
{
    let ghost mut states = seq![(start, 0i32)];
    let mut cursor = (start, 0i32);
    loop
        invariant
            scan_prefix(start, states, next),
            states.last() == cursor,
            forall|iterator: S, offset: i32| next.requires((iterator, offset)),
    {
        let ghost before = cursor;
        let observation = next(cursor.0, cursor.1);
        assert(next.ensures(before, observation));
        match observation {
            Ok(None) => {
                assert(completed_scan(start, states, next, Ok(before.1)));
                return Ok(cursor.1);
            },
            Err(error) => {
                assert(completed_scan(start, states, next, Err(error)));
                return Err(error);
            },
            Ok(Some(advanced)) => {
                proof {
                    let prefix = states;
                    states = prefix.push(advanced);
                    assert forall|i: int| 0 <= i < states.len() - 1 implies
                        #[trigger] scan_link(states, next, i) by {
                        if i < prefix.len() - 1 {
                            assert(states[i] == prefix[i] && states[i + 1] == prefix[i + 1]);
                            assert(scan_link(prefix, next, i));
                        } else {
                            assert(states[i] == before && states[i + 1] == advanced);
                        }
                    };
                }
                cursor = advanced;
            },
        }
    }
}

/// Install the traceback before consulting linecache. Python before 3.11
/// consumes offset zero, and Python before 3.13 leaves linecache alone.
pub fn attach_display<E, P, T, C>(minor: u8, positions: P, install: T, cache: C)
    -> (result: Result<(), E>)
    where P: FnOnce() -> Result<i32, E>, T: FnOnce(i32) -> Result<(), E>,
          C: FnOnce() -> Result<(), E>,
    requires
        minor >= 11 ==> positions.requires(()),
        minor < 11 ==> install.requires((0i32,)),
        forall|offset: i32| minor >= 11 && #[trigger] positions.ensures((), Ok(offset))
            ==> install.requires((offset,)),
        forall|offset: i32, installed: Result<(), E>| minor >= 13 && positions.ensures((), Ok(offset))
            && #[trigger] install.ensures((offset,), installed) && installed is Ok ==> cache.requires(()),
    ensures
        exists|position: Result<i32, E>| #[trigger] display_position(minor, positions, position)
            && match position {
                Err(error) => result == Err(error),
                Ok(offset) => exists|installed: Result<(), E>| #[trigger] install.ensures((offset,), installed)
                    && match installed {
                        Ok(()) if minor >= 13 => cache.ensures((), result),
                        _ => result == installed,
                    },
            },
{
    let (read, update) = policy::traceback_features(minor);
    let position = if read {
        let position = positions();
        assert(positions.ensures((), position));
        position
    } else { Ok(0) };
    assert(display_position(minor, positions, position));
    let offset = match position {
        Ok(offset) => offset,
        Err(error) => return Err(error),
    };
    let installed = install(offset);
    assert(install.ensures((offset,), installed));
    if update && installed.is_ok() {
        assert(positions.ensures((), Ok(offset)));
        assert(install.ensures((offset,), installed));
        cache()
    } else {
        installed
    }
}

#[verifier::prophetic]
pub open spec fn display_position<E, P: FnOnce() -> Result<i32, E>>(
    minor: u8, positions: P, offset: Result<i32, E>,
) -> bool {
    if minor >= 11 { positions.ensures((), offset) } else { offset == Ok(0) }
}

#[verifier::prophetic]
pub open spec fn cache_lines<Q, L, E, R, N>(
    lookup: Result<Q, E>, read: R, rebuild: N, lines: Result<L, E>,
) -> bool
    where R: FnOnce(Q, usize) -> Result<L, E>,
          N: FnOnce(usize, usize, &'static str) -> Result<L, E>,
{
    match lookup {
        Ok(entry) => read.ensures((entry, 2usize), lines),
        Err(_) => rebuild.ensures((96usize, 95usize, "    sys.exit(main())\n"), lines),
    }
}

/// The old cache lookup is opportunistic. A found entry is read in place.
/// Failed lookup rebuilds, while a failed read or write keeps its own error.
pub fn update_linecache<'a, Q, L, E, R, N, W, S>(
    lookup: Result<Q, E>, line: u32, source: &'a str, read: R, rebuild: N, write: W, store: S,
) -> (result: Result<(), E>)
    where R: FnOnce(Q, usize) -> Result<L, E>,
          N: FnOnce(usize, usize, &'static str) -> Result<L, E>,
          W: FnOnce(L, usize, &'a str) -> Result<L, E>, S: FnOnce(L) -> Result<(), E>,
    requires
        line > 0,
        lookup is Ok ==> read.requires((lookup->Ok_0, 2usize)),
        lookup is Err ==> rebuild.requires((96usize, 95usize, "    sys.exit(main())\n")),
        forall|lines: L| #[trigger] cache_lines(lookup, read, rebuild, Ok(lines))
            ==> write.requires((lines, (line - 1) as usize, source)),
        forall|lines: L, updated: L| cache_lines(lookup, read, rebuild, Ok(lines))
            && #[trigger] write.ensures((lines, (line - 1) as usize, source), Ok(updated))
            ==> store.requires((updated,)),
    ensures
        exists|lines: Result<L, E>| #[trigger] cache_lines(lookup, read, rebuild, lines)
            && match lines {
                Err(error) => result == Err(error),
                Ok(lines) => exists|updated: Result<L, E>|
                    #[trigger] write.ensures((lines, (line - 1) as usize, source), updated)
                    && match updated {
                        Err(error) => result == Err(error),
                        Ok(updated) => store.ensures((updated,), result),
                    },
            },
{
    let lines = match lookup {
        Ok(entry) => {
            let ghost original = entry;
            let lines = read(entry, 2);
            assert(read.ensures((original, 2usize), lines));
            lines
        },
        Err(_) => {
            let lines = rebuild(96, 95, "    sys.exit(main())\n");
            assert(rebuild.ensures((96usize, 95usize, "    sys.exit(main())\n"), lines));
            lines
        },
    };
    assert(cache_lines(lookup, read, rebuild, lines));
    let lines = match lines {
        Ok(lines) => lines,
        Err(error) => return Err(error),
    };
    let index = (line - 1) as usize;
    let ghost before = lines;
    let updated = write(lines, index, source);
    assert(write.ensures((before, index, source), updated));
    match updated {
        Err(error) => Err(error),
        Ok(lines) => store(lines),
    }
}

} // verus!

#[cfg(not(verus_keep_ghost))]
extern "C" {
    fn PyFrame_New(
        thread: *mut ffi::PyThreadState,
        code: *mut c_void,
        globals: *mut ffi::PyObject,
        locals: *mut ffi::PyObject,
    ) -> *mut ffi::PyObject;
}
#[cfg(not(verus_keep_ghost))]
impl Site {
    fn attach(&self, py: Python<'_>, error: &PyErr) -> PyResult<()> {
        let sys = py.import("sys")?;
        let main = sys.getattr("modules")?.get_item("__main__")?;
        let filename = main.getattr("__file__")?;
        let function = policy::traceback_frame(self.line);
        let indent = self.source.len() - self.source.trim_start().len();
        let layout = layout(self.line, indent, self.source.trim_end().as_bytes())
            .ok_or_else(|| pyo3::exceptions::PyValueError::new_err("invalid traceback location"))?;
        let mut snippet = "\n".repeat(layout.blanks);
        snippet.push_str(&format!("def {function}():\n"));
        for depth in 0..layout.blocks {
            snippet.push_str(&format!("{}if True:\n", " ".repeat(4 * (depth + 1))));
        }
        snippet.push_str(self.source);
        if layout.colon {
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
        attach_display(
            minor,
            || {
                let span =
                    expression_span(self.source.find(self.expression), self.expression.len())
                        .ok_or_else(|| {
                            pyo3::exceptions::PyValueError::new_err("invalid traceback span")
                        })?;
                let instructions = py
                    .import("dis")?
                    .call_method1("get_instructions", (&code,))?
                    .try_iter()?;
                scan_positions(
                    instructions,
                    |mut iter: Bound<'_, pyo3::types::PyIterator>, previous| {
                        let Some(step) = iter.next().transpose()? else {
                            return Ok(None);
                        };
                        let position = step.getattr("positions")?;
                        let instruction_line =
                            position.getattr("lineno")?.extract::<Option<u32>>()?;
                        let offset = policy::traceback_offset(
                            previous,
                            self.line,
                            instruction_line,
                            span,
                            || {
                                let begin =
                                    position.getattr("col_offset")?.extract::<Option<usize>>()?;
                                let end = position
                                    .getattr("end_col_offset")?
                                    .extract::<Option<usize>>()?;
                                Ok((begin, end))
                            },
                            || step.getattr("offset")?.extract::<i32>(),
                        )?;
                        Ok(Some((iter, offset)))
                    },
                )
            },
            |offset| {
                let tb = py.import("types")?.getattr("TracebackType")?.call1((
                    error.traceback(py),
                    frame,
                    offset,
                    self.line,
                ))?;
                error.value(py).setattr("__traceback__", tb)
            },
            || {
                let cache = py.import("linecache")?.getattr("cache")?;
                update_linecache(
                    cache.get_item(&filename),
                    self.line,
                    self.source,
                    |entry: Bound<'_, PyAny>, index| entry.get_item(index),
                    |size, entry, text| {
                        let list = pyo3::types::PyList::new(py, vec!["\n"; size])?;
                        list.set_item(entry, text)?;
                        Ok(list.into_any())
                    },
                    |lines: Bound<'_, PyAny>, index, source| {
                        lines.set_item(index, format!("{source}\n"))?;
                        Ok(lines)
                    },
                    |lines| cache.set_item(&filename, (0, py.None(), lines, &filename)),
                )
            },
        )
    }
}

#[cfg(not(verus_keep_ghost))]
pub trait Located<T> {
    fn at(self, py: Python<'_>, site: Site) -> PyResult<T>;
}
#[cfg(not(verus_keep_ghost))]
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
