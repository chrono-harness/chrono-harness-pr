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

pub fn local_mock_path(scheme: bool, fragment: bool, authority: bool) -> (valid: bool)
    ensures valid == (!scheme && !fragment && !authority),
{ !(scheme || fragment || authority) }

pub fn historical_coverage(count: usize) -> (complete: bool)
    ensures complete == (count == 50),
{ count == 50 }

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
/// The legacy mock sends a fault on both streams, and invalid JSON only on stdout.
#[derive(Debug, PartialEq, Eq)]
pub enum MockReply { ApiFault, InvalidJson, Body }

pub fn mock_reply(fault: bool, invalid_json: bool) -> (reply: MockReply)
    ensures reply == if fault { MockReply::ApiFault }
        else if invalid_json { MockReply::InvalidJson } else { MockReply::Body },
{
    if fault { MockReply::ApiFault }
    else if invalid_json { MockReply::InvalidJson }
    else { MockReply::Body }
}

/// Python's query has exactly one observation nonce and the requested fields.
pub fn accepts_mock_query(nonce_count: usize, first: &[u8], same_params: bool) -> (accepted: bool)
    ensures accepted == (nonce_count == 1 && same_params && first.len() == 32
        && forall|i: int| 0 <= i < first.len() ==>
            (48 <= #[trigger] first@[i] <= 57 || 97 <= first@[i] <= 102)),
{
    nonce_count == 1 && same_params && observation_nonce(first)
}

/// The parser groups URL-decoded keys. Each group must have exactly one
/// value, including groups whose first value is the one we expected.
pub(crate) fn mock_parameters(expected: usize, groups: &[(usize, bool)]) -> (ok: bool)
    ensures ok == (groups.len() == expected && forall|i:int| 0 <= i < groups.len()
        ==> (#[trigger] groups@[i]) == (1usize, true)),
{
    if groups.len() != expected { return false; }
    let mut i = 0;
    while i < groups.len()
        invariant i <= groups.len(), groups.len() == expected,
            forall|j:int| 0 <= j < i ==> (#[trigger] groups@[j]) == (1usize, true),
        decreases groups.len() - i,
    {
        if groups[i].0 != 1 || !groups[i].1 {
            assert(groups@[i as int] != (1usize, true));
            return false;
        }
        i += 1;
    }
    true
}

pub enum Target { Invalid, Changed, Query }

/// Check the method, headers and local target before consulting the tape.
pub(crate) fn mock_target<E>(get: bool, scheme: bool, fragment: bool, authority: bool,
    same: Result<bool,E>) -> (out: Result<Target,E>)
    ensures out == if !get || scheme || fragment || authority { Ok(Target::Invalid) }
        else { match same {
            Err(e) => Err(e), Ok(true) => Ok(Target::Query), Ok(false) => Ok(Target::Changed),
        } },
{
    if !get || !local_mock_path(scheme, fragment, authority) { return Ok(Target::Invalid); }
    match same { Err(e) => Err(e), Ok(equal) => Ok(if equal { Target::Query } else { Target::Changed }) }
}

pub(crate) fn first_bad_field<F: Fn(usize) -> bool>(count: usize, has_equals: F)
    -> (bad: Option<usize>)
    requires forall|i: usize| i < count ==> has_equals.requires((i,)),
    ensures match bad {
        Some(k) => k < count && has_equals.ensures((k,), false)
            && forall|i: usize| i < k ==> has_equals.ensures((i,), true),
        None => forall|i: usize| i < count ==> has_equals.ensures((i,), true),
    },
{
    let mut i = 0;
    while i < count
        invariant i <= count,
            forall|j: usize| j < count ==> has_equals.requires((j,)),
            forall|j: usize| j < i ==> has_equals.ensures((j,), true),
        decreases count - i,
    {
        let ok = has_equals(i);
        assert(has_equals.ensures((i,), ok));
        if !ok { return Some(i); }
        i += 1;
    }
    None
}

/// Live replay validates the URL first. Readback rejects recorded input
/// first, retaining the entire offending call as its diagnostic.
pub(crate) fn validate_request<T,E,F: FnOnce() -> Result<T,E>, G: FnOnce() -> E>(
    recorded: bool, empty: bool, url: F, input_error: G,
) -> (out: Result<T,E>)
    requires url.requires(()), input_error.requires(()),
    ensures if empty { url.ensures((), out) } else { match out {
        Ok(_) => false,
        Err(e) => if recorded { input_error.ensures((), e) }
            else { url.ensures((), out) ||
                ((exists|v:T| #[trigger] url.ensures((), Ok::<T,E>(v)))
                    && input_error.ensures((), e)) },
    } },
{
    if recorded && !empty { return Err(input_error()); }
    let result = url();
    assert(url.ensures((), result));
    match result {
        Err(e) => Err(e),
        Ok(value) => if empty { Ok(value) } else { Err(input_error()) },
    }
}

pub enum Flag { Null, Boolean(bool), Number(bool), Sized(usize) }

fn fixture_truth(flag: Flag) -> (yes: bool)
    ensures yes == match flag {
        Flag::Null => false, Flag::Boolean(b) => b,
        Flag::Number(zero) => !zero, Flag::Sized(n) => n > 0,
    },
{
    match flag {
        Flag::Null => false,
        Flag::Boolean(b) => b,
        Flag::Number(zero) => !zero,
        Flag::Sized(n) => n != 0,
    }
}

/// Only an absent log starts a new tape. Never rewind after a read error.
pub(crate) fn request_index<E>(log: Result<usize,(bool,E)>) -> (out: Result<usize,E>)
    ensures out == match log {
        Ok(n) => Ok(n), Err((missing,e)) => if missing { Ok(0usize) } else { Err(e) },
    },
{
    match log {
        Ok(count) => Ok(count),
        Err((true,_)) => Ok(0),
        Err((false,error)) => Err(error),
    }
}

/// A failed write or flush cannot become a successful delivery. A failed
/// receipt write takes precedence even when the intended exit was zero.
pub(crate) fn deliver<E, W: FnOnce(MockReply) -> Result<(), E>, R: FnOnce(i32) -> Result<(), E>>(
    fault: bool, invalid: bool, write: W, record: R,
) -> (out: Result<i32,E>)
    requires forall|reply: MockReply| write.requires((reply,)),
        forall|code: i32| record.requires((code,)),
    ensures exists|reply:MockReply, written:Result<(),E>|
        #[trigger] write.ensures((reply,), written)
        && reply == (if fault { MockReply::ApiFault } else if invalid { MockReply::InvalidJson } else { MockReply::Body })
        && match written {
            Err(e) => out == Err(e),
            Ok(_) => exists|code:i32, saved:Result<(),E>| #[trigger] record.ensures((code,), saved)
                && code == (if fault { 1i32 } else { 0i32 })
                && out == match saved { Ok(_) => Ok(code), Err(e) => Err(e) },
        },
{
    let reply = mock_reply(fault, invalid);
    let code = match reply { MockReply::ApiFault => 1, _ => 0 };
    let written = write(reply);
    assert(write.ensures((reply,), written));
    if let Err(e) = written { return Err(e); }
    let saved = record(code);
    assert(record.ensures((code,), saved));
    match saved { Ok(()) => Ok(code), Err(e) => Err(e) }
}

/// Only a typed fixture exception generates a launcher receipt.
pub(crate) fn replay_result<T,E,F: FnOnce(T) -> Result<(), E>>(
    result: Result<i32, Result<T,E>>, save: F,
) -> (out: Result<i32,E>)
    requires forall|v:T| save.requires((v,)),
    ensures match result {
        Ok(code) => out == Ok(code),
        Err(Err(error)) => out == Err(error),
        Err(Ok(v)) => exists|saved: Result<(),E>| #[trigger] save.ensures((v,), saved)
            && out == match saved { Ok(_) => Ok(1i32), Err(e) => Err(e) },
    },
{
    match result {
        Ok(code) => Ok(code),
        Err(Err(error)) => Err(error),
        Err(Ok(v)) => {
            let saved = save(v);
            assert(save.ensures((v,), saved));
            match saved { Ok(()) => Ok(1), Err(e) => Err(e) }
        },
    }
}

pub(crate) fn fixture_enabled<M: FnOnce() -> bool, L: FnOnce() -> bool>(
    gh: bool, marker: M, linked: L,
) -> (yes: bool)
    requires marker.requires(()), linked.requires(()),
    ensures
        yes ==> gh && marker.ensures((), true) && linked.ensures((), true),
        !yes ==> !gh || marker.ensures((), false)
            || (marker.ensures((), true) && linked.ensures((), false)),
{
    gh && marker() && linked()
}

pub(crate) fn fixture_exit<E, F: FnOnce() -> Result<i32,E>>(enabled: bool, consume: F)
    -> (out: Option<(i32,Option<E>)>)
    requires consume.requires(()),
    ensures match out {
        None => !enabled,
        Some((code, None)) => enabled && consume.ensures((), Ok(code)),
        Some((code, Some(e))) => enabled && code == 1 && consume.ensures((), Err(e)),
    },
{
    if !enabled { return None; }
    let result = consume();
    assert(consume.ensures((), result));
    Some(match result { Ok(n) => (n, None), Err(e) => (1, Some(e)) })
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

    // verus-boundary c1e1bfc6cfc0f772e30bee2848aa49214660f57ef21b18c547cfab56f41847ce Borrow the JSON fixture array.
    fn list(value: &Value) -> Result<&[Value]> {
        value
            .as_array()
            .map(Vec::as_slice)
            .ok_or_else(|| "expected a fixture array".into())
    }

    // The recorded hashes use Python's sorted-key, ASCII JSON with spaced separators.
    // verus-boundary e30dc129dd434f653ac4033b17c4c8ca9087a7db3768cd19065fb2215633ce25 Serialize JSON with the historical escaping convention.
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

    // verus-boundary 262c387f2778378716e919d5be6f77fd602ca34a8444ddef8b17939c1627d579 Parse calendar and clock fields with time after timestamp_shape.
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

    // verus-boundary 49ea1a6907a02298c0db303e1e86e99031064ec95608d0008843a29611689064 Traverse JSON and normalize observation_time_field values.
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

    // verus-boundary f35b4a7d24a46c1143eb1a0ec7f5baa6bfbf48fd82939ac29e64aca4933ca322 Read JSON lines from the fixture file.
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

    #[derive(Debug)]
    struct FixtureException(Value);

    impl std::fmt::Display for FixtureException {
        // verus-boundary 47a06785b0eb9e565b83268be0d49b1d0fe61ffd80fc854d1b4f8e6825c3262b Display a fixture exception through Rust formatting.
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            write!(f, "{}", self.0)
        }
    }

    impl Error for FixtureException {}

    // verus-boundary 2d8ecdb8f706401401ac874ffb6d5a55dda45694a0f57bfe62d60bba308db921 Serialize fixture assertion details.
    fn assertion(detail: Value, tuple: bool) -> Box<dyn Error> {
        Box::new(FixtureException(json!({
            "exception":"AssertionError", "detail":detail, "tuple":tuple
        })))
    }

    // verus-boundary 0d125ec6bae91e81040635de8dc347bcda216bdd5ff82070c68b4c58978f541f Render the requested driver's exception format.
    fn driver_assertion(
        python_errors: bool,
        message: String,
        detail: Value,
        tuple: bool,
    ) -> Box<dyn Error> {
        if python_errors {
            assertion(detail, tuple)
        } else {
            message.into()
        }
    }

    // verus-boundary 03de2f5b3a29cb8bfff7d7645d28d0aaa692f19278581fda80851dc34b1bbec4 Attach the fixture name to serialized exception details.
    fn case_error(name: &str, error: Box<dyn Error>, python_errors: bool) -> Box<dyn Error> {
        if let (true, Some(ex)) = (python_errors, error.downcast_ref::<FixtureException>()) {
            if ex.0["exception"] == "AssertionError" && ex.0["tuple"] == true {
                return json!({"case":name, "exception":"AssertionError", "tuple":ex.0["detail"]})
                    .to_string()
                    .into();
            }
            let mut receipt = ex.0.clone();
            receipt["case"] = json!(name);
            return receipt.to_string().into();
        }
        format!("{name}: {error}").into()
    }

    // verus-boundary 451be5c4272b7394b49d23b229a501aeba70f0f2307e2b4a7063d12daad41ae0 Borrow a required JSON field or format a fixture error.
    fn required_member<'a>(request: &'a Value, key: &str) -> Result<&'a Value> {
        request.get(key).ok_or_else(|| {
            Box::new(FixtureException(json!({"exception":"KeyError","key":key}))) as Box<dyn Error>
        })
    }

    // verus-boundary baec12daa59d6209eb2d6d6bfdd8f1e1943b51e6e96a336318ff79ca3a331b6b Encode a filesystem exception for the driver.
    fn file_exception(path: &Path, error: std::io::Error) -> Box<dyn Error> {
        Box::new(FixtureException(json!({
            "exception":"OSError","errno":error.raw_os_error(),"path":path
        })))
    }

    // verus-boundary 6239cd8f46cdbfde4650c7700d6d63533fd4e0317e1628b232b303fab99c7334 Parse mock URL fields for local_mock_path and accepts_mock_query.
    fn validate_url(args: &[String], request: &Value) -> Result<String> {
        let Some((url, prefix)) = args.split_last() else {
            return Err(assertion(json!(args), false));
        };
        let url = url
            .trim_start_matches(|c: char| c <= ' ')
            .replace(['\t', '\n', '\r'], "");
        let (url, fragment) = url.split_once('#').unwrap_or((&url, ""));
        let (path, query) = url.split_once('?').unwrap_or((url, ""));
        let scheme = path.split_once(':').is_some_and(|(s, _)| {
            s.starts_with(|c: char| c.is_ascii_alphabetic())
                && s.bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'+' | b'-' | b'.'))
        });
        let local = path.strip_prefix("//").unwrap_or(path);
        match super::mock_target(
            prefix == GET,
            scheme,
            !fragment.is_empty(),
            path.strip_prefix("//")
                .is_some_and(|v| !v.is_empty() && !v.starts_with('/')),
            required_member(request, "path").map(|p| p == local),
        )? {
            super::Target::Invalid => return Err(assertion(json!(args), false)),
            super::Target::Changed => return Err(assertion(json!([local, request["path"]]), true)),
            super::Target::Query => {}
        }
        if !query.is_empty() {
            let fields: Vec<_> = query.split('&').collect();
            if let Some(i) = super::first_bad_field(fields.len(), |i| fields[i].contains('=')) {
                let field = fields[i];
                return Err(Box::new(FixtureException(
                    json!({"exception":"ValueError","field":field}),
                )));
            }
        }
        let mut params: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (key, value) in form_urlencoded::parse(query.as_bytes()) {
            params
                .entry(key.into_owned())
                .or_default()
                .push(value.into_owned());
        }
        let nonces = params.remove("_cq_observation").unwrap_or_default();
        let first = nonces.first().map(String::as_str).unwrap_or("");
        let values = required_member(request, "params")?
            .as_object()
            .ok_or("expected query parameter map")?;
        let groups: Vec<_> = params
            .iter()
            .map(|(key, observed)| {
                let expected = values.get(key).and_then(Value::as_str);
                (
                    observed.len(),
                    observed.first().map(String::as_str) == expected,
                )
            })
            .collect();
        let same_params = super::mock_parameters(values.len(), &groups);
        if !super::accepts_mock_query(nonces.len(), first.as_bytes(), same_params) {
            return Err(assertion(json!(args), false));
        }
        Ok(first.to_owned())
    }

    // verus-boundary 4ce06e33a093d3c93c6adc3102ca8d41ec3f4d44a08470b19c3d39d6fa7d97ee Serialize ordered JSON using the fixture number format.
    fn ordered_json(value: &json_syntax::JsonValue) -> String {
        use json_syntax::JsonValue;
        match value {
            JsonValue::Object(entries) => {
                let mut keys = Vec::new();
                let mut values = BTreeMap::new();
                for (key, value) in entries.entries() {
                    if values.insert(key.as_str(), value).is_none() {
                        keys.push(key.as_str());
                    }
                }
                let items = keys
                    .iter()
                    .map(|key| {
                        format!(
                            "{}: {}",
                            historical_json(&json!(key)),
                            ordered_json(values[key])
                        )
                    })
                    .collect::<Vec<_>>();
                format!("{{{}}}", items.join(", "))
            }
            JsonValue::Array(items) => format!(
                "[{}]",
                items
                    .iter()
                    .map(ordered_json)
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            JsonValue::String(text) => historical_json(&json!(text.as_str())),
            JsonValue::Number(number) => {
                let original = number.to_string();
                if original.contains(['.', 'e', 'E']) {
                    let repr = format!("{:?}", original.parse::<f64>().unwrap());
                    if let Some((mantissa, exp)) = repr.split_once('e') {
                        format!("{mantissa}e{:+03}", exp.parse::<i32>().unwrap())
                    } else {
                        repr
                    }
                } else if original == "-0" {
                    "0".into()
                } else {
                    original
                }
            }
            JsonValue::Boolean(value) => value.to_string(),
            JsonValue::Null => "null".into(),
        }
    }

    // verus-boundary 9a6e184f5366d01a30e72743249bb13d8efd3986ac31a793ea875cf7b5bb63b9 Decode JSON value kinds using fixture truth semantics.
    fn truthy(value: &Value) -> bool {
        use super::Flag;
        super::fixture_truth(match value {
            Value::Null => Flag::Null,
            Value::Bool(b) => Flag::Boolean(*b),
            Value::Number(n) => Flag::Number(n.as_f64() == Some(0.0)),
            Value::String(s) => Flag::Sized(s.len()),
            Value::Array(items) => Flag::Sized(items.len()),
            Value::Object(fields) => Flag::Sized(fields.len()),
        })
    }

    // verus-boundary 24efded466ddcf5332e027300b7b74521cb377de59c9ac3b2ab7a6c8b7c9355c Normalize newline encodings in captured text.
    fn splitline_count(data: &str) -> usize {
        let normalized = data.replace("\r\n", "\n");
        normalized
            .split_terminator([
                '\n', '\r', '\u{b}', '\u{c}', '\u{1c}', '\u{1d}', '\u{1e}', '\u{85}', '\u{2028}',
                '\u{2029}',
            ])
            .count()
    }

    // verus-boundary cf288025ccad1546646d95135565cbfc8ee4a0ab701cbee8e85e4817bd3dedc3 Append a fixture observation to the requested file.
    fn append_line(path: &str, line: &str) -> std::io::Result<()> {
        use std::io::Write;
        let mut file = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)?;
        writeln!(file, "{line}")
    }

    // verus-boundary 4ace139d544d8a9a74f7e62cc5a89cb0576ce019f7034a0bfbb9cf744b1bd664 Write the recorded mock exception or forward the fixture exit.
    pub fn replay_mock(args: &[String], receipt: &Path) -> Result<i32> {
        let result = consume_mock_request(args).map_err(|e| e.downcast::<FixtureException>());
        super::replay_result(result, |detail| {
            fs::write(receipt, serde_json::to_vec(&detail.0)?)?;
            Ok(())
        })
    }

    // verus-boundary 7392d94b1205a0b9ac910f76fd7fa83bd5580ddcd9418e8208f94fe453c664e7 Read the recorded exchange and emit the selected mock_reply.
    pub(super) fn consume_mock_request(args: &[String]) -> Result<i32> {
        use json_syntax::{JsonParse, JsonValue};
        use std::io::{Read, Write};

        let index = super::request_index(
            fs::read_to_string("calls.jsonl")
                .map(|text| splitline_count(&text))
                .map_err(|e| (e.kind() == std::io::ErrorKind::NotFound, e)),
        )?;
        let mut input = String::new();
        std::io::stdin().read_to_string(&mut input)?;
        append_line(
            "calls.jsonl",
            &historical_json(&json!({"args":args,"stdin":input})),
        )?;
        let tape_path = std::env::current_dir()?.join("tape.json");
        let tape = fs::read(&tape_path).map_err(|err| file_exception(&tape_path, err))?;
        let decoded: Value = serde_json::from_slice(&tape).map_err(|_| {
            FixtureException(
                json!({"exception":"JSONDecodeError","document":String::from_utf8_lossy(&tape)}),
            )
        })?;
        let requests = list(&decoded)?;
        let request = requests
            .get(index)
            .ok_or_else(|| assertion(json!(["unexpected request", args]), true))?;
        super::validate_request(
            false,
            input.is_empty(),
            || validate_url(args, request),
            || assertion(json!(input), false),
        )?;
        super::deliver(
            truthy(&request["fault"]),
            truthy(&request["invalid_json"]),
            |reply| {
                // Like the CLI publisher, use File so a bad descriptor is
                // reported before a delivery can be recorded.
                use std::os::fd::AsFd;
                let mut stdout = fs::File::from(std::io::stdout().as_fd().try_clone_to_owned()?);
                match reply {
                    super::MockReply::ApiFault => {
                        writeln!(stdout, "{PRIVATE}")?;
                        let mut stderr =
                            fs::File::from(std::io::stderr().as_fd().try_clone_to_owned()?);
                        writeln!(stderr, "{PRIVATE}")?;
                        stderr.flush()?;
                    }
                    super::MockReply::InvalidJson => {
                        writeln!(stdout, "{PRIVATE}")?;
                    }
                    super::MockReply::Body => {
                        required_member(request, "body")?;
                        let (ordered, _) = JsonValue::parse_slice(&tape)?;
                        let body = ordered
                            .as_array()
                            .and_then(|a| a.get(index))
                            .and_then(JsonValue::as_object)
                            .and_then(|o| {
                                o.entries()
                                    .iter()
                                    .rev()
                                    .find(|(k, _)| k.as_str() == "body")
                                    .map(|(_, v)| v)
                            })
                            .ok_or("missing body")?;
                        writeln!(stdout, "{}", ordered_json(body))?;
                    }
                }
                stdout.flush()?;
                Ok(())
            },
            |exit| {
                append_line(
                    "delivered.jsonl",
                    &format!("{{\"index\": {index}, \"exit\": {exit}}}"),
                )?;
                Ok(())
            },
        )
    }

    // verus-boundary ca8c87d6fb2f34c1bd73b319866873e3c24860db9bf117c5f8eb316e41f0213c Decode stdin and URL fields from recorded command JSON.
    fn validate_call(call: &Value, request: &Value) -> Result<String> {
        let args: Vec<String> = serde_json::from_value(call["args"].clone())?;
        super::validate_request(
            true,
            call["stdin"] == "",
            || validate_url(&args, request),
            || assertion(call.clone(), false),
        )
    }

    // verus-boundary 6b04be8cd79f96e10ab8e0f646ace896f88dd7d053da1e39429d2ba2051984e5 Execute the isolated fixture and compare process_observation against its receipts.
    fn run(
        binary: &Path,
        case: &Value,
        tape: &[&Value],
        args: &[String],
        python_errors: bool,
    ) -> Result<Value> {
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
        fs::write(dir.path().join("tape.json"), serde_json::to_vec(tape)?)?;
        let delivered: Vec<_> = tape.iter().enumerate().map(|(index, request)| {
            json!({"index":index, "exit": i32::from(truthy(&request["fault"]))})
        }).collect();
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
        let stdout = std::str::from_utf8(&result.stdout)?
            .replace("\r\n", "\n")
            .replace('\r', "\n");
        let stderr = std::str::from_utf8(&result.stderr)?
            .replace("\r\n", "\n")
            .replace('\r', "\n");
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
        use super::ProcessObservation::*;
        if verdict == Unfinished {
            return Err(format!(
                "Unfinished: expected exit {expected}, observed {observed:?}, process failure {:?}",
                result.failure
            )
            .into());
        }
        if verdict == WrongRequestCount {
            return Err(driver_assertion(
                python_errors,
                format!(
                    "expected {} requests, observed {}; expected exit {expected}, observed {observed:?}",
                    tape.len(),
                    calls.len()
                ),
                json!([calls.len(), tape.len(), stdout, stderr]),
                true,
            ));
        }

        let deliveries = lines(&dir.path().join("delivered.jsonl"))?;
        if deliveries != delivered {
            return Err(driver_assertion(
                python_errors,
                "request count or delivery log differs from fixture".into(),
                json!(deliveries),
                false,
            ));
        }
        let mut nonces = BTreeSet::new();
        for (call, request) in calls.iter().zip(tape) {
            let nonce = validate_call(call, request)?;
            if !nonces.insert(nonce.clone()) {
                return Err(driver_assertion(
                    python_errors,
                    "reused nonce".into(),
                    json!(["reused observation nonce", nonce]),
                    true,
                ));
            }
        }

        if verdict != Collected {
            let exit = result
                .exit_code
                .map(i64::from)
                .or_else(|| result.signal.map(|signal| -i64::from(signal)));
            let (detail, tuple) = match verdict {
                WrongExit => (json!([exit, expected, stdout, stderr]), true),
                UnexpectedStderr => (json!(stderr), false),
                PrivateOutput => (json!(stdout), false),
                _ => unreachable!(),
            };
            return Err(driver_assertion(
                python_errors,
                format!(
                    "{verdict:?}: expected exit {expected}, observed {observed:?}, process failure {:?}",
                    result.failure
                ),
                detail,
                tuple,
            ));
        }
        if case["help_output"] == true {
            if !stdout.contains("--repo") || !stdout.contains("--pr") {
                return Err(driver_assertion(
                    python_errors,
                    "missing --repo or --pr in help output".into(),
                    json!(stdout),
                    false,
                ));
            }
            return Ok(Value::Null);
        }
        let mut value = serde_json::from_str(&stdout).map_err(|e| -> Box<dyn Error> {
            if python_errors {
                Box::new(FixtureException(
                    json!({"exception":"JSONDecodeError", "document":stdout}),
                ))
            } else {
                Box::new(e)
            }
        })?;
        normalize(&mut value)?;
        Ok(value)
    }

    // verus-boundary a4ac4f115d07d509382e19f235f99d47828c57581beabd553096e8bc6272e1c0 Load historical and additional JSON snapshots under historical_coverage and replay their commands.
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
        if !super::historical_coverage(cases.len()) {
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
            let actual = run(binary, case, &tape, &args, python_errors)
                .map_err(|error| case_error(&name, error, python_errors))?;
            if let Some(digest) = case["digest"].as_str() {
                let observed = Sha256::digest(historical_json(&actual))
                    .iter()
                    .map(|byte| format!("{byte:02x}"))
                    .collect::<String>();
                if observed != digest {
                    return Err(case_error(
                        &name,
                        driver_assertion(
                            python_errors,
                            format!("expected digest {digest}, observed {observed}"),
                            json!([digest, actual]),
                            true,
                        ),
                        python_errors,
                    ));
                }
            } else if let Some(branch) = case["focused_base_ref"].as_str() {
                let mut expected: Value = baseline.clone().ok_or("missing focused baseline")?;
                expected["prs"]["ready"][0]["base_ref"] = json!(branch);
                if actual != expected {
                    return Err(case_error(
                        &name,
                        driver_assertion(
                            python_errors,
                            format!("expected {expected}, observed {actual}"),
                            json!([expected, actual]),
                            true,
                        ),
                        python_errors,
                    ));
                }
            } else if actual != case["expected"] {
                return Err(case_error(
                    &name,
                    driver_assertion(
                        python_errors,
                        format!("expected {}, observed {actual}", case["expected"]),
                        json!([case["expected"], actual]),
                        true,
                    ),
                    python_errors,
                ));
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
// verus-boundary 300a14673edb9f85373a3672b548daffeb092653f82f115d0bcbb7a0fa90169b Inspect process arguments for the fixture invocation.
fn is_fixture(program: &std::ffi::OsStr) -> bool {
    let program = std::path::Path::new(program);
    fixture_enabled(
        program.file_name() == Some("gh".as_ref()),
        || std::fs::read(".chrono-pr-offline-replay").is_ok_and(|s| s == b"chrono-pr/v1"),
        || {
            std::fs::read_link("gh")
                .and_then(std::fs::canonicalize)
                .ok()
                .zip(std::env::current_exe().and_then(std::fs::canonicalize).ok())
                .is_some_and(|(link, exe)| link == exe)
        },
    )
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary 2207c0ffffab937a5033af474601bffa9d0606aef861a248a8a90d4e10a5abc2 Dispatch the fixture process and report its diagnostics.
pub fn dispatch_fixture(program: &std::ffi::OsStr) {
    if let Some((exit, diagnostic)) = fixture_exit(is_fixture(program), || {
        let args: Vec<String> = std::env::args().skip(1).collect();
        offline::consume_mock_request(&args)
    }) {
        if let Some(error) = diagnostic {
            eprintln!("{error}");
        }
        std::process::exit(exit);
    }
}

/// Run the offline suite against the binary selected by the caller.
#[cfg(not(verus_keep_ghost))]
// verus-boundary c13e9351395af76890b502048b28e3f8c7e9de43510213752b601f939f98d2df Read fixture paths and present the offline verification result.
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

#[cfg(not(verus_keep_ghost))]
pub use offline::replay_mock;
