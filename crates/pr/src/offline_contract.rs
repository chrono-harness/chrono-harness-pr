//! Offline contract for an independently installed chrono-pr binary.
#![allow(unexpected_cfgs)]

#[cfg(not(verus_keep_ghost))]
use crate::gh_process as process;

#[cfg(not(verus_keep_ghost))]
use verus_builtin_macros::verus;
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

verus! {
/// Decide which observation prevents the driver from accepting a subprocess result.
#[derive(Debug, PartialEq, Eq)]
pub enum ProcessObservation { Collected, Unfinished, WrongRequestCount, WrongExit, UnexpectedStderr, PrivateOutput }

pub fn process_observation(completed: bool, calls: usize, requests: usize, observed: Option<u64>, expected: u64,
    empty_stderr: bool, contains_private: bool) -> (result: ProcessObservation)
    ensures result == if !completed { ProcessObservation::Unfinished }
        else if calls != requests { ProcessObservation::WrongRequestCount }
        else if observed != Some(expected) { ProcessObservation::WrongExit }
        else if !empty_stderr { ProcessObservation::UnexpectedStderr }
        else if contains_private { ProcessObservation::PrivateOutput }
        else { ProcessObservation::Collected },
{
    if !completed { ProcessObservation::Unfinished }
    else if calls != requests { ProcessObservation::WrongRequestCount }
    else if !matches!(observed, Some(code) if code == expected) { ProcessObservation::WrongExit }
    else if !empty_stderr { ProcessObservation::UnexpectedStderr }
    else if contains_private { ProcessObservation::PrivateOutput }
    else { ProcessObservation::Collected }
}

/// Additional cases refer to a fixed prefix of the historical request table.
/// Historical cases can only address the request table supplied by the caller.
pub fn fixture_request(index: usize, additional_case: bool, additional_start: usize,
    historical_count: usize, additional_count: usize) -> (source: Option<(bool, usize)>)
    ensures source == (if additional_case && index >= additional_start {
        if (index - additional_start) < additional_count {
            Some((true, (index - additional_start) as usize))
        } else { None }
    } else if index < historical_count { Some((false, index)) } else { None }),
{
    if additional_case && index >= additional_start {
        let offset = index - additional_start;
        if offset < additional_count { Some((true, offset)) } else { None }
    } else if index < historical_count { Some((false, index)) } else { None }
}

pub fn observation_nonce(bytes: &[u8]) -> (valid: bool)
    ensures valid == (bytes.len() == 32 && forall|i: int| 0 <= i < bytes.len()
        ==> (48 <= #[trigger] bytes@[i] <= 57 || 97 <= bytes@[i] <= 102))
{
    if bytes.len() != 32 { return false; }
    let mut i = 0;
    while i < bytes.len()
        invariant i <= bytes.len(), bytes.len() == 32,
            forall|j: int| 0 <= j < i ==> (48 <= #[trigger] bytes@[j] <= 57 || 97 <= bytes@[j] <= 102),
        decreases bytes.len() - i,
    {
        let b = bytes[i];
        if !(48 <= b && b <= 57 || 97 <= b && b <= 102) { return false; }
        i += 1;
    }
    true
}
/// Each UTC timestamp has a whole second or one to nine fractional digits.
pub open spec fn timestamp_byte(i: int, size: int, b: u8) -> bool {
    if i == size - 1 { b == 90 }
    else if i == 4 || i == 7 { b == 45 }
    else if i == 10 { b == 84 }
    else if i == 13 || i == 16 { b == 58 }
    else if i == 19 { b == 46 }
    else { 48 <= b && b <= 57 }
}

pub fn timestamp_shape(bytes: &[u8]) -> (valid: bool)
    ensures valid == ((bytes.len() == 20 || 22 <= bytes.len() <= 30)
        && forall|i: int| 0 <= i < bytes.len() ==> timestamp_byte(i, bytes.len() as int, #[trigger] bytes@[i]))
{
    let size = bytes.len();
    if size != 20 && (size < 22 || size > 30) { return false; }
    let mut i = 0;
    while i < size
        invariant i <= size, size == bytes.len(), 20 <= size <= 30,
            forall|j: int| 0 <= j < i ==> timestamp_byte(j, size as int, #[trigger] bytes@[j]),
        decreases size - i,
    {
        let b = bytes[i];
        let accepted = if i == size - 1 { b == 90u8 }
            else if i == 4 || i == 7 { b == 45u8 }
            else if i == 10 { b == 84u8 }
            else if i == 13 || i == 16 { b == 58u8 }
            else if i == 19 { b == 46u8 }
            else { 48u8 <= b && b <= 57u8 };
        if !accepted { return false; }
        i += 1;
    }
    true
}

pub fn observation_time_field(key: &String) -> (yes: bool)
    ensures yes == (key@ == "started_at"@ || key@ == "completed_at"@
        || key@ == "observed_at"@ || key@ == "validated_at"@)
{
    *key == "started_at".to_string() || *key == "completed_at".to_string() || *key == "observed_at".to_string() || *key == "validated_at".to_string()
}

}

#[cfg(not(verus_keep_ghost))]
mod offline {
    use serde_json::{Value, json};
    use sha2::{Digest, Sha256};
    use std::{
        collections::{BTreeMap, BTreeSet},
        error::Error,
        fmt::Write,
        fs,
        path::Path,
        time::Duration,
    };
    use time::{Date, Month, Time};

    const REPO: &str = "the-omega-institute/trureturing";
    const PRIVATE: &str = "private diagnostics and response body";
    const GET: &[&str] = &[
        "api",
        "--hostname",
        "github.com",
        "--method",
        "GET",
        "-H",
        "Accept: application/vnd.github+json",
        "-H",
        "X-GitHub-Api-Version: 2022-11-28",
        "-H",
        "Cache-Control: no-cache",
    ];

    type Result<T> = std::result::Result<T, Box<dyn Error>>;

    #[derive(Debug)]
    struct RequestCountError {
        observed: usize,
        expected: usize,
        stdout: String,
        stderr: String,
        observed_exit: Option<u64>,
        expected_exit: u64,
    }

    impl std::fmt::Display for RequestCountError {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            write!(
                f,
                "expected {} requests, observed {}; expected exit {}, observed {:?}",
                self.expected, self.observed, self.expected_exit, self.observed_exit
            )
        }
    }

    impl Error for RequestCountError {}

    fn list(value: &Value) -> Result<&[Value]> {
        value
            .as_array()
            .map(Vec::as_slice)
            .ok_or_else(|| "expected a fixture array".into())
    }

    // The recorded hashes use Python's sorted-key, ASCII JSON with spaced separators.
    fn historical_json(value: &Value) -> String {
        match value {
            Value::Object(fields) => {
                let sorted: BTreeMap<_, _> = fields.iter().collect();
                let items: Vec<_> = sorted
                    .into_iter()
                    .map(|(k, v)| format!("{}: {}", historical_json(&json!(k)), historical_json(v)))
                    .collect();
                format!("{{{}}}", items.join(", "))
            }
            Value::Array(items) => format!(
                "[{}]",
                items
                    .iter()
                    .map(historical_json)
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            Value::String(_) => {
                let mut out = String::new();
                for ch in value.to_string().chars() {
                    if ch < '\u{7f}' {
                        out.push(ch);
                    } else {
                        for unit in ch.encode_utf16(&mut [0; 2]) {
                            write!(&mut out, "\\u{unit:04x}").unwrap();
                        }
                    }
                }
                out
            }
            _ => value.to_string(),
        }
    }

    fn valid_time(s: &str) -> bool {
        if !super::timestamp_shape(s.as_bytes()) {
            return false;
        }
        let number = |start: usize, end: usize| s[start..end].parse::<u8>().ok();
        let date_time = || {
            let year: i32 = s[..4].parse().ok()?;
            if year < 1 {
                return None;
            }
            Date::from_calendar_date(year, Month::try_from(number(5, 7)?).ok()?, number(8, 10)?)
                .ok()?;
            Time::from_hms(number(11, 13)?, number(14, 16)?, number(17, 19)?).ok()
        };
        date_time().is_some()
    }

    fn normalize(value: &mut Value) -> Result<()> {
        match value {
            Value::Object(fields) => {
                for (key, item) in fields {
                    if super::observation_time_field(key) {
                        if !item.as_str().is_some_and(valid_time) {
                            return Err(
                                format!("invalid observation timestamp {key}: {item}").into()
                            );
                        }
                        *item = json!("<observation-time>");
                    } else {
                        normalize(item)?;
                    }
                }
            }
            Value::Array(items) => items.iter_mut().try_for_each(normalize)?,
            _ => {}
        }
        Ok(())
    }

    fn lines(path: &Path) -> Result<Vec<Value>> {
        match fs::read_to_string(path) {
            Ok(s) => s
                .lines()
                .map(|line| Ok(serde_json::from_str(line)?))
                .collect(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(vec![]),
            Err(e) => Err(e.into()),
        }
    }

    fn validate_call(call: &Value, request: &Value) -> Result<String> {
        let args: Vec<String> = serde_json::from_value(call["args"].clone())?;
        let (url, prefix) = args.split_last().ok_or("missing GET arguments")?;
        if prefix != GET || call["stdin"] != "" {
            return Err(format!("unexpected GET arguments or stdin: {call}").into());
        }
        let (path, query) = url.split_once('?').ok_or("missing query string")?;
        if url.contains('#')
            || !path.starts_with('/')
            || path.starts_with("//")
            || request["path"] != path
        {
            return Err(format!("unexpected request URL: {url}").into());
        }
        if !query.split('&').all(|field| field.contains('=')) {
            return Err("invalid query field".into());
        }
        let mut params = serde_json::Map::new();
        for (key, value) in form_urlencoded::parse(query.as_bytes()) {
            if params.insert(key.into_owned(), json!(value)).is_some() {
                return Err("duplicate query parameter".into());
            }
        }
        let nonce = params.remove("_cq_observation").ok_or("missing nonce")?;
        let nonce = nonce.as_str().ok_or("invalid nonce")?;
        if !super::observation_nonce(nonce.as_bytes()) {
            return Err("invalid nonce".into());
        }
        if Value::Object(params) != request["params"] {
            return Err(format!("unexpected request parameters: {url}").into());
        }
        Ok(nonce.into())
    }

    fn run(binary: &Path, case: &Value, tape: &[&Value], args: &[String]) -> Result<Value> {
        let dir = tempfile::Builder::new()
            .prefix("chrono-pr-contract-")
            .tempdir()?;
        if case["missing_gh"] != true {
            fs::write(
                dir.path().join(".chrono-pr-offline-replay"),
                b"chrono-pr/v1",
            )?;
            std::os::unix::fs::symlink(std::env::current_exe()?, dir.path().join("gh"))?;
        }
        let mut steps = vec![];
        let mut delivered = vec![];
        for (i, r) in tape.iter().enumerate() {
            let fault = r["fault"] == true;
            let stdout = if fault || r["invalid_json"] == true {
                PRIVATE.to_string()
            } else {
                r["body"].to_string()
            };
            let exit = i32::from(fault);
            steps.push(json!({"prefix":["api","--hostname"],"stdin":"","stdout":format!("{stdout}\n"),
                "stderr":if fault {format!("{PRIVATE}\n")} else {String::new()}, "record_delivery":true,"exit":exit}));
            delivered.push(json!({"index":i,"exit":exit}));
        }
        fs::write(dir.path().join("steps.json"), serde_json::to_vec(&steps)?)?;
        let home = dir.path().to_str().ok_or("non-UTF-8 temporary path")?;
        let env = [
            ("PATH", home),
            ("HOME", home),
            ("TMPDIR", home),
            ("LC_ALL", "C"),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
        let mut argv = vec!["contribution-queue".into()];
        argv.extend_from_slice(args);
        let result = super::process::run(
            dir.path(),
            binary,
            &argv,
            &env,
            &[],
            Duration::from_secs(120),
            usize::MAX,
        )?;
        let stdout = std::str::from_utf8(&result.stdout)?;
        let expected = case["exit"].as_u64().ok_or("missing expected exit code")?;
        let observed = result.exit_code.map(u64::from);
        let calls = if result.failure.is_none() {
            lines(&dir.path().join("calls.jsonl"))?
        } else {
            Vec::new()
        };
        let verdict = super::process_observation(
            result.failure.is_none(),
            calls.len(),
            tape.len(),
            observed,
            expected,
            result.stderr.is_empty(),
            stdout.contains(PRIVATE),
        );
        if verdict == super::ProcessObservation::WrongRequestCount {
            return Err(Box::new(RequestCountError {
                observed: calls.len(),
                expected: tape.len(),
                stdout: stdout.to_owned(),
                stderr: std::str::from_utf8(&result.stderr)?.to_owned(),
                observed_exit: observed,
                expected_exit: expected,
            }));
        }
        if verdict != super::ProcessObservation::Collected {
            return Err(format!("{verdict:?}: expected exit {expected}, observed {observed:?}, process failure {:?}", result.failure).into());
        }
        if lines(&dir.path().join("delivered.jsonl"))? != delivered {
            return Err("request count or delivery log differs from fixture".into());
        }
        let mut nonces = BTreeSet::new();
        for (call, request) in calls.iter().zip(tape) {
            if !nonces.insert(validate_call(call, request)?) {
                return Err("reused nonce".into());
            }
        }
        if case["help_output"] == true {
            if !stdout.contains("--repo") || !stdout.contains("--pr") {
                return Err("missing --repo or --pr in help output".into());
            }
            return Ok(Value::Null);
        }
        let mut value = serde_json::from_str(stdout)?;
        normalize(&mut value)?;
        Ok(value)
    }

    pub fn check(binary: &Path, fixture: Option<&Path>, python_errors: bool) -> Result<()> {
        let history: Value = match fixture {
            Some(path) => serde_json::from_slice(&fs::read(path)?)?,
            None => serde_json::from_str(include_str!(
                "../tests/contribution_queue_contract/historical.json"
            ))?,
        };
        let extra: Value = serde_json::from_str(include_str!(
            "../tests/contribution_queue_contract/additional.json"
        ))?;
        let historical_requests = list(&history["requests"])?;
        let additional_requests = list(&extra["requests"])?;
        let additional_start = serde_json::from_value(extra["additional_request_start"].clone())?;
        let cases = list(&history["cases"])?;
        if cases.len() != 50 {
            return Err("all 50 historical snapshots are required".into());
        }
        let mut baseline = None;
        let mut passed = 0;
        for (i, case) in cases.iter().chain(list(&extra["cases"])?).enumerate() {
            let historical_case = i < cases.len();
            let (name, args) = if historical_case {
                case["digest"]
                    .as_str()
                    .ok_or("missing historical receipt digest")?;
                let suffix = if i == 16 {
                    " / test_cli_error_is_versioned_json_and_nonzero"
                } else {
                    ""
                };
                let mut args = vec!["--repo".to_string(), REPO.to_string()];
                if !case["focused"].is_null() {
                    args.extend(["--pr".into(), case["focused"].to_string()]);
                }
                (
                    format!(
                        "{} [{i}]{suffix}",
                        case["name"].as_str().ok_or("missing fixture case name")?
                    ),
                    args,
                )
            } else {
                (
                    case["name"]
                        .as_str()
                        .ok_or("missing fixture case name")?
                        .into(),
                    serde_json::from_value(case["args"].clone())?,
                )
            };
            let tape: Vec<_> = list(&case["requests"])?
                .iter()
                .map(|n| {
                    let index = n
                        .as_u64()
                        .and_then(|n| usize::try_from(n).ok())
                        .ok_or("invalid fixture request index")?;
                    match super::fixture_request(
                        index,
                        !historical_case,
                        additional_start,
                        historical_requests.len(),
                        additional_requests.len(),
                    ) {
                        Some((false, n)) => Ok(&historical_requests[n]),
                        Some((true, n)) => Ok(&additional_requests[n]),
                        None => Err("invalid fixture request index"),
                    }
                })
                .collect::<std::result::Result<_, _>>()?;
            let actual = run(binary, case, &tape, &args).map_err(|error| {
                if let (true, Some(count)) =
                    (python_errors, error.downcast_ref::<RequestCountError>())
                {
                    return json!({
                        "case": name, "exception": "AssertionError",
                        "tuple": [count.observed, count.expected, count.stdout, count.stderr]
                    })
                    .to_string();
                }
                format!("{name}: {error}")
            })?;
            if let Some(digest) = case["digest"].as_str() {
                let observed = Sha256::digest(historical_json(&actual))
                    .iter()
                    .map(|byte| format!("{byte:02x}"))
                    .collect::<String>();
                if observed != digest {
                    return Err(
                        format!("{name}: expected digest {digest}, observed {observed}").into(),
                    );
                }
            } else if let Some(branch) = case["focused_base_ref"].as_str() {
                let mut expected: Value = baseline.clone().ok_or("missing focused baseline")?;
                expected["prs"]["ready"][0]["base_ref"] = json!(branch);
                if actual != expected {
                    return Err(format!("{name}: expected {expected}, observed {actual}").into());
                }
            } else if actual != case["expected"] {
                return Err(
                    format!("{name}: expected {}, observed {actual}", case["expected"]).into(),
                );
            }
            if i == 7 {
                baseline = Some(actual);
            }
            println!("PASS {name}");
            passed += 1;
        }
        println!("{passed} chrono-pr contribution queue CLI scenarios passed");
        Ok(())
    }
}

#[cfg(not(verus_keep_ghost))]
fn is_fixture(program: &std::ffi::OsStr) -> bool {
    let program = std::path::Path::new(program);
    program.file_name() == Some("gh".as_ref())
        && std::fs::read(".chrono-pr-offline-replay").is_ok_and(|s| s == b"chrono-pr/v1")
        && std::fs::read_link("gh")
            .and_then(std::fs::canonicalize)
            .ok()
            .zip(std::env::current_exe().and_then(std::fs::canonicalize).ok())
            .is_some_and(|(link, exe)| link == exe)
}

#[cfg(not(verus_keep_ghost))]
pub fn dispatch_fixture(program: &std::ffi::OsStr) {
    if !is_fixture(program) {
        return;
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let step = crate::contract_replay::replay(&args);
    std::process::exit(step["exit"].as_i64().unwrap_or(0) as i32);
}

/// Run the offline suite against the binary selected by the caller.
#[cfg(not(verus_keep_ghost))]
pub fn verify(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let (binary, fixture, python_errors) = match args {
        [binary] => (binary, None, false),
        [flag, file, binary] if flag == "--historical" => {
            (binary, Some(std::path::Path::new(file)), false)
        }
        [mode, flag, file, binary] if mode == "--python-errors" && flag == "--historical" => {
            (binary, Some(std::path::Path::new(file)), true)
        }
        _ => return Err("expected one chrono-pr path".into()),
    };
    offline::check(&std::fs::canonicalize(binary)?, fixture, python_errors)
}
