//! Offline contract for an independently installed chrono-pr binary.
#![allow(unexpected_cfgs)]

#[cfg(not(verus_keep_ghost))]
#[allow(dead_code)]
#[path = "../support/gh.rs"]
mod mock_gh;
#[cfg(not(verus_keep_ghost))]
#[allow(dead_code)]
#[path = "../../src/gh_process.rs"]
mod process;

#[cfg(not(verus_keep_ghost))]
use verus_builtin_macros::verus;
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

verus! {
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
    fn list(value: &Value) -> &[Value] {
        value.as_array().expect("fixture array")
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

    fn normalize(value: &mut Value) {
        match value {
            Value::Object(fields) => {
                for (key, item) in fields {
                    if super::observation_time_field(key) {
                        assert!(item.as_str().is_some_and(valid_time), "{key}: {item}");
                        *item = json!("<observation-time>");
                    } else {
                        normalize(item);
                    }
                }
            }
            Value::Array(items) => items.iter_mut().for_each(normalize),
            _ => {}
        }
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
        assert_eq!(prefix, GET);
        assert_eq!(call["stdin"], "");
        let (path, query) = url.split_once('?').ok_or("missing query string")?;
        assert!(!url.contains('#') && path.starts_with('/') && !path.starts_with("//"));
        assert_eq!(request["path"], path);
        assert!(query.split('&').all(|field| field.contains('=')));
        let mut params = serde_json::Map::new();
        for (key, value) in form_urlencoded::parse(query.as_bytes()) {
            assert!(
                params.insert(key.into_owned(), json!(value)).is_none(),
                "duplicate query parameter"
            );
        }
        let nonce = params.remove("_cq_observation").ok_or("missing nonce")?;
        let nonce = nonce.as_str().ok_or("invalid nonce")?;
        assert!(super::observation_nonce(nonce.as_bytes()), "{nonce}");
        assert_eq!(Value::Object(params), request["params"]);
        Ok(nonce.into())
    }

    fn run(binary: &Path, case: &Value, tape: &[&Value], args: &[String]) -> Result<Value> {
        let dir = tempfile::Builder::new()
            .prefix("chrono-pr-contract-")
            .tempdir()?;
        if case["missing_gh"] != true {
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
        assert!(result.failure.is_none(), "{:?}", result.failure);
        let stdout = std::str::from_utf8(&result.stdout)?;
        let stderr = std::str::from_utf8(&result.stderr)?;
        assert_eq!(
            result.exit_code.map(u64::from),
            case["exit"].as_u64(),
            "{stdout} {stderr}"
        );
        assert!(
            stderr.is_empty() && !stdout.contains(PRIVATE),
            "{stdout} {stderr}"
        );
        let calls = lines(&dir.path().join("calls.jsonl"))?;
        assert_eq!(calls.len(), tape.len(), "{stdout}");
        assert_eq!(lines(&dir.path().join("delivered.jsonl"))?, delivered);
        let mut nonces = BTreeSet::new();
        for (call, request) in calls.iter().zip(tape) {
            assert!(nonces.insert(validate_call(call, request)?), "reused nonce");
        }
        if case["help_output"] == true {
            assert!(stdout.contains("--repo") && stdout.contains("--pr"));
            return Ok(Value::Null);
        }
        let mut value = serde_json::from_str(stdout)?;
        normalize(&mut value);
        Ok(value)
    }

    pub fn check(binary: &Path) -> Result<()> {
        let history: Value = serde_json::from_str(include_str!("historical.json"))?;
        let extra: Value = serde_json::from_str(include_str!("additional.json"))?;
        let requests: Vec<_> = list(&history["requests"])
            .iter()
            .chain(list(&extra["requests"]))
            .collect();
        let cases = list(&history["cases"]);
        assert_eq!(cases.len(), 50);
        let mut baseline = None;
        let mut passed = 0;
        for (i, case) in cases.iter().chain(list(&extra["cases"])).enumerate() {
            let (name, args) = if i < cases.len() {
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
                    format!("{} [{i}]{suffix}", case["name"].as_str().unwrap()),
                    args,
                )
            } else {
                (
                    case["name"].as_str().unwrap().into(),
                    serde_json::from_value(case["args"].clone())?,
                )
            };
            let tape: Vec<_> = list(&case["requests"])
                .iter()
                .map(|n| requests[n.as_u64().unwrap() as usize])
                .collect();
            let actual =
                run(binary, case, &tape, &args).map_err(|error| format!("{name}: {error}"))?;
            if let Some(digest) = case["digest"].as_str() {
                assert_eq!(
                    Sha256::digest(historical_json(&actual))
                        .iter()
                        .map(|byte| format!("{byte:02x}"))
                        .collect::<String>(),
                    digest,
                    "{name}: {actual}"
                );
            } else if let Some(branch) = case["focused_base_ref"].as_str() {
                let mut expected: Value = baseline.clone().ok_or("missing focused baseline")?;
                expected["prs"]["ready"][0]["base_ref"] = json!(branch);
                assert_eq!(actual, expected, "{name}");
            } else {
                assert_eq!(actual, case["expected"], "{name}");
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
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os();
    if std::path::Path::new(&args.next().unwrap()).file_name() == Some("gh".as_ref()) {
        mock_gh::main();
        return Ok(());
    }
    let binary = args
        .next()
        .ok_or("expected path to independently installed chrono-pr")?;
    if args.next().is_some() {
        return Err("expected one chrono-pr path".into());
    }
    offline::check(&std::fs::canonicalize(binary)?)
}
