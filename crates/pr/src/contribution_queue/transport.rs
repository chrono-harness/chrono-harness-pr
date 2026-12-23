#[cfg(not(verus_keep_ghost))]
use verus_builtin_macros::verus;
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

verus! {
/// RFC 3986 unreserved bytes may pass through as path or query data.
pub(crate) fn unreserved(byte: u8) -> (literal: bool)
    ensures literal == (48 <= byte <= 57 || 65 <= byte <= 90 || 97 <= byte <= 122
        || byte == 45 || byte == 46 || byte == 95 || byte == 126),
{
    (b'0' <= byte && byte <= b'9') || (b'A' <= byte && byte <= b'Z')
        || (b'a' <= byte && byte <= b'z') || byte == b'-' || byte == b'.'
        || byte == b'_' || byte == b'~'
}

/// Distinguish a complete page from overrun and short-page truncation.
pub fn queue_page_state(length: u64, count: Option<u64>, short: bool) -> (state: (bool,bool,bool))
    ensures
        state.0 == (count.is_some() && length > count.unwrap()),
        state.1 == (short && count.is_some() && length < count.unwrap()),
        state.2 == (if count.is_some() {length == count.unwrap()} else {short}),
{
    match count {
        Some(total) => (length > total, short && length < total, length == total),
        None => (false, false, short),
    }
}
}

#[cfg(not(verus_keep_ghost))]
use super::{Error, Result};
#[cfg(not(verus_keep_ghost))]
use crate::gh_process;
#[cfg(not(verus_keep_ghost))]
use serde_json::Value;
#[cfg(not(verus_keep_ghost))]
use sha2::{Digest, Sha256};
#[cfg(not(verus_keep_ghost))]
use std::{
    collections::{BTreeMap, BTreeSet},
    env,
    path::PathBuf,
    time::Duration,
};
#[cfg(not(verus_keep_ghost))]
use uuid::Uuid;

