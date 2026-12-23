#[cfg(not(verus_keep_ghost))]
use verus_builtin_macros::verus;
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

use std::collections::HashSet;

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

/// Use the first present JSON field, including explicit null. None selects the row fingerprint.
pub fn page_identity<T>(id: Option<T>, login: Option<T>, number: Option<T>) -> (key: Option<T>)
    ensures key == if id.is_some() { id } else if login.is_some() { login } else { number },
{
    match id { Some(_) => id, None => match login { Some(_) => login, None => number } }
}

/// A counted endpoint must declare its total on every page, even when the list is empty.
pub fn page_total(counted: bool, previous: Option<u64>, reported: Option<u64>)
    -> (out: std::result::Result<Option<u64>, ()>)
    ensures out == if !counted { Ok::<Option<u64>, ()>(None) }
        else if reported.is_none() || (previous.is_some() && previous != reported) {
            Err::<Option<u64>, ()>(())
        } else { Ok::<Option<u64>, ()>(reported) },
{
    if !counted { return Ok(None); }
    match reported {
        Some(n) => match previous {
            Some(old_total) if old_total != n => Err(()),
            _ => Ok(Some(n)),
        },
        None => Err(()),
    }
}

fn record_key(seen: &mut HashSet<String>, key: String) -> (fresh: bool)
    requires vstd::std_specs::hash::hash_set_inv(old(seen)),
    ensures
        vstd::std_specs::hash::hash_set_inv(final(seen)),
        final(seen).deep_view() == old(seen).deep_view().insert(key@),
        fresh == !old(seen).deep_view().contains(key@),
{
    proof {
        reveal(vstd::laws_eq::obeys_deep_eq);
        assert(vstd::laws_eq::obeys_deep_eq::<String>());
    }
    seen.insert(key)
}