#[cfg(not(verus_keep_ghost))]
// verus-boundary 15110695ec8fb6e31fcc42c2c6318a79c83060c5cee3773c34a424d33c422a70 Format non-unreserved UTF-8 bytes as uppercase percent escapes for REST paths and queries.
pub(crate) fn encoded(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        if unreserved(byte) {
            out.push(char::from(byte));
        } else {
            use std::fmt::Write;
            write!(out, "%{byte:02X}").unwrap();
        }
    }
    out
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary 22c7a5974b22bcb0c76535c0e54edd32322af8de04d32741b0419d1c7f9b39cd Encode canonical JSON bytes for the policy fingerprint.
pub(super) fn fingerprint(value: &Value) -> String {
    // The original fingerprint uses sorted compact JSON with Python's ensure_ascii.
    let serialized = serde_json::to_string(value).expect("JSON value");
    let mut canonical = String::new();
    for ch in serialized.chars() {
        if (' '..='~').contains(&ch) {
            canonical.push(ch);
        } else {
            use std::fmt::Write;
            for unit in ch.encode_utf16(&mut [0; 2]) {
                write!(canonical, "\\u{unit:04x}").unwrap();
            }
        }
    }
    Sha256::digest(canonical.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

#[cfg(not(verus_keep_ghost))]
pub(super) struct GitHub {
    root: PathBuf,
    environment: BTreeMap<String, String>,
}

#[cfg(not(verus_keep_ghost))]
impl GitHub {
    // verus-boundary 5e3a51da3dd81bad7eb894089b242ba217bfb28fc1164e44bf8d134fb305dd61 Read the process environment for the GitHub transport.
    pub fn new() -> Result<Self> {
        let root = env::current_dir().map_err(|_| Error::response())?;
        let environment = env::vars_os()
            .filter_map(|(k, v)| Some((k.into_string().ok()?, v.into_string().ok()?)))
            .collect();
        Ok(Self { root, environment })
    }
    // verus-boundary d53cd92ba76cc394d87ed80fa4b5a53d026467b6968ad4ea0ab1dd7f1ea09ddf Invoke gh and decode its JSON response or process error.
    pub fn get(&self, path: &str, params: &[(&str, String)]) -> Result<Value> {
        let mut query = params
            .iter()
            .map(|(k, v)| format!("{}={}", encoded(k), encoded(v)))
            .collect::<Vec<_>>();
        query.push(format!("_cq_observation={}", Uuid::new_v4().simple()));
        let endpoint = format!("{path}?{}", query.join("&"));
        let args: Vec<String> = [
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
            &endpoint,
        ]
        .map(String::from)
        .into();
        let unavailable = || {
            Error::new(
                "api_unavailable",
                format!("GitHub GET unavailable: {path}; check gh authentication/network"),
            )
        };
        let program = which::which_in("gh", self.environment.get("PATH"), &self.root)
            .map_err(|_| unavailable())?;
        let call = gh_process::run(
            &self.root,
            &program,
            &args,
            &self.environment,
            &[],
            Duration::from_secs(90),
            usize::MAX,
        )
        .map_err(|_| unavailable())?;
        if call.timed_out || call.failure.is_some() {
            return Err(unavailable());
        }
        if call.exit_code != Some(0) {
            let mut error = format!("GitHub GET failed: {path}.");
            if let Some(code) = call.exit_code {
                let body = crate::snapshot::response(&call.stdout).ok();
                if let Some(hint) = crate::github_guidance(code, &call.stderr, body.as_ref()) {
                    error.push_str(&format!(" gh exited {code}. {hint}"));
                } else {
                    error = format!(
                        "GitHub GET failed: {path}; check repository, Members/read:org, Actions, Checks and Administration read rights"
                    );
                }
            } else if let Some(signal) = call.signal {
                error.push_str(&format!(" gh terminated by signal {signal}."));
            }
            return Err(Error::new("api_error", error));
        }
        serde_json::from_slice(&call.stdout).map_err(|_| {
            Error::new(
                "invalid_api_response",
                format!("GitHub GET returned invalid JSON: {path}"),
            )
        })
    }
    // verus-boundary 4e679e32440967477c811f326bad41fc33c13d072519cd592f1865e7c40ddac3 Fetch numbered GitHub pages and apply queue_page_state to their sizes.
    pub fn pages(
        &self,
        path: &str,
        key: Option<&str>,
        params: &[(&str, &str)],
    ) -> Result<Vec<Value>> {
        let mut rows = Vec::new();
        let mut seen = BTreeSet::new();
        let mut expected = None;
        for page in 1u64.. {
            let mut query = params
                .iter()
                .map(|(k, v)| (*k, v.to_string()))
                .collect::<Vec<_>>();
            query.extend([("per_page", "100".into()), ("page", page.to_string())]);
            let data = self.get(path, &query)?;
            let batch = key
                .map_or(&data, |k| &data[k])
                .as_array()
                .filter(|b| b.iter().all(Value::is_object))
                .ok_or_else(|| {
                    Error::new(
                        "invalid_api_response",
                        format!("Expected a list from {path}"),
                    )
                })?;
            if key.is_some() {
                let total = data["total_count"]
                    .as_u64()
                    .filter(|count| expected.is_none_or(|last| last == *count))
                    .ok_or_else(|| {
                        Error::new(
                            "pagination_changed",
                            format!("List count missing or changed: {path}; retry scan"),
                        )
                    })?;
                expected = Some(total);
            }
            for row in batch {
                let key = ["id", "login", "number"]
                    .iter()
                    .find_map(|k| row.get(k).cloned())
                    .unwrap_or_else(|| Value::String(fingerprint(row)));
                if !seen.insert(key.to_string()) {
                    return Err(Error::new(
                        "pagination_changed",
                        format!("Duplicate item while paginating {path}; retry scan"),
                    ));
                }
            }
            rows.extend_from_slice(batch);
            let (grew, incomplete, complete) =
                queue_page_state(rows.len() as u64, expected, batch.len() < 100);
            if grew {
                return Err(Error::new(
                    "pagination_changed",
                    format!("List grew while paginating {path}; retry scan"),
                ));
            }
            if incomplete {
                return Err(Error::new(
                    "pagination_incomplete",
                    format!("Incomplete list from {path}; retry scan"),
                ));
            }
            if complete {
                return Ok(rows);
            }
        }
        unreachable!()
    }
}