#[verifier::prophetic]
spec fn page_prefix<F: Fn(usize) -> String>(before: Set<Seq<char>>, after: Set<Seq<char>>,
    key: F, prefix: Seq<Seq<char>>) -> bool
{
    &&& prefix.no_duplicates()
    &&& forall|i: int| 0 <= i < prefix.len() ==> {
        &&& !before.contains(#[trigger] prefix[i])
        &&& exists|k: String| #[trigger] key.ensures((i as usize,), k) && k@ == prefix[i]
    }
    &&& after == before.union(prefix.to_set())
}

/// Accept exactly a fresh prefix. On failure the very next key repeats a key
/// in that prefix or in a previous page, and no later key is added.
fn page_keys<F: Fn(usize) -> String>(seen: &mut HashSet<String>, len: usize, key: F)
    -> (out: std::result::Result<(), ()>)
    requires
        vstd::std_specs::hash::hash_set_inv(old(seen)),
        forall|i: usize| i < len ==> key.requires((i,)),
    ensures
        vstd::std_specs::hash::hash_set_inv(final(seen)),
        exists|p: Seq<Seq<char>>| {
            &&& #[trigger] page_prefix(old(seen).deep_view(), final(seen).deep_view(), key, p)
            &&& if out.is_ok() { p.len() == len } else {
                p.len() < len && exists|k: String|
                    #[trigger] key.ensures((p.len() as usize,), k) && final(seen).deep_view().contains(k@)
            }
        },
{
    let mut i = 0;
    let ghost mut prefix = Seq::<Seq<char>>::empty();
    let ghost before = seen.deep_view();
    proof {
        prefix.to_set_ensures();
        assert(before.union(prefix.to_set()) =~= before);
    }
    while i < len
        invariant
            i <= len, prefix.len() == i,
            before == old(seen).deep_view(),
            forall|j: usize| j < len ==> key.requires((j,)),
            vstd::std_specs::hash::hash_set_inv(seen),
            page_prefix(before, seen.deep_view(), key, prefix),
        decreases len - i,
    {
        let k = key(i);
        assert(key.ensures((i,), k));
        let ghost s = k@;
        let ghost prior = seen.deep_view();
        if !record_key(seen, k) {
            assert(seen.deep_view() =~= prior);
            assert(prefix.len() < len);
            assert(key.ensures((prefix.len() as usize,), k));
            assert(seen.deep_view().contains(k@));
            assert(exists|x: String| #[trigger] key.ensures((prefix.len() as usize,), x) && seen.deep_view().contains(x@));
            assert(page_prefix(old(seen).deep_view(), seen.deep_view(), key, prefix));
            return Err(());
        }
        proof {
            prefix.to_set_ensures();
            assert(!prefix.contains(s));
            prefix.lemma_push_to_set_commute(s);
            assert(prefix.push(s).to_set() =~= prefix.to_set().insert(s));
            assert(prefix.push(s).no_duplicates());
            let next = prefix.push(s);
            assert forall|j: int| 0 <= j < next.len() implies {
                &&& !before.contains(#[trigger] next[j])
                &&& exists|x: String| #[trigger] key.ensures((j as usize,), x) && x@ == next[j]
            } by {
                if j == i {
                    assert(key.ensures((j as usize,), k));
                    assert(k@ == next[j]);
                } else {
                    assert(next[j] == prefix[j]);
                }
            }
            assert(seen.deep_view() =~= before.union(next.to_set()));
            assert(page_prefix(before, seen.deep_view(), key, next));
            prefix = next;
        }
        i += 1;
    }
    assert(page_prefix(before, seen.deep_view(), key, prefix));
    Ok(())
}

fn is_short_page(received: usize) -> (short: bool)
    ensures short == (received < 100),
{ received < 100 }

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
use std::{collections::BTreeMap, env, path::PathBuf, time::Duration};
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
    // verus-boundary 52bdc347e70943c15b5d19c4149141e34592554dcd9fc6f3dbbec5381eee8d19 Invoke gh and map queue_get's verified result to a queue diagnostic.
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
        use crate::verified_snapshot::{GetFailure, queue_get};
        queue_get(
            call.timed_out,
            call.failure.is_some(),
            call.exit_code,
            call.signal,
            &call.stdout,
            crate::snapshot::response,
        )
        .map_err(|failure| match failure {
            GetFailure::Unavailable => unavailable(),
            GetFailure::InvalidJson => Error::new(
                "invalid_api_response",
                format!("GitHub GET returned invalid JSON: {path}"),
            ),
            GetFailure::Nonzero(code) => {
                let body = crate::snapshot::response(&call.stdout).ok();
                let error = if let Some(hint) = crate::github_guidance(code, &call.stderr, body.as_ref()) {
                    format!("GitHub GET failed: {path}. gh exited {code}. {hint}")
                } else {
                    format!(
                        "GitHub GET failed: {path}; check repository, Members/read:org, Actions, Checks and Administration read rights"
                    )
                };
                Error::new("api_error", error)
            }
            GetFailure::Signal(signal) => Error::new(
                "api_error",
                format!("GitHub GET failed: {path}. gh terminated by signal {signal}."),
            ),
            GetFailure::MissingStatus => Error::new("api_error", format!("GitHub GET failed: {path}.")),
        })
    }
    // verus-boundary b3dacc5ebe0a7ded96bbc2c9f00672a05d8b2ef4d234d41e76c441fb748b4d83 Decode GitHub lists and project JSON keys for page_total, page_keys and queue_page_state.
    pub fn pages(
        &self,
        path: &str,
        key: Option<&str>,
        params: &[(&str, &str)],
    ) -> Result<Vec<Value>> {
        let mut rows = Vec::new();
        let mut seen = HashSet::new();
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
            expected = page_total(key.is_some(), expected, data["total_count"].as_u64()).map_err(
                |()| {
                    Error::new(
                        "pagination_changed",
                        format!("List count missing or changed: {path}; retry scan"),
                    )
                },
            )?;
            page_keys(&mut seen, batch.len(), |i| {
                let row = &batch[i];
                page_identity(row.get("id"), row.get("login"), row.get("number")).map_or_else(
                    || Value::String(fingerprint(row)).to_string(),
                    Value::to_string,
                )
            })
            .map_err(|()| {
                Error::new(
                    "pagination_changed",
                    format!("Duplicate item while paginating {path}; retry scan"),
                )
            })?;
            rows.extend_from_slice(batch);
            let (grew, incomplete, complete) =
                queue_page_state(rows.len() as u64, expected, is_short_page(batch.len()));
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
