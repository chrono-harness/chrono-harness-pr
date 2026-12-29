//! Pull request check and snapshot outcome classification with a single Verus owner.
#![allow(unexpected_cfgs)]
#![cfg_attr(verus_keep_ghost, feature(proc_macro_hygiene))]

#[cfg(not(verus_keep_ghost))]
use crate::offline_contract;
#[cfg(verus_keep_ghost)]
use client::offline_contract;
use std::collections::{BTreeMap, BTreeSet, HashSet};
#[cfg(not(verus_keep_ghost))]
use verus_builtin_macros::verus;
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;
#[cfg(verus_keep_ghost)]
use vstd::std_specs::btree::{btree_map_inv, btree_set_inv, increasing_seq};
#[cfg(verus_keep_ghost)]
use vstd::std_specs::hash::{hash_map_inv, hash_set_inv};
#[cfg(verus_keep_ghost)]
use vstd::std_specs::iter::IteratorSpec;
#[cfg(verus_keep_ghost)]
use vstd::string::StringSliceAdditionalSpecFns;

#[cfg(verus_keep_ghost)]
#[path = "bin/development-check.rs"]
mod checkout_launcher;
#[cfg(verus_keep_ghost)]
#[path = "../../../.github/release/native/build.rs"]
mod extension_build;
#[cfg(verus_keep_ghost)]
#[path = "../../../.github/release/native/src/lib.rs"]
mod release;
#[cfg(verus_keep_ghost)]
#[path = "../../../.github/release/native/src/bin/build-release.rs"]
mod release_build;
#[cfg(verus_keep_ghost)]
#[path = "../../../.chrono-harness/setup_check_retention.rs"]
mod retention;

#[cfg(verus_keep_ghost)]
#[path = "reminders.rs"]
pub mod reminders;

#[cfg(verus_keep_ghost)]
#[path = "main.rs"]
mod publication;

#[cfg(verus_keep_ghost)]
#[path = "lib.rs"]
pub(crate) mod client;
#[cfg(not(verus_keep_ghost))]
use crate::{GithubFailure, github_failure};
#[cfg(not(verus_keep_ghost))]
pub use crate::{record_pr_observation, snapshot::pull_request_merged};
#[cfg(verus_keep_ghost)]
use client::{GithubFailure, github_failure};
#[cfg(verus_keep_ghost)]
pub use client::{record_pr_observation, snapshot::pull_request_merged};

#[cfg(verus_keep_ghost)]
#[path = "gh_process.rs"]
pub(crate) mod gh_process;
#[cfg(not(verus_keep_ghost))]
use crate::contribution_queue::evidence::from_actions;
#[cfg(not(verus_keep_ghost))]
use crate::gh_process;
#[cfg(verus_keep_ghost)]
use client::contribution_queue::evidence::from_actions;
#[cfg(verus_keep_ghost)]
#[path = "notification.rs"]
mod watch_timer;
#[cfg(verus_keep_ghost)]
pub use self::gh_process::{
    append_output,
    group::{confirmed_absent, observed_pidfd_event},
};
#[cfg(verus_keep_ghost)]
pub use self::watch_timer::{valid_watch_interval, watch_delay};
#[cfg(not(verus_keep_ghost))]
pub use crate::gh_process::{
    append_output,
    group::{confirmed_absent, observed_pidfd_event},
};
#[cfg(not(verus_keep_ghost))]
pub use crate::watch_timer::{valid_watch_interval, watch_delay};

#[cfg(not(verus_keep_ghost))]
pub use crate::contribution_queue::{
    evidence::{
        CheckSelection, queue_check_passed, queue_checks_supported, queue_rule_supported,
        select_check,
    },
    queue_refresh, queue_rejections,
    transport::queue_page_state,
};
#[cfg(verus_keep_ghost)]
pub use client::contribution_queue::{
    evidence::{
        CheckSelection, queue_check_passed, queue_checks_supported, queue_rule_supported,
        select_check,
    },
    queue_refresh, queue_rejections,
    transport::{page_identity, page_total, queue_page_state},
};

/// Bind the standard UTF-8 and whitespace observations to the creation policy.
#[cfg(not(verus_keep_ghost))]
// verus-boundary a0a72f1699e72300de0c89dc9cd07d3d958f02051dc138357c2859f382d2dd5a Apply Rust UTF-8 and whitespace decoding before creation_number.
pub fn decode_creation_receipt(stdout: &[u8], repository: &str) -> Result<u64, &'static str> {
    let url = std::str::from_utf8(stdout)
        .ok()
        .map(|text| text.trim().as_bytes());
    creation_number(url, repository.as_bytes())
}

verus! {



/// GitHub CLI parses typed fields with -F. Cursors, even numeric ones, are opaque strings.
pub(crate) fn graphql_field(key: &str) -> (flag: &'static str)
    ensures flag == (if key@ == "number"@ { "-F" } else { "-f" }),
{
    if same_text(key, "number") { "-F" } else { "-f" }
}

/// Decode with serde's depth and number bounds first. Only publish that value
/// after inspecting the same bytes for ambiguous object members.
pub(crate) fn checked_response<'a, T, D, I>(bytes: &'a [u8], decode: D, inspect: I)
    -> (result: Result<T, String>)
    where D: FnOnce(&'a [u8]) -> Result<T, String>,
          I: FnOnce(&'a [u8]) -> Result<Option<String>, String>,
    requires decode.requires((bytes,)), inspect.requires((bytes,)),
    ensures exists|parsed: Result<T, String>| #[trigger] decode.ensures((bytes,), parsed)
        && match parsed {
            Err(error) => result == Err::<T, String>(error),
            Ok(value) => exists|members: Result<Option<String>, String>|
                #[trigger] inspect.ensures((bytes,), members) && match members {
                    Err(error) => result == Err::<T, String>(error),
                    Ok(Some(key)) => result matches Err(e) && e@ == "duplicate JSON member "@ + key@,
                    Ok(None) => result == Ok::<T, String>(value),
                },
        },
{
    let parsed = decode(bytes);
    assert(decode.ensures((bytes,), parsed));
    let value = match parsed { Err(error) => return Err(error), Ok(value) => value };
    let members = inspect(bytes);
    assert(inspect.ensures((bytes,), members));
    match members {
        Err(error) => Err(error),
        Ok(Some(key)) => {
            let mut message = "duplicate JSON member ".to_string();
            message.push_str(key.as_str());
            Err(message)
        }
        Ok(None) => Ok(value),
    }
}

/// Charge both streams once across root, context, suite and Actions reads.
/// A successful last read may consume the remaining budget exactly.
pub(crate) fn fetch_page<T, F: FnOnce(usize) -> Result<(T, usize), String>>(remaining: usize, read: F)
    -> (result: Result<(T, usize), String>)
    requires remaining > 0 ==> read.requires((remaining,)),
    ensures if remaining == 0 {
        result matches Err(e) && e@ == "check pages exceed the configured output limit"@
    } else {
        exists|reply: Result<(T, usize), String>| #[trigger] read.ensures((remaining,), reply)
            && match reply {
                Err(e) => result == Err::<(T, usize), String>(e),
                Ok((page, used)) => if used > remaining {
                    result matches Err(e) && e@ == "check pages exceed the configured output limit"@
                } else { result == Ok::<(T, usize), String>((page, (remaining - used) as usize)) },
            }
    },
{
    let error = "check pages exceed the configured output limit";
    if remaining == 0 { return Err(error.to_string()); }
    let reply = read(remaining);
    assert(read.ensures((remaining,), reply));
    match reply {
        Err(e) => Err(e),
        Ok((page, used)) => match remaining.checked_sub(used) {
            Some(left) => Ok((page, left)),
            None => Err(error.to_string()),
        }
    }
}

pub(crate) fn protected_snapshot(receipt: bool, watch_open: bool, draft: bool, observed_draft: bool)
    -> (protected: bool)
    ensures protected == (receipt || (watch_open && !draft && !observed_draft)),
{
    receipt || (watch_open && !(draft || observed_draft))
}

/// Only bind a first protected source after its checks have been read successfully.
pub(crate) fn check_source(live: &str, recorded: &str, valid_ref: bool, prior_match: Option<bool>)
    -> (bind: Result<bool, &'static str>)
    ensures bind == if live@ != recorded@ { Err("recorded PR head does not match live head") }
        else if !valid_ref { Err("invalid PR head branch") }
        else if prior_match == Some(false) { Err("PR head branch mismatch") }
        else { Ok(prior_match.is_none()) },
{
    if observed_head_is_stale(live, recorded) { Err("recorded PR head does not match live head") }
    else if !valid_ref { Err("invalid PR head branch") }
    else {
        match prior_match {
            Some(false) => Err("PR head branch mismatch"),
            Some(true) => Ok(false),
            None => Ok(true),
        }
    }
}

/// Decide whether to read checks before taking ownership of the parsed snapshot.
/// The client projects the live and recorded fields from the same PR.
mod snapshot_input {
    pub struct SnapshotPlan {
        pub active: bool,
        pub protected: bool,
        pub bind: bool,
    }
    pub struct RevisionFields<'a> {
        pub base: Option<&'a str>,
        pub mergeable: Option<&'a str>,
        pub head: Option<&'a str>,
        pub state: Option<&'a str>,
        pub live_base: Option<&'a str>,
        pub live_head: Option<&'a str>,
    }
    pub struct CheckedRevision<'a> {
        pub recorded_base: &'a str,
        pub recorded_head: &'a str,
        pub base: &'a str,
        pub head: &'a str,
        pub state: &'a str,
        pub mergeable: &'a str,
    }
    /// Observations on the same PR after its recorded and live commits have
    /// been checked. Null is distinct from an absent merge or queue field.
    pub struct PrDetails<'a> {
        pub url: Option<&'a str>,
        pub merge_null: bool,
        pub merge_oid: Option<&'a str>,
        pub queue_null: bool,
        pub enabled_at: Option<&'a str>,
        pub branch: Option<&'a str>,
        pub draft: Option<bool>,
    }
    pub struct CheckedDetails<'a> {
        pub url: &'a str,
        pub merge_commit: Option<&'a str>,
        pub auto_merge_enabled: bool,
        pub branch: &'a str,
        pub draft: bool,
    }
}
pub(crate) use self::snapshot_input::{SnapshotPlan, RevisionFields, CheckedRevision, PrDetails, CheckedDetails};

pub(crate) fn snapshot_plan<'a, V: FnOnce(&'a str) -> bool>(
    state: &str, protected: bool, live: &str, recorded: &str,
    repo: &str, branch: &'a str, prior: Option<(&str, &str)>, valid: V,
) -> (out: Result<SnapshotPlan, &'static str>)
    requires valid.requires((branch,)),
    ensures ({
        let active = state@ == "OPEN"@;
        if !protected {
            out == Ok(SnapshotPlan { active, protected: false, bind: false })
        } else {
            exists|ok:bool| #[trigger] valid.ensures((branch,),ok) &&
                out == if live@ != recorded@ { Err("recorded PR head does not match live head") }
                else if !ok { Err("invalid PR head branch") }
                else if prior matches Some((r,b)) && (r@ != repo@ || b@ != branch@) {
                    Err("PR head branch mismatch")
                } else { Ok(SnapshotPlan { active, protected: true, bind: prior.is_none() }) }
        }
    }),
{
    let active = pull_request_open(state);
    if !protected {
        return Ok(SnapshotPlan { active, protected: false, bind: false });
    }
    let matched = match prior {
        Some((r,b)) => Some(matching_head(repo, r, branch, b)),
        None => None,
    };
    let ok = valid(branch);
    assert(valid.ensures((branch,),ok));
    match check_source(live, recorded, ok, matched) {
        Err(reason) => Err(reason),
        Ok(bind) => Ok(SnapshotPlan { active, protected, bind }),
    }
}

#[verifier::prophetic]
pub open spec fn published_snapshot<S,T,R,C,I,B,P>(
    client:S, parsed:T, number:u64, p:SnapshotPlan, read:R, retire:C, identify:I, bind:B, publish:P,
    t:T, result:S,
) -> bool
    where R: FnOnce(S,T,bool) -> (S,T,Result<(),String>), C: FnOnce(S,u64) -> S,
        I: FnOnce(S,&T) -> S, B: FnOnce(S,&T) -> S, P: FnOnce(S,&T) -> S,
{
    exists|seen:(S,T,Result<(),String>),start:S,recorded:S,ready:S|
        #[trigger] read.ensures((client,parsed,p.protected),seen)
        && seen.2.is_ok() && seen.1 == t
        && #[trigger] identify.ensures((start,&t),recorded)
        && #[trigger] publish.ensures((ready,&t),result)
        && (if p.active { start == seen.0 } else { retire.ensures((seen.0,number),start) })
        && (if p.bind { bind.ensures((recorded,&t),ready) } else { ready == recorded })
}

/// Keep the state returned by the check reader, including its process receipts.
/// A verified terminal PR settles custody even on a check error. Only a complete
/// observation may bind a source and publish check rows.
pub(crate) fn deliver_snapshot<S,T,R,C,I,B,P>(
    client: S, parsed: T, number: u64, plan: Result<SnapshotPlan, &'static str>,
    read: R, retire: C, identify: I, bind: B, publish: P,
) -> (out: (S, Result<T,String>))
    where R: FnOnce(S,T,bool) -> (S,T,Result<(),String>), C: FnOnce(S,u64) -> S,
        I: FnOnce(S,&T) -> S, B: FnOnce(S,&T) -> S, P: FnOnce(S,&T) -> S,
    requires
        forall|p:bool| read.requires((client,parsed,p)),
        forall|s:S| retire.requires((s,number)),
        forall|s:S,t:&T| identify.requires((s,t)),
        forall|s:S,t:&T| bind.requires((s,t)),
        forall|s:S,t:&T| publish.requires((s,t)),
    ensures match plan {
        Err(reason) => out.0 == client && (out.1 matches Err(e) && e@ == reason@),
        Ok(p) => match out.1 {
            Err(e) => exists|seen:(S,T,Result<(),String>)|
                #[trigger] read.ensures((client,parsed,p.protected),seen)
                && seen.2 == Err(e) && if p.active { out.0 == seen.0 } else {
                    exists|start:S| #[trigger] retire.ensures((seen.0,number),start)
                        && identify.ensures((start,&seen.1),out.0)
                },
            Ok(t) => published_snapshot(client,parsed,number,p,read,retire,identify,bind,publish,t,out.0),
        },
    },
{
    let p = match plan {
        Err(reason) => return (client, Err(reason.to_string())),
        Ok(p) => p,
    };
    let seen = read(client, parsed, p.protected);
    assert(read.ensures((client,parsed,p.protected),seen));
    let (state, snapshot, checks) = seen;
    if !record_pr_observation(p.active, checks.is_ok()) {
        return (state, Err(checks.unwrap_err()));
    }
    let start = if p.active { state } else { retire(state, number) };
    assert(!p.active ==> retire.ensures((seen.0,number),start));
    let recorded = identify(start, &snapshot);
    assert(identify.ensures((start,&snapshot),recorded));
    if let Err(error) = checks {
        return (recorded, Err(error));
    }
    assert(checks.is_ok());
    let ready = if p.bind { bind(recorded, &snapshot) } else { recorded };
    assert(p.bind ==> bind.ensures((recorded,&snapshot),ready));
    let next = publish(ready, &snapshot);
    assert(publish.ensures((ready,&snapshot),next));
    assert(published_snapshot(client,parsed,number,p,read,retire,identify,bind,publish,snapshot,next));
    (next, Ok(snapshot))
}

/// A continuation must belong to the same PR even outside protected watch.
/// Return whether the caller also needs to compare live refs and eligibility.
pub(crate) fn context_page(
    commit: &str, head: &str, recorded: Option<&str>, pr_head: &str,
    observed: Option<u64>, number: u64, page_base: Option<&str>, base: &str,
    protected: bool, auto_merge: bool,
) -> (result: Result<bool, &'static str>)
    ensures result == if commit@ != head@ { Err("check continuation identity mismatch") }
        else if recorded.is_none() { Err("invalid remote field /data/repository/pullRequest/headRefOid") }
        else if recorded.unwrap()@ != pr_head@ || observed != Some(number)
            || page_base.is_none() || page_base.unwrap()@ != base@ {
            Err("check continuation identity mismatch")
        } else { Ok(protected || auto_merge) },
{
    let mismatch = "check continuation identity mismatch";
    if !same_text(commit, head) { return Err(mismatch); }
    let recorded = match recorded {
        Some(value) => value,
        None => return Err("invalid remote field /data/repository/pullRequest/headRefOid"),
    };
    if !same_text(recorded, pr_head) || !matches_pr_number(observed, number) {
        return Err(mismatch);
    }
    match page_base {
        Some(name) if same_text(name, base) => Ok(protected || auto_merge),
        _ => Err(mismatch),
    }
}

pub open spec fn page_key_result<'a>(
    previous: Option<Option<&str>>, observed: Option<&'a str>, more: Option<bool>, cached_first_matches: Option<bool>,
) -> Result<Option<&'a str>, &'static str> {
    if more == Some(true) && observed.is_none() {
        Err("invalid remote field /id")
    } else if previous.is_some() && (previous.unwrap().is_some() != observed.is_some()
        || (observed.is_some() && previous.unwrap().is_some()
            && previous.unwrap().unwrap()@ != observed.unwrap()@)) {
        Err("check suite identity mismatch")
    } else if more != Some(true) {
        Ok(None)
    } else if cached_first_matches == Some(false) {
        Err("inconsistent first check suite page")
    } else {
        Ok(observed)
    }
}

/// Compare opaque node IDs within this snapshot, including a complete view
/// of a previously paged suite. Some(None) is a prior view without an ID.
/// Only two paged views must also agree on the first page before cache reuse.
pub(crate) fn suite_page_key<'a>(
    previous: Option<Option<&str>>, observed: Option<&'a str>,
    more: Option<bool>, cached_first_matches: Option<bool>,
) -> (result: Result<Option<&'a str>, &'static str>)
    ensures result == page_key_result(previous,observed,more,cached_first_matches),
{
    let paged = more == Some(true);
    if paged && observed.is_none() { return Err("invalid remote field /id"); }
    if let Some(first) = previous {
        let agrees = match (first, observed) {
            (Some(a), Some(b)) => same_text(a, b),
            (None, None) => true,
            _ => false,
        };
        if !agrees { return Err("check suite identity mismatch"); }
    }
    if !paged { return Ok(None); }
    if cached_first_matches == Some(false) { return Err("inconsistent first check suite page"); }
    Ok(observed)
}

pub(crate) fn suite_page(
    node: &str, key: &str, id: Option<u64>, suite: u64,
    commit: Option<&str>, head: &str, repository: Option<&str>, repo: &str,
) -> (result: Result<(), &'static str>)
    ensures result == if node@ != key@ || id != Some(suite) { Err("check suite continuation identity mismatch") }
        else if commit.is_none() { Err("invalid remote field /commit/oid") }
        else if commit.unwrap()@ != head@ { Err("check suite continuation identity mismatch") }
        else if repository.is_none() { Err("invalid remote field /commit/repository/nameWithOwner") }
        else if repository.unwrap()@ != repo@ { Err("check suite continuation identity mismatch") }
        else { Ok(()) },
{
    let mismatch = "check suite continuation identity mismatch";
    if !same_text(node, key) || id != Some(suite) { return Err(mismatch); }
    match commit {
        None => return Err("invalid remote field /commit/oid"),
        Some(oid) if !same_text(oid, head) => return Err(mismatch),
        _ => (),
    }
    match repository {
        None => Err("invalid remote field /commit/repository/nameWithOwner"),
        Some(name) if !same_text(name, repo) => Err(mismatch),
        _ => Ok(()),
    }
}

pub(crate) fn single_page_count(present: bool, advertised: Option<u64>, collected: usize)
    -> (valid: bool)
    ensures valid == (!present || advertised == Some(collected as u64)),
{
    !present || advertised == Some(collected as u64)
}

pub(crate) fn advancing_cursor(cursor: &str, fresh: bool) -> (valid: bool)
    ensures valid == (cursor@.len() > 0 && fresh),
{
    !cursor.is_empty() && fresh
}

pub(crate) fn continuation_count(observed: Option<u64>, count: u64) -> (valid: bool)
    ensures valid == (observed == Some(count)),
{
    observed == Some(count)
}

pub(crate) fn continuation_nodes(count: usize) -> (valid: bool)
    ensures valid == (count > 0),
{
    count != 0
}

/// Both the borrowed suite view and the owned connection decode these fields.
/// A malformed total is present, while an unreadable flag never means false.
#[verifier::prophetic]
pub open spec fn page_metadata<'a,T:'a,P,U,B>(
    page:&'a T, field:P, number:U, flag:B, count:Option<Option<u64>>, more:Option<bool>,
) -> bool
    where P:Fn(&'a T,&'static str) -> Option<&'a T>,
          U:FnOnce(&'a T) -> Option<u64>, B:FnOnce(&'a T) -> Option<bool>,
{
    &&& exists|v:Option<&'a T>| #[trigger] field.ensures((page,"/totalCount"),v) &&
        match v {
            None => count.is_none(),
            Some(raw) => count.is_some() && number.ensures((raw,),count.unwrap()),
        }
    &&& exists|v:Option<&'a T>| #[trigger] field.ensures((page,"/pageInfo/hasNextPage"),v) &&
        match v {
            None => more.is_none(),
            Some(raw) => flag.ensures((raw,),more),
        }
}

fn read_page_metadata<'a,T:'a,P,U,B>(
    page:&'a T, field:P, number:U, flag:B,
) -> (out:(Option<Option<u64>>,Option<bool>))
    where P:Fn(&'a T,&'static str) -> Option<&'a T>,
          U:FnOnce(&'a T) -> Option<u64>, B:FnOnce(&'a T) -> Option<bool>,
    requires
        field.requires((page,"/totalCount")), field.requires((page,"/pageInfo/hasNextPage")),
        forall|v:&'a T| number.requires((v,)), forall|v:&'a T| flag.requires((v,)),
    ensures page_metadata(page,field,number,flag,out.0,out.1),
{
    let total = field(page,"/totalCount");
    let count = match total { None => None, Some(raw) => Some(number(raw)) };
    let next = field(page,"/pageInfo/hasNextPage");
    let more = match next { None => None, Some(raw) => flag(raw) };
    (count,more)
}

/// Retain the exact suite and first page used by the cache and continuation
/// reader. An empty latest set needs a present, explicitly null cursor.
pub(crate) fn project_members<'a,T:'a,C,F,R,P,U,B,N>(
    suite:&'a T, child:C, text:F, rows:R, field:P, number:U, flag:B, null:N,
) -> (out:MemberPage<'a,T>)
    where C:Fn(&'a T,&'static str) -> &'a T,
          F:FnOnce(&'a T,&'static str) -> Option<&'a str>,
          R:FnOnce(&'a T,&'static str) -> Option<&'a [T]>,
          P:Fn(&'a T,&'static str) -> Option<&'a T> + Copy,
          U:FnOnce(&'a T) -> Option<u64>, B:FnOnce(&'a T) -> Option<bool>, N:FnOnce(&'a T) -> bool,
    requires
        child.requires((suite,"app")), child.requires((suite,"workflowRun")),
        child.requires((suite,"checkRuns")), text.requires((suite,"/id")),
        forall|v:&'a T| rows.requires((v,"nodes")),
        forall|v:&'a T,k:&'static str| field.requires((v,k)),
        forall|v:&'a T| number.requires((v,)), forall|v:&'a T| flag.requires((v,)),
        forall|v:&'a T| null.requires((v,)),
    ensures
        text.ensures((suite,"/id"),out.key),
        child.ensures((suite,"app"),out.origin.0),
        child.ensures((suite,"workflowRun"),out.origin.1),
        child.ensures((suite,"checkRuns"),out.first),
        rows.ensures((out.first,"nodes"),out.rows),
        page_metadata(out.first,field,number,flag,out.count,out.more),
        exists|v:Option<&'a T>| #[trigger] field.ensures((out.first,"/pageInfo/endCursor"),v) &&
            match v { None => !out.null_cursor, Some(raw) => null.ensures((raw,),out.null_cursor) },
{
    let first = child(suite,"checkRuns");
    let (count,more) = read_page_metadata(first,field,number,flag);
    let cursor = field(first,"/pageInfo/endCursor");
    let null_cursor = match cursor { None => false, Some(raw) => null(raw) };
    MemberPage {
        key:text(suite,"/id"), origin:(child(suite,"app"),child(suite,"workflowRun")),
        first, more, rows:rows(first,"nodes"), count, null_cursor,
    }
}

/// Read both initial and continuation pages from the same connection object.
pub(crate) fn project_check_page<'a,T:'a,R,P,U,B,F>(
    page:&'a T, nodes:R, field:P, number:U, flag:B, cursor:F,
) -> (out:CheckPage<T>)
    where R:FnOnce(&'a T,&'static str) -> Option<Vec<T>>,
          P:Fn(&'a T,&'static str) -> Option<&'a T>,
          U:FnOnce(&'a T) -> Option<u64>, B:FnOnce(&'a T) -> Option<bool>,
          F:FnOnce(&'a T,&'static str) -> Option<String>,
    requires
        nodes.requires((page,"nodes")), cursor.requires((page,"/pageInfo/endCursor")),
        field.requires((page,"/totalCount")), field.requires((page,"/pageInfo/hasNextPage")),
        forall|v:&'a T| number.requires((v,)), forall|v:&'a T| flag.requires((v,)),
    ensures
        nodes.ensures((page,"nodes"),out.nodes),
        page_metadata(page,field,number,flag,out.count,out.more),
        cursor.ensures((page,"/pageInfo/endCursor"),out.cursor),
{
    let (count,more) = read_page_metadata(page,field,number,flag);
    CheckPage { nodes:nodes(page,"nodes"), count, more, cursor:cursor(page,"/pageInfo/endCursor") }
}

impl<T> CheckPage<T> {
    pub open spec fn opening(&self) -> Result<Option<u64>,&'static str> {
        if self.nodes.is_none() { Err("invalid check page nodes") }
        else if self.more.is_none() { Err("missing check page information") }
        else if !self.more.unwrap() {
            if self.count.is_some() && self.count.unwrap() != Some(self.nodes.unwrap()@.len() as u64) {
                Err("incomplete check page")
            } else { Ok(None) }
        } else if self.count.is_none() || self.count.unwrap().is_none() { Err("missing check page count") }
        else { Ok(self.count.unwrap()) }
    }

    pub open spec fn continuation(&self, total:u64) -> Result<Vec<T>,&'static str> {
        if self.count != Some(Some(total)) { Err("check page count changed") }
        else if self.nodes.is_none() { Err("invalid check page nodes") }
        else if self.nodes.unwrap()@.len() == 0 { Err("empty check continuation") }
        else { Ok(self.nodes.unwrap()) }
    }

    /// The first page checks nodes before page info. A continuation checks
    /// the original total before nodes, then page info on the next iteration.
    fn first(&self) -> (out:Result<Option<u64>,&'static str>)
        ensures out == self.opening(),
    {
        let size = match &self.nodes { Some(rows) => rows.len(), None => return Err("invalid check page nodes") };
        let more = match self.more { Some(m) => m, None => return Err("missing check page information") };
        let count = match self.count { Some(n) => n, None => None };
        if !more {
            if !single_page_count(self.count.is_some(),count,size) { return Err("incomplete check page"); }
            return Ok(None);
        }
        if count.is_none() { return Err("missing check page count"); }
        Ok(count)
    }

    fn entries(self, total:u64) -> (out:Result<(Vec<T>,Option<bool>,Option<String>),&'static str>)
        ensures out == match self.continuation(total) {
            Err(e) => Err(e),
            Ok(rows) => Ok((rows,self.more,self.cursor)),
        },
    {
        let count = match self.count { Some(n) => n, None => None };
        if !continuation_count(count,total) { return Err("check page count changed"); }
        let rows = match self.nodes { Some(r) => r, None => return Err("invalid check page nodes") };
        if !continuation_nodes(rows.len()) { return Err("empty check continuation"); }
        Ok((rows,self.more,self.cursor))
    }
}

pub open spec fn check_progress(
    size:nat, total:u64, more:Option<bool>, cursor:Option<String>, seen:Set<Seq<char>>,
) -> Result<Option<String>,&'static str> {
    if more.is_none() { Err("missing check page information") }
    else if !more.unwrap() {
        if size == total { Ok(None) } else { Err("incomplete check connection") }
    } else if size == 0 || size >= total { Err("inconsistent check page count") }
    else if cursor.is_none() { Err("invalid remote field /pageInfo/endCursor") }
    else if cursor.unwrap()@.len() == 0 || seen.contains(cursor.unwrap()@) {
        Err("check page cursor did not advance")
    } else { Ok(cursor) }
}

pub(crate) fn check_cursor(
    size:usize, total:u64, more:Option<bool>, cursor:Option<String>, seen:&HashSet<String>,
) -> (out:Result<Option<String>,&'static str>)
    requires hash_set_inv(seen),
    ensures out == check_progress(size as nat,total,more,cursor,seen.deep_view()),
{
    let more = match more { Some(m) => m, None => return Err("missing check page information") };
    if !page_count_agrees(size,total,more) {
        return if more { Err("inconsistent check page count") } else { Err("incomplete check connection") };
    }
    if !more { return Ok(None); }
    let key = match cursor { Some(k) => k, None => return Err("invalid remote field /pageInfo/endCursor") };
    proof {
        reveal(vstd::laws_eq::obeys_deep_eq);
        assert(vstd::laws_eq::obeys_deep_eq::<String>());
    }
    if !advancing_cursor(key.as_str(),!seen.contains(&key)) { return Err("check page cursor did not advance"); }
    Ok(Some(key))
}

/// Only an accepted cursor can advance the reader. A nonempty reply
/// decreases the remaining advertised count, even on the last read.
#[verifier::prophetic]
pub open spec fn remaining_pages<T,S,L>(
    rows:Seq<T>, total:u64, more:Option<bool>, cursor:Option<String>, seen:Set<Seq<char>>,
    source:S, read:L, out:(S,Result<Vec<T>,String>),
) -> bool
    where L:Fn(S,&String) -> (S,Result<CheckPage<T>,String>),
    decreases if rows.len() < total { total - rows.len() } else { 0int },
{
    match check_progress(rows.len(),total,more,cursor,seen) {
        Err(reason) => out.0 == source && (out.1 matches Err(e) && e@ == reason@),
        Ok(None) => out.0 == source && (out.1 matches Ok(delivered) && delivered@ == rows),
        Ok(Some(key)) => exists|reply:(S,Result<CheckPage<T>,String>)|
            #[trigger] read.ensures((source,&key),reply) && match reply.1 {
                Err(e) => out == (reply.0,Err::<Vec<T>,_>(e)),
                Ok(page) => match page.continuation(total) {
                    Err(reason) => out.0 == reply.0 && (out.1 matches Err(e) && e@ == reason@),
                    Ok(next) => remaining_pages(rows+next@,total,page.more,page.cursor,
                        seen.insert(key@),reply.0,read,out),
                },
            },
    }
}

#[verifier::prophetic]
pub open spec fn connection_result<T,S,L>(
    first:CheckPage<T>, source:S, read:L, out:(S,Result<Vec<T>,String>),
) -> bool
    where L:Fn(S,&String) -> (S,Result<CheckPage<T>,String>),
{
    match first.opening() {
        Err(reason) => out.0 == source && (out.1 matches Err(e) && e@ == reason@),
        Ok(None) => out == (source,Ok::<_,String>(first.nodes.unwrap())),
        Ok(Some(total)) => remaining_pages(first.nodes.unwrap()@,total,first.more,first.cursor,
            Set::empty(),source,read,out),
    }
}

pub(crate) fn check_pages<T,S,L>(
    first:CheckPage<T>, source:S, read:L,
) -> (out:(S,Result<Vec<T>,String>))
    where L:Fn(S,&String) -> (S,Result<CheckPage<T>,String>),
    requires forall|s:S,key:&String| read.requires((s,key)),
    ensures connection_result(first,source,read,out),
{
    let count = match first.first() {
        Err(e) => return (source,Err(e.to_string())),
        Ok(n) => n,
    };
    let mut rows = first.nodes.unwrap();
    let total = match count { None => return (source,Ok(rows)), Some(n) => n };
    let mut seen = HashSet::<String>::new();
    let mut more = first.more;
    let mut cursor = first.cursor;
    let mut s = source;
    proof {
        reveal(vstd::laws_eq::obeys_deep_eq);
        assert(vstd::laws_eq::obeys_deep_eq::<String>());
        assert(seen.deep_view() =~= Set::empty());
    }
    loop
        invariant
            hash_set_inv(&seen), vstd::laws_eq::obeys_deep_eq::<String>(),
            forall|s:S,key:&String| read.requires((s,key)),
            forall|end:(S,Result<Vec<T>,String>)|
                #[trigger] remaining_pages(rows@,total,more,cursor,seen.deep_view(),s,read,end)
                    ==> connection_result(first,source,read,end),
        decreases if rows.len() < total { total - rows.len() } else { 0int },
    {
        let ghost before = (rows@,more,cursor,seen.deep_view(),s);
        let key = match check_cursor(rows.len(),total,more,cursor,&seen) {
            Err(e) => {
                let out = (s,Err(e.to_string()));
                assert(remaining_pages(rows@,total,more,cursor,seen.deep_view(),s,read,out));
                return out;
            },
            Ok(None) => {
                let out = (s,Ok(rows));
                assert(remaining_pages(rows@,total,more,cursor,seen.deep_view(),s,read,out));
                return out;
            },
            Ok(Some(k)) => k,
        };
        let reply = read(s,&key);
        assert(read.ensures((s,&key),reply));
        let page = match reply.1 {
            Err(e) => {
                let out = (reply.0,Err(e));
                assert(remaining_pages(rows@,total,more,cursor,seen.deep_view(),s,read,out));
                return out;
            },
            Ok(page) => page,
        };
        let (mut next,flag,tail) = match page.entries(total) {
            Err(e) => {
                let out = (reply.0,Err(e.to_string()));
                assert(remaining_pages(rows@,total,more,cursor,seen.deep_view(),s,read,out));
                return out;
            },
            Ok(fields) => fields,
        };
        assert(rows.len() < total && next.len() > 0);
        seen.insert(key);
        rows.append(&mut next);
        s = reply.0;
        more = flag;
        cursor = tail;
        assert forall|end:(S,Result<Vec<T>,String>)|
            #[trigger] remaining_pages(rows@,total,more,cursor,seen.deep_view(),s,read,end)
            implies connection_result(first,source,read,end) by {
            assert(remaining_pages(before.0,total,before.1,before.2,before.3,before.4,read,end));
        }
    }
}

/// Missing and non-string fields both name the requested JSON pointer.
pub(crate) fn field<'a, T: 'a, F: FnOnce(&'a T, &'static str) -> Option<&'a str>>(
    raw: &'a T, path: &'static str, text: F,
) -> (out: Result<&'a str, String>)
    requires text.requires((raw, path)),
    ensures exists|seen: Option<&'a str>| #[trigger] text.ensures((raw, path), seen)
        && match seen {
            Some(s) => out == Ok::<_, String>(s),
            None => out matches Err(e) && e@ == "invalid remote field "@ + path@,
        },
{
    match text(raw, path) {
        Some(s) => Ok(s),
        None => {
            let mut error = "invalid remote field ".to_string();
            error.push_str(path);
            Err(error)
        },
    }
}

pub open spec fn accepts_envelope<T>(object: bool, errors: Option<(bool, Option<&[T]>)>) -> bool {
    object && match errors {
        None => true,
        Some((null, rows)) => null || (rows.is_some() && rows.unwrap()@.len() == 0),
    }
}

/// Both repository reads and the queue mutation require an unambiguous
/// GraphQL envelope, even when the command returned zero and data is present.
pub(crate) fn valid_envelope<T>(object:bool, errors:Option<(bool,Option<&[T]>)>) -> (ok:bool)
    ensures ok == accepts_envelope(object,errors),
{
    let failed = match errors {
        None => false,
        Some((null, rows)) => graphql_errors(null, match rows {
            Some(entries) => Some(entries.len()),
            None => None,
        }),
    };
    repository_envelope(object, failed)
}

/// Only a missing errors field, null or an empty array permits the name read.
/// A non-array must never be counted as an empty array.
pub(crate) fn repository_response<'a, T: 'a, F: FnOnce(&'a T, &'static str) -> Option<&'a str>>(
    raw: &'a T, expected: &str, object: bool, errors: Option<(bool, Option<&[T]>)>, text: F,
) -> (out: Result<(), String>)
    requires accepts_envelope(object, errors) ==> text.requires((raw, "/data/repository/nameWithOwner")),
    ensures if !accepts_envelope(object, errors) {
        out matches Err(e) && e@ == "GitHub returned errors or a different repository"@
    } else {
        exists|seen: Option<&'a str>| #[trigger] text.ensures((raw, "/data/repository/nameWithOwner"), seen)
            && match seen {
                None => out matches Err(e) && e@ == "invalid remote field "@ + "/data/repository/nameWithOwner"@,
                Some(name) => if name@ == expected@ { out == Ok::<(), String>(()) }
                    else { out matches Err(e) && e@ == "GitHub returned errors or a different repository"@ },
            }
    },
{
    let rejected = "GitHub returned errors or a different repository";
    if !valid_envelope(object, errors) { return Err(rejected.to_string()); }
    match field(raw, "/data/repository/nameWithOwner", text) {
        Err(e) => Err(e),
        Ok(name) => if same_text(name, expected) { Ok(()) } else { Err(rejected.to_string()) },
    }
}

#[verifier::prophetic]
pub open spec fn source_read<'a,T:'a,F:Fn(&'a T,&'static str) -> Option<&'a str>>(
    pr:&'a T, observed:Option<u64>, number:u64, expected:&str, text:F, out:Result<&'a str,&'static str>,
) -> bool {
    let mismatch = Err::<&str, &str>("PR number, base or head repository mismatch");
    if observed != Some(number) { out == mismatch }
    else { exists|b: Option<&'a str>| #[trigger] text.ensures((pr,"/baseRefName"), b) &&
        match b {
            None => out == Err::<&str, &str>("invalid remote field /baseRefName"),
            Some(base) if base@ != expected@ => out == mismatch,
            Some(_) => exists|s: Option<&'a str>|
                #[trigger] text.ensures((pr,"/headRepository/nameWithOwner"), s)
                && out == match s {
                    None => Err("invalid remote field /headRepository/nameWithOwner"),
                    Some(repo) if source_name(repo.spec_bytes()) => Ok(repo),
                    Some(_) => Err("invalid PR head repository"),
                },
        }
    }
}

/// An unrelated number must not trigger a read of the requested PR's base.
/// Only after both match can the source repository identify a fork.
pub(crate) fn read_pr_source<'a, T:'a, F: Fn(&'a T, &'static str) -> Option<&'a str>>(
    pr:&'a T, observed: Option<u64>, number: u64, expected: &str, text: F,
) -> (out: Result<&'a str, &'static str>)
    requires
        observed == Some(number) ==> text.requires((pr, "/baseRefName")),
        forall|base: &'a str| observed == Some(number)
            && #[trigger] text.ensures((pr, "/baseRefName"), Some(base)) && base@ == expected@
            ==> text.requires((pr, "/headRepository/nameWithOwner")),
    ensures source_read(pr, observed, number, expected, text, out),
{
    let mismatch = "PR number, base or head repository mismatch";
    if !matches_pr_number(observed, number) { return Err(mismatch); }
    let base_name = text(pr, "/baseRefName");
    assert(text.ensures((pr, "/baseRefName"), base_name));
    let Some(base) = base_name else { return Err("invalid remote field /baseRefName"); };
    if !same_text(base, expected) { return Err(mismatch); }
    let source = text(pr, "/headRepository/nameWithOwner");
    assert(text.ensures((pr, "/headRepository/nameWithOwner"), source));
    let Some(repo) = source else { return Err("invalid remote field /headRepository/nameWithOwner"); };
    if !head_repository_name(repo.as_bytes()) { return Err("invalid PR head repository"); }
    Ok(repo)
}

#[verifier::prophetic]
pub open spec fn revision_read<'a,T:'a,F:Fn(&'a T,&'static str) -> Option<&'a str>>(
    pr:&'a T, text:F, r:RevisionFields<'a>,
) -> bool {
    &&& text.ensures((pr, "/baseRefOid"), r.base)
    &&& text.ensures((pr, "/mergeable"), r.mergeable)
    &&& text.ensures((pr, "/headRefOid"), r.head)
    &&& text.ensures((pr, "/state"), r.state)
    &&& text.ensures((pr, "/baseRef/target/oid"), r.live_base)
    &&& text.ensures((pr, "/headRef/target/oid"), r.live_head)
}

/// The JSON reader projects strings without assigning meaning to missing fields.
pub(crate) fn revision_fields<'a, T: 'a, F: Fn(&'a T, &'static str) -> Option<&'a str>>(
    pr: &'a T, text: F,
) -> (r: RevisionFields<'a>)
    requires forall|path: &'static str| text.requires((pr, path)),
    ensures revision_read(pr, text, r),
{
    RevisionFields {
        base: text(pr, "/baseRefOid"),
        mergeable: text(pr, "/mergeable"),
        head: text(pr, "/headRefOid"),
        state: text(pr, "/state"),
        live_base: text(pr, "/baseRef/target/oid"),
        live_head: text(pr, "/headRef/target/oid"),
    }
}

pub open spec fn revision_result<'a>(p:RevisionFields<'a>) -> Result<CheckedRevision<'a>,&'static str> {
    match (p.base, p.mergeable, p.head, p.state) {
        (None, _, _, _) => Err("invalid remote field /baseRefOid"),
        (_, None, _, _) => Err("invalid remote field /mergeable"),
        (Some(b), Some(m), _, _) if !base_and_mergeability(b, m) =>
            Err("invalid PR base SHA or mergeability"),
        (_, _, None, _) => Err("invalid remote field /headRefOid"),
        (_, _, Some(h), _) if !sha_format(h.spec_bytes()) => Err("invalid PR head SHA"),
        (_, _, _, None) => Err("invalid remote field /state"),
        (_, _, _, Some(s)) if !pr_state_spec(s@) => Err("unknown PR state"),
        (Some(recorded_base), Some(mergeable), Some(recorded_head), Some(state)) =>
            match selected_commits(state, recorded_base, recorded_head, p.live_base, p.live_head) {
                Err(e) => Err(e),
                Ok((base, head)) => Ok(CheckedRevision {
                    recorded_base, recorded_head, base, head, state, mergeable,
                }),
            },
    }
}

/// Both recorded base fields are required before validating their contents.
/// A valid live tip cannot vouch for a malformed recorded revision.
pub(crate) fn check_revision<'a>(p: RevisionFields<'a>)
    -> (out: Result<CheckedRevision<'a>, &'static str>)
    ensures out == revision_result(p),
{
    let Some(recorded_base) = p.base else { return Err("invalid remote field /baseRefOid"); };
    let Some(mergeable) = p.mergeable else { return Err("invalid remote field /mergeable"); };
    if !valid_base_and_mergeability(recorded_base, mergeable) {
        return Err("invalid PR base SHA or mergeability");
    }
    let Some(recorded_head) = p.head else { return Err("invalid remote field /headRefOid"); };
    if !valid_sha_text(recorded_head) { return Err("invalid PR head SHA"); }
    let Some(state) = p.state else { return Err("invalid remote field /state"); };
    if !valid_pr_state(state) { return Err("unknown PR state"); }
    let (base, head) = match snapshot_branch_oids(
        state, recorded_base, recorded_head, p.live_base, p.live_head,
    ) {
        Err(e) => return Err(e),
        Ok(pair) => pair,
    };
    Ok(CheckedRevision { recorded_base, recorded_head, base, head, state, mergeable })
}

pub open spec fn initialized_snapshot<T>(
    number:u64, id:Option<&str>, source:&str, revision:CheckedRevision, details:CheckedDetails,
    snap:PrSnapshot<T>,
) -> bool {
    &&& snap.number == number
    &&& match id {
        None => snap.node_id.is_none(),
        Some(node) => snap.node_id matches Some(s) && s@ == node@,
    }
    &&& snap.head_repository@ == source@ && snap.state@ == revision.state@
    &&& snap.pr_base_oid@ == revision.recorded_base@ && snap.pr_head_oid@ == revision.recorded_head@
    &&& snap.base_oid@ == revision.base@ && snap.head@ == revision.head@
    &&& snap.mergeable@ == revision.mergeable@ && snap.url@ == details.url@
    &&& snap.branch@ == details.branch@ && snap.draft == details.draft
    &&& snap.auto_merge_enabled == details.auto_merge_enabled
    &&& match details.merge_commit {
        None => snap.merge_commit.is_none(),
        Some(commit) => snap.merge_commit matches Some(s) && s@ == commit@,
    }
    &&& snap.checks@.len() == 0 && !snap.empty_latest && !snap.defer_queue
    &&& snap.run_pin.is_none() && snap.outcome@ == "pending"@
}

/// Keep both recorded OIDs for protected checks even when an open PR uses
/// the current tips. Check results and pins belong to the subsequent rollup.
pub(crate) fn new_snapshot<T>(
    number: u64, id: Option<&str>, source: &str, revision: CheckedRevision, details: CheckedDetails,
) -> (snap: PrSnapshot<T>)
    ensures initialized_snapshot(number, id, source, revision, details, snap),
{
    PrSnapshot {
        number,
        node_id: match id { Some(s) => Some(s.to_string()), None => None },
        url: details.url.to_string(),
        head: revision.head.to_string(),
        pr_head_oid: revision.recorded_head.to_string(),
        pr_base_oid: revision.recorded_base.to_string(),
        branch: details.branch.to_string(),
        head_repository: source.to_string(),
        base_oid: revision.base.to_string(),
        mergeable: revision.mergeable.to_string(),
        state: revision.state.to_string(),
        merge_commit: match details.merge_commit { Some(s) => Some(s.to_string()), None => None },
        draft: details.draft,
        auto_merge_enabled: details.auto_merge_enabled,
        checks: Vec::new(),
        empty_latest: false,
        defer_queue: false,
        run_pin: None,
        outcome: "pending",
    }
}

pub open spec fn recorded_merge_result<'a>(state: &str, null: bool, oid: Option<&'a str>)
    -> Result<Option<&'a str>, &'static str>
{
    if state@ != "MERGED"@ {
        if null { Ok(None) } else { Err("unmerged PR has a merge commit") }
    } else {
        match oid {
            None => Err("invalid remote field /mergeCommit/oid"),
            Some(id) => if sha_format(id.spec_bytes()) { Ok(Some(id)) } else { Err("invalid actual merge commit") }
        }
    }
}

pub(crate) fn recorded_merge<'a>(state: &str, null: bool, oid: Option<&'a str>)
    -> (result: Result<Option<&'a str>, &'static str>)
    ensures result == recorded_merge_result(state, null, oid),
{
    if !pull_request_merged(state) {
        return if null { Ok(None) } else { Err("unmerged PR has a merge commit") };
    }
    match oid {
        None => Err("invalid remote field /mergeCommit/oid"),
        Some(id) if valid_sha_text(id) => Ok(Some(id)),
        Some(_) => Err("invalid actual merge commit"),
    }
}

pub open spec fn auto_merge_result(null: bool, trimmed_at: Option<&str>) -> Result<bool, &'static str>
{
    if null { Ok(false) }
    else if trimmed_at.is_some() && trimmed_at.unwrap()@.len() > 0 { Ok(true) }
    else { Err("invalid auto-merge request state") }
}

pub(crate) fn auto_merge_request(null: bool, trimmed_at: Option<&str>)
    -> (result: Result<bool, &'static str>)
    ensures result == auto_merge_result(null, trimmed_at),
{
    if null { return Ok(false); }
    match trimmed_at {
        Some(at) if !at.is_empty() => Ok(true),
        _ => Err("invalid auto-merge request state"),
    }
}

#[verifier::prophetic]
pub open spec fn detail_read<'a,T:'a,F,N,D,H>(
    pr:&'a T, text:F, null:N, draft:D, trim:H, r:PrDetails<'a>,
) -> bool
    where F:Fn(&'a T,&'static str) -> Option<&'a str>,
          N:Fn(&'a T,&'static str) -> Option<bool>,
          D:FnOnce(&'a T,&'static str) -> Option<bool>,
          H:FnOnce(&'a str) -> &'a str,
{
    &&& text.ensures((pr,"/url"),r.url)
    &&& exists|v:Option<bool>| #[trigger] null.ensures((pr,"mergeCommit"),v) && r.merge_null == (v == Some(true))
    &&& text.ensures((pr,"/mergeCommit/oid"),r.merge_oid)
    &&& exists|v:Option<bool>| #[trigger] null.ensures((pr,"autoMergeRequest"),v) && r.queue_null == (v == Some(true))
    &&& match r.enabled_at {
        None => text.ensures((pr,"/autoMergeRequest/enabledAt"),None),
        Some(t) => exists|s:&'a str| #[trigger] text.ensures((pr,"/autoMergeRequest/enabledAt"),Some(s))
            && trim.ensures((s,),t),
    }
    &&& text.ensures((pr,"/headRefName"),r.branch)
    &&& draft.ensures((pr,"isDraft"),r.draft)
}

/// Observe the two nullable objects separately on this PR. An absent key
/// never supplies explicit null, even if its nested text is also absent.
pub(crate) fn detail_fields<'a,T:'a,F,N,D,H>(
    pr:&'a T, text:F, null:N, draft:D, trim:H,
) -> (r:PrDetails<'a>)
    where F:Fn(&'a T,&'static str) -> Option<&'a str>,
          N:Fn(&'a T,&'static str) -> Option<bool>,
          D:FnOnce(&'a T,&'static str) -> Option<bool>,
          H:FnOnce(&'a str) -> &'a str,
    requires forall|k:&'static str| text.requires((pr,k)),
        null.requires((pr,"mergeCommit")), null.requires((pr,"autoMergeRequest")),
        draft.requires((pr,"isDraft")),
        forall|s:&'a str| #[trigger] text.ensures((pr,"/autoMergeRequest/enabledAt"),Some(s))
            ==> trim.requires((s,)),
    ensures detail_read(pr, text, null, draft, trim, r),
{
    let actual = null(pr,"mergeCommit");
    let queue = null(pr,"autoMergeRequest");
    let time = text(pr,"/autoMergeRequest/enabledAt");
    assert(text.ensures((pr,"/autoMergeRequest/enabledAt"),time));
    PrDetails {
        url:text(pr,"/url"),
        merge_null:matches!(actual,Some(true)),
        merge_oid:text(pr,"/mergeCommit/oid"),
        queue_null:matches!(queue,Some(true)),
        enabled_at:match time { None => None, Some(s) => Some(trim(s)) },
        branch:text(pr,"/headRefName"),
        draft:draft(pr,"isDraft"),
    }
}

pub open spec fn detail_result<'a>(p:PrDetails<'a>, expected:Seq<char>, state:&str) -> Result<CheckedDetails<'a>,&'static str> {
    if p.url.is_none() { Err("invalid remote field /url") }
        else if p.url.unwrap()@ != expected { Err("PR URL mismatch (only github.com is supported)") }
        else { match recorded_merge_result(state, p.merge_null, p.merge_oid) {
            Err(e) => Err(e),
            Ok(commit) => match auto_merge_result(p.queue_null, p.enabled_at) {
                Err(e) => Err(e),
                Ok(auto) => if p.branch.is_none() { Err("invalid remote field /headRefName") }
                    else if p.draft.is_none() { Err("invalid draft state") }
                    else { Ok(CheckedDetails {
                        url: p.url.unwrap(), merge_commit: commit, auto_merge_enabled: auto,
                        branch: p.branch.unwrap(), draft: p.draft.unwrap(),
                    }) },
            },
        }}
}

/// Keep the first failing field. In particular, a missing head name wins
/// over a malformed draft flag on both the initial and continuation reads.
pub(crate) fn check_details<'a>(p: PrDetails<'a>, expected: &str, state: &str)
    -> (out: Result<CheckedDetails<'a>, &'static str>)
    ensures out == detail_result(p, expected@, state),
{
    let Some(url) = p.url else { return Err("invalid remote field /url"); };
    if !same_text(url, expected) { return Err("PR URL mismatch (only github.com is supported)"); }
    let merge_commit = match recorded_merge(state, p.merge_null, p.merge_oid) {
        Err(e) => return Err(e),
        Ok(oid) => oid,
    };
    let auto_merge_enabled = match auto_merge_request(p.queue_null, p.enabled_at) {
        Err(e) => return Err(e),
        Ok(enabled) => enabled,
    };
    let Some(branch) = p.branch else { return Err("invalid remote field /headRefName"); };
    let Some(draft) = p.draft else { return Err("invalid draft state"); };
    Ok(CheckedDetails { url, merge_commit, auto_merge_enabled, branch, draft })
}

/// Resolve one repository response. The selected node, including its optional
/// ID, is the only source of PR fields. Keep each earlier rejection intact.
pub(crate) fn decode_snapshot<'a,T:'a,R,P,U,F,N,D,H,A>(
    raw:&'a T, repo:&str, base:&str, number:u64,
    repository:R, node:P, unsigned:U, text:F, null:N, draft:D, trim:H, url:A,
) -> (out:Result<PrSnapshot<T>,String>)
    where R:FnOnce(&'a T,&str) -> Result<(),String>,
          P:FnOnce(&'a T,&'static str) -> &'a T,
          U:FnOnce(&'a T,&'static str) -> Option<u64>,
          F:Fn(&'a T,&'static str) -> Option<&'a str> + Copy,
          N:Fn(&'a T,&'static str) -> Option<bool>,
          D:FnOnce(&'a T,&'static str) -> Option<bool>,
          H:FnOnce(&'a str) -> &'a str,
          A:FnOnce(&str,u64) -> String,
    requires
        repository.requires((raw,repo)),
        forall|r:Result<(),String>| #[trigger] repository.ensures((raw,repo),r) && r.is_ok()
            ==> node.requires((raw,"/data/repository/pullRequest")),
        forall|pr:&'a T| #[trigger] node.ensures((raw,"/data/repository/pullRequest"),pr)
            ==> unsigned.requires((pr,"number")) && forall|k:&'static str| text.requires((pr,k)),
        forall|pr:&'a T,n:Option<u64>,src:Result<&'a str,&'static str>,fields:RevisionFields<'a>|
            #[trigger] node.ensures((raw,"/data/repository/pullRequest"),pr)
            && #[trigger] unsigned.ensures((pr,"number"),n)
            && #[trigger] source_read(pr,n,number,base,text,src) && src.is_ok()
            && #[trigger] revision_read(pr,text,fields) && revision_result(fields).is_ok()
            ==> null.requires((pr,"mergeCommit")) && null.requires((pr,"autoMergeRequest"))
                && draft.requires((pr,"isDraft")) && url.requires((repo,number))
                && (forall|s:&'a str| #[trigger] text.ensures((pr,"/autoMergeRequest/enabledAt"),Some(s))
                    ==> trim.requires((s,))),
    ensures exists|checked:Result<(),String>| #[trigger] repository.ensures((raw,repo),checked)
        && match checked {
            Err(e) => out == Err(e),
            Ok(()) => exists|pr:&'a T,n:Option<u64>,source:Result<&'a str,&'static str>|
                #[trigger] node.ensures((raw,"/data/repository/pullRequest"),pr)
                && #[trigger] unsigned.ensures((pr,"number"),n)
                && #[trigger] source_read(pr,n,number,base,text,source)
                && match source {
                    Err(e) => out matches Err(msg) && msg@ == e@,
                    Ok(owner) => exists|fields:RevisionFields<'a>| #[trigger] revision_read(pr,text,fields)
                        && match revision_result(fields) {
                            Err(e) => out matches Err(msg) && msg@ == e@,
                            Ok(rev) => exists|p:PrDetails<'a>,expected:String|
                                #[trigger] detail_read(pr,text,null,draft,trim,p)
                                && #[trigger] url.ensures((repo,number),expected)
                                && match detail_result(p,expected@,rev.state) {
                                    Err(e) => out matches Err(msg) && msg@ == e@,
                                    Ok(details) => exists|id:Option<&'a str>|
                                        #[trigger] text.ensures((pr,"/id"),id) &&
                                        (out matches Ok(s) && initialized_snapshot(number,id,owner,rev,details,s)),
                                },
                        },
                },
        },
{
    let checked = repository(raw,repo);
    assert(repository.ensures((raw,repo),checked));
    if let Err(e) = checked { return Err(e); }
    let pr = node(raw,"/data/repository/pullRequest");
    assert(node.ensures((raw,"/data/repository/pullRequest"),pr));
    let observed = unsigned(pr,"number");
    assert(unsigned.ensures((pr,"number"),observed));
    let source = match read_pr_source(pr,observed,number,base,text) {
        Err(e) => return Err(e.to_string()), Ok(s) => s,
    };
    let revision = match check_revision(revision_fields(pr,text)) {
        Err(e) => return Err(e.to_string()), Ok(r) => r,
    };
    let fields = detail_fields(pr,text,null,draft,trim);
    let expected = url(repo,number);
    assert(url.ensures((repo,number),expected));
    let details = match check_details(fields,expected.as_str(),revision.state) {
        Err(e) => return Err(e.to_string()), Ok(d) => d,
    };
    let id = text(pr,"/id");
    assert(text.ensures((pr,"/id"),id));
    Ok(new_snapshot(number,id,source,revision,details))
}

pub fn continuation(same_state: bool, same_head: bool, same_branch: bool, same_repo: bool,
    same_draft: bool, same_mergeability: bool, same_queue: bool) -> (result: Result<(), &'static str>)
    ensures
        result.is_ok() == (same_state && same_head && same_branch && same_repo && same_draft
            && same_mergeability && same_queue),
        (!same_state || !same_head || !same_branch || !same_repo)
            ==> result == Err("check continuation PR branch mismatch"),
        same_state && same_head && same_branch && same_repo && (!same_draft || !same_mergeability || !same_queue)
            ==> result == Err("check continuation PR merge eligibility changed"),
{
    if !same_state || !same_head || !same_branch || !same_repo {
        Err("check continuation PR branch mismatch")
    } else if !same_draft || !same_mergeability || !same_queue {
        Err("check continuation PR merge eligibility changed")
    } else { Ok(()) }
}

pub fn config_limits(api: u64, watch: u64, interval: Option<u64>, bytes: usize) -> (ok: bool)
    ensures ok == (1 <= api <= 3600 && 1 <= watch <= 86400
        && (interval.is_none() || 60 <= interval.unwrap() <= 3600)
        && 4096 <= bytes <= 16777216),
{
    let frequency_ok = match interval { None => true, Some(n) => valid_watch_interval(n) };
    api > 0 && api <= 3600 && watch > 0 && watch <= 86400
        && frequency_ok && bytes >= 4096 && bytes <= 16777216
}

pub fn valid_config(base: bool, gh: bool, app: bool, total: usize, unique: usize,
    valid_names: bool, limits: bool) -> (ok: bool)
    ensures ok == (base && gh && app && total > 0 && total == unique && valid_names && limits),
{ base && gh && app && total != 0 && unique == total && valid_names && limits }

pub enum Contribution { ExcludeOwner, RejectChanged, Inspect }

/// Preserve the identity error even if the remaining settings are also bad.
pub(crate) fn validate_host<F: FnOnce() -> bool>(schema: &str, repository: bool, fields: F)
    -> (result: Result<(), &'static str>)
    requires schema@ == "chrono-pr-config/v3"@ && repository ==> fields.requires(()),
    ensures if schema@ != "chrono-pr-config/v3"@ || !repository {
        result == Err("invalid config schema or owner/repository")
    } else {
        match result {
            Ok(()) => fields.ensures((), true),
            Err(message) => fields.ensures((), false)
                && message@ == "invalid PR config: branch, tool, checks or resource bounds"@,
        }
    },
{
    if !same_text(schema, "chrono-pr-config/v3") || !repository {
        return Err("invalid config schema or owner/repository");
    }
    if !fields() {
        return Err("invalid PR config: branch, tool, checks or resource bounds");
    }
    Ok(())
}

/// Read one byte past the allowed prefix. A complete document followed
/// by more data is too large even when the prefix would parse.
pub(crate) fn bounded_file<E, F: FnOnce(u64) -> Result<Vec<u8>, E>>(
    limit: usize, read: F, overflow: E,
) -> (result: Result<Vec<u8>, E>)
    requires limit < u64::MAX ==> read.requires(((limit + 1) as u64,)),
    ensures if limit >= u64::MAX { result == Err::<Vec<u8>, E>(overflow) }
        else { exists|seen: Result<Vec<u8>, E>|
            #[trigger] read.ensures(((limit + 1) as u64,), seen)
            && result == match seen {
                Err(e) => Err(e),
                Ok(bytes) => if bytes.len() > limit { Err(overflow) } else { Ok(bytes) },
            }
        },
        result matches Ok(bytes) ==> bytes.len() <= limit,
{
    if limit as u64 == u64::MAX { return Err(overflow); }
    let seen = read(limit as u64 + 1);
    assert(read.ensures(((limit + 1) as u64,), seen));
    match seen {
        Ok(bytes) if bytes.len() > limit => Err(overflow),
        other => other,
    }
}

pub(crate) fn host_path<E>(canonical: Result<bool,E>, redirected: E) -> (out: Result<(),E>)
    ensures out == match canonical {
        Err(e) => Err(e), Ok(false) => Err(redirected), Ok(true) => Ok(()),
    },
{
    match canonical {
        Err(e) => Err(e),
        Ok(false) => Err(redirected),
        Ok(true) => Ok(()),
    }
}


/// The adapter splits the URL and compares the host without regard to ASCII case.
/// A missing scheme denotes the scp-style authority:path form.
pub(crate) fn git_origin<'a>(scheme: Option<&str>, github: bool, repository: &'a str, valid: bool)
    -> (out: Option<&'a str>)
    ensures out == if github && valid && match scheme {
        None => true,
        Some(s) => s@ == "https"@ || s@ == "http"@ || s@ == "ssh"@ || s@ == "git"@,
    } { Some(repository) } else { None },
{
    let supported = match scheme {
        None => true,
        Some(s) => same_text(s, "https") || same_text(s, "http")
            || same_text(s, "ssh") || same_text(s, "git"),
    };
    if supported && github && valid { Some(repository) } else { None }
}

/// A path outside Actions must not make a local event authoritative.
pub(crate) fn actions_event<T>(actions: Option<&str>, path: Option<T>) -> (out: Option<T>)
    ensures out == if actions.is_some() && actions.unwrap()@ == "true"@ { path } else { None },
{
    match actions {
        Some(flag) if same_text(flag, "true") => path,
        _ => None,
    }
}

pub(crate) fn event_target<'a>(same_repo: bool, target: Option<&'a str>, valid: bool)
    -> (out: Option<&'a str>)
    ensures out == if same_repo && valid { target } else { None },
{
    if same_repo && valid { target } else { None }
}

/// Only an absent or inapplicable event permits a second query. A failed
/// event read cannot be repaired by substituting a remote observation.
pub(crate) fn default_branch<T,E,F: FnOnce() -> Result<T,E>>(
    event: Result<Option<T>,E>, remote: F,
) -> (out: Result<T,E>)
    requires event == Ok::<Option<T>,E>(None) ==> remote.requires(()),
    ensures match event {
        Err(e) => out == Err::<T,E>(e),
        Ok(Some(target)) => out == Ok::<T,E>(target),
        Ok(None) => remote.ensures((), out),
    },
{
    match event {
        Err(e) => Err(e),
        Ok(Some(target)) => Ok(target),
        Ok(None) => remote(),
    }
}

pub(crate) fn symref(first: Option<&str>, valid: bool, more: bool)
    -> (out: Result<&str, &'static str>)
    ensures out == match first {
        Some(target) if valid => if more { Err("origin advertises more than one default branch") }
            else { Ok(target) },
        _ => Err("origin does not advertise a valid default branch"),
    },
{
    match first {
        Some(target) if valid => {
            if more { Err("origin advertises more than one default branch") }
            else { Ok(target) }
        },
        _ => Err("origin does not advertise a valid default branch"),
    }
}

mod git_requests {
pub const PR_CONFIG_LIMIT: usize = 1048576;
pub enum GitQuery<'a> { Origin, Head, Remote(&'a str) }
}
pub(crate) use self::git_requests::{GitQuery, PR_CONFIG_LIMIT};

/// The registered worktree remote applies only to post-merge synchronization.
pub(crate) fn git_arguments<'a>(query: GitQuery<'a>, timeout: u64) -> (plan: (Vec<&'a str>, u64, usize))
    ensures plan.1 == timeout, plan.2 == 1048576, plan.0@ == match query {
        GitQuery::Origin => seq!["config", "--get", "remote.origin.url"],
        GitQuery::Head => seq!["ls-remote", "--symref", "origin", "HEAD"],
        GitQuery::Remote(name) => seq!["remote", "get-url", "--all", name],
    },
{
    let mut args = Vec::new();
    match query {
        GitQuery::Origin => {
            args.push("config");
            args.push("--get");
            args.push("remote.origin.url");
        },
        GitQuery::Head => {
            args.push("ls-remote");
            args.push("--symref");
            args.push("origin");
            args.push("HEAD");
        },
        GitQuery::Remote(name) => {
            args.push("remote");
            args.push("get-url");
            args.push("--all");
            args.push(name);
        },
    }
    (args, timeout, PR_CONFIG_LIMIT)
}

/// Local Git and worktree commands never inherit the GitHub client's environment.
pub(crate) fn local_settings() -> (out: ([&'static str; 9], &'static str, &'static str))
    ensures out.0@ == seq!["PATH", "HOME", "SSH_AUTH_SOCK", "XDG_CONFIG_HOME",
            "SSL_CERT_FILE", "SSL_CERT_DIR", "HTTPS_PROXY", "HTTP_PROXY", "NO_PROXY"],
        out.1 == "GIT_TERMINAL_PROMPT", out.2 == "0",
{
    (["PATH", "HOME", "SSH_AUTH_SOCK", "XDG_CONFIG_HOME",
        "SSL_CERT_FILE", "SSL_CERT_DIR", "HTTPS_PROXY", "HTTP_PROXY", "NO_PROXY"],
        "GIT_TERMINAL_PROMPT", "0")
}

pub(crate) fn git_output<T,E,U: FnOnce() -> E,D: FnOnce() -> Result<T,E>>(
    failure: Option<E>, exit: Option<u32>, signal: Option<i32>, unsuccessful: U, decode: D,
) -> (out: Result<T,E>)
    requires failure.is_none() && exit == Some(0) && signal.is_none() ==> decode.requires(()), unsuccessful.requires(()),
    ensures match failure {
        Some(e) => out == Err::<T,E>(e),
        None => if exit == Some(0) && signal.is_none() { decode.ensures((), out) }
            else { out matches Err(e) && unsuccessful.ensures((),e) },
    },
{
    if let Some(e) = failure { return Err(e); }
    if !helper_success(exit, false, signal.is_some()) { return Err(unsuccessful()); }
    decode()
}

pub(crate) fn policy_timeout(repo: bool, base: bool, seconds: Option<u64>)
    -> (out: Result<u64, &'static str>)
    ensures out == if repo || base {
        Err("pr-policy.json must leave repository and base to the origin binding")
    } else { match seconds {
        Some(n) if 1 <= n <= 3600 => Ok(n),
        _ => Err("invalid pr-policy.json API timeout"),
    } },
{
    if repo || base {
        return Err("pr-policy.json must leave repository and base to the origin binding");
    }
    match seconds {
        Some(n) if n != 0 && n <= 3600 => Ok(n),
        _ => Err("invalid pr-policy.json API timeout"),
    }
}

pub(crate) fn policy_scope<F: FnOnce() -> bool>(valid: bool, insert: F) -> (ok: bool)
    requires valid ==> insert.requires(()),
    ensures if valid { insert.ensures((), ok) } else { !ok },
{
    valid && insert()
}

/// Every repository's check names must be valid. Only new names for this
/// repository are appended to the common set.
pub(crate) fn policy_check<F: FnOnce() -> bool>(
    name: &str, blank: bool, control: bool, selected: bool, present: F,
) -> (add: Option<bool>)
    requires !blank && !control && selected ==> present.requires(()),
    ensures if blank || control { add.is_none() }
        else if !selected { add == Some(false) }
        else { add matches Some(append) && present.ensures((), !append) },
{
    if protected_name(name, blank, control).is_err() { return None; }
    Some(selected && !present())
}

/// Validate the exact serialized size (including the newline) before writing.
/// An occupied path is read back and validated by the ordinary config reader.
pub(crate) fn install_policy<E, V: FnOnce() -> Result<(),E>, P: FnOnce() -> Result<(),(bool,E)>>(
    bytes: usize, limit: usize, oversized: E, validate: V, publish: P,
) -> (out: Result<(),E>)
    requires bytes <= limit ==> validate.requires(()), publish.requires(()),
    ensures if bytes > limit { out == Err::<(),E>(oversized) }
        else { exists|checked: Result<(),E>| #[trigger] validate.ensures((), checked)
            && match checked {
                Err(e) => out == Err::<(),E>(e),
                Ok(()) => exists|written: Result<(),(bool,E)>| #[trigger] publish.ensures((), written)
                    && out == match written {
                        Err((false,e)) => Err(e),
                        _ => Ok(()),
                    },
            }
        },
{
    if bytes > limit { return Err(oversized); }
    let checked = validate();
    assert(validate.ensures((), checked));
    if let Err(e) = checked { return Err(e); }
    let written = publish();
    assert(publish.ensures((), written));
    match written {
        Err((false, e)) => Err(e),
        _ => Ok(()),
    }
}


pub(crate) enum ConfigSource { Reject, Initialize, Read }

pub(crate) fn config_source<M: FnOnce() -> bool>(
    normal: bool, action: &ClientAction, explicit: bool, missing: M,
) -> (src: ConfigSource)
    requires normal && *action == ClientAction::Open && !explicit ==> missing.requires(()),
    ensures if !normal { src == ConfigSource::Reject }
        else if *action == ClientAction::Open && !explicit {
            (src == ConfigSource::Initialize && missing.ensures((), true))
                || (src == ConfigSource::Read && missing.ensures((), false))
        } else { src == ConfigSource::Read },
{
    if !normal { ConfigSource::Reject }
    else if matches!(action, ClientAction::Open) && !explicit && missing() { ConfigSource::Initialize }
    else { ConfigSource::Read }
}

pub(crate) struct ClientSettings {
    pub(crate) host: bool,
    pub(crate) overrides: bool,
    pub(crate) bind_base: bool,
    pub(crate) waiting: bool,
}

pub(crate) fn client_settings(action: &ClientAction, requested_matches: Option<bool>)
    -> (opts: ClientSettings)
    ensures opts.host == (requested_matches != Some(false)),
        opts.overrides == (*action == ClientAction::Open || *action == ClientAction::Snapshot(false)
            || *action == ClientAction::MergeWatch),
        opts.bind_base == (*action == ClientAction::Open || *action == ClientAction::Snapshot(true) || *action == ClientAction::Snapshot(false)),
        opts.waiting == (*action == ClientAction::MergeWatch || *action == ClientAction::RunWatch
            || *action == ClientAction::Snapshot(false)),
{
    ClientSettings {
        host: !matches!(requested_matches, Some(false)),
        overrides: matches!(action, ClientAction::Open | ClientAction::Snapshot(false) | ClientAction::MergeWatch),
        bind_base: matches!(action, ClientAction::Open | ClientAction::Snapshot(_)),
        waiting: matches!(action, ClientAction::MergeWatch | ClientAction::RunWatch | ClientAction::Snapshot(false)),
    }
}

/// The native adapter parses unsigned integers. The effective limits still
/// go through config_limits after applying any authorized overrides.
pub(crate) fn request_limits<E>(watch: u64, api: u64,
    requested_watch: Result<Option<u64>, E>, requested_api: Result<Option<u64>, E>)
    -> (selected: Result<(u64,u64), &'static str>)
    ensures selected == match (requested_watch, requested_api) {
        (Err(_), _) => Err("invalid watch timeout"),
        (Ok(_), Err(_)) => Err("invalid API timeout"),
        (Ok(w), Ok(a)) => Ok((match w { Some(n) => n, None => watch },
            match a { Some(n) => n, None => api })),
    },
{
    let w = match requested_watch {
        Err(_) => return Err("invalid watch timeout"),
        Ok(Some(n)) => n, Ok(None) => watch,
    };
    let a = match requested_api {
        Err(_) => return Err("invalid API timeout"),
        Ok(Some(n)) => n, Ok(None) => api,
    };
    Ok((w, a))
}

pub(crate) fn client_budget(waiting: bool, watch: u64, api: u64) -> (seconds: u64)
    ensures seconds == if waiting { watch }
        else if api * 4 > u64::MAX { u64::MAX } else { (api * 4) as u64 },
{
    if waiting { watch }
    else if api > u64::MAX / 4 { u64::MAX }
    else { api * 4 }
}

mod command_settings {
pub enum Credentials<T> { Inherit, Local, Refresh(T, &'static str) }
}
pub(crate) use self::command_settings::Credentials;

/// A configured application always suppresses the inherited application
/// token. The destination of a successful refresh depends on the command.
pub(crate) fn credentials<T>(helper: Option<T>, creating: bool, repository_token: bool)
    -> (plan: Credentials<T>)
    ensures plan == match helper {
        None => Credentials::Inherit,
        Some(h) => if creating { Credentials::Refresh(h, "GH_TOKEN") }
            else if repository_token { Credentials::Refresh(h, "GITHUB_TOKEN") }
            else { Credentials::Local },
    },
{
    match helper {
        None => Credentials::Inherit,
        Some(h) if refresh_app_token(creating, repository_token) =>
            Credentials::Refresh(h, if creating { "GH_TOKEN" } else { "GITHUB_TOKEN" }),
        Some(_) => Credentials::Local,
    }
}

/// Neither a failed launch nor a partial or signalled helper response
/// authorizes using its output.
pub(crate) fn helper_success(exit: Option<u32>, failure: bool, signal: bool) -> (ok: bool)
    ensures ok == (exit == Some(0) && !failure && !signal),
{
    matches!(exit, Some(0)) && !failure && !signal
}

/// The adapter decodes UTF-8 and strips trailing CR and LF. Whitespace
/// or any other non-graphic byte in the remaining value rejects it.
pub(crate) fn graphic_token(bytes: &[u8]) -> (valid: bool)
    ensures valid == (bytes.len() > 0 && forall|i:int| #![trigger bytes@[i]] 0 <= i < bytes.len() ==> 33 <= bytes@[i] <= 126),
{
    if bytes.is_empty() { return false; }
    let mut i = 0;
    while i < bytes.len()
        invariant 0 <= i <= bytes.len(),
            forall|j:int| #![trigger bytes@[j]] 0 <= j < i ==> 33 <= bytes@[j] <= 126,
        decreases bytes.len() - i,
    {
        if bytes[i] < 33 || bytes[i] > 126 {
            assert(!(33 <= bytes@[i as int] <= 126));
            return false;
        }
        i += 1;
    }
    true
}

/// Validate the branch selected for this command.
pub(crate) fn checked_target<'a, F: FnOnce(&'a str) -> bool>(
    configured: &'a str, requested: Option<&'a str>, valid: F,
) -> (out: Result<&'a str, &'static str>)
    requires forall|name: &'a str| valid.requires((name,)),
    ensures ({
        let target = match requested { Some(name) => name, None => configured };
        match out {
            Ok(name) => name@ == target@ && valid.ensures((name,), true),
            Err(error) => error@ == "invalid expected base branch"@
                && exists|name:&str| #[trigger] valid.ensures((name,), false) && name@ == target@,
        }
    }),
{
    let target = status_base(configured, requested);
    if valid(target) { Ok(target) } else { Err("invalid expected base branch") }
}

/// A message file may have one LF or CRLF separator after the title.
/// A separate body file starts at byte zero, including any leading newline.
pub(crate) fn body_start(message: bool, rest: &[u8], blank: bool, control: bool)
    -> (out: Result<usize, &'static str>)
    ensures out == if blank || control { Err("invalid PR title") }
        else if !message { Ok(0usize) }
        else if rest.len() >= 2 && rest@[0] == 13 && rest@[1] == 10 { Ok(2usize) }
        else if rest.len() >= 1 && rest@[0] == 10 { Ok(1usize) }
        else { Ok(0usize) },
        out matches Ok(n) ==> n <= rest.len(),
{
    if blank || control { return Err("invalid PR title"); }
    if !message { return Ok(0); }
    if rest.len() >= 2 && rest[0] == 13 && rest[1] == 10 { return Ok(2); }
    if !rest.is_empty() && rest[0] == 10 { return Ok(1); }
    Ok(0)
}

pub fn contribution(owner: bool, id: Option<u64>, requested: u64, same_author: bool)
    -> (decision: Contribution)
    ensures
        (decision == Contribution::ExcludeOwner) == owner,
        (decision == Contribution::Inspect) == (!owner && id == Some(requested) && same_author),
        (decision == Contribution::RejectChanged) == (!owner && (id != Some(requested) || !same_author)),
{
    if owner { Contribution::ExcludeOwner }
    else if id != Some(requested) || !same_author { Contribution::RejectChanged }
    else { Contribution::Inspect }
}

pub fn message_options(file: bool, title: bool, body: bool) -> (result: Result<(), &'static str>)
    ensures
        result.is_ok() == (if file { !title && !body } else { title && body }),
        !file && !title ==> result == Err("missing --title"),
        !file && title && !body ==> result == Err("missing --body-file"),
        file && (title || body) ==> result == Err("--message-file conflicts with --title and --body-file"),
{
    if file && (title || body) { Err("--message-file conflicts with --title and --body-file") }
    else if !file && !title { Err("missing --title") }
    else if !file && !body { Err("missing --body-file") }
    else { Ok(()) }
}

pub fn head_options(resolve: bool, supplied: bool) -> (read_sha: Result<bool, &'static str>)
    ensures
        read_sha.is_ok() == !(resolve && supplied),
        read_sha == (if !resolve { Ok(true) }
            else if supplied { Err("choose either --resolve-head or --head-sha") } else { Ok(false) }),
{
    if resolve && supplied { return Err("choose either --resolve-head or --head-sha"); }
    Ok(!resolve)
}

pub fn watch_run_options(receipt: bool, terminal: bool, interval: bool) -> (ok: bool)
    ensures ok == (!receipt && !terminal && !interval),
{ !(receipt || terminal || interval) }

pub enum NameKind { Login, Organization, Project, RepositoryPart }

pub open spec fn name_byte(kind: NameKind, i: int, b: u8) -> bool {
    48 <= b <= 57 || 65 <= b <= 90 || 97 <= b <= 122 ||
    ((i > 0 || kind == NameKind::Project) && (b == 45
        || (kind == NameKind::Login && (b == 91 || b == 93))
        || ((kind == NameKind::Project || kind == NameKind::RepositoryPart) && (b == 95 || b == 46))))
}

pub fn github_name(bytes: &[u8], kind: NameKind) -> (ok: bool)
    ensures ok == (bytes.len() > 0 && forall|i:int| 0 <= i < bytes.len() ==>
        name_byte(kind, i, #[trigger] bytes@[i])),
{
    if bytes.is_empty() { return false; }
    let mut i = 0;
    while i < bytes.len()
        invariant i <= bytes.len(),
            forall|j:int| 0 <= j < i ==> name_byte(kind, j, #[trigger] bytes@[j]),
        decreases bytes.len() - i,
    {
        let b = bytes[i];
        let letter_or_digit = (b >= 48 && b <= 57) || (b >= 65 && b <= 90) || (b >= 97 && b <= 122);
        let extra = match kind {
            NameKind::Login => b == 91 || b == 93,
            NameKind::Organization => false,
            NameKind::Project | NameKind::RepositoryPart => b == 95 || b == 46,
        };
        if !letter_or_digit && ((i == 0 && !matches!(kind, NameKind::Project)) || (b != 45 && !extra)) {
            assert(!name_byte(kind, i as int, bytes@[i as int]));
            return false;
        }
        i += 1;
    }
    true
}

pub(crate) fn repository_path(owner_valid: bool, name: &str, name_valid: bool) -> (ok: bool)
    ensures ok == (owner_valid && (name@ == ".github"@ || name_valid)),
{
    owner_valid && (name_valid || same_text(name, ".github"))
}

pub(crate) fn head_syntax(owner: Option<bool>, valid_ref: bool) -> (result: Result<(), &'static str>)
    ensures result == if owner == Some(false) { Err("invalid head owner") }
        else if !valid_ref { Err("invalid head branch") } else { Ok(()) },
{
    if let Some(false) = owner { Err("invalid head owner") }
    else if !valid_ref { Err("invalid head branch") }
    else { Ok(()) }
}

pub const LOCK_SUFFIX: [u8; 5] = [b'.', b'l', b'o', b'c', b'k'];

// UTF-8 leaves every ASCII separator and punctuation byte unambiguous.
// Rust reports Unicode whitespace and control characters from the same input.
pub open spec fn branch_byte(s: Seq<u8>, i: int) -> bool
    recommends 0 <= i < s.len(),
{
    let b = s[i];
    let first = i == 0 || s[i-1] == b'/';
    let last = i+1 == s.len() || s[i+1] == b'/';
    !(i == 0 && b == b'-')
        && !(b == b'/' && (first || i+1 == s.len()))
        && !(b == b'.' && (first || last || s[i+1] == b'.'))
        && !(b == b'@' && (s.len() == 1 || (i+1 < s.len() && s[i+1] == b'{')))
        && !(last && i >= 4 && prefix_at(s, i-4, LOCK_SUFFIX@))
        && b != b'~' && b != b'^' && b != b':' && b != b'?' && b != b'*'
        && b != b'[' && b != b'\\'
}

pub fn valid_branch(bytes: &[u8], whitespace_or_control: bool) -> (ok: bool)
    ensures ok == (!whitespace_or_control && bytes.len() > 0
        && forall|i: int| 0 <= i < bytes.len() ==> #[trigger] branch_byte(bytes@, i)),
{
    if whitespace_or_control || bytes.is_empty() { return false; }
    let mut i = 0;
    while i < bytes.len()
        invariant i <= bytes.len(),
            forall|j: int| 0 <= j < i ==> #[trigger] branch_byte(bytes@, j),
        decreases bytes.len() - i,
    {
        let b = bytes[i];
        let first = i == 0 || bytes[i-1] == b'/';
        let end = i+1 == bytes.len();
        let last = end || bytes[i+1] == b'/';
        if (i == 0 && b == b'-')
            || (b == b'/' && (first || end))
            || (b == b'.' && (first || last || bytes[i+1] == b'.'))
            || (b == b'@' && (bytes.len() == 1 || (!end && bytes[i+1] == b'{')))
            || (last && i >= 4 && has_prefix_at(bytes, i-4, &LOCK_SUFFIX))
            || b == b'~' || b == b'^' || b == b':' || b == b'?' || b == b'*'
            || b == b'[' || b == b'\\'
        {
            assert(!branch_byte(bytes@, i as int));
            return false;
        }
        i += 1;
    }
    true
}

pub fn queue_pending(protected: bool, requested: bool, enabled: bool, empty: bool, open: bool,
    conflict: bool, decision: AutoMerge) -> (queue: bool)
    ensures queue == (protected && !requested && !enabled && !empty && open && !conflict
        && decision == AutoMerge::Queue),
{
    protected && open && !(requested || enabled || empty || conflict)
        && matches!(decision, AutoMerge::Queue)
}

/// Plain open must keep the pending snapshot on deferral or incomplete coverage.
/// Only the state returned by a successful coverage read may submit this target.
pub(crate) fn queue_on_open<S, T, E, R, Q>(
    client: S, target: T, deferred: bool, read: R, queue: Q,
) -> (out: (S, Result<bool, E>))
    where R: FnOnce(S) -> (S, Result<bool, E>),
          Q: FnOnce(S, T) -> (S, Result<(), E>),
    requires !deferred ==> read.requires((client,)),
        forall|s: S| !deferred && read.ensures((client,), (s, Ok::<bool, E>(true)))
            ==> #[trigger] queue.requires((s, target)),
    ensures if deferred { out == (client, Ok::<bool, E>(false)) }
    else {
        exists|seen: (S, Result<bool, E>)| #[trigger] read.ensures((client,), seen) &&
            match seen.1 {
                Err(e) => out == (seen.0, Err::<bool, E>(e)),
                Ok(false) => out == (seen.0, Ok::<bool, E>(false)),
                Ok(true) => exists|sent: (S, Result<(), E>)|
                    #[trigger] queue.ensures((seen.0, target), sent) &&
                    out.0 == sent.0 && out.1 == match sent.1 {
                        Ok(()) => Ok::<bool, E>(true),
                        Err(e) => Err::<bool, E>(e),
                    },
            }
    },
{
    if deferred { return (client, Ok(false)); }
    let ghost before = client;
    let (client, covered) = read(client);
    assert(read.ensures((before,), (client, covered)));
    match covered {
        Err(e) => return (client, Err(e)),
        Ok(false) => return (client, Ok(false)),
        Ok(true) => {}
    }
    let ghost checked = client;
    let (client, result) = queue(client, target);
    assert(queue.ensures((checked, target), (client, result)));
    match result {
        Ok(()) => (client, Ok(true)),
        Err(e) => (client, Err(e)),
    }
}

/// A protected read already has live requirements. Both reasons to wait can hold at once.
pub(crate) fn queue_on_watch<S, T, E, Q: FnOnce(S, T) -> (S, Result<(), E>)>(
    client: S, target: T, protected: bool, requested: bool, enabled: bool,
    empty_latest: bool, deferred: bool, state: &str, mergeable: &str,
    decision: AutoMerge, queue: Q,
) -> (out: (S, Result<(), E>))
    requires protected && !requested && !enabled && !empty_latest && !deferred
        && state@ == "OPEN"@ && mergeable@ != "CONFLICTING"@ && decision == AutoMerge::Queue
            ==> queue.requires((client, target)),
    ensures if protected && !requested && !enabled && !empty_latest && !deferred
        && state@ == "OPEN"@ && mergeable@ != "CONFLICTING"@ && decision == AutoMerge::Queue {
        queue.ensures((client, target), out)
    } else { out == (client, Ok::<(), E>(())) },
{
    if queue_pending(protected, requested, enabled, empty_latest || deferred,
        pull_request_open(state), same_text(mergeable, "CONFLICTING"), decision) {
        queue(client, target)
    } else {
        (client, Ok(()))
    }
}

pub enum ReceiptDetail { Green, LegacyDeadline, Stale, Closed, Conflict, Failure, Timeout }

pub fn receipt_detail(outcome: &str, expected: &str, head: &str, complete: bool,
    states: &[&str], deadline: bool, legacy: bool) -> (result: Result<ReceiptDetail, &'static str>)
    ensures
        (result == Ok(ReceiptDetail::Green)) == (outcome@ == "passed"@
            && expected@ == head@ && complete && states.len() > 0
            && forall|i: int| 0 <= i < states.len() ==> (#[trigger] states@[i])@ == "SUCCESS"@),
        head@ != expected@ ==> result == (if deadline && legacy { Ok(ReceiptDetail::LegacyDeadline) }
            else if outcome@ == "stale"@ { Ok(ReceiptDetail::Stale) } else { Err("head mismatch") }),
        head@ == expected@ && outcome@ != "passed"@ ==> result == (
            if outcome@ == "closed"@ { Ok(ReceiptDetail::Closed) }
            else if outcome@ == "conflict"@ { Ok(ReceiptDetail::Conflict) }
            else if complete && outcome@ == "failed"@ { Ok(ReceiptDetail::Failure) }
            else if complete && outcome@ == "timeout"@ { Ok(ReceiptDetail::Timeout) }
            else { Err("incomplete terminal evidence") }),
        head@ == expected@ && outcome@ == "passed"@ && result != Ok(ReceiptDetail::Green)
            ==> result == Err("incomplete terminal evidence"),
{
    if watch_green(outcome, expected, head, complete, states) { return Ok(ReceiptDetail::Green); }
    if !same_text(head, expected) {
        if deadline && legacy { return Ok(ReceiptDetail::LegacyDeadline); }
        if same_text(outcome, "stale") { return Ok(ReceiptDetail::Stale); }
        return Err("head mismatch");
    }
    if same_text(outcome, "passed") { return Err("incomplete terminal evidence"); }
    if same_text(outcome, "closed") { Ok(ReceiptDetail::Closed) }
    else if same_text(outcome, "conflict") { Ok(ReceiptDetail::Conflict) }
    else if complete && same_text(outcome, "failed") { Ok(ReceiptDetail::Failure) }
    else if complete && same_text(outcome, "timeout") { Ok(ReceiptDetail::Timeout) }
    else { Err("incomplete terminal evidence") }
}

/// Check the branch before either array. Both arrays are required even when
/// a host publishes all its names through just one of them.
pub(crate) fn protection_arrays<'a, T>(
    expected: &str, branch: Option<&str>, protected: bool,
    contexts: Option<&'a Vec<T>>, checks: Option<&'a Vec<T>>,
) -> (reply: Result<(&'a Vec<T>, &'a Vec<T>), &'static str>)
    ensures reply == if branch.is_none() || branch.unwrap()@ != expected@ || !protected {
        Err("branch protection not established")
    } else if contexts.is_none() { Err("missing protection contexts") }
    else if checks.is_none() { Err("missing protected checks") }
    else if contexts.unwrap().len() == 0 && checks.unwrap().len() == 0 {
        Err("empty protected check set")
    } else { Ok((contexts.unwrap(), checks.unwrap())) },
{
    if !protected || !match branch { Some(name) => same_text(name, expected), None => false } {
        return Err("branch protection not established");
    }
    let Some(contexts) = contexts else { return Err("missing protection contexts"); };
    let Some(checks) = checks else { return Err("missing protected checks"); };
    if contexts.is_empty() && checks.is_empty() { return Err("empty protected check set"); }
    Ok((contexts, checks))
}

/// Rust supplies Unicode whitespace and control character observations.
pub(crate) fn protected_name(name: &str, blank: bool, control: bool)
    -> (valid: Result<&str, &'static str>)
    ensures valid == if blank || control { Err("invalid protected check name") } else { Ok(name) },
{
    if blank || control { Err("invalid protected check name") } else { Ok(name) }
}

pub open spec fn includes(names: Seq<String>, name: Seq<char>) -> bool {
    exists|j: int| 0 <= j < names.len() && (#[trigger] names[j])@ == name
}

fn contains_name(names: &[String], name: &String) -> (found: bool)
    ensures found == includes(names@, name@),
{
    let mut j = 0;
    while j < names.len()
        invariant j <= names.len(),
            forall|k: int| 0 <= k < j ==> (#[trigger] names@[k])@ != name@,
        decreases names.len() - j,
    {
        if &names[j] == name {
            assert(names@[j as int]@ == name@);
            return true;
        }
        j += 1;
    }
    false
}

/// Queuing needs coverage, not equality. A host may protect extra checks.
pub(crate) fn covers_checks(names: &[String], required: &[String]) -> (covered: bool)
    ensures covered == (forall|i: int| 0 <= i < required.len() ==>
        includes(names@, (#[trigger] required@[i])@)),
{
    let mut i = 0;
    while i < required.len()
        invariant i <= required.len(),
            forall|k: int| 0 <= k < i ==> includes(names@, (#[trigger] required@[k])@),
        decreases required.len() - i,
    {
        if !contains_name(names, &required[i]) {
            assert(!includes(names@, required@[i as int]@));
            return false;
        }
        i += 1;
    }
    true
}

pub open spec fn same_policy(names: Seq<String>, initial: &AppBindings, observed: Seq<String>,
    current: &AppBindings) -> bool
{
    &&& names.len() == observed.len()
    &&& forall|i: int| 0 <= i < names.len() ==> {
        &&& (#[trigger] names[i])@ == observed[i]@
        &&& effective_app(initial.deep_view(), names[i]@) == effective_app(current.deep_view(), observed[i]@)
    }
}

/// Both name vectors are the sorted union of contexts and checks. Look up
/// effective bindings by name, independent of check order or multiplicity.
pub(crate) fn same_requirements(
    names: &[String], initial: &AppBindings, observed: &[String], current: &AppBindings,
) -> (same: bool)
    requires hash_map_inv(initial), hash_map_inv(current),
    ensures same == same_policy(names@, initial, observed@, current),
{
    if names.len() != observed.len() { return false; }
    let mut i = 0;
    while i < names.len()
        invariant i <= names.len(), names.len() == observed.len(),
            hash_map_inv(initial), hash_map_inv(current),
            forall|k: int| 0 <= k < i ==> {
                &&& (#[trigger] names@[k])@ == observed@[k]@
                &&& effective_app(initial.deep_view(), names@[k]@) ==
                    effective_app(current.deep_view(), observed@[k]@)
            },
        decreases names.len() - i,
    {
        if names[i] != observed[i] || required_app(initial, names[i].as_str()) != required_app(current, observed[i].as_str()) {
            assert(!same_policy(names@, initial, observed@, current)) by {
                assert(names@[i as int]@ != observed@[i as int]@ ||
                    effective_app(initial.deep_view(), names@[i as int]@) !=
                    effective_app(current.deep_view(), observed@[i as int]@));
            }
            return false;
        }
        i += 1;
    }
    true
}

/// A terminal receipt must account for each required row in order.
pub(crate) fn complete_rows(names: &[&str], states: usize, required: &[String]) -> (ok: bool)
    ensures ok == (names.len() == required.len() && states == required.len()
        && forall|j: int| 0 <= j < names.len() ==> (#[trigger] names@[j])@ == required@[j]@),
{
    if names.len() != required.len() || states != required.len() { return false; }
    let mut i = 0;
    while i < names.len()
        invariant i <= names.len(), names.len() == required.len(),
            forall|j: int| 0 <= j < i ==> (#[trigger] names@[j])@ == required@[j]@,
        decreases names.len() - i,
    {
        if !same_text(names[i], required[i].as_str()) {
            assert(names@[i as int]@ != required@[i as int]@);
            return false;
        }
        i += 1;
    }
    true
}

/// Only a passing snapshot can trigger a second protection read. The reader
/// observes equality of the sorted sets and expiry after that same read.
pub(crate) fn protected_observation<S, W, R>(
    state: S, initial: Result<Requirements, String>, watch: W, reread: R,
) -> (out: (S, &'static str, Result<String, String>))
    where W: FnOnce(S, Requirements) -> (S, Result<(), String>, bool, String),
          R: FnOnce(S) -> (S, Result<(bool, bool), String>),
    requires
        forall|requirements: Requirements| watch.requires((state, requirements)),
        forall|s: S| reread.requires((s,)),
    ensures match initial {
        Err(e) => out == (state, "required-set", Err::<String, String>(e)),
        Ok(requirements) => exists|seen: (S, Result<(), String>, bool, String)|
            #[trigger] watch.ensures((state, requirements), seen) && (
                if seen.2 {
                    out.0 == seen.0 && out.1 == "snapshot" && out.2.is_ok()
                        && out.2.unwrap()@ == "timeout"@
                } else if seen.1.is_err() {
                    out == (seen.0, "snapshot", Err::<String, String>(seen.1.unwrap_err()))
                } else if seen.3@ != "passed"@ {
                    out == (seen.0, "snapshot", Ok::<String, String>(seen.3))
                } else {
                    exists|last: (S, Result<(bool, bool), String>)|
                        #[trigger] reread.ensures((seen.0,), last) &&
                        out.0 == last.0 && out.1 == "required-set" && match last.1 {
                            Err(e) => out.2 == Err::<String, String>(e),
                            Ok((same, expired)) => if same && !expired {
                                out.2 == Ok::<String, String>(seen.3)
                            } else {
                                out.2.is_err() && out.2.unwrap_err()@
                                    == "unconfirmed required check set at deadline"@
                            },
                        }
                }),
    },
{
    let requirements = match initial {
        Err(e) => return (state, "required-set", Err(e)),
        Ok(requirements) => requirements,
    };
    let ghost start = state;
    let (state, run, deadline, outcome) = watch(state, requirements);
    assert(watch.ensures((start, requirements), (state, run, deadline, outcome)));
    if deadline { return (state, "snapshot", Ok("timeout".to_string())); }
    if let Err(e) = run { return (state, "snapshot", Err(e)); }
    if !same_text(outcome.as_str(), "passed") { return (state, "snapshot", Ok(outcome)); }
    let ghost next = state;
    let (state, result) = reread(state);
    assert(reread.ensures((next,), (state, result)));
    let confirmed = match result {
        Err(e) => Err(e),
        Ok((same, expired)) => if confirmed_requirements(same, expired) { Ok(outcome) }
            else { Err("unconfirmed required check set at deadline".to_string()) },
    };
    (state, "required-set", confirmed)
}

pub open spec fn pending_prefix(states: Seq<&str>, n: nat, missing: bool) -> nat
    decreases n,
{
    if n == 0 || n > states.len() { 0 } else {
        let last = states[n - 1]@;
        pending_prefix(states, (n - 1) as nat, missing)
            + if check_class_spec(last) == CheckClass::Pending
                && (last == "MISSING"@) == missing { 1nat } else { 0nat }
    }
}

/// A missing context is unfinished but must not be counted twice.
pub(crate) fn timeout_counts(states: &[&str]) -> (counts: Result<(usize, usize), &'static str>)
    ensures
        counts.is_err() == (pending_prefix(states@, states@.len(), false) == 0
            && pending_prefix(states@, states@.len(), true) == 0),
        counts.is_err() ==> counts == Err("missing pending observation"),
        counts.is_ok() ==> counts.unwrap().0 == pending_prefix(states@, states@.len(), false)
            && counts.unwrap().1 == pending_prefix(states@, states@.len(), true),
{
    let mut pending = 0;
    let mut missing = 0;
    let mut i = 0;
    while i < states.len()
        invariant i <= states.len(), pending + missing <= i,
            pending == pending_prefix(states@, i as nat, false),
            missing == pending_prefix(states@, i as nat, true),
        decreases states.len() - i,
    {
        if matches!(classify_check(states[i]), CheckClass::Pending) {
            if same_text(states[i], "MISSING") { missing += 1; } else { pending += 1; }
        }
        i += 1;
    }
    if pending == 0 && missing == 0 { return Err("missing pending observation"); }
    Ok((pending, missing))
}

pub(crate) fn receipt_label(detail: &ReceiptDetail) -> (label: &'static str)
    ensures
        (label@ == "green"@) == (*detail == ReceiptDetail::Green),
        (label@ == "timeout"@) == (*detail == ReceiptDetail::LegacyDeadline || *detail == ReceiptDetail::Timeout),
        (label@ == "stale"@) == (*detail == ReceiptDetail::Stale),
        (label@ == "closed"@) == (*detail == ReceiptDetail::Closed),
        (label@ == "red"@) == (*detail == ReceiptDetail::Conflict || *detail == ReceiptDetail::Failure),
{
    match detail {
        ReceiptDetail::Green => "green",
        ReceiptDetail::LegacyDeadline | ReceiptDetail::Timeout => "timeout",
        ReceiptDetail::Stale => "stale",
        ReceiptDetail::Closed => "closed",
        ReceiptDetail::Conflict | ReceiptDetail::Failure => "red",
    }
}

pub fn confirmed_requirements(unchanged: bool, expired: bool) -> (ok: bool)
    ensures ok == (unchanged && !expired),
{ unchanged && !expired }

pub fn request_after_green(requested: bool, open: bool, ready: bool, queued: bool) -> (send: bool)
    ensures send == (requested && open && ready && !queued),
{ requested && open && ready && !queued }

mod watch_inputs {
/// A receipt can request the pinned merge only after live requirements were confirmed.
/// Keep the expected head with the request, never with an unverified status row.
pub enum WatchVerdict<'a> {
    Reply(&'static str, String),
    Merge(&'a str),
}

pub enum WatchFields<'a> {
    Plain,
    Observed(&'a str),
    Conflict,
    Failed(&'a str, &'a str),
    TimedOut(usize, usize),
}

pub struct WatchInput<'a> {
    pub outcome: &'a str,
    pub names: &'a [&'a str],
    pub states: &'a [&'a str],
    pub required: &'a [String],
    pub observed: &'a str,
    pub deadline: bool,
    pub legacy: bool,
    pub requested: bool,
    pub open: bool,
    pub ready: bool,
    pub queued: bool,
}

}
pub(crate) use self::watch_inputs::{WatchInput, WatchFields, WatchVerdict};

spec fn policy_rows(raw: Seq<&str>, mode: bool, rows: Seq<&str>) -> bool {
    rows.len() == raw.len() && forall|i:int| 0 <= i < raw.len() ==>
        (#[trigger] rows[i])@ == receipt_state_spec(raw[i]@, mode)
}

fn receipt_states<'a>(raw: &[&'a str], legacy: bool) -> (rows: Vec<&'a str>)
    ensures policy_rows(raw@, legacy, rows@),
{
    let mut rows = Vec::with_capacity(raw.len());
    let mut i = 0;
    while i < raw.len()
        invariant rows@.len() == i, i <= raw.len(),
            forall|j:int| 0 <= j < i ==> (#[trigger] rows@[j])@ == receipt_state_spec(raw@[j]@, legacy),
        decreases raw.len() - i,
    {
        rows.push(receipt_state(raw[i], legacy));
        i += 1;
    }
    rows
}

#[verifier::prophetic]
pub open spec fn printed<'a, 'h, F: FnOnce(WatchFields<'a>) -> String>(
    format: F, fields: WatchFields<'a>, label: Seq<char>, out: Result<WatchVerdict<'h>, &'static str>,
) -> bool {
    out matches Ok(WatchVerdict::Reply(text, body)) && text@ == label && format.ensures((fields,), body)
}

impl<'a> WatchInput<'a> {
    pub open spec fn complete(&self) -> bool {
        self.names.len() == self.required.len() && self.states.len() == self.required.len()
            && forall|i:int| 0 <= i < self.names.len() ==>
                (#[trigger] self.names@[i])@ == self.required@[i]@
    }

    pub open spec fn failed(&self, i:int) -> bool {
        check_class_spec(receipt_state_spec(self.states@[i]@, self.legacy)) == CheckClass::Failed
    }

    #[verifier::prophetic]
    pub open spec fn decision<'h, F: FnOnce(WatchFields<'a>) -> String>(
        &self, expected: &'h str, format: F, out: Result<WatchVerdict<'h>, &'static str>,
    ) -> bool {
        if self.observed@ != expected@ {
            if self.deadline && self.legacy {
                printed(format, WatchFields::Observed(self.observed), "timeout"@, out)
            } else if self.outcome@ == "stale"@ {
                printed(format, WatchFields::Observed(self.observed), "stale"@, out)
            } else { out == Err("head mismatch") }
        } else if self.outcome@ == "passed"@ {
            if self.complete() && self.states.len() > 0 && (forall|i:int| 0 <= i < self.states.len() ==>
                    receipt_state_spec((#[trigger] self.states@[i])@, self.legacy) == "SUCCESS"@) {
                if self.requested && self.open && self.ready && !self.queued {
                    out == Ok(WatchVerdict::Merge(expected))
                } else { printed(format, WatchFields::Plain, "green"@, out) }
            } else { out == Err("incomplete terminal evidence") }
        } else if self.outcome@ == "closed"@ {
            printed(format, WatchFields::Plain, "closed"@, out)
        } else if self.outcome@ == "conflict"@ {
            printed(format, WatchFields::Conflict, "red"@, out)
        } else if self.complete() && self.outcome@ == "failed"@ {
            if forall|i:int| 0 <= i < self.states.len() ==> !(#[trigger] self.failed(i)) {
                out == Err("no failed context")
            } else {
                exists|i:int| 0 <= i < self.states.len() && (#[trigger] self.failed(i))
                    && (forall|j:int| 0 <= j < i ==> !(#[trigger] self.failed(j)))
                    && printed(format, WatchFields::Failed(self.names@[i], self.states@[i]), "red"@, out)
            }
        } else if self.complete() && self.outcome@ == "timeout"@ {
            let p = pending_prefix(self.states@, self.states@.len(), false);
            let m = pending_prefix(self.states@, self.states@.len(), true);
            if p == 0 && m == 0 { out == Err("missing pending observation") }
            else { printed(format, WatchFields::TimedOut(p as usize, m as usize), "timeout"@, out) }
        } else { out == Err("incomplete terminal evidence") }
    }

    pub(crate) fn verdict<'h, F: FnOnce(WatchFields<'a>) -> String>(
        &self, expected: &'h str, format: F,
    ) -> (out: Result<WatchVerdict<'h>, &'static str>)
        requires forall|fields: WatchFields<'a>| format.requires((fields,)),
        ensures self.decision(expected, format, out),
    {
        let complete = complete_rows(self.names, self.states.len(), self.required);
        let policy = receipt_states(self.states, self.legacy);
        assert(complete == self.complete());
        proof {
            assert((forall|i:int| 0 <= i < self.states.len() ==>
                receipt_state_spec((#[trigger] self.states@[i])@, self.legacy) == "SUCCESS"@) ==
                    (forall|i:int| 0 <= i < policy.len() ==> (#[trigger] policy@[i])@ == "SUCCESS"@)) by {
                if forall|i:int| 0 <= i < policy.len() ==> (#[trigger] policy@[i])@ == "SUCCESS"@ {
                    assert forall|j:int| 0 <= j < self.states.len() implies
                        receipt_state_spec((#[trigger] self.states@[j])@, self.legacy) == "SUCCESS"@ by {
                        assert(policy@[j]@ == "SUCCESS"@);
                    }
                }
            }
        }
        let detail = match receipt_detail(self.outcome, expected, self.observed, complete,
            &policy, self.deadline, self.legacy) {
            Err(e) => return Err(e),
            Ok(detail) => detail,
        };
        let label = receipt_label(&detail);
        let fields = match detail {
            ReceiptDetail::Green => {
                if request_after_green(self.requested, self.open, self.ready, self.queued) {
                    return Ok(WatchVerdict::Merge(expected));
                }
                WatchFields::Plain
            },
            ReceiptDetail::LegacyDeadline | ReceiptDetail::Stale => WatchFields::Observed(self.observed),
            ReceiptDetail::Closed => WatchFields::Plain,
            ReceiptDetail::Conflict => WatchFields::Conflict,
            ReceiptDetail::Failure => {
                let i = match first_failed_check(&policy) {
                    Some(i) => i,
                    None => {
                        assert forall|j:int| 0 <= j < self.states.len() implies !(#[trigger] self.failed(j)) by {
                            assert(check_class_spec(policy@[j]@) != CheckClass::Failed);
                        }
                        return Err("no failed context");
                    },
                };
                assert(self.failed(i as int));
                assert forall|j:int| 0 <= j < i implies !(#[trigger] self.failed(j)) by {
                    assert(check_class_spec(policy@[j]@) != CheckClass::Failed);
                }
                WatchFields::Failed(self.names[i], self.states[i])
            },
            ReceiptDetail::Timeout => match timeout_counts(self.states) {
                Ok((p, m)) => WatchFields::TimedOut(p, m),
                Err(e) => return Err(e),
            },
        };
        let body = format(fields);
        assert(format.ensures((fields,), body));
        Ok(WatchVerdict::Reply(label, body))
    }
}

/// Keep the original observation error or receipt. Resolve the PR number
/// lazily and use that number and the confirmed head for the only write.
pub(crate) fn finish_watch<'h, S, N, M>(
    client: S, step: &mut &'static str, verdict: Result<WatchVerdict<'h>, String>,
    number: N, send: M,
) -> (out: (S, Result<(&'static str, String), String>))
    where N: FnOnce() -> Result<u64, String>, M: FnOnce(S, u64, &'h str) -> (S, Result<(), String>),
    requires number.requires(()), forall|n:u64, h:&'h str| send.requires((client,n,h)),
    ensures match verdict {
        Err(e) => *final(step) == *old(step) && out == (client, Err::<(&'static str,String),String>(e)),
        Ok(WatchVerdict::Reply(label, body)) => *final(step) == *old(step)
            && out == (client, Ok::<(&'static str,String),String>((label, body))),
        Ok(WatchVerdict::Merge(head)) => *final(step) == "auto-merge"
            && exists|id:Result<u64,String>| #[trigger] number.ensures((), id) && match id {
                Err(e) => out == (client, Err::<(&'static str,String),String>(e)),
                Ok(n) => exists|sent:(S,Result<(),String>)| #[trigger] send.ensures((client,n,head),sent)
                    && out.0 == sent.0 && match sent.1 {
                        Err(e) => out.1 == Err(e),
                        Ok(()) => out.1 matches Ok((label,body)) && label@ == "green"@ && body@.len() == 0,
                    },
            },
    },
{
    let head = match verdict {
        Err(e) => return (client, Err(e)),
        Ok(WatchVerdict::Reply(label, body)) => return (client, Ok((label, body))),
        Ok(WatchVerdict::Merge(head)) => head,
    };
    *step = "auto-merge";
    let id = number();
    assert(number.ensures((), id));
    let n = match id { Ok(n) => n, Err(e) => return (client, Err(e)) };
    let ghost before = client;
    let sent = send(client, n, head);
    assert(send.ensures((before,n,head), sent));
    let (next, reply) = sent;
    match reply {
        Err(e) => (next, Err(e)),
        Ok(()) => (next, Ok(("green", String::new()))),
    }
}

/// A request already visible on this PR needs no second mutation.
pub(crate) fn queue_target(enabled: bool, id: Option<&str>)
    -> (target: Result<Option<&str>, &'static str>)
    ensures target == if enabled { Ok(None) }
        else if id.is_none() || id.unwrap()@ == ""@ { Err("missing PR node ID for auto-merge") }
        else { Ok(id) },
{
    if enabled { return Ok(None); }
    match id {
        Some(node) if !same_text(node, "") => Ok(Some(node)),
        _ => Err("missing PR node ID for auto-merge"),
    }
}

pub fn queue_receipt(same_pr: bool, same_head: bool, enabled: bool) -> (ok: bool)
    ensures ok == (same_pr && same_head && enabled),
{ same_pr && same_head && enabled }

/// Reject partial replies before consuming any payload. Only the requested
/// PR at the pinned head can supply a nonblank enablement timestamp.
pub(crate) fn queue_response<'a,T:'a,F,H>(
    raw:&'a T, object:bool, errors:Option<(bool,Option<&[T]>)>, id:&str, head:&str,
    text:F, trimmed:H,
) -> (out:Result<(),&'static str>)
    where F:Fn(&'a T,&'static str) -> Option<&'a str>,
          H:FnOnce(&'a T,&'static str) -> Option<&'a str>,
    requires
        accepts_envelope(object,errors) ==> text.requires((raw,"/data/enablePullRequestAutoMerge/pullRequest/id")),
        accepts_envelope(object,errors) ==> text.requires((raw,"/data/enablePullRequestAutoMerge/pullRequest/headRefOid")),
        accepts_envelope(object,errors)
            && (exists|p:&'a str| #[trigger] text.ensures((raw,"/data/enablePullRequestAutoMerge/pullRequest/id"),Some(p)) && p@ == id@)
            && (exists|h:&'a str| #[trigger] text.ensures((raw,"/data/enablePullRequestAutoMerge/pullRequest/headRefOid"),Some(h)) && h@ == head@)
            ==> trimmed.requires((raw,"/data/enablePullRequestAutoMerge/pullRequest/autoMergeRequest/enabledAt")),
    ensures if !accepts_envelope(object,errors) {
        out == Err::<(),&str>("GitHub returned GraphQL errors for auto-merge queue")
    } else {
        exists|p:Option<&'a str>,h:Option<&'a str>|
            #[trigger] text.ensures((raw,"/data/enablePullRequestAutoMerge/pullRequest/id"),p)
            && #[trigger] text.ensures((raw,"/data/enablePullRequestAutoMerge/pullRequest/headRefOid"),h)
            && if p.is_none() || p.unwrap()@ != id@ || h.is_none() || h.unwrap()@ != head@ {
                out == Err::<(),&str>("auto-merge queue receipt does not match requested PR and head")
            } else {
                exists|t:Option<&'a str>|
                    #[trigger] trimmed.ensures((raw,"/data/enablePullRequestAutoMerge/pullRequest/autoMergeRequest/enabledAt"),t)
                    && out == match t {
                        None => Err("invalid remote field /autoMergeRequest/enabledAt"),
                        Some(at) => if at@.len() == 0 { Err("auto-merge queue receipt does not match requested PR and head") }
                            else { Ok(()) },
                    }
            }
    },
{
    if !valid_envelope(object,errors) { return Err("GitHub returned GraphQL errors for auto-merge queue"); }
    let p = text(raw,"/data/enablePullRequestAutoMerge/pullRequest/id");
    let h = text(raw,"/data/enablePullRequestAutoMerge/pullRequest/headRefOid");
    let same_pr = match p { Some(v) => same_text(v,id), None => false };
    let same_head = match h { Some(v) => same_text(v,head), None => false };
    let enabled = if same_pr && same_head {
        let time = trimmed(raw,"/data/enablePullRequestAutoMerge/pullRequest/autoMergeRequest/enabledAt");
        match time {
            None => return Err("invalid remote field /autoMergeRequest/enabledAt"),
            Some(at) => !at.is_empty(),
        }
    } else { false };
    if queue_receipt(same_pr,same_head,enabled) { Ok(()) }
    else { Err("auto-merge queue receipt does not match requested PR and head") }
}

pub fn merge_state(state: &str, merged: bool) -> (label: Option<&'static str>)
    ensures label == (if state@ == "open"@ && !merged { Some("OPEN") }
        else if state@ == "closed"@ { Some(if merged { "MERGED" } else { "CLOSED" }) }
        else { None }),
{
    if !merged && same_text(state, "open") { Some("OPEN") }
    else if same_text(state, "closed") { Some(if merged { "MERGED" } else { "CLOSED" }) }
    else { None }
}

pub enum GetFailure {
    Unavailable,
    Nonzero(u32),
    Signal(i32),
    MissingStatus,
    InvalidJson,
}

/// Only successful GETs may supply queue evidence. A failed process can still
/// provide a diagnostic body, but that body cannot become an observation.
pub(crate) fn queue_get<'a, T, D>(
    timed_out: bool, failed: bool, code: Option<u32>, signal: Option<i32>,
    stdout: &'a [u8], decode: D,
) -> (result: Result<T, GetFailure>)
    where D: FnOnce(&'a [u8]) -> Result<T, String>,
    requires decode.requires((stdout,)),
    ensures if timed_out || failed { result == Err::<T, GetFailure>(GetFailure::Unavailable) }
        else { match code {
            Some(0) => exists|json: Result<T, String>| #[trigger] decode.ensures((stdout,), json)
                && match json {
                    Ok(value) => result == Ok::<T, GetFailure>(value),
                    Err(_) => result == Err::<T, GetFailure>(GetFailure::InvalidJson),
                },
            Some(n) => result == Err::<T, GetFailure>(GetFailure::Nonzero(n)),
            None => result == Err::<T, GetFailure>(match signal {
                Some(s) => GetFailure::Signal(s),
                None => GetFailure::MissingStatus,
            }),
        } },
{
    let failure = if timed_out || failed { Some(()) } else { None };
    match command_reply(failure, code, signal, false) {
        CommandReply::TransportFailure(_) | CommandReply::CreationUrl => Err(GetFailure::Unavailable),
        CommandReply::Signal(s) => Err(GetFailure::Signal(s)),
        CommandReply::MissingStatus => Err(GetFailure::MissingStatus),
        CommandReply::Nonzero(n) => Err(GetFailure::Nonzero(n)),
        CommandReply::Json => {
            let json = decode(stdout);
            assert(decode.ensures((stdout,), json));
            match json {
                Ok(value) => Ok(value),
                Err(_) => Err(GetFailure::InvalidJson),
            }
        }
    }
}

/// Only a successfully completed gh invocation supplies bytes for an operation response.
pub enum CommandReply<E> {
    TransportFailure(E),
    Signal(i32),
    MissingStatus,
    Nonzero(u32),
    CreationUrl,
    Json,
}

pub fn command_reply<E>(failure: Option<E>, code: Option<u32>, signal: Option<i32>, creating: bool)
    -> (reply: CommandReply<E>)
    ensures reply == (match failure {
        Some(error) => CommandReply::TransportFailure(error),
        None => match code {
            Some(0) => if creating { CommandReply::CreationUrl } else { CommandReply::Json },
            Some(code) => CommandReply::Nonzero(code),
            None => match signal {
                Some(signal) => CommandReply::Signal(signal),
                None => CommandReply::MissingStatus,
            },
        },
    }),
{
    match failure {
        Some(error) => CommandReply::TransportFailure(error),
        None => match code {
            Some(0) => if creating { CommandReply::CreationUrl } else { CommandReply::Json },
            Some(code) => CommandReply::Nonzero(code),
            None => match signal {
                Some(signal) => CommandReply::Signal(signal),
                None => CommandReply::MissingStatus,
            },
        },
    }
}

/// Classify one valid run observation for the requested commit.
pub fn run_watch_outcome(stale: bool, completed: bool, success: bool) -> (out: &'static str)
    ensures out@ == (if stale { "stale"@ } else if completed {
        if success { "passed"@ } else { "failed"@ }
    } else { "pending"@ }),
{
    if stale { "stale" } else if completed {
        if success { "passed" } else { "failed" }
    } else { "pending" }
}

pub open spec fn completed_conclusion(text: Seq<char>) -> bool {
    text == "success"@ || text == "failure"@ || text == "cancelled"@ ||
    text == "timed_out"@ || text == "action_required"@ || text == "neutral"@ ||
    text == "skipped"@ || text == "stale"@ || text == "startup_failure"@
}

pub open spec fn pending_run_status(text: Seq<char>) -> bool {
    text == "queued"@ || text == "requested"@ || text == "pending"@ ||
    text == "waiting"@ || text == "in_progress"@
}

pub open spec fn workflow_result(status: &str, conclusion: &str, head: &str, expected: &str,
    out: Result<&'static str, &'static str>) -> bool
{
    match out {
        Err(error) => if status@ == "completed"@ {
            !completed_conclusion(conclusion@) && error@ == "unknown completed workflow conclusion"@
        } else {
            (!pending_run_status(status@) || conclusion@ != ""@) &&
                error@ == "unknown or inconsistent workflow status"@
        },
        Ok(value) => {
            (if status@ == "completed"@ { completed_conclusion(conclusion@) }
             else { pending_run_status(status@) && conclusion@ == ""@ }) &&
            value@ == (if head@ != expected@ { "stale"@ } else if status@ == "completed"@ {
                if conclusion@ == "success"@ { "passed"@ } else { "failed"@ }
            } else { "pending"@ })
        },
    }
}

/// Validate the provider's observation before reporting its outcome.
pub fn workflow_outcome(status: &str, conclusion: &str, head: &str, expected: &str)
    -> (out: Result<&'static str, &'static str>)
    ensures workflow_result(status, conclusion, head, expected, out),
{
    let completed = same_text(status, "completed");
    if completed {
        if !(same_text(conclusion, "success") || same_text(conclusion, "failure") ||
            same_text(conclusion, "cancelled") || same_text(conclusion, "timed_out") ||
            same_text(conclusion, "action_required") || same_text(conclusion, "neutral") ||
            same_text(conclusion, "skipped") || same_text(conclusion, "stale") ||
            same_text(conclusion, "startup_failure")) {
            return Err("unknown completed workflow conclusion");
        }
    } else if !(same_text(status, "queued") || same_text(status, "requested") ||
        same_text(status, "pending") || same_text(status, "waiting") || same_text(status, "in_progress"))
        || !same_text(conclusion, "") {
        return Err("unknown or inconsistent workflow status");
    }
    Ok(run_watch_outcome(!same_text(head, expected), completed, same_text(conclusion, "success")))
}

/// GitHub GraphQL expects a positive signed 32-bit PR number.
pub fn valid_pr_number(number: u64) -> (valid: bool)
    ensures valid == (1 <= number <= 2147483647),
{
    number > 0 && number <= i32::MAX as u64
}

pub const MAX_PR_NUMBER: u64 = i32::MAX as u64;
pub const INVALID_PR_NUMBER: u64 = MAX_PR_NUMBER + 1;
pub const GITHUB_URL: [u8; 19] = [
    'h' as u8, 't' as u8, 't' as u8, 'p' as u8, 's' as u8, ':' as u8, '/' as u8,
    '/' as u8, 'g' as u8, 'i' as u8, 't' as u8, 'h' as u8, 'u' as u8, 'b' as u8,
    '.' as u8, 'c' as u8, 'o' as u8, 'm' as u8, '/' as u8,
];
pub const PULL_PATH: [u8; 6] = ['/' as u8, 'p' as u8, 'u' as u8, 'l' as u8, 'l' as u8, '/' as u8];

pub open spec fn pr_decimal(text: Seq<u8>) -> u64
    decreases text.len(),
{
    if text.len() == 0 {
        0
    } else {
        let prior = pr_decimal(text.drop_last());
        let byte = text.last();
        let number = prior * 10 + (byte as int - 48);
        if 48 <= byte <= 57 && number <= MAX_PR_NUMBER {
            number as u64
        } else {
            INVALID_PR_NUMBER
        }
    }
}

pub fn parse_pr_number(bytes: &[u8], start: usize) -> (number: Option<u64>)
    requires start <= bytes@.len(),
    ensures ({
        let value = pr_decimal(bytes@.skip(start as int));
        number == if 1 <= value <= MAX_PR_NUMBER { Some(value) } else { None }
    }),
{
    let mut index = start;
    let mut number = 0;
    proof {
        assert(bytes@.subrange(start as int, start as int) =~= Seq::<u8>::empty());
    }
    while index < bytes.len()
        invariant
            start <= index <= bytes@.len(),
            number <= INVALID_PR_NUMBER,
            number == pr_decimal(bytes@.subrange(start as int, index as int)),
        decreases bytes.len() - index,
    {
        let byte = bytes[index];
        if 48 <= byte && byte <= 57 {
            let next = number * 10 + u64::from(byte - 48);
            number = if next <= MAX_PR_NUMBER { next } else { INVALID_PR_NUMBER };
        } else {
            number = INVALID_PR_NUMBER;
        }
        proof {
            let prefix = bytes@.subrange(start as int, (index + 1) as int);
            assert(prefix.drop_last() =~= bytes@.subrange(start as int, index as int));
            assert(prefix.last() == bytes@[index as int]);
            reveal_with_fuel(pr_decimal, 2);
        }
        index += 1;
    }
    proof {
        assert(bytes@.subrange(start as int, index as int) =~= bytes@.skip(start as int));
    }
    if valid_pr_number(number) { Some(number) } else { None }
}

pub open spec fn prefix_at(bytes: Seq<u8>, offset: int, prefix: Seq<u8>) -> bool {
    0 <= offset && offset + prefix.len() <= bytes.len()
        && bytes.subrange(offset, offset + prefix.len()) =~= prefix
}

fn has_prefix_at(bytes: &[u8], offset: usize, prefix: &[u8]) -> (matches: bool)
    requires offset <= bytes@.len(),
    ensures matches == prefix_at(bytes@, offset as int, prefix@),
{
    let length = bytes.len();
    if prefix.len() > length - offset {
        return false;
    }
    let mut index = 0;
    while index < prefix.len()
        invariant
            offset + prefix@.len() <= length == bytes@.len(),
            index <= prefix@.len(),
            forall|i: int| 0 <= i < index ==> #[trigger] prefix@[i] == bytes@[offset + i],
        decreases prefix.len() - index,
    {
        if prefix[index] != bytes[offset + index] {
            return false;
        }
        index += 1;
    }
    assert(bytes@.subrange(offset as int, offset + prefix@.len()) =~= prefix@);
    true
}

/// Replace literal matches left to right. Bytes in the replacement are not
/// searched again until the next credential is applied.
pub open spec fn masked(bytes: Seq<u8>, token: Seq<u8>) -> Seq<u8>
    decreases bytes.len(),
{
    if token.len() == 0 || bytes.len() == 0 { bytes }
    else if prefix_at(bytes, 0, token) {
        "[REDACTED]".spec_bytes() + masked(bytes.skip(token.len() as int), token)
    } else {
        seq![bytes[0]] + masked(bytes.drop_first(), token)
    }
}

/// Leave the original allocation untouched when there is no match.
fn mask_literal(stream: &mut Vec<u8>, token: &[u8])
    ensures final(stream)@ == masked(old(stream)@, token@),
{
    if token.is_empty() { return; }
    let bytes = stream.as_slice();
    let mut clean = Vec::new();
    let mut start = 0usize;
    let mut i = 0usize;
    proof {
        assert(bytes@.skip(0) =~= bytes@);
        assert(bytes@.subrange(0, 0) =~= Seq::<u8>::empty());
    }
    while i < bytes.len()
        invariant
            bytes@ == stream@,
            token.len() > 0,
            start <= i <= bytes.len(),
            start == 0 ==> clean.len() == 0,
            masked(bytes@, token@) == clean@ + bytes@.subrange(start as int, i as int)
                + masked(bytes@.skip(i as int), token@),
        decreases bytes.len() - i,
    {
        let ghost rest = bytes@.skip(i as int);
        proof {
            if i + token.len() <= bytes.len() {
                assert(rest.subrange(0, token@.len() as int) =~=
                    bytes@.subrange(i as int, i + token@.len()));
            }
            assert(prefix_at(rest, 0, token@) == prefix_at(bytes@, i as int, token@));
        }
        if has_prefix_at(bytes, i, token) {
            proof {
                assert(rest.skip(token@.len() as int) =~= bytes@.skip(i + token@.len()));
            }
            clean.extend_from_slice(&bytes[start..i]);
            clean.extend_from_slice("[REDACTED]".as_bytes());
            i += token.len();
            start = i;
            assert(bytes@.subrange(start as int, i as int) =~= Seq::<u8>::empty());
        } else {
            proof {
                assert(rest.drop_first() =~= bytes@.skip(i + 1));
                assert(bytes@.subrange(start as int, i + 1) =~=
                    bytes@.subrange(start as int, i as int) + seq![rest[0]]);
            }
            i += 1;
        }
    }
    proof {
        assert(bytes@.skip(i as int) =~= Seq::<u8>::empty());
        assert(bytes@.subrange(0, i as int) =~= bytes@);
    }
    if start != 0 {
        clean.extend_from_slice(&bytes[start..]);
        *stream = clean;
    }
}

pub(crate) fn mask_credentials(stream: &mut Vec<u8>, gh: &str, github: &str)
    ensures final(stream)@ == masked(masked(old(stream)@, gh.spec_bytes()), github.spec_bytes()),
{
    mask_literal(stream, gh.as_bytes());
    mask_literal(stream, github.as_bytes());
}

/// The shell diagnostic stops at the first OS suffix, irrespective of its payload.
pub(crate) fn reason_end(text: &[u8]) -> (end: usize)
    ensures
        end <= text.len(),
        end < text.len() ==> prefix_at(text@, end as int, " (os error ".spec_bytes()),
        forall|i: int| 0 <= i < end ==> !(#[trigger] prefix_at(text@, i, " (os error ".spec_bytes())),
{
    let marker = " (os error ".as_bytes();
    let mut i = 0;
    while i < text.len()
        invariant
            i <= text.len(),
            marker@ == " (os error ".spec_bytes(),
            forall|j: int| 0 <= j < i ==> !(#[trigger] prefix_at(text@, j, marker@)),
        decreases text.len() - i,
    {
        if has_prefix_at(text, i, marker) {
            return i;
        }
        i += 1;
    }
    i
}

// Match only the caller's lowercased error metadata. HTTP codes need
// ASCII token boundaries. A bare diagnosis must occupy the entire line.
pub(crate) enum Marker { Text, Http, Line }

pub open spec fn ascii_word(b: u8) -> bool {
    48 <= b <= 57 || 65 <= b <= 90 || 97 <= b <= 122
}

fn word_byte(b: u8) -> (yes: bool)
    ensures yes == ascii_word(b),
{
    (b >= 48 && b <= 57) || (b >= 65 && b <= 90) || (b >= 97 && b <= 122)
}

pub(crate) closed spec fn marker_at(s: Seq<u8>, i: int, token: Seq<u8>, mode: Marker) -> bool {
    let end = i + token.len();
    prefix_at(s, i, token) && match mode {
        Marker::Text => true,
        Marker::Http => (i == 0 || !ascii_word(s[i-1])) && (end == s.len() || !ascii_word(s[end])),
        Marker::Line => (i == 0 || s[i-1] == 10) && (end == s.len() || s[end] == 10
            || (end+1 < s.len() && s[end] == 13 && s[end+1] == 10)),
    }
}

pub(crate) closed spec fn marker(s: Seq<u8>, token: Seq<u8>, mode: Marker) -> bool {
    exists|i: int| 0 <= i < s.len() && #[trigger] marker_at(s, i, token, mode)
}

pub(crate) fn has_marker(s: &[u8], token: &str, mode: Marker) -> (found: bool)
    ensures found == marker(s@, token.spec_bytes(), mode),
{
    let bytes = token.as_bytes();
    let mut i = 0;
    while i < s.len()
        invariant
            i <= s.len(),
            bytes@ == token.spec_bytes(),
            forall|j:int| 0 <= j < i ==> !(#[trigger] marker_at(s@, j, bytes@, mode)),
        decreases s.len() - i,
    {
        if has_prefix_at(s, i, bytes) {
            let end = i + bytes.len();
            let accepted = match mode {
                Marker::Text => true,
                Marker::Http => (i == 0 || !word_byte(s[i-1])) && (end == s.len() || !word_byte(s[end])),
                Marker::Line => (i == 0 || s[i-1] == 10) && (end == s.len() || s[end] == 10
                    || (s[end] == 13 && end + 1 < s.len() && s[end+1] == 10)),
            };
            if accepted {
                assert(marker_at(s@, i as int, bytes@, mode));
                return true;
            }
        }
        assert(!marker_at(s@, i as int, bytes@, mode));
        i += 1;
    }
    false
}

pub closed spec fn http_marker(message: Seq<u8>, token: Seq<u8>) -> bool {
    marker(message, token, Marker::Http)
}

/// The API status and any complete HTTP markers share one priority order.
/// The CLI's exit 4 is a fallback only if no such status was present.
pub open spec fn status_for(body: Seq<char>, message: Seq<u8>) -> Option<&'static str> {
    if body == "429"@ || http_marker(message, "http 429".spec_bytes()) { Some("429") }
    else if body == "401"@ || http_marker(message, "http 401".spec_bytes()) { Some("401") }
    else if body == "403"@ || http_marker(message, "http 403".spec_bytes()) { Some("403") }
    else { None }
}

pub(crate) fn github_status(body: &str, message: &[u8]) -> (status: Option<&'static str>)
    ensures status == status_for(body@, message@),
{
    if same_text(body, "429") || has_marker(message, "http 429", Marker::Http) { Some("429") }
    else if same_text(body, "401") || has_marker(message, "http 401", Marker::Http) { Some("401") }
    else if same_text(body, "403") || has_marker(message, "http 403", Marker::Http) { Some("403") }
    else { None }
}

pub(crate) fn diagnose_github(code: u32, body: &str, message: &[u8])
    -> (out: (Option<&'static str>, GithubFailure))
    ensures ({
        let s = message@;
        let status = out.0;
        let limited = status == Some("429") || marker(s, "rate limit".spec_bytes(), Marker::Text)
            || marker(s, "rate_limit".spec_bytes(), Marker::Text)
            || marker(s, "rate-limit".spec_bytes(), Marker::Text)
            || marker(s, "too many requests".spec_bytes(), Marker::Text)
            || marker(s, "abuse detection".spec_bytes(), Marker::Text);
        let auth = status == Some("401") || (status.is_none() && code == 4)
            || marker(s, "bad credentials".spec_bytes(), Marker::Text)
            || marker(s, "requires authentication".spec_bytes(), Marker::Text)
            || marker(s, "unauthorized".spec_bytes(), Marker::Line);
        let app = marker(s, "resource not accessible by integration".spec_bytes(), Marker::Text);
        let denied = status == Some("403")
            || marker(s, "resource not accessible by personal access token".spec_bytes(), Marker::Text)
            || marker(s, "forbidden".spec_bytes(), Marker::Line)
            || marker(s, "graphql: forbidden".spec_bytes(), Marker::Line)
            || marker(s, "gh: forbidden".spec_bytes(), Marker::Line);
        &&& status == status_for(body@, s)
        &&& out.1 == (if limited { GithubFailure::RateLimit }
            else if auth { GithubFailure::Authentication }
            else if app { GithubFailure::Integration }
            else if denied { GithubFailure::Permission }
            else { GithubFailure::Other })
    }),
{
    proof { reveal_strlit("429"); reveal_strlit("401"); reveal_strlit("403"); reveal_strlit(""); }
    let status = github_status(body, message);
    let digits = match status { Some(text) => text, None => "" };
    let limited = same_text(digits, "429")
        || has_marker(message, "rate limit", Marker::Text)
        || has_marker(message, "rate_limit", Marker::Text)
        || has_marker(message, "rate-limit", Marker::Text)
        || has_marker(message, "too many requests", Marker::Text)
        || has_marker(message, "abuse detection", Marker::Text);
    let auth = same_text(digits, "401") || (status.is_none() && code == 4)
        || has_marker(message, "bad credentials", Marker::Text)
        || has_marker(message, "requires authentication", Marker::Text)
        || has_marker(message, "unauthorized", Marker::Line);
    let app = has_marker(message, "resource not accessible by integration", Marker::Text);
    let denied = same_text(digits, "403")
        || has_marker(message, "resource not accessible by personal access token", Marker::Text)
        || has_marker(message, "forbidden", Marker::Line)
        || has_marker(message, "graphql: forbidden", Marker::Line)
        || has_marker(message, "gh: forbidden", Marker::Line);
    (status, github_failure(limited, auth, app, denied))
}

/// Identify the endpoint after the full configured repository.
/// A repository or owner named "branches" is ordinary path data.
pub open spec fn repo_endpoint(path: Seq<u8>, repo: Seq<u8>, suffix: Seq<u8>) -> bool {
    let root = "repos/".spec_bytes();
    prefix_at(path, 0, root) && prefix_at(path, root.len() as int, repo)
        && prefix_at(path, root.len() as int + repo.len(), suffix)
}

fn is_endpoint(path: &[u8], repo: &[u8], suffix: &[u8]) -> (yes: bool)
    ensures yes == repo_endpoint(path@, repo@, suffix@),
{
    let root = "repos/".as_bytes();
    if !has_prefix_at(path, 0, root) || !has_prefix_at(path, root.len(), repo) {
        return false;
    }
    let _length = path.len();
    assert(root@.len() + repo@.len() <= _length);
    has_prefix_at(path, root.len() + repo.len(), suffix)
}

/// Generated gh calls carry a fork repository only on a GraphQL ref read.
/// The adapter supplies the decoded fields and formats the selected label.
pub(crate) fn request_identity<'a>(
    command: &str, action: &str, repo: &[u8], query: &str, has_ref: bool,
    fork: Option<(&'a str, &'a str)>,
) -> (identity: (&'static str, Option<(&'a str, &'a str)>))
    ensures ({
        let graphql = command@ == "api"@ && action@ == "graphql"@;
        let mutation = prefix_at(query.spec_bytes(), 0, "query=mutation".spec_bytes());
        &&& identity.1 == (if graphql && !mutation && has_ref { fork } else { None })
        &&& identity.0@ == (
            if command@ == "pr"@ && action@ == "create"@ { "gh pr create"@ }
            else if command@ == "pr"@ && action@ == "list"@ { "gh pr list"@ }
            else if command@ == "pr"@ && action@ == "merge"@ { "gh pr merge --auto"@ }
            else if command@ == "run"@ && action@ == "view"@ { "gh run view (read Actions jobs)"@ }
            else if command@ == "run"@ && action@ == "watch"@ { "gh run watch (read Actions progress)"@ }
            else if graphql && mutation { "gh api graphql (enable auto-merge)"@ }
            else if graphql && has_ref { "gh api graphql (read head branch)"@ }
            else if graphql { "gh api graphql (read PR and checks)"@ }
            else if command@ == "api"@ && repo_endpoint(action.spec_bytes(), repo@, "/branches/".spec_bytes()) {
                "gh api (read branch protection)"@
            } else if command@ == "api"@ && repo_endpoint(action.spec_bytes(), repo@, "/actions/runs?".spec_bytes()) {
                "gh api (read Actions runs)"@
            } else if command@ == "api"@ && repo_endpoint(action.spec_bytes(), repo@, "/actions/runs/".spec_bytes()) {
                "gh api (read Actions attempt jobs)"@
            } else { "gh api (read PR merge state)"@ }
        )
    }),
{
    if same_text(command, "pr") {
        if same_text(action, "create") { return ("gh pr create", None); }
        if same_text(action, "list") { return ("gh pr list", None); }
        if same_text(action, "merge") { return ("gh pr merge --auto", None); }
    } else if same_text(command, "run") {
        if same_text(action, "view") { return ("gh run view (read Actions jobs)", None); }
        if same_text(action, "watch") { return ("gh run watch (read Actions progress)", None); }
    } else if same_text(command, "api") {
        if same_text(action, "graphql") {
            if has_prefix_at(query.as_bytes(), 0, "query=mutation".as_bytes()) {
                return ("gh api graphql (enable auto-merge)", None);
            }
            if has_ref { return ("gh api graphql (read head branch)", fork); }
            return ("gh api graphql (read PR and checks)", None);
        }
        if is_endpoint(action.as_bytes(), repo, "/branches/".as_bytes()) {
            return ("gh api (read branch protection)", None);
        }
        if is_endpoint(action.as_bytes(), repo, "/actions/runs?".as_bytes()) {
            return ("gh api (read Actions runs)", None);
        }
        if is_endpoint(action.as_bytes(), repo, "/actions/runs/".as_bytes()) {
            return ("gh api (read Actions attempt jobs)", None);
        }
    }
    ("gh api (read PR merge state)", None)
}

pub open spec fn creation_number_spec(url: Seq<u8>, repository: Seq<u8>) -> Option<u64> {
    let host_end = GITHUB_URL@.len() as int;
    let repo_end = host_end + repository.len();
    let number_start = repo_end + PULL_PATH@.len();
    let value = pr_decimal(url.skip(number_start));
    if prefix_at(url, 0, GITHUB_URL@) && prefix_at(url, host_end, repository)
        && prefix_at(url, repo_end, PULL_PATH@) && 1 <= value <= MAX_PR_NUMBER
    {
        Some(value)
    } else {
        None
    }
}

/// The adapter supplies the decoded and whitespace-trimmed stdout, or None for invalid UTF-8.
pub fn creation_number(url: Option<&[u8]>, repository: &[u8])
    -> (number: Result<u64, &'static str>)
    ensures number == match url {
        None => Err("non-UTF-8 creation output"),
        Some(bytes) => match creation_number_spec(bytes@, repository@) {
            Some(number) => Ok(number),
            None => Err("creation returned an invalid PR URL; query existing PR before retrying"),
        },
    },
{
    let Some(url) = url else {
        return Err("non-UTF-8 creation output");
    };
    let invalid = "creation returned an invalid PR URL; query existing PR before retrying";
    if !has_prefix_at(url, 0, &GITHUB_URL) || !has_prefix_at(url, GITHUB_URL.len(), repository) {
        return Err(invalid);
    }
    let length = url.len();
    assert(GITHUB_URL@.len() + repository@.len() <= length);
    let repo_end = GITHUB_URL.len() + repository.len();
    if !has_prefix_at(url, repo_end, &PULL_PATH) {
        return Err(invalid);
    }
    assert(repo_end + PULL_PATH@.len() <= length);
    match parse_pr_number(url, repo_end + PULL_PATH.len()) {
        Some(number) => Ok(number),
        None => Err(invalid),
    }
}

/// Rust lines() accepts a final LF or CRLF. Keep all other bytes for
/// validation, including any earlier line ending or an isolated CR.
pub open spec fn origin_end(bytes: Seq<u8>) -> int {
    let n = bytes.len() as int;
    if n > 0 && bytes[n - 1] == 10 {
        if n >= 2 && bytes[n - 2] == 13 { n - 2 } else { n - 1 }
    } else { n }
}

pub open spec fn origin_byte(b: u8) -> bool {
    b != 10 && b != 13 && b != 60 && b != 62
}

/// Return both the exact slice for the JSON decoder and the end of the
/// unchanged header. No second line can be hidden in the JSON whitespace.
pub(crate) fn origin_payload(bytes: &[u8]) -> (bounds: Option<(usize,usize,usize)>)
    ensures ({
        let start = "<!-- chrono-ci-worktree-origin/v1 ".spec_bytes().len() as int;
        let end = origin_end(bytes@);
        let stop = end - " -->".spec_bytes().len();
        let accepted = start < stop && stop <= end <= bytes.len()
            && prefix_at(bytes@, 0, "<!-- chrono-ci-worktree-origin/v1 ".spec_bytes())
            && prefix_at(bytes@, stop, " -->".spec_bytes())
            && bytes@[start] == 123
            && forall|i:int| start <= i < stop ==> origin_byte(#[trigger] bytes@[i]);
        bounds == if accepted { Some((start as usize, stop as usize, end as usize)) } else { None }
    }),
{
    let start_marker = "<!-- chrono-ci-worktree-origin/v1 ".as_bytes();
    let end_marker = " -->".as_bytes();
    let start = start_marker.len();
    let mut end = bytes.len();
    if end > 0 && bytes[end-1] == 10 {
        end -= 1;
        if end > 0 && bytes[end-1] == 13 { end -= 1; }
    }
    assert(end as int == origin_end(bytes@));
    if end < end_marker.len() { return None; }
    let stop = end - end_marker.len();
    if start >= stop || !has_prefix_at(bytes, 0, start_marker)
        || !has_prefix_at(bytes, stop, end_marker) || bytes[start] != b'{' {
        return None;
    }
    let mut i = start;
    while i < stop
        invariant start <= i <= stop <= bytes.len(),
            start == "<!-- chrono-ci-worktree-origin/v1 ".spec_bytes().len(),
            end as int == origin_end(bytes@),
            stop as int == end - " -->".spec_bytes().len(),
            forall|j:int| start <= j < i ==> origin_byte(#[trigger] bytes@[j]),
        decreases stop - i,
    {
        let b = bytes[i];
        if b == b'\n' || b == b'\r' || b == b'<' || b == b'>' {
            assert(!origin_byte(bytes@[i as int]));
            assert(!(forall|j:int| start <= j < stop ==> origin_byte(#[trigger] bytes@[j])));
            return None;
        }
        i += 1;
    }
    Some((start,stop,end))
}

/// Only a record naming this branch can supply the line used by creation.
pub(crate) fn bind_origin<'a, E, F: FnOnce() -> E>(
    line: &'a str, reported: &str, branch: &str, mismatch: F,
) -> (out: Result<&'a str,E>)
    requires reported@ != branch@ ==> mismatch.requires(()),
    ensures if reported@ == branch@ { out == Ok::<&str,E>(line) }
        else { out matches Err(e) && mismatch.ensures((), e) },
{
    if same_text(reported, branch) { Ok(line) } else { Err(mismatch()) }
}

pub(crate) struct OriginCommand<'a> {
    pub(crate) program: &'a str,
    pub(crate) argv: [String; 3],
    pub(crate) env: Option<(&'static str, &'a str)>,
}

/// The adapter supplies whitespace and embedded-NUL observations from
/// the two configured fields. Never pass GitHub client settings to the producer.
pub(crate) fn origin_command<'a>(
    program: &'a str, context: &str, path: Option<&'a str>,
    program_blank: bool, program_nul: bool, context_blank: bool, context_nul: bool,
) -> (out: Result<OriginCommand<'a>, &'static str>)
    ensures if program_blank || program_nul || context_blank || context_nul {
        out == Err::<OriginCommand, &str>("worktree_origin requires a program and a context path")
    } else {
        out matches Ok(c) && c.program == program && c.argv@[0]@ == "worktree-origin"@
            && c.argv@[1]@ == "--context"@ && c.argv@[2]@ == context@
            && c.env == match path { None => None, Some(value) => Some(("PATH", value)) }
    },
{
    if program_blank || program_nul || context_blank || context_nul {
        return Err("worktree_origin requires a program and a context path");
    }
    Ok(OriginCommand {
        program,
        argv: ["worktree-origin".to_string(), "--context".to_string(), context.to_string()],
        env: match path { Some(value) => Some(("PATH", value)), None => None },
    })
}

pub(crate) fn origin_window(args: &[String], remaining: u128, api: u128, limit: usize)
    -> (out: Result<(u64, usize), &'static str>)
    requires args.len() == 3, args@[0]@ == "worktree-origin"@,
        remaining <= u64::MAX, 0 < api <= u64::MAX,
    ensures out == if remaining == 0 {
        Err("operation deadline reached before worktree origin production")
    } else {
        Ok(((if api < remaining { api } else { remaining }) as u64, limit))
    },
{
    match gh_process::command_plan(args, false, remaining, api) {
        Ok(plan) => Ok((plan.timeout_ns, limit)),
        Err(_) => Err("operation deadline reached before worktree origin production"),
    }
}

mod producer_status {
pub enum OriginFailure<E> { Process(E), Exit(u32), Signal(i32), Missing }
}
pub(crate) use self::producer_status::OriginFailure;

/// Even a valid-looking header is unusable after a failed invocation.
pub(crate) fn origin_status<E>(failure: Option<E>, code: Option<u32>, signal: Option<i32>)
    -> (out: Result<(),OriginFailure<E>>)
    ensures out == match failure {
        Some(e) => Err(OriginFailure::Process(e)),
        None => match (code, signal) {
            (Some(0), None) => Ok(()),
            (Some(c), _) => Err(OriginFailure::Exit(c)),
            (None, Some(s)) => Err(OriginFailure::Signal(s)),
            (None, None) => Err(OriginFailure::Missing),
        },
    },
{
    if let Some(e) = failure { return Err(OriginFailure::Process(e)); }
    if helper_success(code, false, signal.is_some()) { return Ok(()); }
    if let Some(c) = code { return Err(OriginFailure::Exit(c)); }
    if let Some(s) = signal { return Err(OriginFailure::Signal(s)); }
    Err(OriginFailure::Missing)
}

/// The producer is called only from the create arm of materialize_open.
/// Propagate its error or prefix exactly one line and one blank line.
pub(crate) fn with_origin<C,E,F: FnOnce(C) -> Result<String,E>>(
    config: Option<C>, body: String, produce: F,
) -> (out: Result<String,E>)
    requires match config { None => true, Some(c) => produce.requires((c,)) },
    ensures match config {
        None => out == Ok::<String,E>(body),
        Some(c) => exists|reply: Result<String,E>| #[trigger] produce.ensures((c,), reply)
            && match reply {
                Err(e) => out == Err::<String,E>(e),
                Ok(line) => out matches Ok(text) && text@ == line@ + "\n\n"@ + body@,
            },
    },
{
    let Some(c) = config else { return Ok(body); };
    let reply = produce(c);
    assert(produce.ensures((c,), reply));
    let mut text = match reply { Err(e) => return Err(e), Ok(line) => line };
    text.push_str("\n\n");
    text.push_str(body.as_str());
    Ok(text)
}

pub enum OpenCandidate {
    Create,
    Reuse(u64),
}

pub open spec fn candidate_result(count:nat, number:Option<u64>) -> Result<OpenCandidate,&'static str> {
    if count == 0 { Ok(OpenCandidate::Create) }
    else if count > 1 { Err("ambiguous existing PRs; no creation attempted") }
    else if number.is_some() && 1 <= number.unwrap() <= 2147483647 { Ok(OpenCandidate::Reuse(number.unwrap())) }
    else { Err("invalid existing PR number") }
}

pub fn open_candidate(count: usize, first_number: Option<u64>)
    -> (choice: Result<OpenCandidate, &'static str>)
    ensures
        choice == candidate_result(count as nat, first_number),
        match choice {
            Ok(OpenCandidate::Create) => count == 0,
            Ok(OpenCandidate::Reuse(n)) => count == 1 && first_number == Some(n) && 1 <= n <= 2147483647,
            Err(error) => if count > 1 {
                error@ == "ambiguous existing PRs; no creation attempted"@
            } else {
                count == 1 && !(exists|n: u64| first_number == Some(n) && 1 <= n <= 2147483647)
                    && error@ == "invalid existing PR number"@
            },
        },
{
    if count == 0 {
        Ok(OpenCandidate::Create)
    } else if count > 1 {
        Err("ambiguous existing PRs; no creation attempted")
    } else {
        match first_number {
            Some(number) if valid_pr_number(number) => Ok(OpenCandidate::Reuse(number)),
            _ => Err("invalid existing PR number"),
        }
    }
}

/// A qualified listing can contain rows from other forks. Read both fields
/// before filtering. An unqualified listing asks GitHub for numbers only.
#[verifier::prophetic]
pub open spec fn listed_head<'a,T:'a,F:Fn(&'a T,&'static str) -> Option<&'a str>>(
    row:&'a T, owner:Option<&str>, branch:&str, text:F, out:Result<bool,&'static str>,
) -> bool {
    match owner {
        None => out == Ok(true),
        Some(requested) => exists|login:Option<&'a str>|
            #[trigger] text.ensures((row,"/headRepositoryOwner/login"),login) &&
            match login {
                None => out == Err("invalid remote field /headRepositoryOwner/login"),
                Some(who) => exists|name:Option<&'a str>|
                    #[trigger] text.ensures((row,"/headRefName"),name) &&
                    match name {
                        None => out == Err("invalid remote field /headRefName"),
                        Some(actual) => out == Ok(who@ == requested@ && actual@ == branch@),
                    },
            },
    }
}

fn listed_match<'a,T:'a,F:Fn(&'a T,&'static str) -> Option<&'a str>>(
    row:&'a T, owner:Option<&str>, branch:&str, text:F,
) -> (out:Result<bool,&'static str>)
    requires owner.is_some() ==> text.requires((row,"/headRepositoryOwner/login")),
        forall|who:&'a str| owner.is_some() &&
            #[trigger] text.ensures((row,"/headRepositoryOwner/login"),Some(who)) ==>
            text.requires((row,"/headRefName")),
    ensures listed_head(row,owner,branch,text,out),
{
    let Some(requested) = owner else { return Ok(true); };
    let login = text(row,"/headRepositoryOwner/login");
    assert(text.ensures((row,"/headRepositoryOwner/login"),login));
    let Some(who) = login else { return Err("invalid remote field /headRepositoryOwner/login"); };
    let name = text(row,"/headRefName");
    assert(text.ensures((row,"/headRefName"),name));
    let Some(actual) = name else { return Err("invalid remote field /headRefName"); };
    Ok(matching_head(who,requested,actual,branch))
}

#[verifier::prophetic]
pub open spec fn candidate_rows<'a,T:'a,F,N>(
    rows:Seq<T>, owner:Option<&str>, branch:&str, text:F, number:N,
    count:nat, selected:Option<u64>, out:Result<OpenCandidate,&'static str>,
) -> bool
    where F:Fn(&'a T,&'static str) -> Option<&'a str>, N:Fn(&'a T,&'static str) -> Option<u64>,
    decreases rows.len(),
{
    if rows.len() == 0 { out == candidate_result(count,selected) }
    else {
        exists|matched:Result<bool,&'static str>|
            #[trigger] listed_head(&rows[0],owner,branch,text,matched) &&
            match matched {
                Err(e) => out == Err(e),
                Ok(false) => candidate_rows(rows.skip(1),owner,branch,text,number,count,selected,out),
                Ok(true) => exists|n:Option<u64>| #[trigger] number.ensures((&rows[0],"number"),n)
                    && candidate_rows(rows.skip(1),owner,branch,text,number,count+1,n,out),
            }
    }
}

/// Defer ambiguity and number validation until all rows have been decoded.
/// Neither the count nor the selected PR changes on an unrelated row.
pub(crate) fn select_open<'a,T:'a,F,N>(
    list:Option<&'a [T]>, owner:Option<&str>, branch:&str, text:F, number:N,
) -> (out:Result<OpenCandidate,&'static str>)
    where F:Fn(&'a T,&'static str) -> Option<&'a str> + Copy, N:Fn(&'a T,&'static str) -> Option<u64>,
    requires
        forall|row:&'a T,key:&'static str| owner.is_some() ==> text.requires((row,key)),
        forall|row:&'a T| #[trigger] listed_head(row,owner,branch,text,Ok(true)) ==> number.requires((row,"number")),
    ensures match list {
        None => out == Err("invalid PR list"),
        Some(rows) => candidate_rows(rows@,owner,branch,text,number,0,None,out),
    },
{
    let Some(rows) = list else { return Err("invalid PR list"); };
    let mut i = 0;
    let mut count = 0;
    let mut selected = None;
    assert(rows@.skip(0) =~= rows@);
    while i < rows.len()
        invariant
            list == Some(rows), count <= i <= rows.len(),
            forall|row:&'a T,key:&'static str| owner.is_some() ==> text.requires((row,key)),
            forall|row:&'a T| #[trigger] listed_head(row,owner,branch,text,Ok(true)) ==> number.requires((row,"number")),
            forall|end:Result<OpenCandidate,&'static str>|
                #[trigger] candidate_rows(rows@.skip(i as int),owner,branch,text,number,count as nat,selected,end)
                ==> candidate_rows(rows@,owner,branch,text,number,0,None,end),
        decreases rows.len() - i,
    {
        let ghost rest = rows@.skip(i as int);
        let ghost prior = (count,selected);
        let row = &rows[i];
        let matched = listed_match(row,owner,branch,text);
        assert(listed_head(&rest[0],owner,branch,text,matched));
        match matched {
            Err(e) => {
                assert(candidate_rows(rest,owner,branch,text,number,count as nat,selected,Err(e)));
                return Err(e);
            },
            Ok(false) => {},
            Ok(true) => {
                count += 1;
                selected = number(row,"number");
                assert(number.ensures((&rest[0],"number"),selected));
            },
        }
        assert(rest.skip(1) =~= rows@.skip(i + 1));
        assert forall|end:Result<OpenCandidate,&'static str>|
            #[trigger] candidate_rows(rows@.skip(i + 1),owner,branch,text,number,count as nat,selected,end)
            implies candidate_rows(rows@,owner,branch,text,number,0,None,end) by {
            assert(candidate_rows(rest,owner,branch,text,number,prior.0 as nat,prior.1,end));
        }
        i += 1;
    }
    let result = open_candidate(count,selected);
    assert(candidate_rows(rows@.skip(i as int),owner,branch,text,number,count as nat,selected,result));
    result
}

/// Only the create arm may submit a write. Preserve its number or the
/// original error. Fork writes must disable maintainer edits. Reuse returns
/// the selected identity without a write.
pub(crate) fn materialize_open<E, C: FnOnce(bool) -> Result<u64, E>>(
    choice: OpenCandidate, same_repository: bool, create: C,
)
    -> (result: Result<(u64, &'static str), E>)
    requires choice == OpenCandidate::Create ==> create.requires((!same_repository,)),
    ensures match choice {
        OpenCandidate::Reuse(n) => result == Ok::<(u64, &'static str), E>((n, "existing")),
        OpenCandidate::Create => {
            exists|restrict: bool, reply: Result<u64, E>| #[trigger] create.ensures((restrict,), reply)
                && restrict == !same_repository && result == match reply {
                    Ok(n) => Ok::<(u64, &'static str), E>((n, "opened")),
                    Err(e) => Err::<(u64, &'static str), E>(e),
                }
        },
    },
{
    match choice {
        OpenCandidate::Reuse(n) => Ok((n, "existing")),
        OpenCandidate::Create => {
            let reply = create(!same_repository);
            assert(create.ensures((!same_repository,), reply));
            match reply {
                Ok(n) => Ok((n, "opened")),
                Err(e) => Err(e),
            }
        }
    }
}

pub(crate) enum OpenReadback { Preserve, Publish, EvaluateMerge }

/// A non-draft receipt hands off to the protected watcher. It reads live
/// requirements before deciding checks or requesting a merge.
pub(crate) fn open_readback(accepted: bool, watch: bool, draft: bool, mergeable: &str, outcome: &str)
    -> (next: OpenReadback)
    ensures next == if !accepted { OpenReadback::Preserve }
        else if watch && !draft { OpenReadback::Publish }
        else if mergeable@ == "CONFLICTING"@ && outcome@ == "failed"@ { OpenReadback::Preserve }
        else { OpenReadback::EvaluateMerge },
{
    if !accepted { OpenReadback::Preserve }
    else if watch && !draft { OpenReadback::Publish }
    else if same_text(mergeable, "CONFLICTING") && same_text(outcome, "failed") {
        OpenReadback::Preserve
    } else { OpenReadback::EvaluateMerge }
}

/// A qualified source selects only its owner's requested branch from the base repository list.
pub fn matching_head(owner: &str, requested_owner: &str, branch: &str, requested_branch: &str)
    -> (same: bool)
    ensures same == (owner@ == requested_owner@ && branch@ == requested_branch@),
{
    same_text(owner, requested_owner) && same_text(branch, requested_branch)
}

/// Caller has accepted the open PR readback for the requested source identity.
pub enum AutoMerge {
    Skip,
    Stale,
    Preserve,
    Queue,
    Request,
}

pub fn open_auto_merge(requested: bool, requested_draft: bool, observed_draft: bool,
    requested_head: &str, live_head: &str, pr_head: &str, outcome: &str) -> (action: AutoMerge)
    ensures action == (if !requested || requested_draft || observed_draft { AutoMerge::Skip }
        else if requested_head@ != live_head@ || requested_head@ != pr_head@ { AutoMerge::Stale }
        else if outcome@ == "passed"@ { AutoMerge::Request }
        else if outcome@ == "pending"@ { AutoMerge::Queue }
        else { AutoMerge::Preserve }),
{
    if !requested || requested_draft || observed_draft {
        AutoMerge::Skip
    } else if !same_text(requested_head, live_head) || !same_text(requested_head, pr_head) {
        AutoMerge::Stale
    } else if same_text(outcome, "passed") {
        AutoMerge::Request
    } else if same_text(outcome, "pending") {
        AutoMerge::Queue
    } else {
        AutoMerge::Preserve
    }
}

/// True publishes opened/existing. False preserves the terminal or stale snapshot.
pub fn accept_open_readback(branch: &str, requested_branch: &str, repo: &str, requested_repo: &str,
    outcome: &str, state: &str, requested_draft: bool, draft: bool)
    -> (decision: Result<bool, &'static str>)
    ensures
        match decision {
            Ok(accept) => branch@ == requested_branch@ && repo@ == requested_repo@ &&
                if outcome@ == "stale"@ || outcome@ == "closed"@ || outcome@ == "conflict"@ { !accept }
                else { accept && state@ == "OPEN"@ && (!requested_draft || draft) },
            Err(message) => if branch@ != requested_branch@ || repo@ != requested_repo@ {
                message@ == "PR head branch mismatch"@
            } else {
                outcome@ != "stale"@ && outcome@ != "closed"@ && outcome@ != "conflict"@ &&
                if state@ != "OPEN"@ {
                    message@ == "PR merged during open; creation result is no longer open"@
                } else {
                    requested_draft && !draft &&
                    message@ == "requested draft state not present; existing PR was preserved"@
                }
            },
        },
{
    if !same_text(branch, requested_branch) || !same_text(repo, requested_repo) {
        Err("PR head branch mismatch")
    } else if same_text(outcome, "stale") || same_text(outcome, "closed") || same_text(outcome, "conflict") {
        Ok(false)
    } else if !pull_request_open(state) {
        Err("PR merged during open; creation result is no longer open")
    } else if requested_draft && !draft {
        Err("requested draft state not present; existing PR was preserved")
    } else {
        Ok(true)
    }
}

/// An already failed or conflicting PR takes precedence over base movement.
pub fn report_base_change(state: &str, previous_head: &str, next_head: &str,
    previous_base: &str, next_base: &str, outcome: &str) -> (changed: bool)
    ensures changed == (state@ == "OPEN"@ && previous_head@ == next_head@ && previous_base@ != next_base@
                        && outcome@ != "conflict"@ && outcome@ != "failed"@),
{
    same_text(state, "OPEN") && same_text(previous_head, next_head) && !same_text(previous_base, next_base)
        && !same_text(outcome, "conflict") && !same_text(outcome, "failed")
}

/// Absent enablement defaults to true. An explicit non-boolean is invalid.
/// A disabled registration need not supply a remote.
pub(crate) fn sync_remote<'a>(
    schema: Option<&str>, enabled: Option<Option<bool>>, remote: Option<(&'a str,bool)>,
) -> (out: Result<Option<&'a str>, &'static str>)
    ensures out == if schema.is_none() || schema.unwrap()@ != "chrono-worktree-config/v3"@ {
        Err("unsupported worktree registration")
    } else if enabled == Some(None) { Err("invalid sync_default_branch") }
    else if enabled == Some(Some(false)) { Ok(None) }
    else { match remote {
        None => Err("invalid remote field /remote"),
        Some((name, true)) => Ok(Some(name)),
        _ => Err("invalid registered remote"),
    } },
{
    match schema {
        Some(s) if same_text(s, "chrono-worktree-config/v3") => {},
        _ => return Err("unsupported worktree registration"),
    }
    match enabled {
        Some(None) => return Err("invalid sync_default_branch"),
        Some(Some(false)) => return Ok(None),
        _ => {},
    }
    match remote {
        None => Err("invalid remote field /remote"),
        Some((name, true)) => Ok(Some(name)),
        _ => Err("invalid registered remote"),
    }
}

/// The adapter compares the first parsed GitHub repository ignoring ASCII case.
/// Even a matching first fetch URL cannot authorize an ambiguous remote.
pub(crate) fn sync_program<'a>(first_matches: bool, extra: bool, configured: Option<&'a str>)
    -> (program: Option<&'a str>)
    ensures program == if first_matches && !extra {
        match configured { Some(p) => Some(p), None => Some("chrono-worktree") }
    } else { None },
{
    if !first_matches || extra { return None; }
    match configured { Some(p) => Some(p), None => Some("chrono-worktree") }
}

pub(crate) fn sync_command(root: &str, api: u64, bytes: usize)
    -> (plan: ([String;3],u64,usize))
    ensures plan.0@[0]@ == "sync-default"@, plan.0@[1]@ == "--host-root"@,
        plan.0@[2]@ == root@, plan.1 == api, plan.2 == bytes,
{
    (["sync-default".to_string(), "--host-root".to_string(), root.to_string()], api, bytes)
}

/// The JSON adapter supplies trimmed strings and retains the full original reply.
pub(crate) fn sync_report(status: Option<&str>, reason: Option<&str>)
    -> (out: Result<(), &'static str>)
    ensures out == if status.is_none() || status.unwrap()@.len() == 0 {
        Err("invalid default_branch_sync.status")
    } else if reason.is_none() || reason.unwrap()@.len() == 0 {
        Err("invalid default_branch_sync.reason")
    } else { Ok(()) },
{
    match status {
        Some(s) if !s.is_empty() => {},
        _ => return Err("invalid default_branch_sync.status"),
    }
    match reason {
        Some(r) if !r.is_empty() => Ok(()),
        _ => Err("invalid default_branch_sync.reason"),
    }
}

/// REST observations are bound to the requested number and repository before
/// their head can supersede the caller's pinned head.
pub(crate) fn merge_head<'a>(
    requested: u64, observed: Option<u64>, repository: &str, name: Option<&str>, head: Option<&'a str>,
) -> (out: Result<&'a str, &'static str>)
    ensures out == if observed != Some(requested) {
        Err("unexpected repository or pull request number")
    } else if name.is_none() { Err("invalid remote field /base/repo/full_name") }
    else if name.unwrap()@ != repository@ { Err("unexpected repository or pull request number") }
    else { match head {
        None => Err("invalid remote field /head/sha"),
        Some(id) if sha_format(id.spec_bytes()) => Ok(id),
        _ => Err("invalid observed head"),
    } },
{
    if observed != Some(requested) { return Err("unexpected repository or pull request number"); }
    let Some(repo) = name else { return Err("invalid remote field /base/repo/full_name"); };
    if !same_text(repo, repository) { return Err("unexpected repository or pull request number"); }
    match head {
        None => Err("invalid remote field /head/sha"),
        Some(id) if valid_sha_text(id) => Ok(id),
        _ => Err("invalid observed head"),
    }
}

/// REST can supply a speculative merge SHA while open. Only an actual merge
/// requires and publishes its commit, even if the pinned head also changed.
pub(crate) fn merge_result<'a>(state: &str, merged: Option<bool>, oid: Option<&'a str>)
    -> (out: Result<(&'static str, Option<&'a str>), &'static str>)
    ensures out == if merged.is_none() { Err("missing merged flag") }
    else if state@ == "open"@ && !merged.unwrap() { Ok(("OPEN", None)) }
    else if state@ != "closed"@ { Err("inconsistent pull request merge state") }
    else if !merged.unwrap() { Ok(("CLOSED", None)) }
    else { match oid {
        None => Err("invalid remote field /merge_commit_sha"),
        Some(id) if sha_format(id.spec_bytes()) => Ok(("MERGED", Some(id))),
        _ => Err("invalid pull request merge commit"),
    } },
{
    let Some(flag) = merged else { return Err("missing merged flag"); };
    let Some(label) = merge_state(state, flag) else {
        return Err("inconsistent pull request merge state");
    };
    if !flag { return Ok((label, None)); }
    match oid {
        None => Err("invalid remote field /merge_commit_sha"),
        Some(id) if valid_sha_text(id) => Ok((label, Some(id))),
        _ => Err("invalid pull request merge commit"),
    }
}

pub(crate) struct MergeAction {
    pub(crate) outcome: &'static str,
    pub(crate) clear_reminder: bool,
    pub(crate) pending: bool,
    pub(crate) sync: bool,
}

/// Only a validated GitHub default branch is eligible for local synchronization.
pub(crate) fn merge_action(
    expected: Option<&str>, head: &str, state: &str, merged: bool,
    base: &str, default: Option<(&str,bool)>, host: bool, ci: bool,
) -> (action: MergeAction)
    ensures action.outcome@ == if expected.is_some() && expected.unwrap()@ != head@ { "stale"@ }
        else if state@ == "open"@ { "pending"@ }
        else if merged { "passed"@ } else { "closed"@ },
        action.clear_reminder == (state@ == "closed"@),
        action.pending == (action.outcome@ == "pending"@),
        action.sync == (action.outcome@ == "passed"@ && host && !ci && match default {
            Some((name, true)) => name@ == base@,
            _ => false,
        }),
{
    let pinned = open_expected_head(expected, head);
    let outcome = merge_observation(observed_head_is_stale(head, pinned), same_text(state, "open"), merged);
    let sync = match default {
        Some((name, true)) => sync_after_merge(outcome, base, name, host, ci),
        _ => false,
    };
    MergeAction {
        outcome,
        clear_reminder: same_text(state, "closed"),
        pending: same_text(outcome, "pending"),
        sync,
    }
}

/// Elapsed wall time is already counted against the deadline. Only a shorter
/// wait (including a virtual wait) consumes additional budget.
pub(crate) fn wait_charge(requested: u64, elapsed: u128) -> (extra: u64)
    ensures extra as int == if elapsed < requested { requested - elapsed } else { 0 },
{
    if elapsed < requested as u128 { requested - elapsed as u64 } else { 0 }
}

/// A late wakeup cancels a planned read. Only a permitted read increments
/// the counter and reduces retained history to the initial receipt.
pub(crate) fn readback_step(planned: bool, unlimited: bool, elapsed: u128, budget: u128, count: u64)
    -> (step: Option<(u64,usize)>)
    ensures step == if planned && (unlimited || elapsed < budget) {
        Some((if count == u64::MAX { count } else { (count + 1) as u64 }, 1usize))
    } else { None },
{
    if !planned || (!unlimited && elapsed >= budget) { return None; }
    let next = if count == u64::MAX { count } else { count + 1 };
    Some((next, 1))
}

/// An open pull request remains pending until GitHub reports its merge.
pub fn merge_observation(stale: bool, open: bool, merged: bool) -> (outcome: &'static str)
    ensures outcome@ == (if stale { "stale"@ } else if open { "pending"@ }
        else if merged { "passed"@ } else { "closed"@ }),
{
    if stale { "stale" } else if open { "pending" } else if merged { "passed" } else { "closed" }
}

/// The caller validates the PR identity, merge SHA and GitHub default branch first.
pub fn sync_after_merge(outcome: &str, base: &str, default: &str, host_repo: bool, ci: bool)
    -> (sync: bool)
    ensures sync == (outcome@ == "passed"@ && base@ == default@ && host_repo && !ci),
{
    same_text(outcome, "passed") && same_text(base, default) && host_repo && !ci
}

pub fn outcome_exit(outcome: &str) -> (code: u8)
    ensures code == (if outcome@ == "opened"@ || outcome@ == "existing"@ || outcome@ == "passed"@ { 0u8 }
        else if outcome@ == "failed"@ || outcome@ == "closed"@ || outcome@ == "conflict"@ { 1 }
        else if outcome@ == "pending"@ || outcome@ == "changed"@ { 3 }
        else if outcome@ == "stale"@ { 4 } else { 2 }),
{
    if same_text(outcome, "opened") || same_text(outcome, "existing") || same_text(outcome, "passed") { 0 }
    else if same_text(outcome, "failed") || same_text(outcome, "closed") || same_text(outcome, "conflict") { 1 }
    else if same_text(outcome, "pending") || same_text(outcome, "changed") { 3 }
    else if same_text(outcome, "stale") { 4 } else { 2 }
}

/// SQLite supplies signed Unix seconds for the observed creation time.
pub fn reminder_deadline(created: i64) -> (deadline: Option<i64>)
    ensures match deadline {
        Some(value) => value as int == created as int + 30 * 24 * 60 * 60,
        None => created as int + 30 * 24 * 60 * 60 > i64::MAX,
    }
{
    created.checked_add(30 * 24 * 60 * 60)
}

pub fn reminder_expired(deadline: i64, now: i64) -> (expired: bool)
    ensures expired == (deadline <= now),
{
    deadline <= now
}

// The pinned verifier specifies standard String equality on character sequences.
pub(crate) fn same_text(left: &str, right: &str) -> (same: bool)
    ensures same <==> left@ == right@,
{
    left.to_string() == right.to_string()
}

#[cfg_attr(not(verus_keep_ghost), derive(Clone, Copy, Debug, PartialEq, Eq))]
pub enum CheckClass {
    Passed,
    Pending,
    Failed,
    Unknown,
}

#[cfg_attr(not(verus_keep_ghost), derive(Clone, Copy, Debug, PartialEq, Eq))]
pub enum SnapshotOutcome {
    Stale,
    Closed,
    Failed,
    Pending,
    Passed,
    Unknown,
}

pub open spec fn check_class_spec(state: Seq<char>) -> CheckClass {
    if state == "SUCCESS"@ {
        CheckClass::Passed
    } else if state == "MISSING"@ || state == "QUEUED"@
        || state == "IN_PROGRESS"@ || state == "WAITING"@
        || state == "REQUESTED"@ || state == "PENDING"@ || state == "EXPECTED"@ {
        CheckClass::Pending
    } else if state == "FAILURE"@ || state == "ERROR"@
        || state == "CANCELLED"@ || state == "TIMED_OUT"@
        || state == "ACTION_REQUIRED"@ || state == "STARTUP_FAILURE"@
        || state == "STALE"@ || state == "NEUTRAL"@ || state == "SKIPPED"@ {
        CheckClass::Failed
    } else {
        CheckClass::Unknown
    }
}

pub fn classify_check(state: &str) -> (class: CheckClass)
    ensures class == check_class_spec(state@),
{
    if same_text(state, "SUCCESS") {
        CheckClass::Passed
    } else if same_text(state, "MISSING")
        || same_text(state, "QUEUED")
        || same_text(state, "IN_PROGRESS")
        || same_text(state, "WAITING")
        || same_text(state, "REQUESTED")
        || same_text(state, "PENDING")
        || same_text(state, "EXPECTED") {
        CheckClass::Pending
    } else if same_text(state, "FAILURE")
        || same_text(state, "ERROR")
        || same_text(state, "CANCELLED")
        || same_text(state, "TIMED_OUT")
        || same_text(state, "ACTION_REQUIRED")
        || same_text(state, "STARTUP_FAILURE")
        || same_text(state, "STALE")
        || same_text(state, "NEUTRAL")
        || same_text(state, "SKIPPED") {
        CheckClass::Failed
    } else {
        CheckClass::Unknown
    }
}

pub fn check_class_label(class: CheckClass) -> (label: &'static str)
    ensures label@ == match class {
        CheckClass::Passed => "passed"@,
        CheckClass::Pending => "pending"@,
        CheckClass::Failed => "failed"@,
        CheckClass::Unknown => "unknown"@,
    },
{
    match class {
        CheckClass::Passed => "passed",
        CheckClass::Pending => "pending",
        CheckClass::Failed => "failed",
        CheckClass::Unknown => "unknown",
    }
}

/// PR 快照只接受 provider 返回的完整小写 40 位提交 SHA。
#[verifier::inline]
pub open spec fn sha_byte(byte: u8) -> bool {
    48 <= byte <= 57 || 97 <= byte <= 102
}

pub open spec fn sha_format(bytes: Seq<u8>) -> bool {
    bytes.len() == 40
        && forall|i: int| 0 <= i < bytes.len() ==> sha_byte(#[trigger] bytes[i])
}

pub fn valid_sha(bytes: &[u8]) -> (valid: bool)
    ensures valid == sha_format(bytes@),
{
    if bytes.len() != 40 {
        return false;
    }
    let mut i = 0;
    while i < bytes.len()
        invariant
            0 <= i <= bytes.len(),
            bytes.len() == 40,
            forall|j: int| 0 <= j < i ==> sha_byte(#[trigger] bytes[j]),
        decreases bytes.len() - i,
    {
        let byte = bytes[i];
        if !((48 <= byte && byte <= 57) || (97 <= byte && byte <= 102)) {
            return false;
        }
        i += 1;
    }
    true
}

pub fn valid_sha_text(text: &str) -> (valid: bool)
    ensures valid == sha_format(text.spec_bytes()),
{
    valid_sha(text.as_bytes())
}

pub open spec fn pr_state_spec(state: Seq<char>) -> bool {
    state == "OPEN"@ || state == "CLOSED"@ || state == "MERGED"@
}

pub fn valid_pr_state(state: &str) -> (valid: bool)
    ensures valid == pr_state_spec(state@),
{
    same_text(state, "OPEN")
        || same_text(state, "CLOSED")
        || same_text(state, "MERGED")
}

pub open spec fn selected_commits<'a>(
    state: &str, pr_base: &'a str, pr_head: &'a str,
    live_base: Option<&'a str>, live_head: Option<&'a str>,
) -> Result<(&'a str, &'a str), &'static str> {
    if state@ != "OPEN"@ { Ok((pr_base, pr_head)) }
    else { match (live_base, live_head) {
        (None, _) => Err("invalid remote field /baseRef/target/oid"),
        (_, None) => Err("invalid remote field /headRef/target/oid"),
        (Some(base), Some(head)) => if sha_format(base.spec_bytes()) && sha_format(head.spec_bytes()) {
            Ok((base, head))
        } else { Err("invalid live branch SHA") },
    }}
}

/// GitHub may retain the PR's recorded base after the branch moves. Open PRs
/// use the live refs, and terminal PRs retain their recorded OIDs.
pub fn snapshot_branch_oids<'a>(
    state: &str, pr_base: &'a str, pr_head: &'a str,
    live_base: Option<&'a str>, live_head: Option<&'a str>,
) -> (selected: Result<(&'a str, &'a str), &'static str>)
    ensures selected == selected_commits(state, pr_base, pr_head, live_base, live_head), match selected {
        Ok((base, head)) => if state@ == "OPEN"@ {
            live_base == Some(base) && live_head == Some(head)
                && sha_format(base.spec_bytes()) && sha_format(head.spec_bytes())
        } else { base == pr_base && head == pr_head },
        Err(error) => state@ == "OPEN"@ && match (live_base, live_head) {
            (None, _) => error@ == "invalid remote field /baseRef/target/oid"@,
            (Some(_), None) => error@ == "invalid remote field /headRef/target/oid"@,
            (Some(base), Some(head)) => error@ == "invalid live branch SHA"@
                && (!sha_format(base.spec_bytes()) || !sha_format(head.spec_bytes())),
        },
    },
{
    if !pull_request_open(state) {
        return Ok((pr_base, pr_head));
    }
    let base = match live_base {
        Some(base) => base,
        None => return Err("invalid remote field /baseRef/target/oid"),
    };
    let head = match live_head {
        Some(head) => head,
        None => return Err("invalid remote field /headRef/target/oid"),
    };
    if !valid_sha_text(base) || !valid_sha_text(head) {
        return Err("invalid live branch SHA");
    }
    Ok((base, head))
}

pub open spec fn snapshot_outcome_spec(
    stale: bool, closed: bool, failed: bool, pending: bool,
) -> SnapshotOutcome {
    if stale {
        SnapshotOutcome::Stale
    } else if closed {
        SnapshotOutcome::Closed
    } else if failed {
        SnapshotOutcome::Failed
    } else if pending {
        SnapshotOutcome::Pending
    } else {
        SnapshotOutcome::Passed
    }
}

pub fn refresh_app_token(creating: bool, has_repository_token: bool) -> (refresh: bool)
    ensures refresh == (creating || has_repository_token),
{
    creating || has_repository_token
}

pub fn opened_or_existing(outcome: &str) -> (accepted: bool)
    ensures accepted == (outcome@ == "opened"@ || outcome@ == "existing"@),
{
    same_text(outcome, "opened") || same_text(outcome, "existing")
}

pub fn open_expected_head<'a>(requested: Option<&'a str>, remote: &'a str) -> (head: &'a str)
    ensures match requested { Some(sha) => head@ == sha@, None => head@ == remote@ },
{
    match requested { Some(sha) => sha, None => remote }
}

pub fn observed_head_is_stale(observed: &str, expected: &str) -> (stale: bool)
    ensures stale == (observed@ != expected@),
{ !same_text(observed, expected) }

pub fn status_base<'a>(configured: &'a str, requested: Option<&'a str>) -> (base: &'a str)
    ensures base@ == (match requested { Some(target) => target@, None => configured@ }),
{
    match requested {
        Some(target) => target,
        None => configured,
    }
}

pub fn pull_request_closed(state: &str) -> (closed: bool)
    ensures closed == (state@ == "CLOSED"@),
{ same_text(state, "CLOSED") }

pub fn pull_request_open(state: &str) -> (open: bool)
    ensures open == (state@ == "OPEN"@),
{ same_text(state, "OPEN") }

pub fn open_conflict(state: &str, mergeable: &str, allow_conflict: bool) -> (conflict: bool)
    ensures conflict == (!allow_conflict && state@ == "OPEN"@ && mergeable@ == "CONFLICTING"@),
{
    !allow_conflict && same_text(state, "OPEN") && same_text(mergeable, "CONFLICTING")
}

pub fn snapshot_outcome(stale: bool, closed: bool, failed: bool, pending: bool)
    -> (outcome: SnapshotOutcome)
    ensures outcome == snapshot_outcome_spec(stale, closed, failed, pending),
{
    if stale {
        SnapshotOutcome::Stale
    } else if closed {
        SnapshotOutcome::Closed
    } else if failed {
        SnapshotOutcome::Failed
    } else if pending {
        SnapshotOutcome::Pending
    } else {
        SnapshotOutcome::Passed
    }
}

pub fn snapshot_outcome_label(outcome: SnapshotOutcome) -> (label: &'static str)
    ensures label@ == match outcome {
        SnapshotOutcome::Stale => "stale"@,
        SnapshotOutcome::Closed => "closed"@,
        SnapshotOutcome::Failed => "failed"@,
        SnapshotOutcome::Pending => "pending"@,
        SnapshotOutcome::Passed => "passed"@,
        SnapshotOutcome::Unknown => "unknown"@,
    },
{
    match outcome {
        SnapshotOutcome::Stale => "stale",
        SnapshotOutcome::Closed => "closed",
        SnapshotOutcome::Failed => "failed",
        SnapshotOutcome::Pending => "pending",
        SnapshotOutcome::Passed => "passed",
        SnapshotOutcome::Unknown => "unknown",
    }
}

pub fn matches_pr_number(observed: Option<u64>, number: u64) -> (matches: bool)
    ensures matches == (observed == Some(number)),
{
    match observed {
        Some(candidate) => candidate == number,
        None => false,
    }
}

pub fn positive_id(observed: Option<u64>) -> (id: Option<u64>)
    ensures id == (match observed { Some(n) if n > 0 => Some(n), _ => None }),
{
    match observed {
        Some(n) if n > 0 => Some(n),
        _ => None,
    }
}

pub fn repository_envelope(object: bool, errors: bool) -> (accepted: bool)
    ensures accepted == (object && !errors),
{
    object && !errors
}

pub fn graphql_errors(null: bool, count: Option<usize>) -> (errors: bool)
    ensures errors == (!null && count != Some(0usize)),
{
    !null && !matches!(count, Some(0))
}

pub open spec fn source_name(bytes: Seq<u8>) -> bool {
    exists|i: int| 0 < i && i + 1 < bytes.len()
        && (#[trigger] bytes[i]) == 47
        && forall|j: int| 0 <= j < bytes.len() && i != j ==> (#[trigger] bytes[j]) != 47
}

pub fn head_repository_name(bytes: &[u8]) -> (accepted: bool)
    ensures accepted == source_name(bytes@),
{
    let mut slash = bytes.len();
    let mut i = 0;
    while i < bytes.len()
        invariant
            i <= bytes.len(),
            slash < i || slash == bytes.len(),
            slash < i ==> bytes@[slash as int] == 47 && 0 < slash && slash + 1 < bytes.len(),
            forall|j: int| 0 <= j < i && j != slash ==> (#[trigger] bytes@[j]) != 47,
        decreases bytes.len() - i,
    {
        if bytes[i] == 47 {
            if slash < i {
                assert(bytes@[slash as int] == 47 && bytes@[i as int] == 47);
                return false;
            }
            if i == 0 || i + 1 == bytes.len() {
                return false;
            }
            slash = i;
        }
        i += 1;
    }
    if slash < bytes.len() {
        assert(bytes@[slash as int] == 47);
        true
    } else {
        false
    }
}

pub open spec fn base_and_mergeability(base: &str, mergeable: &str) -> bool {
    sha_format(base.spec_bytes()) && (mergeable@ == "MERGEABLE"@
        || mergeable@ == "CONFLICTING"@ || mergeable@ == "UNKNOWN"@)
}

pub fn valid_base_and_mergeability(base: &str, mergeable: &str) -> (accepted: bool)
    ensures accepted == base_and_mergeability(base, mergeable),
{
    valid_sha_text(base) && (same_text(mergeable, "MERGEABLE")
        || same_text(mergeable, "CONFLICTING") || same_text(mergeable, "UNKNOWN"))
}

pub fn complete_check_page(has_next: Option<bool>) -> (complete: bool)
    ensures complete == (has_next == Some(false)),
{
    matches!(has_next, Some(false))
}

pub fn page_count_agrees(collected: usize, advertised: u64, more: bool) -> (valid: bool)
    ensures valid == if more { 0 < collected < advertised } else { collected == advertised },
{
    if more { collected > 0 && (collected as u64) < advertised } else { collected as u64 == advertised }
}

pub enum CheckContext { Run, Status, Unknown }

pub fn check_context(kind: &str) -> (context: CheckContext)
    ensures context == (if kind@ == "CheckRun"@ { CheckContext::Run }
        else if kind@ == "StatusContext"@ { CheckContext::Status }
        else { CheckContext::Unknown }),
{
    if same_text(kind, "CheckRun") { CheckContext::Run }
    else if same_text(kind, "StatusContext") { CheckContext::Status }
    else { CheckContext::Unknown }
}

pub fn new_check_id(known: Option<u64>) -> (fresh: bool)
    ensures fresh == known.is_none(),
{
    known.is_none()
}

pub fn nonempty_latest_ids(ids: &[u64]) -> (nonempty: bool)
    ensures nonempty == (ids@.len() > 0),
{
    ids.len() > 0
}

pub fn nonempty_check_name(name: &str) -> (nonempty: bool)
    ensures nonempty == (name@.len() > 0),
{
    !name.is_empty()
}

pub enum CheckRunState { Completed, Pending, PendingWithConclusion, Unknown }

pub fn check_run_state(status: &str, explicit_null: bool) -> (state: CheckRunState)
    ensures state == (
        if status@ == "COMPLETED"@ { CheckRunState::Completed }
        else if check_class_spec(status@) == CheckClass::Pending
            && status@ != "MISSING"@ && status@ != "EXPECTED"@ {
            if explicit_null { CheckRunState::Pending } else { CheckRunState::PendingWithConclusion }
        } else { CheckRunState::Unknown }
    ),
{
    if completed_check(status) { CheckRunState::Completed }
    else if pending_check_status(status) {
        if explicit_null { CheckRunState::Pending } else { CheckRunState::PendingWithConclusion }
    } else { CheckRunState::Unknown }
}

pub fn completed_check(status: &str) -> (completed: bool)
    ensures completed == (status@ == "COMPLETED"@),
{
    same_text(status, "COMPLETED")
}

pub fn supported_run_conclusion(conclusion: &str) -> (accepted: bool)
    ensures accepted == (check_class_spec(conclusion@) == CheckClass::Passed
        || (check_class_spec(conclusion@) == CheckClass::Failed && conclusion@ != "ERROR"@)),
{
    match classify_check(conclusion) {
        CheckClass::Passed => true,
        CheckClass::Failed => !same_text(conclusion, "ERROR"),
        _ => false,
    }
}

pub fn pending_check_status(status: &str) -> (accepted: bool)
    ensures accepted == (check_class_spec(status@) == CheckClass::Pending
        && status@ != "MISSING"@ && status@ != "EXPECTED"@),
{
    match classify_check(status) {
        CheckClass::Pending => !same_text(status, "MISSING") && !same_text(status, "EXPECTED"),
        _ => false,
    }
}

pub open spec fn commit_state(state:Seq<char>) -> bool {
    state == "SUCCESS"@ || state == "FAILURE"@ || state == "ERROR"@
        || state == "PENDING"@ || state == "EXPECTED"@
}

pub fn supported_commit_status(state: &str) -> (accepted: bool)
    ensures accepted == commit_state(state@),
{
    same_text(state, "SUCCESS") || same_text(state, "FAILURE") || same_text(state, "ERROR")
        || same_text(state, "PENDING") || same_text(state, "EXPECTED")
}

pub fn canonical_set_equal(left: &[u64], right: &[u64]) -> (equal: bool)
    ensures equal == (left@ == right@),
{
    if left.len() != right.len() {
        return false;
    }
    let mut i = 0;
    while i < left.len()
        invariant
            i <= left.len(), left.len() == right.len(),
            forall|j: int| 0 <= j < i ==> (#[trigger] left@[j]) == right@[j],
        decreases left.len() - i,
    {
        if left[i] != right[i] {
            return false;
        }
        i += 1;
    }
    assert(left@ =~= right@);
    true
}

pub fn contains_check_id(ids: &[u64], id: u64) -> (present: bool)
    ensures present == (exists|i: int| 0 <= i < ids@.len() && (#[trigger] ids@[i]) == id),
{
    let mut i = 0;
    while i < ids.len()
        invariant
            i <= ids.len(),
            forall|j: int| 0 <= j < i ==> (#[trigger] ids@[j]) != id,
        decreases ids.len() - i,
    {
        if ids[i] == id {
            return true;
        }
        i += 1;
    }
    false
}

pub open spec fn latest_result(
    ids: Seq<u64>, id: u64, protected: bool, state: &str, total: Option<u64>, null_cursor: bool,
) -> Result<LatestCheck, &'static str> {
    if ids.len() > 0 {
        if exists|i: int| 0 <= i < ids.len() && (#[trigger] ids[i]) == id {
            Ok(LatestCheck::Current)
        } else { Ok(LatestCheck::Superseded) }
    } else if !protected || state@ != "OPEN"@ { Err("empty latest check set") }
    else if total != Some(0u64) || !null_cursor { Err("incomplete empty latest check page") }
    else { Ok(LatestCheck::Unresolved) }
}

/// Called after page completeness and ID validation. Only a protected open PR
/// can wait for a fully described empty suite.
pub(crate) fn latest_check(
    ids: &[u64], id: u64, protected: bool, state: &str, total: Option<u64>, null_cursor: bool,
) -> (result: Result<LatestCheck, &'static str>)
    ensures result == latest_result(ids@,id,protected,state,total,null_cursor),
{
    if nonempty_latest_ids(ids) {
        if contains_check_id(ids, id) { Ok(LatestCheck::Current) }
        else { Ok(LatestCheck::Superseded) }
    } else if !protected || !pull_request_open(state) {
        Err("empty latest check set")
    } else if !matches!(total, Some(0)) || !null_cursor {
        Err("incomplete empty latest check page")
    } else {
        Ok(LatestCheck::Unresolved)
    }
}

pub fn latest_members_belong(suite: u64, observed_suites: &[Option<u64>]) -> (complete: bool)
    ensures complete == (forall|i: int| 0 <= i < observed_suites@.len()
        ==> (#[trigger] observed_suites@[i]) == Some(suite)),
{
    let mut i = 0;
    while i < observed_suites.len()
        invariant
            i <= observed_suites.len(),
            forall|j: int| 0 <= j < i ==> (#[trigger] observed_suites@[j]) == Some(suite),
        decreases observed_suites.len() - i,
    {
        if !matches_pr_number(observed_suites[i], suite) {
            return false;
        }
        i += 1;
    }
    true
}

/// Branch protection permits an unspecified App or -1 for any source.
pub open spec fn binding_result(absent: bool, raw: Option<i64>, prior: Option<Option<u64>>)
    -> Result<Option<u64>, &'static str>
{
    let any = absent || raw == Some(-1i64);
    let id = if any { None } else { Some(raw.unwrap() as u64) };
    if !any && (raw.is_none() || raw.unwrap() <= 0) {
        Err("invalid required App ID")
    } else if prior.is_some() && prior.unwrap() != id {
        Err("conflicting required App IDs")
    } else { Ok(id) }
}

pub(crate) fn app_binding(absent: bool, raw: Option<i64>, prior: Option<Option<u64>>)
    -> (result: Result<Option<u64>, &'static str>)
    ensures result == binding_result(absent, raw, prior),
{
    let id = match raw {
        _ if absent => None,
        Some(-1) => None,
        Some(n) if n > 0 => Some(n as u64),
        _ => return Err("invalid required App ID"),
    };
    if matches!(prior, Some(previous) if previous != id) { return Err("conflicting required App IDs"); }
    Ok(id)
}

pub(crate) type AppBindings = std::collections::HashMap<String, Option<u64>>;
pub(crate) type Requirements = (Vec<String>, AppBindings);
type AppRow = (String, bool, Option<i64>);

/// One response can repeat a name. Remember even an unrestricted row until
/// all declarations have been checked, so a later restriction conflicts.
pub open spec fn prior_app(before: Map<Seq<char>, Option<u64>>, name: Seq<char>)
    -> Option<Option<u64>>
{
    if before.contains_key(name) { Some(before[name]) } else { None }
}

#[verifier::prophetic]
pub open spec fn binding_rows<R, F: Fn(&R) -> AppRow>(
    rows: Seq<R>, read: F, before: Map<Seq<char>, Option<u64>>,
    result: Result<Map<Seq<char>, Option<u64>>, &'static str>,
) -> bool
    decreases rows.len(),
{
    if rows.len() == 0 { result == Ok(before) }
    else {
        exists|row: AppRow| #[trigger] read.ensures((&rows[0],), row) &&
            match binding_result(row.1, row.2, prior_app(before, row.0@)) {
                Err(e) => result == Err(e),
                Ok(id) => binding_rows(rows.skip(1), read, before.insert(row.0@, id), result),
            }
    }
}

/// Read in response order. The first invalid or conflicting ID ends the scan.
pub(crate) fn app_bindings<R, F: Fn(&R) -> AppRow>(rows: &[R], read: F)
    -> (out: Result<AppBindings, &'static str>)
    requires forall|r: &R| read.requires((r,)),
    ensures
        out matches Ok(m) ==> hash_map_inv(&m),
        binding_rows(rows@, read, Map::empty(), match out {
            Ok(m) => Ok(m.deep_view()), Err(e) => Err(e),
        }),
{
    let mut apps = AppBindings::new();
    let mut i = 0;
    proof {
        reveal(vstd::laws_eq::obeys_deep_eq);
        assert(vstd::laws_eq::obeys_deep_eq::<String>());
        assert(apps@ == Map::<String, Option<u64>>::empty());
        reveal(vstd::std_specs::hash::hash_map_deep_view_impl);
        assert(apps.deep_view() =~= Map::empty());
        assert(rows@.skip(0) =~= rows@);
    }
    while i < rows.len()
        invariant
            i <= rows.len(), forall|r: &R| read.requires((r,)),
            hash_map_inv(&apps),
            vstd::laws_eq::obeys_deep_eq::<String>(),
            forall|end: Result<Map<Seq<char>, Option<u64>>, &'static str>|
                #[trigger] binding_rows(rows@.skip(i as int), read, apps.deep_view(), end)
                    ==> binding_rows(rows@, read, Map::empty(), end),
        decreases rows.len() - i,
    {
        let ghost rest = rows@.skip(i as int);
        let ghost before = apps.deep_view();
        let row = read(&rows[i]);
        assert(read.ensures((&rest[0],), row));
        let prior = match apps.get(&row.0) { Some(id) => Some(*id), None => None };
        assert(prior == prior_app(before, row.0@));
        let id = match app_binding(row.1, row.2, prior) {
            Err(e) => {
                assert(binding_rows(rest, read, before, Err(e)));
                return Err(e);
            },
            Ok(id) => id,
        };
        apps.insert(row.0, id);
        assert(rest.skip(1) =~= rows@.skip(i + 1));
        assert forall|end: Result<Map<Seq<char>, Option<u64>>, &'static str>|
            #[trigger] binding_rows(rows@.skip(i + 1), read, apps.deep_view(), end)
                implies binding_rows(rows@, read, Map::empty(), end) by {
            assert(binding_rows(rest, read, before, end));
        }
        i += 1;
    }
    assert(binding_rows(rows@.skip(i as int), read, apps.deep_view(), Ok(apps.deep_view())));
    Ok(apps)
}

pub open spec fn effective_app(apps: Map<Seq<char>, Option<u64>>, name: Seq<char>)
    -> Option<u64>
{
    if apps.contains_key(name) { apps[name] } else { None }
}

/// A context without a checks row and an explicit any-source row agree.
pub(crate) fn required_app(apps: &AppBindings, name: &str) -> (out: Option<u64>)
    requires hash_map_inv(apps),
    ensures out == effective_app(apps.deep_view(), name@),
{
    let found = apps.get(name);
    proof {
        use vstd::std_specs::borrow::BorrowSpec;
        use vstd::std_specs::cmp::PartialEqSpec;
        reveal(vstd::laws_eq::obeys_deep_eq);
        assert(vstd::laws_eq::obeys_deep_eq::<String>());
        broadcast use {vstd::map::group_map_lemmas, vstd::set::group_set_lemmas, Set::lemma_map_contains};
        reveal(vstd::std_specs::hash::hash_map_deep_view_impl);
        match found {
            Some(v) => {
                let stored = choose|k:String| #[trigger] apps@.contains_key(k)
                    && name.eq_spec(<String as BorrowSpec<str>>::borrow_spec(&k)) && apps@[k] == *v;
                assert(stored@ == name@);
                assert(apps.deep_view().contains_key(name@));
                let key = choose|k:String| apps@.contains_key(k) && #[trigger] k.deep_view() == name@;
                assert(key == stored);
            },
            None => {
                if apps.deep_view().contains_key(name@) {
                    let key = choose|k:String| apps@.contains_key(k) && #[trigger] k.deep_view() == name@;
                    assert(name.eq_spec(<String as BorrowSpec<str>>::borrow_spec(&key)));
                }
            },
        }
    }
    match found { Some(id) => *id, None => None }
}

/// Only an actual empty array can supply zero rows. Missing or unreadable
/// metadata must not turn a partial connection into a unique association.
pub(crate) fn project_association<'a,T:'a,R,P,U,B,F>(
    page:&'a T, rows:R, field:P, number:U, flag:B, text:F,
) -> (out:Association<'a>)
    where R:FnOnce(&'a T,&'static str) -> Option<&'a [T]>,
        P:Fn(&'a T,&'static str) -> Option<&'a T> + Copy,
        U:FnOnce(&'a T) -> Option<u64> + Copy, B:FnOnce(&'a T) -> Option<bool>,
        F:Fn(&'a T,&'static str) -> Option<&'a str>,
    requires rows.requires((page,"nodes")),
        forall|v:&'a T,k:&'static str| field.requires((v,k)),
        forall|v:&'a T| number.requires((v,)),
        forall|v:&'a T| flag.requires((v,)),
        forall|v:&'a T,k:&'static str| text.requires((v,k)),
    ensures
        exists|total:Option<Option<u64>>| #[trigger] page_metadata(page,field,number,flag,total,out.more)
            && out.count == match total { Some(n) => n, None => None },
        exists|items:Option<&'a [T]>| #[trigger] rows.ensures((page,"nodes"),items)
            && out.rows == match items {
                Some(slice) => Some(slice.len()), None => None,
            }
            && if items.is_some() && items.unwrap().len() > 0 {
                let row = &items.unwrap()[0];
                &&& exists|v:Option<&'a T>| #[trigger] field.ensures((row,"/number"),v)
                    && match v { Some(raw) => number.ensures((raw,),out.number), None => out.number.is_none() }
                &&& text.ensures((row,"/repository/nameWithOwner"),out.repo)
                &&& text.ensures((row,"/headRefOid"),out.head)
                &&& text.ensures((row,"/baseRefName"),out.base)
            } else {
                out.number.is_none() && out.repo.is_none() && out.head.is_none() && out.base.is_none()
            },
{
    let (total,more) = read_page_metadata(page,field,number,flag);
    let count = match total { Some(n) => n, None => None };
    let items = rows(page,"nodes");
    let size = match items { Some(slice) => Some(slice.len()), None => None };
    if let Some(slice) = items {
        if !slice.is_empty() {
            let row = &slice[0];
            let id = field(row,"/number");
            return Association {
                count, more, rows:size,
                number:match id { Some(raw) => number(raw), None => None },
                repo:text(row,"/repository/nameWithOwner"),
                head:text(row,"/headRefOid"),
                base:text(row,"/baseRefName"),
            };
        }
    }
    Association { count, more, rows:size, number:None, repo:None, head:None, base:None }
}

/// Association alone never identifies the triggering run. A fork can
/// have an empty commit connection even when its source ref identifies the PR.
pub(crate) fn unique_association(
    count: Option<u64>, more: Option<bool>, rows: Option<usize>, matches: bool, allow_empty: bool,
) -> (yes: bool)
    ensures yes == (more == Some(false) && (
        (count == Some(1u64) && rows == Some(1usize) && matches)
        || (allow_empty && count == Some(0u64) && rows == Some(0usize)))),
{
    more == Some(false) && ((count == Some(1) && rows == Some(1) && matches)
        || (allow_empty && count == Some(0) && rows == Some(0)))
}

impl<'a> Association<'a> {
    pub open spec fn identifies(&self, target: &Target, allow_empty: bool) -> bool {
        self.more == Some(false) && ((self.count == Some(1u64) && self.rows == Some(1usize)
            && self.number == Some(target.number) && self.repo.is_some() && self.repo.unwrap()@ == target.repo@
            && self.head.is_some() && self.head.unwrap()@ == target.head@
            && self.base.is_some() && self.base.unwrap()@ == target.base@)
            || (allow_empty && self.count == Some(0u64) && self.rows == Some(0usize)))
    }

    fn unique(&self, target: &Target, allow_empty: bool) -> (yes: bool)
        ensures yes == self.identifies(target, allow_empty),
    {
        let matched = match (self.repo, self.head, self.base) {
            (Some(repo), Some(head), Some(base)) => matches_pr_number(self.number, target.number)
                && same_text(repo, target.repo) && same_text(head, target.head) && same_text(base, target.base),
            _ => false,
        };
        unique_association(self.count, self.more, self.rows, matched, allow_empty)
    }
}

/// Only a fork can omit the commit association. The branch still must identify the PR.
pub(crate) fn shared_head(target: &Target, source: &str, branch: Association, commit: Association)
    -> (shared: bool)
    ensures shared == (!branch.identifies(target, false) || !commit.identifies(target, source@ != target.repo@)),
{
    !branch.unique(target, false) || !commit.unique(target, !same_text(source, target.repo))
}

/// Both Actions scans must use the association decision for this page.
/// Only the merge object supplies the optional revision checked before a read.
pub(crate) fn run_revision<'a,T:'a,A,F>(
    target:&Target<'a>, origin:&RunSource<'a>, page:&PageIdentity<'a,T>, project:A, text:F,
) -> (rev:RunRevision<'a>)
    where A:Fn(&'a T) -> Association<'a>, F:FnOnce(&'a T,&'static str) -> Option<&'a str>,
    requires project.requires((page.branch_prs,)), project.requires((page.commit_prs,)),
        text.requires((page.merge,"/oid")),
    ensures rev.pr_head == target.recorded, rev.live == origin.head,
        text.ensures((page.merge,"/oid"),rev.merge),
        exists|branch:Association<'a>,commit:Association<'a>|
            #[trigger] project.ensures((page.branch_prs,),branch)
            && #[trigger] project.ensures((page.commit_prs,),commit)
            && rev.shared == (!branch.identifies(target,false)
                || !commit.identifies(target,origin.head_repository@ != target.repo@)),
{
    let branch = project(page.branch_prs);
    let commit = project(page.commit_prs);
    let shared = shared_head(target,origin.head_repository,branch,commit);
    RunRevision { pr_head:target.recorded, live:origin.head, shared, merge:text(page.merge,"/oid") }
}

impl<'a,T> RollupInput<'a,T> {
    pub open spec fn stop(&self) -> Option<&'static str> {
        if self.observed@ != self.head@ { Some("stale") }
        else if self.state@ == "CLOSED"@ { Some("closed") }
        else if self.state@ == "OPEN"@ && self.mergeable@ == "CONFLICTING"@ && !self.allow_conflict {
            Some("conflict")
        } else { None }
    }

    fn early_outcome(&self) -> (out:Option<&'static str>)
        ensures out == self.stop(),
    {
        if observed_head_is_stale(self.observed,self.head) { return Some("stale"); }
        if pull_request_closed(self.state) { return Some("closed"); }
        if open_conflict(self.state,self.mergeable,self.allow_conflict) { return Some("conflict"); }
        None
    }

    pub open spec fn connection(&self) -> Result<(Target<'a>,Option<&'a T>),&'static str> {
        if self.commit.is_none() { Err("invalid remote field /oid") }
        else if self.commit.unwrap()@ != self.head@ { Err("check commit does not match expected head") }
        else if self.rollup.is_none() { Err("missing check rollup field") }
        else if self.base.is_none() { Err("invalid remote field /baseRefName") }
        else {
            let (empty,contexts) = self.rollup.unwrap();
            Ok((Target { number:self.number, repo:self.repo, head:self.head, base:self.base.unwrap(),
                recorded:self.recorded, protected:self.protected, auto:self.auto },
                if empty { None } else { Some(contexts) }))
        }
    }

    fn checked_connection(&self) -> (out:Result<(Target<'a>,Option<&'a T>),&'static str>)
        ensures out == self.connection(),
    {
        let commit = match self.commit { Some(v) => v, None => return Err("invalid remote field /oid") };
        if !same_text(commit,self.head) { return Err("check commit does not match expected head"); }
        let (empty,contexts) = match self.rollup { Some(v) => v, None => return Err("missing check rollup field") };
        let base = match self.base { Some(v) => v, None => return Err("invalid remote field /baseRefName") };
        let target = Target {
            number:self.number, repo:self.repo, head:self.head, base,
            recorded:self.recorded, protected:self.protected, auto:self.auto,
        };
        Ok((target,if empty { None } else { Some(contexts) }))
    }
}

/// Stop before the reader on a terminal outcome or an invalid header.
/// Only a present, non-null rollup needs a read. Keep its target with the rows.
pub(crate) fn open_checks<'a,T,S,L>(
    input: RollupInput<'a,T>, outcome: &mut &'static str, source:S, read:L,
) -> (out:(S,Result<Option<(Target<'a>,Vec<T>)>,String>))
    where L:FnOnce(S,&Target<'a>,&'a T) -> (S,Result<Vec<T>,String>),
    requires forall|t:&Target<'a>,p:&'a T| read.requires((source,t,p)),
    ensures match input.stop() {
        Some(label) => *final(outcome) == label && out.0 == source && out.1 == Ok(None),
        None => *final(outcome) == *old(outcome) && match input.connection() {
            Err(reason) => out.0 == source && (out.1 matches Err(e) && e@ == reason@),
            Ok((target,None)) => out.0 == source && (out.1 matches Ok(Some((t,rows))) && t == target && rows@.len() == 0),
            Ok((target,Some(page))) => match out.1 {
                Err(e) => read.ensures((source,&target,page),(out.0,Err(e))),
                Ok(Some((t,rows))) => t == target && read.ensures((source,&target,page),(out.0,Ok(rows))),
                Ok(None) => false,
            },
        },
    },
{
    if let Some(label) = input.early_outcome() {
        *outcome = label;
        return (source,Ok(None));
    }
    let (target,page) = match input.checked_connection() {
        Err(reason) => return (source,Err(reason.to_string())),
        Ok(pair) => pair,
    };
    let page = match page {
        None => return (source,Ok(Some((target,Vec::new())))),
        Some(page) => page,
    };
    let (next,reply) = read(source,&target,page);
    match reply {
        Err(e) => (next,Err(e)),
        Ok(rows) => (next,Ok(Some((target,rows)))),
    }
}

/// Both observations use the PR and commit from one repository envelope.
/// Associations describe different objects even when their arrays happen to agree.
pub(crate) fn project_context_page<'a,T:'a,C,F,U>(
    reply:&'a T, child:C, text:F, number:U,
) -> (out:ContextPage<'a,T>)
    where C:Fn(&'a T,&'static str) -> &'a T,
        F:Fn(&'a T,&'static str) -> Option<&'a str>, U:FnOnce(&'a T) -> Option<u64>,
    requires forall|v:&'a T,k:&'static str| child.requires((v,k)),
        forall|v:&'a T,k:&'static str| text.requires((v,k)),
        forall|v:&'a T| number.requires((v,)),
    ensures exists|data:&'a T,repo:&'a T,pr:&'a T,commit:&'a T,branch:&'a T,id:&'a T|
        #[trigger] child.ensures((reply,"data"),data)
        && #[trigger] child.ensures((data,"repository"),repo)
        && #[trigger] child.ensures((repo,"pullRequest"),pr)
        && #[trigger] child.ensures((repo,"object"),commit)
        && #[trigger] child.ensures((pr,"headRef"),branch)
        && #[trigger] child.ensures((pr,"number"),id) && number.ensures((id,),out.number)
        && child.ensures((pr,"createdAt"),out.identity.created)
        && child.ensures((pr,"potentialMergeCommit"),out.identity.merge)
        && child.ensures((branch,"associatedPullRequests"),out.identity.branch_prs)
        && child.ensures((commit,"associatedPullRequests"),out.identity.commit_prs)
        && text.ensures((commit,"/oid"),out.commit)
        && text.ensures((pr,"/headRefOid"),out.recorded)
        && text.ensures((pr,"/baseRefName"),out.base),
{
    let data = child(reply,"data");
    let repo = child(data,"repository");
    let pr = child(repo,"pullRequest");
    let commit = child(repo,"object");
    let branch = child(pr,"headRef");
    ContextPage {
        identity:PageIdentity {
            created:child(pr,"createdAt"),
            merge:child(pr,"potentialMergeCommit"),
            branch_prs:child(branch,"associatedPullRequests"),
            commit_prs:child(commit,"associatedPullRequests"),
        },
        commit:text(commit,"/oid"),
        recorded:text(pr,"/headRefOid"),
        number:number(child(pr,"number")),
        base:text(pr,"/baseRefName"),
    }
}

/// Parse only when read_context requests a live comparison. The head is the
/// requested revision, not the recorded PR head or the first live ref.
pub(crate) fn context_eligibility<T,P>(
    row:&T, t:&Target, first:&PrSnapshot<T>, parse:P,
) -> (out:Result<Eligibility,String>)
    where P:FnOnce(&T,&str,&str,u64) -> Result<PrSnapshot<T>,String>,
    requires parse.requires((row,t.repo,t.base,t.number)),
    ensures exists|reply:Result<PrSnapshot<T>,String>|
        #[trigger] parse.ensures((row,t.repo,t.base,t.number),reply) && match reply {
            Err(e) => out == Err(e),
            Ok(p) => out matches Ok(f)
                && f.state == (p.state@ == first.state@)
                && f.head == (p.head@ == t.head@)
                && f.branch == (p.branch@ == first.branch@)
                && f.repo == (p.head_repository@ == first.head_repository@)
                && f.draft == (p.draft == first.draft)
                && f.mergeable == (p.mergeable@ == first.mergeable@)
                && f.queue == (p.auto_merge_enabled == first.auto_merge_enabled),
        },
{
    let reply = parse(row,t.repo,t.base,t.number);
    assert(parse.ensures((row,t.repo,t.base,t.number),reply));
    let page = match reply { Ok(page) => page, Err(e) => return Err(e) };
    Ok(Eligibility {
        state:page.state == first.state,
        head:same_text(page.head.as_str(),t.head),
        branch:page.branch == first.branch,
        repo:page.head_repository == first.head_repository,
        draft:page.draft == first.draft,
        mergeable:page.mergeable == first.mergeable,
        queue:page.auto_merge_enabled == first.auto_merge_enabled,
    })
}

/// Missing or malformed parents deliver the same absent value as a missing
/// leaf. The existing continuation check owns the resulting count error.
#[verifier::prophetic]
pub open spec fn context_delivery<T,A:FnOnce(T,&'static str) -> Option<T>>(
    row:T, take:A, absent:T, out:Result<T,String>,
) -> bool {
    exists|value:Option<T>| #[trigger] take.ensures((row,"/data/repository/object/statusCheckRollup/contexts"),value)
        && out == Ok(match value { Some(page) => page, None => absent })
}

impl<'a,T> ContextPage<'a,T> {
    pub open spec fn decision(&self, first: &PageIdentity<T>, t: &Target) -> Result<bool,&'static str> {
        let mismatch = "check continuation identity mismatch";
        if self.identity.created != first.created || self.identity.merge != first.merge
            || self.identity.branch_prs != first.branch_prs || self.identity.commit_prs != first.commit_prs {
            Err(mismatch)
        } else if self.commit.is_none() { Err("invalid remote field /data/repository/object/oid") }
        else if self.commit.unwrap()@ != t.head@ { Err(mismatch) }
        else if self.recorded.is_none() { Err("invalid remote field /data/repository/pullRequest/headRefOid") }
        else if self.recorded.unwrap()@ != t.recorded@ || self.number != Some(t.number)
            || self.base.is_none() || self.base.unwrap()@ != t.base@ { Err(mismatch) }
        else { Ok(t.protected || t.auto) }
    }

    fn check<F: Fn(&T,&T) -> bool>(&self, first: &PageIdentity<T>, t: &Target, equal: F) -> (out: Result<bool,&'static str>)
        requires
            forall|a:&T,b:&T| equal.requires((a,b)),
            forall|a:&T,b:&T,v:bool| equal.ensures((a,b),v) ==> v == (*a == *b),
        ensures out == self.decision(first,t),
    {
        if !equal(self.identity.created,first.created) || !equal(self.identity.merge,first.merge)
            || !equal(self.identity.branch_prs,first.branch_prs) || !equal(self.identity.commit_prs,first.commit_prs) {
            return Err("check continuation identity mismatch");
        }
        let oid = match self.commit {
            Some(value) => value,
            None => return Err("invalid remote field /data/repository/object/oid"),
        };
        context_page(oid, t.head, self.recorded, t.recorded, self.number, t.number,
            self.base, t.base, t.protected, t.auto)
    }
}

impl Eligibility {
    pub open spec fn decision(&self) -> Result<(),&'static str> {
        if !self.state || !self.head || !self.branch || !self.repo {
            Err("check continuation PR branch mismatch")
        } else if !self.draft || !self.mergeable || !self.queue {
            Err("check continuation PR merge eligibility changed")
        } else { Ok(()) }
    }
}

/// A failed read wins over any page diagnosis. Only a matching page may require
/// live PR checks, and the consumer receives contexts from that same reply.
pub(crate) fn read_context<T,L,P,F,E,A>(
    t: &Target, first: &PageIdentity<T>, cursor: &str, read: L, project: P, equal: F, eligibility: E,
    take: A, absent: T,
) -> (out: Result<T,String>)
    where L: FnOnce(u64,&str,&str) -> Result<T,String>,
        P: FnOnce(&T) -> ContextPage<'_,T>, F: Fn(&T,&T) -> bool,
        E: FnOnce(&T,&Target) -> Result<Eligibility,String>,
        A: FnOnce(T,&'static str) -> Option<T>,
    requires read.requires((t.number,t.head,cursor)), forall|r:&T| project.requires((r,)),
        forall|r:&T| eligibility.requires((r,t)),
        forall|r:T| take.requires((r,"/data/repository/object/statusCheckRollup/contexts")),
        forall|a:&T,b:&T| equal.requires((a,b)),
        forall|a:&T,b:&T,v:bool| equal.ensures((a,b),v) ==> v == (*a == *b),
    ensures exists|reply:Result<T,String>| #[trigger] read.ensures((t.number,t.head,cursor),reply)
        && match reply {
            Err(e) => out == Err(e),
            Ok(row) => exists|p:ContextPage<T>| #[trigger] project.ensures((&row,),p) && match p.decision(first,t) {
                Err(reason) => out matches Err(e) && e@ == reason@,
                Ok(false) => context_delivery(row,take,absent,out),
                Ok(true) => exists|state:Result<Eligibility,String>|
                    #[trigger] eligibility.ensures((&row,t),state) && match state {
                        Err(e) => out == Err(e),
                        Ok(flags) => match flags.decision() {
                            Err(reason) => out matches Err(e) && e@ == reason@,
                            Ok(()) => context_delivery(row,take,absent,out),
                        },
                    },
            },
        },
{
    let reply = read(t.number, t.head, cursor);
    assert(read.ensures((t.number,t.head,cursor),reply));
    let row = match reply { Err(e) => return Err(e), Ok(row) => row };
    let p = project(&row);
    assert(project.ensures((&row,),p));
    let live = match p.check(first,t,equal) {
        Err(reason) => return Err(reason.to_string()),
        Ok(live) => live,
    };
    if live {
        let state = eligibility(&row,t);
        assert(eligibility.ensures((&row,t),state));
        let f = match state { Err(e) => return Err(e), Ok(f) => f };
        if let Err(reason) = continuation(f.state, f.head, f.branch, f.repo, f.draft, f.mergeable, f.queue) {
            return Err(reason.to_string());
        }
    }
    let value = take(row,"/data/repository/object/statusCheckRollup/contexts");
    assert(take.ensures((row,"/data/repository/object/statusCheckRollup/contexts"),value));
    Ok(match value { Some(page) => page, None => absent })
}

/// The repository in the GraphQL envelope says nothing about the commit of
/// the returned node. Bind every identity field to that one node.
pub(crate) fn project_suite<'a,T:'a,C,F,U>(
    reply:&'a T, child:C, text:F, number:U,
) -> (out:SuitePage<'a,T>)
    where C:Fn(&'a T,&'static str) -> &'a T,
        F:Fn(&'a T,&'static str) -> Option<&'a str>, U:FnOnce(&'a T) -> Option<u64>,
    requires forall|v:&'a T,k:&'static str| child.requires((v,k)),
        forall|v:&'a T,k:&'static str| text.requires((v,k)),
        forall|v:&'a T| number.requires((v,)),
    ensures exists|data:&'a T,page:&'a T,id:&'a T|
        #[trigger] child.ensures((reply,"data"),data) && #[trigger] child.ensures((data,"node"),page)
        && child.ensures((page,"app"),out.app) && child.ensures((page,"workflowRun"),out.run)
        && text.ensures((page,"/id"),out.node)
        && #[trigger] child.ensures((page,"databaseId"),id) && number.ensures((id,),out.id)
        && text.ensures((page,"/commit/oid"),out.commit)
        && text.ensures((page,"/commit/repository/nameWithOwner"),out.repo),
{
    let data = child(reply,"data");
    let page = child(data,"node");
    SuitePage {
        app:child(page,"app"), run:child(page,"workflowRun"),
        node:text(page,"/id"), id:number(child(page,"databaseId")),
        commit:text(page,"/commit/oid"), repo:text(page,"/commit/repository/nameWithOwner"),
    }
}

impl<'a,T> SuitePage<'a,T> {
    pub open spec fn decision(&self, origin: (&T,&T), key: &str, suite: u64, t: &Target) -> Result<(),&'static str> {
        let mismatch = "check suite continuation identity mismatch";
        if self.app != origin.0 || self.run != origin.1 { Err("check suite origin changed") }
        else if self.node.is_none() { Err("invalid remote field /id") }
        else if self.node.unwrap()@ != key@ || self.id != Some(suite) { Err(mismatch) }
        else if self.commit.is_none() { Err("invalid remote field /commit/oid") }
        else if self.commit.unwrap()@ != t.head@ { Err(mismatch) }
        else if self.repo.is_none() { Err("invalid remote field /commit/repository/nameWithOwner") }
        else if self.repo.unwrap()@ != t.repo@ { Err(mismatch) }
        else { Ok(()) }
    }
}

/// Consume checkRuns only from the reply whose origin and identity passed.
pub(crate) fn read_suite<T,L,P,F,A>(
    t: &Target, suite: u64, key: &str, cursor: &str, origin: (&T,&T), read: L, project: P, equal: F, take: A,
) -> (out: Result<T,String>)
    where L: FnOnce(&str,&str) -> Result<T,String>, P: FnOnce(&T) -> SuitePage<'_,T>, F: Fn(&T,&T) -> bool,
        A: FnOnce(T,&'static str,&'static str,&'static str) -> T,
    requires read.requires((key,cursor)), forall|r:&T| project.requires((r,)),
        forall|a:&T,b:&T| equal.requires((a,b)),
        forall|a:&T,b:&T,v:bool| equal.ensures((a,b),v) ==> v == (*a == *b),
        forall|row:T,p:SuitePage<T>| #[trigger] project.ensures((&row,),p)
            && p.decision(origin,key,suite,t).is_ok() ==> take.requires((row,"data","node","checkRuns")),
    ensures exists|reply:Result<T,String>| #[trigger] read.ensures((key,cursor),reply)
        && match reply {
            Err(e) => out == Err(e),
            Ok(row) => exists|p:SuitePage<T>| #[trigger] project.ensures((&row,),p)
                && match p.decision(origin,key,suite,t) {
                    Err(reason) => out matches Err(e) && e@ == reason@,
                    Ok(()) => out matches Ok(page) && take.ensures((row,"data","node","checkRuns"),page),
                },
        },
{
    let reply = read(key,cursor);
    assert(read.ensures((key,cursor),reply));
    let row = match reply { Err(e) => return Err(e), Ok(row) => row };
    let p = project(&row);
    assert(project.ensures((&row,),p));
    if !equal(p.app,origin.0) || !equal(p.run,origin.1) { return Err("check suite origin changed".to_string()); }
    let node = match p.node { Some(node) => node, None => return Err("invalid remote field /id".to_string()) };
    match suite_page(node,key,p.id,suite,p.commit,t.head,p.repo,t.repo) {
        Err(reason) => Err(reason.to_string()),
        Ok(()) => Ok(take(row,"data","node","checkRuns")),
    }
}

/// Bind the entire App and workflow run to the numeric suite before consulting a cached page.
pub(crate) fn register_origin<'a,T,F>(
    origins: &mut BTreeMap<u64,(&'a T,&'a T)>, suite: u64, origin: (&'a T,&'a T), equal: F,
) -> (out: Result<(),&'static str>)
    where F: Fn(&T,&T) -> bool,
    requires btree_map_inv(old(origins)),
        forall|a:&T,b:&T| equal.requires((a,b)),
        forall|a:&T,b:&T,v:bool| equal.ensures((a,b),v) ==> v == (*a == *b),
    ensures btree_map_inv(final(origins)), final(origins)@ == old(origins)@.insert(suite,origin),
        out == if old(origins)@.contains_key(suite) && old(origins)@[suite] != origin {
            Err("inconsistent check suite origin")
        } else { Ok(()) },
{
    if let Some(prior) = origins.insert(suite,origin) {
        if !equal(prior.0,origin.0) || !equal(prior.1,origin.1) { return Err("inconsistent check suite origin"); }
    }
    Ok(())
}

pub(crate) fn fresh_check(owners: &BTreeMap<u64,u64>, raw: Option<u64>)
    -> (out: Result<u64,&'static str>)
    requires btree_map_inv(owners),
    ensures out == match raw {
        Some(id) if id > 0 => if owners@.contains_key(id) { Err("duplicate check ID") } else { Ok(id) },
        _ => Err("invalid check ID"),
    },
{
    let id = match positive_id(raw) { Some(id) => id, None => return Err("invalid check ID") };
    let owner = match owners.get(&id) { None => None, Some(n) => Some(*n) };
    if !new_check_id(owner) { return Err("duplicate check ID"); }
    Ok(id)
}

pub(crate) fn add_member(ids: &mut BTreeSet<u64>, raw: Option<u64>)
    -> (out: Result<(),&'static str>)
    requires btree_set_inv(old(ids)),
    ensures btree_set_inv(final(ids)), match raw {
        Some(id) if id > 0 => if old(ids)@.contains(id) {
            out == Err("duplicate latest check ID") && final(ids)@ == old(ids)@
        } else { out == Ok(()) && final(ids)@ == old(ids)@.insert(id) },
        _ => out == Err("invalid latest check ID") && final(ids)@ == old(ids)@,
    },
{
    let id = match positive_id(raw) { Some(id) => id, None => return Err("invalid latest check ID") };
    if ids.contains(&id) { return Err("duplicate latest check ID"); }
    ids.insert(id);
    Ok(())
}

/// Retain the first complete view, including an absent opaque ID. Every
/// check gets an owner even when the current view will supersede it.
pub(crate) fn bind_members<'a>(
    owners: &mut BTreeMap<u64,u64>, suites: &mut BTreeMap<u64,(Option<&'a str>,Vec<u64>)>,
    check: u64, suite: u64, key: Option<&'a str>, ids: Vec<u64>,
) -> (out: Result<(),&'static str>)
    requires btree_map_inv(old(owners)), btree_map_inv(old(suites)),
    ensures btree_map_inv(final(owners)), btree_map_inv(final(suites)),
        final(owners)@ == old(owners)@.insert(check,suite),
        if old(suites)@.contains_key(suite) {
            final(suites)@ == old(suites)@ && out == if old(suites)@[suite].1@ == ids@ {
                Ok(())
            } else { Err("inconsistent latest check set") }
        } else {
            final(suites)@ == old(suites)@.insert(suite,(key,ids)) && out == Ok(())
        },
{
    owners.insert(check,suite);
    match suites.get(&suite) {
        Some(previous) => if !canonical_set_equal(&previous.1, &ids) {
            return Err("inconsistent latest check set");
        },
        None => { suites.insert(suite,(key,ids)); },
    }
    Ok(())
}

impl<'a> RunInput<'a> {
    pub open spec fn state(&self) -> Result<&'a str,&'static str> {
        if self.status.is_none() { Err("invalid remote field /status") }
        else if self.status.unwrap()@ == "COMPLETED"@ && self.conclusion.is_none() { Err("invalid remote field /conclusion") }
        else if self.status.unwrap()@ == "COMPLETED"@ {
            let c = self.conclusion.unwrap();
            if check_class_spec(c@) == CheckClass::Passed
                || (check_class_spec(c@) == CheckClass::Failed && c@ != "ERROR"@) { Ok(c) }
            else { Err("invalid completed check conclusion") }
        } else if check_class_spec(self.status.unwrap()@) == CheckClass::Pending
            && self.status.unwrap()@ != "MISSING"@ && self.status.unwrap()@ != "EXPECTED"@ {
            if self.explicit_null { Ok(self.status.unwrap()) } else { Err("pending check has a conclusion") }
        } else { Err("unknown check status") }
    }

    pub open spec fn header(&self, owners: Map<u64,u64>, head: &str)
        -> Result<(u64,&'a str,&'a str,u64),&'static str>
    {
        if positive(self.check).is_none() { Err("invalid check ID") }
        else if owners.contains_key(self.check.unwrap()) { Err("duplicate check ID") }
        else if self.name.is_none() { Err("invalid remote field /name") }
        else if self.state().is_err() { Err(self.state().unwrap_err()) }
        else if self.commit.is_none() { Err("invalid remote field /checkSuite/commit/oid") }
        else if self.commit.unwrap()@ != head@ { Err("check suite commit mismatch") }
        else if positive(self.suite).is_none() { Err("invalid check suite ID") }
        else { Ok((self.check.unwrap(),self.name.unwrap(),self.state().unwrap(),self.suite.unwrap())) }
    }

    fn run_state(&self) -> (out: Result<&'a str,&'static str>)
        ensures out == self.state(),
    {
        let status = match self.status {
            Some(s) => s,
            None => return Err("invalid remote field /status"),
        };
        match check_run_state(status, self.explicit_null) {
            CheckRunState::Completed => {
                let c = match self.conclusion {
                    Some(c) => c,
                    None => return Err("invalid remote field /conclusion"),
                };
                if !supported_run_conclusion(c) { return Err("invalid completed check conclusion"); }
                Ok(c)
            },
            CheckRunState::Pending => Ok(status),
            CheckRunState::PendingWithConclusion => Err("pending check has a conclusion"),
            CheckRunState::Unknown => Err("unknown check status"),
        }
    }

    fn validate(&self, owners: &BTreeMap<u64,u64>, head: &str)
        -> (out: Result<(u64,&'a str,&'a str,u64),&'static str>)
        requires btree_map_inv(owners),
        ensures out == self.header(owners@,head),
    {
        let id = match fresh_check(owners,self.check) { Ok(n) => n, Err(e) => return Err(e) };
        let name = match self.name { Some(n) => n, None => return Err("invalid remote field /name") };
        let state = match self.run_state() { Ok(s) => s, Err(e) => return Err(e) };
        let commit = match self.commit {
            Some(c) => c,
            None => return Err("invalid remote field /checkSuite/commit/oid"),
        };
        if !same_text(commit,head) { return Err("check suite commit mismatch"); }
        let suite = match positive_id(self.suite) { Some(s) => s, None => return Err("invalid check suite ID") };
        Ok((id,name,state,suite))
    }
}

/// The first invalid or repeated ID ends the scan, even for optional suites.
#[verifier::prophetic]
pub open spec fn member_scan<T,I: Fn(&T) -> Option<u64>>(
    rows: Seq<T>, id: I, seen: Set<u64>, out: Result<Set<u64>,&'static str>,
) -> bool
    decreases rows.len(),
{
    if rows.len() == 0 { out == Ok::<_,&'static str>(seen) }
    else {
        exists|raw:Option<u64>| #[trigger] id.ensures((&rows[0],),raw) &&
            match raw {
                Some(n) if n > 0 => if seen.contains(n) { out == Err::<Set<u64>,_>("duplicate latest check ID") }
                    else { member_scan(rows.skip(1),id,seen.insert(n),out) },
                _ => out == Err::<Set<u64>,_>("invalid latest check ID"),
            }
    }
}

fn member_ids<T,I: Fn(&T) -> Option<u64>>(rows: &[T], id: I)
    -> (out: Result<BTreeSet<u64>,&'static str>)
    requires forall|row:&T| id.requires((row,)),
    ensures member_scan(rows@,id,Set::empty(),match out { Ok(m) => Ok(m@), Err(e) => Err(e) }),
        out matches Ok(m) ==> btree_set_inv(&m) && m@.len() == rows.len(),
{
    let mut ids = BTreeSet::new();
    let mut i = 0usize;
    assert(rows@.skip(0) =~= rows@);
    while i < rows.len()
        invariant
            btree_set_inv(&ids), ids@.len() == i, i <= rows.len(),
            forall|row:&T| id.requires((row,)),
            forall|end:Result<Set<u64>,&'static str>|
                #[trigger] member_scan(rows@.skip(i as int),id,ids@,end)
                    ==> member_scan(rows@,id,Set::empty(),end),
        decreases rows.len() - i,
    {
        let ghost rest = rows@.skip(i as int);
        let ghost before = ids@;
        let raw = id(&rows[i]);
        assert(rest[0] == rows@[i as int]);
        assert(id.ensures((&rest[0],),raw));
        if let Err(e) = add_member(&mut ids,raw) {
            assert(member_scan(rest,id,before,Err(e)));
            return Err(e);
        }
        i += 1;
        assert(rest.skip(1) =~= rows@.skip(i as int));
        assert forall|end:Result<Set<u64>,&'static str>|
            #[trigger] member_scan(rows@.skip(i as int),id,ids@,end)
                implies member_scan(rows@,id,Set::empty(),end) by {
            assert(member_scan(rest,id,before,end));
        }
    }
    assert(member_scan(rows@.skip(i as int),id,ids@,Ok(ids@)));
    Ok(ids)
}

/// An iterator with one position per member and no omissions cannot add a foreign ID.
proof fn exact_members(s: Set<u64>, xs: Seq<u64>)
    requires s.subset_of(xs.to_set()), s.len() >= xs.len(),
    ensures s == xs.to_set(), s.len() == xs.len(),
    decreases xs.len(),
{
    if xs.len() == 0 {
        assert(xs.to_set() =~= Set::<u64>::empty());
        assert(s =~= Set::<u64>::empty());
        return;
    }
    let prefix = xs.drop_last();
    let last = xs.last();
    assert(prefix.push(last) =~= xs);
    assert(xs.to_set() =~= prefix.to_set().insert(last));
    assert(s.remove(last).subset_of(prefix.to_set()));
    exact_members(s.remove(last), prefix);
    assert(s.contains(last));
    assert(s =~= s.remove(last).insert(last));
}

fn ordered_ids(ids: BTreeSet<u64>) -> (out: Vec<u64>)
    requires btree_set_inv(&ids),
    ensures out@.to_set() == ids@, increasing_seq(out@), out@.len() == ids@.len(),
{
    let mut out = Vec::with_capacity(ids.len());
    let mut it = ids.iter();
    let ghost all = it.remaining().map_values(|n:&u64| *n);
    proof {
        use vstd::std_specs::cmp::OrdSpec;
        assert(increasing_seq(it.remaining()));
        vstd::std_specs::btree::axiom_increasing_seq_meaning(it.remaining());
        let seq = it.remaining();
        assert forall|i:int,j:int| 0 <= i < j < seq.len() implies *(#[trigger] seq[i]) < *(#[trigger] seq[j]) by {
            assert(<&u64 as OrdSpec>::cmp_spec(&seq[i],&seq[j]) is Less);
            assert(*seq[i] < *seq[j]);
        }
        assert(increasing_seq(all));
        assert forall|n:u64| ids@.contains(n) implies all.to_set().contains(n) by {
            assert(it.remaining().contains(&n));
            let j = it.remaining().index_of(&n);
            assert(all[j] == n);
            assert(all.contains(n));
        }
        assert(ids@.subset_of(all.to_set()));
        exact_members(ids@,all);
    }
    loop
        invariant
            all.to_set() == ids@, increasing_seq(all), all.len() == ids@.len(),
            out@ + it.remaining().map_values(|n:&u64| *n) == all,
        decreases it.remaining().len(),
    {
        match it.next() {
            Some(id) => { out.push(*id); assert(out@ + it.remaining().map_values(|n:&u64| *n) =~= all); },
            None => { assert(out@ =~= all); return out; }
        }
    }
}

#[verifier::prophetic]
pub open spec fn members_from<T,I: Fn(&T) -> Option<u64>>(
    rows: Seq<T>, id: I, result: Result<Vec<u64>,String>,
) -> bool {
    match result {
        Err(e) => exists|reason:&'static str| #[trigger] member_scan(rows,id,Set::empty(),Err(reason)) && e@ == reason@,
        Ok(ids) => member_scan(rows,id,Set::empty(),Ok(ids@.to_set()))
            && ids.len() == rows.len() && increasing_seq(ids@),
    }
}

fn members<T,I: Fn(&T) -> Option<u64>>(rows: &[T], id: I) -> (out: Result<Vec<u64>,String>)
    requires forall|row:&T| id.requires((row,)),
    ensures members_from(rows@,id,out),
{
    match member_ids(rows,id) {
        Err(e) => Err(e.to_string()),
        Ok(ids) => Ok(ordered_ids(ids)),
    }
}

pub(crate) type SuiteIndex<'a> = BTreeMap<u64,(Option<&'a str>,Vec<u64>)>;
pub(crate) type SuiteCache<'a,T> = BTreeMap<u64,(&'a T,Vec<T>)>;

impl<'a,T> MemberPage<'a,T> {
    pub open spec fn key_result(&self, suite:u64, suites: &SuiteIndex, cache: &SuiteCache<T>)
        -> Result<Option<&'a str>,&'static str>
    {
        let previous = if suites@.contains_key(suite) { Some(suites@[suite].0) } else { None };
        let matched = if cache@.contains_key(suite) { Some(cache@[suite].0 == self.first) } else { None };
        page_key_result(previous,self.key,self.more,matched)
    }

    fn page_key<F: Fn(&T,&T) -> bool>(&self, suite:u64, suites:&SuiteIndex, cache:&SuiteCache<T>, equal:F)
        -> (out: Result<Option<&'a str>,&'static str>)
        requires btree_map_inv(suites), btree_map_inv(cache),
            forall|a:&T,b:&T| equal.requires((a,b)),
            forall|a:&T,b:&T,v:bool| equal.ensures((a,b),v) ==> v == (*a == *b),
        ensures out == self.key_result(suite,suites,cache),
    {
        let previous = match suites.get(&suite) { Some(entry) => Some(entry.0), None => None };
        let matched = match cache.get(&suite) {
            Some(entry) => Some(equal(entry.0,self.first)),
            None => None,
        };
        suite_page_key(previous,self.key,self.more,matched)
    }

    pub open spec fn total(&self) -> Option<u64> {
        match self.count { Some(n) => n, None => None }
    }

    #[verifier::prophetic]
    pub open spec fn single<I: Fn(&T) -> Option<u64>>(&self, id:I, result:Result<Vec<u64>,String>) -> bool {
        if self.more != Some(false) {
            result matches Err(e) && e@ == "missing or truncated check page; complete facts required"@
        } else if self.rows.is_none() {
            result matches Err(e) && e@ == "invalid latest checks"@
        } else if self.count.is_some() && self.total() != Some(self.rows.unwrap().len() as u64) {
            result matches Err(e) && e@ == "incomplete suite check page"@
        } else { members_from(self.rows.unwrap()@,id,result) }
    }

    fn single_members<I>(&self, id:I) -> (result:Result<Vec<u64>,String>)
        where I:Fn(&T) -> Option<u64>,
        requires forall|row:&T| id.requires((row,)),
        ensures self.single(id,result),
    {
        if !complete_check_page(self.more) {
            return Err("missing or truncated check page; complete facts required".to_string());
        }
        let rows = match self.rows { Some(r) => r, None => return Err("invalid latest checks".to_string()) };
        let total = match self.count { Some(n) => n, None => None };
        if !single_page_count(self.count.is_some(),total,rows.len()) {
            return Err("incomplete suite check page".to_string());
        }
        members(rows,id)
    }
}

/// No reader state change on an early error, a complete view or a cache hit.
/// A miss loads this suite and origin, and only a successful read installs a page.
impl<'a,T> MemberPage<'a,T> {
    #[verifier::prophetic]
    pub open spec fn loaded<S,L,I>(
        &self, suite:u64, suites:&SuiteIndex, before:&SuiteCache<'a,T>, after:&SuiteCache<'a,T>,
        source:S, read:L, id:I, out:(S,Result<Vec<u64>,String>),
    ) -> bool
        where L:FnOnce(S,u64,&str,(&T,&T),&T) -> (S,Result<Vec<T>,String>), I:Fn(&T) -> Option<u64>,
    {
        match self.key_result(suite,suites,before) {
            Err(reason) => after@ == before@ && out.0 == source && (out.1 matches Err(e) && e@ == reason@),
            Ok(None) => after@ == before@ && out.0 == source && self.single(id,out.1),
            Ok(Some(key)) => if before@.contains_key(suite) {
                after@ == before@ && out.0 == source && members_from(before@[suite].1@,id,out.1)
            } else {
                exists|reply:(S,Result<Vec<T>,String>)|
                    #[trigger] read.ensures((source,suite,key,self.origin,self.first),reply)
                    && out.0 == reply.0 && match reply.1 {
                        Err(e) => after@ == before@ && out.1 == Err::<Vec<u64>,_>(e),
                        Ok(rows) => after@ == before@.insert(suite,(self.first,rows)) && members_from(rows@,id,out.1),
                    }
            },
        }
    }

    fn load<S,L,F,I>(
        &self, suite:u64, suites:&SuiteIndex, cache:&mut SuiteCache<'a,T>,
        source:S, read:L, equal:F, id:I,
    ) -> (out:(S,Result<Vec<u64>,String>))
        where L:FnOnce(S,u64,&str,(&T,&T),&T) -> (S,Result<Vec<T>,String>),
            F:Fn(&T,&T) -> bool, I:Fn(&T) -> Option<u64>,
        requires btree_map_inv(suites), btree_map_inv(old(cache)),
            forall|key:&str| self.key_result(suite,suites,old(cache)) == Ok::<_,&'static str>(Some(key))
                && !old(cache)@.contains_key(suite) ==> read.requires((source,suite,key,self.origin,self.first)),
            forall|a:&T,b:&T| equal.requires((a,b)),
            forall|a:&T,b:&T,v:bool| equal.ensures((a,b),v) ==> v == (*a == *b),
            forall|row:&T| id.requires((row,)),
        ensures btree_map_inv(final(cache)), self.loaded(suite,suites,old(cache),final(cache),source,read,id,out),
    {
        let key = match self.page_key(suite,suites,cache,equal) {
            Err(e) => return (source,Err(e.to_string())),
            Ok(None) => return (source,self.single_members(id)),
            Ok(Some(key)) => key,
        };
        if let Some(entry) = cache.get(&suite) {
            return (source,members(&entry.1,id));
        }
        let reply = read(source,suite,key,self.origin,self.first);
        assert(read.ensures((source,suite,key,self.origin,self.first),reply));
        let rows = match reply.1 { Err(e) => return (reply.0,Err(e)), Ok(r) => r };
        let checked = members(&rows,id);
        cache.insert(suite,(self.first,rows));
        (reply.0,checked)
    }
}

pub(crate) type SuiteOrigins<'a,T> = BTreeMap<u64,(&'a T,&'a T)>;
pub(crate) type CheckDelivery<'a> = Result<Option<(&'a str,&'a str,bool)>,String>;

impl<'a,T> MemberPage<'a,T> {
    pub open spec fn recorded(
        &self, owners:&BTreeMap<u64,u64>, suites:&SuiteIndex<'a>,
        next_owners:&BTreeMap<u64,u64>, next_suites:&SuiteIndex<'a>,
        row:(u64,&'a str,&'a str,u64), protected:bool, state:&str, ids:Vec<u64>, out:CheckDelivery<'a>,
    ) -> bool {
        let (check,name,conclusion,suite) = row;
        match latest_result(ids@,check,protected,state,self.total(),self.null_cursor) {
            Err(reason) => next_owners@ == owners@ && next_suites@ == suites@ && (out matches Err(e) && e@ == reason@),
            Ok(selection) => {
                let prior = suites@.contains_key(suite);
                &&& next_owners@ == owners@.insert(check,suite)
                &&& next_suites@ == if prior { suites@ } else { suites@.insert(suite,(self.key,ids)) }
                &&& if prior && suites@[suite].1@ != ids@ {
                    out matches Err(e) && e@ == "inconsistent latest check set"@
                } else {
                    out == Ok::<_,String>(if selection == LatestCheck::Superseded { None }
                        else { Some((name,conclusion,selection == LatestCheck::Unresolved)) })
                }
            },
        }
    }

    fn record(&self, owners:&mut BTreeMap<u64,u64>, suites:&mut SuiteIndex<'a>,
        row:(u64,&'a str,&'a str,u64), protected:bool, state:&str, ids:Vec<u64>,
    ) -> (out:CheckDelivery<'a>)
        requires btree_map_inv(old(owners)), btree_map_inv(old(suites)),
        ensures btree_map_inv(final(owners)), btree_map_inv(final(suites)),
            self.recorded(old(owners),old(suites),final(owners),final(suites),row,protected,state,ids,out),
    {
        let (check,name,conclusion,suite) = row;
        let total = match self.count { Some(n) => n, None => None };
        let selection = match latest_check(&ids,check,protected,state,total,self.null_cursor) {
            Err(e) => return Err(e.to_string()),
            Ok(x) => x,
        };
        if let Err(e) = bind_members(owners,suites,check,suite,self.key,ids) {
            return Err(e.to_string());
        }
        match selection {
            LatestCheck::Superseded => Ok(None),
            LatestCheck::Unresolved => Ok(Some((name,conclusion,true))),
            LatestCheck::Current => Ok(Some((name,conclusion,false))),
        }
    }
}

#[verifier::prophetic]
pub open spec fn run_delivery<'a,T,S,L,I>(
    input:RunInput<'a>, page:MemberPage<'a,T>, head:&str, protected:bool, state:&str,
    owners:&BTreeMap<u64,u64>, suites:&SuiteIndex<'a>, origins:&SuiteOrigins<'a,T>, cache:&SuiteCache<'a,T>,
    next_owners:&BTreeMap<u64,u64>, next_suites:&SuiteIndex<'a>, next_origins:&SuiteOrigins<'a,T>,
    next_cache:&SuiteCache<'a,T>, source:S, read:L, id:I, out:(S,CheckDelivery<'a>),
) -> bool
    where L:FnOnce(S,u64,&str,(&T,&T),&T) -> (S,Result<Vec<T>,String>), I:Fn(&T) -> Option<u64>,
{
    ({
        let unchanged = next_owners@ == owners@ && next_suites@ == suites@;
        let unread = next_cache@ == cache@ && out.0 == source;
        match input.header(owners@,head) {
            Err(reason) => unread && unchanged && next_origins@ == origins@
                && (out.1 matches Err(e) && e@ == reason@),
            Ok(row) => {
                let suite = row.3;
                &&& next_origins@ == origins@.insert(suite,page.origin)
                &&& if origins@.contains_key(suite) && origins@[suite] != page.origin {
                    unread && unchanged && (out.1 matches Err(e) && e@ == "inconsistent check suite origin"@)
                } else {
                    exists|loaded:(S,Result<Vec<u64>,String>)|
                        #[trigger] page.loaded(suite,suites,cache,next_cache,source,read,id,loaded)
                        && out.0 == loaded.0 && match loaded.1 {
                            Err(e) => unchanged && out.1 == Err::<Option<(&str,&str,bool)>,_>(e),
                            Ok(ids) => page.recorded(owners,suites,next_owners,next_suites,
                                row,protected,state,ids,out.1),
                        }
                }
            },
        }
    })
}

/// Check the row before touching a suite. A conflicting source takes
/// precedence over a stale page, and no failed read can bind an owner.
pub(crate) fn evaluate_run<'a,T,S,L,F,I>(
    input: RunInput<'a>, page:MemberPage<'a,T>, head:&str, protected:bool, state:&str,
    owners:&mut BTreeMap<u64,u64>, suites:&mut SuiteIndex<'a>, origins:&mut SuiteOrigins<'a,T>,
    cache:&mut SuiteCache<'a,T>, source:S, read:L, equal:F, id:I,
) -> (out:(S,CheckDelivery<'a>))
    where L:FnOnce(S,u64,&str,(&T,&T),&T) -> (S,Result<Vec<T>,String>),
        F:Fn(&T,&T) -> bool + Copy, I:Fn(&T) -> Option<u64>,
    requires btree_map_inv(old(owners)), btree_map_inv(old(suites)), btree_map_inv(old(origins)),
        btree_map_inv(old(cache)),
        forall|s:u64,k:&str| input.suite == Some(s) && page.key == Some(k) ==>
            read.requires((source,s,k,page.origin,page.first)),
        forall|a:&T,b:&T| equal.requires((a,b)),
        forall|a:&T,b:&T,v:bool| equal.ensures((a,b),v) ==> v == (*a == *b),
        forall|row:&T| id.requires((row,)),
    ensures btree_map_inv(final(owners)), btree_map_inv(final(suites)),
        btree_map_inv(final(origins)), btree_map_inv(final(cache)),
        run_delivery(input,page,head,protected,state,old(owners),old(suites),old(origins),old(cache),
            final(owners),final(suites),final(origins),final(cache),source,read,id,out),
{
    let row = match input.validate(owners,head) {
        Err(e) => return (source,Err(e.to_string())),
        Ok(row) => row,
    };
    if let Err(e) = register_origin(origins,row.3,page.origin,equal) {
        return (source,Err(e.to_string()));
    }
    let loaded = page.load(row.3,suites,cache,source,read,equal,id);
    assert(page.loaded(row.3,suites,old(cache),cache,source,read,id,loaded));
    let result = match loaded.1 {
        Err(e) => Err(e),
        Ok(ids) => page.record(owners,suites,row,protected,state,ids),
    };
    (loaded.0,result)
}

impl<'a> StatusInput<'a> {
    pub open spec fn checked(&self, head:&str) -> Result<(&'a str,&'a str,bool),&'static str> {
        if self.commit.is_none() { Err("invalid remote field /commit/oid") }
        else if self.commit.unwrap()@ != head@ { Err("status commit mismatch") }
        else if self.state.is_none() { Err("invalid remote field /state") }
        else if !commit_state(self.state.unwrap()@) { Err("unknown commit status") }
        else if self.context.is_none() { Err("invalid remote field /context") }
        else { Ok((self.context.unwrap(),self.state.unwrap(),false)) }
    }

    fn validate(&self, head:&str) -> (row:Result<(&'a str,&'a str,bool),&'static str>)
        ensures row == self.checked(head),
    {
        let commit = match self.commit { Some(c) => c, None => return Err("invalid remote field /commit/oid") };
        if !same_text(commit,head) { return Err("status commit mismatch"); }
        let state = match self.state { Some(s) => s, None => return Err("invalid remote field /state") };
        if !supported_commit_status(state) { return Err("unknown commit status"); }
        let name = match self.context { Some(n) => n, None => return Err("invalid remote field /context") };
        Ok((name,state,false))
    }
}

pub open spec fn delivered<'a>(
    rows:Seq<RequiredRow<'a>>, ids:Set<u64>, after:Seq<RequiredRow<'a>>, added:Set<u64>,
    names:Seq<String>, apps:&AppBindings, shared:bool, source:CheckSource, row:CheckDelivery<'a>,
    out:Result<(),String>,
) -> bool {
    let unchanged = rows == after && ids == added;
    match row {
        Err(e) => unchanged && out == Err::<(),_>(e),
        Ok(None) => unchanged && out == Ok::<_,String>(()),
        Ok(Some((name,state,empty))) => if name@.len() == 0 {
            unchanged && (out matches Err(e) && e@ == "empty or ambiguous check name"@)
        } else {
            exists|slot:Option<usize>| #[trigger] slot_result(names,name,empty,slot) && match slot {
                None => unchanged && out == Ok::<_,String>(()),
                Some(i) => exists|d:Result<(),&'static str>| #[trigger] source_result(
                    rows,ids,after,added,effective_app(apps.deep_view(),name@),shared,source,i,name,state,empty,d)
                    && match d {
                        Ok(()) => out == Ok::<_,String>(()),
                        Err(reason) => out matches Err(e) && e@ == reason@,
                    },
            }
        },
    }
}

/// Validate the row even for optional names. Empty suites can hold a slot
/// beyond the policy, so look up the App by name, never by slot or position.
pub(crate) fn deliver_context<'a>(
    rows:&mut Vec<RequiredRow<'a>>, ids:&mut BTreeSet<u64>, names:&[String],
    apps:&AppBindings, shared:bool, source:CheckSource, row:CheckDelivery<'a>,
) -> (out:Result<(),String>)
    requires btree_set_inv(old(ids)), hash_map_inv(apps),
    ensures btree_set_inv(final(ids)),
        delivered(old(rows)@,old(ids)@,final(rows)@,final(ids)@,names@,apps,shared,source,row,out),
{
    let (name,state,empty) = match row {
        Err(e) => return Err(e),
        Ok(None) => return Ok(()),
        Ok(Some(fields)) => fields,
    };
    if !nonempty_check_name(name) { return Err("empty or ambiguous check name".to_string()); }
    let slot = match required_slot(names,name,empty) { None => return Ok(()), Some(i) => i };
    let app = required_app(apps,name);
    match select_source(rows,ids,app,shared,source,slot,name,state,empty) {
        Err(e) => Err(e.to_string()),
        Ok(()) => Ok(()),
    }
}

impl<'a,T,S> ContextState<'a,T,S> {
    pub open spec fn valid(&self) -> bool {
        &&& btree_map_inv(&self.owners)
        &&& btree_map_inv(&self.suites)
        &&& btree_map_inv(&self.origins)
        &&& btree_map_inv(&self.cache)
        &&& btree_set_inv(&self.workflows)
    }

    pub open spec fn empty(&self, source:S) -> bool {
        &&& self.source == source
        &&& self.owners@ == Map::<u64,u64>::empty()
        &&& self.suites@ == Map::empty()
        &&& self.origins@ == Map::empty()
        &&& self.cache@ == Map::empty()
        &&& self.rows@ == Seq::empty()
        &&& self.workflows@ == Set::empty()
    }
}

pub(crate) fn start_contexts<'a,T,S>(source:S) -> (d:ContextState<'a,T,S>)
    ensures d.valid(), d.empty(source),
{
    ContextState { source, owners:BTreeMap::new(), suites:BTreeMap::new(), origins:BTreeMap::new(),
        cache:BTreeMap::new(), rows:Vec::new(), workflows:BTreeSet::new() }
}

/// Keep the App and workflow run used for attribution identical to the two
/// objects saved for suite pagination. JSON type tests belong to the readers.
pub(crate) fn project_context<'a,T:'a,C,F,U,N,H,P>(
    node:&'a T, child:C, text:F, number:U, null:N, null_field:H, members:P,
) -> (out:ContextInput<'a,T>)
    where C:Fn(&'a T,&'static str) -> &'a T,
          F:Fn(&'a T,&'static str) -> Option<&'a str>,
          U:Fn(&'a T,&'static str) -> Option<u64>,
          N:Fn(&'a T) -> bool,
          H:FnOnce(&'a T,&'static str) -> Option<bool>,
          P:FnOnce(&'a T) -> MemberPage<'a,T>,
    requires
        forall|v:&'a T,k:&'static str| child.requires((v,k)),
        forall|v:&'a T,k:&'static str| text.requires((v,k)),
        forall|v:&'a T,k:&'static str| number.requires((v,k)),
        forall|v:&'a T| null.requires((v,)),
        null_field.requires((node,"conclusion")),
        forall|suite:&'a T| members.requires((suite,)),
    ensures
        text.ensures((node,"/__typename"),out.kind),
        text.ensures((node,"/commit/oid"),out.status.commit),
        text.ensures((node,"/state"),out.status.state),
        text.ensures((node,"/context"),out.status.context),
        number.ensures((node,"databaseId"),out.run.check),
        text.ensures((node,"/name"),out.run.name),
        text.ensures((node,"/status"),out.run.status),
        text.ensures((node,"/conclusion"),out.run.conclusion),
        exists|v:Option<bool>| #[trigger] null_field.ensures((node,"conclusion"),v)
            && out.run.explicit_null == (v == Some(true)),
        exists|suite:&'a T| #[trigger] child.ensures((node,"checkSuite"),suite)
            && members.ensures((suite,),out.page) && null.ensures((suite,),out.legacy)
            && number.ensures((suite,"databaseId"),out.run.suite)
            && text.ensures((suite,"/commit/oid"),out.run.commit),
        number.ensures((out.page.origin.0,"databaseId"),out.app),
        null.ensures((out.page.origin.1,),!out.has_run),
        text.ensures((out.page.origin.1,"/event"),out.event),
        number.ensures((out.page.origin.1,"databaseId"),out.run_id),
        number.ensures((out.page.origin.1,"runAttempt"),out.attempt),
        exists|flow:&'a T| #[trigger] child.ensures((out.page.origin.1,"workflow"),flow)
            && number.ensures((flow,"databaseId"),out.workflow),
{
    let suite = child(node,"checkSuite");
    let page = members(suite);
    let (app,run) = page.origin;
    let conclusion = null_field(node,"conclusion");
    let flow = child(run,"workflow");
    ContextInput {
        kind:text(node,"/__typename"),
        status:StatusInput {
            commit:text(node,"/commit/oid"),
            state:text(node,"/state"),
            context:text(node,"/context"),
        },
        run:RunInput {
            check:number(node,"databaseId"),
            name:text(node,"/name"),
            status:text(node,"/status"),
            conclusion:text(node,"/conclusion"),
            explicit_null:matches!(conclusion,Some(true)),
            commit:text(suite,"/commit/oid"),
            suite:number(suite,"databaseId"),
        },
        app:number(app,"databaseId"),
        legacy:null(suite),
        has_run:!null(run),
        event:text(run,"/event"),
        workflow:number(flow,"databaseId"),
        run_id:number(run,"databaseId"),
        attempt:number(run,"runAttempt"),
        page,
    }
}

impl<'a,T> ContextInput<'a,T> {
    pub open spec fn identity(&self) -> CheckSource<'a> {
        CheckSource { app:self.app, status:self.legacy, has_run:self.has_run, event:self.event,
            workflow:self.workflow, suite:self.run.suite, run:self.run_id, attempt:self.attempt, check:self.run.check }
    }

    #[verifier::prophetic]
    pub open spec fn dispatched<S,L,I>(
        &self, head:&str, protected:bool, state:&str, before:&ContextState<'a,T,S>,
        after:&ContextState<'a,T,S>, read:L, id:I, row:CheckDelivery<'a>,
    ) -> bool
        where L:FnOnce(S,u64,&str,(&T,&T),&T) -> (S,Result<Vec<T>,String>), I:Fn(&T) -> Option<u64>,
    {
        if self.kind.is_some() && self.kind.unwrap()@ == "CheckRun"@ {
            run_delivery(self.run,self.page,head,protected,state,
                &before.owners,&before.suites,&before.origins,&before.cache,
                &after.owners,&after.suites,&after.origins,&after.cache,before.source,read,id,(after.source,row))
        } else {
            &&& after.source == before.source && after.owners@ == before.owners@ && after.suites@ == before.suites@
            &&& after.origins@ == before.origins@ && after.cache@ == before.cache@
            &&& if self.kind.is_none() {
                row matches Err(e) && e@ == "invalid remote field /__typename"@
            } else if self.kind.unwrap()@ != "StatusContext"@ {
                row matches Err(e) && e@ == "unknown check context type"@
            } else {
                match self.status.checked(head) {
                    Err(reason) => row matches Err(e) && e@ == reason@,
                    Ok(fields) => row == Ok::<_,String>(Some(fields)),
                }
            }
        }
    }

    #[verifier::prophetic]
    pub open spec fn step<S,L,I>(
        &self, head:&str, protected:bool, state:&str, names:Seq<String>, apps:&AppBindings, shared:bool,
        before:&ContextState<'a,T,S>, after:&ContextState<'a,T,S>, read:L, id:I, out:Result<(),String>,
    ) -> bool
        where L:FnOnce(S,u64,&str,(&T,&T),&T) -> (S,Result<Vec<T>,String>), I:Fn(&T) -> Option<u64>,
    {
        exists|row:CheckDelivery<'a>| #[trigger] self.dispatched(head,protected,state,before,after,read,id,row)
            && delivered(before.rows@,before.workflows@,after.rows@,after.workflows@,
                names,apps,shared,self.identity(),row,out)
    }
}

/// Dispatch before filtering. A status or type error cannot touch the suite
/// reader. Both kinds use the IDs from this same projected node.
pub(crate) fn context_step<'a,T,S,L,F,I>(
    input:ContextInput<'a,T>, head:&str, protected:bool, state:&str, names:&[String], apps:&AppBindings,
    shared:bool, start:ContextState<'a,T,S>, read:L, equal:F, id:I,
) -> (out:(ContextState<'a,T,S>,Result<(),String>))
    where L:FnOnce(S,u64,&str,(&T,&T),&T) -> (S,Result<Vec<T>,String>),
        F:Fn(&T,&T) -> bool + Copy, I:Fn(&T) -> Option<u64>,
    requires start.valid(), hash_map_inv(apps),
        forall|s:u64,k:&str| input.run.suite == Some(s) && input.page.key == Some(k) ==>
            read.requires((start.source,s,k,input.page.origin,input.page.first)),
        forall|a:&T,b:&T| equal.requires((a,b)),
        forall|a:&T,b:&T,v:bool| equal.ensures((a,b),v) ==> v == (*a == *b),
        forall|row:&T| id.requires((row,)),
    ensures out.0.valid(), input.step(head,protected,state,names@,apps,shared,&start,&out.0,read,id,out.1),
{
    let mut d = start;
    let source = CheckSource { app:input.app, status:input.legacy, has_run:input.has_run, event:input.event,
        workflow:input.workflow, suite:input.run.suite, run:input.run_id, attempt:input.attempt, check:input.run.check };
    let row = match input.kind {
        None => Err("invalid remote field /__typename".to_string()),
        Some(kind) => match check_context(kind) {
            CheckContext::Unknown => Err("unknown check context type".to_string()),
            CheckContext::Status => match input.status.validate(head) {
                Err(e) => Err(e.to_string()),
                Ok(fields) => Ok(Some(fields)),
            },
            CheckContext::Run => {
                let result = evaluate_run(input.run,input.page,head,protected,state,&mut d.owners,&mut d.suites,
                    &mut d.origins,&mut d.cache,d.source,read,equal,id);
                d.source = result.0;
                result.1
            },
        },
    };
    let result = deliver_context(&mut d.rows,&mut d.workflows,names,apps,shared,source,row);
    assert(input.dispatched(head,protected,state,&start,&d,read,id,row));
    (d,result)
}

#[verifier::prophetic]
pub open spec fn projected_step<'a,T:'a,S,P,L,I>(
    node:&'a T, head:&str, protected:bool, state:&str, names:Seq<String>, apps:&AppBindings, shared:bool,
    before:&ContextState<'a,T,S>, after:&ContextState<'a,T,S>, project:P, read:L, id:I, out:Result<(),String>,
) -> bool
    where P:Fn(&'a T) -> ContextInput<'a,T>, L:Fn(S,u64,&str,(&T,&T),&T) -> (S,Result<Vec<T>,String>),
        I:Fn(&T) -> Option<u64>,
{
    exists|input:ContextInput<'a,T>| #[trigger] project.ensures((node,),input)
        && input.step(head,protected,state,names,apps,shared,before,after,read,id,out)
}

#[verifier::prophetic]
pub open spec fn context_prefix<'a,T:'a,S,P,L,I>(
    nodes:Seq<T>, head:&str, protected:bool, state:&str, names:Seq<String>, apps:&AppBindings, shared:bool,
    start:ContextState<'a,T,S>, project:P, read:L, id:I, states:Seq<ContextState<'a,T,S>>,
) -> bool
    where P:Fn(&'a T) -> ContextInput<'a,T>, L:Fn(S,u64,&str,(&T,&T),&T) -> (S,Result<Vec<T>,String>),
        I:Fn(&T) -> Option<u64>,
{
    &&& 0 < states.len() <= nodes.len()+1
    &&& states[0] == start
    &&& forall|j:int| 0 <= j < states.len()-1 ==>
        #[trigger] projected_step(&nodes[j],head,protected,state,names,apps,shared,
            &states[j],&states[j+1],project,read,id,Ok(()))
}

#[verifier::prophetic]
pub open spec fn context_scan<'a,T:'a,S,P,L,I>(
    nodes:Seq<T>, head:&str, protected:bool, state:&str, names:Seq<String>, apps:&AppBindings, shared:bool,
    start:ContextState<'a,T,S>, project:P, read:L, id:I, states:Seq<ContextState<'a,T,S>>,
    last:ContextState<'a,T,S>, out:Result<ContextState<'a,T,S>,String>,
) -> bool
    where P:Fn(&'a T) -> ContextInput<'a,T>, L:Fn(S,u64,&str,(&T,&T),&T) -> (S,Result<Vec<T>,String>),
        I:Fn(&T) -> Option<u64>,
{
    &&& context_prefix(nodes,head,protected,state,names,apps,shared,start,project,read,id,states)
    &&& match out {
        Ok(d) => states.len() == nodes.len()+1 && states.last() == d && last == d,
        Err(e) => states.len() <= nodes.len() && projected_step(&nodes[states.len()-1],
            head,protected,state,names,apps,shared,&states.last(),&last,project,read,id,Err(e)),
    }
}

/// The same scan consumes one complete page or the joined pages in response
/// order. An error ends the scan before another node or suite is requested.
pub(crate) fn collect_contexts<'a,T:'a,S,P,L,F,I>(
    nodes:&'a [T], head:&str, protected:bool, state:&str, names:&[String], apps:&AppBindings, shared:bool,
    start:ContextState<'a,T,S>, project:P, read:L, equal:F, id:I,
) -> (out:Result<ContextState<'a,T,S>,String>)
    where P:Fn(&'a T) -> ContextInput<'a,T>, L:Fn(S,u64,&str,(&T,&T),&T) -> (S,Result<Vec<T>,String>) + Copy,
        F:Fn(&T,&T) -> bool + Copy, I:Fn(&T) -> Option<u64> + Copy,
    requires start.valid(), hash_map_inv(apps),
        forall|node:&'a T| project.requires((node,)),
        forall|s:S,n:u64,k:&str,o:(&T,&T),p:&T| read.requires((s,n,k,o,p)),
        forall|a:&T,b:&T| equal.requires((a,b)),
        forall|a:&T,b:&T,v:bool| equal.ensures((a,b),v) ==> v == (*a == *b),
        forall|row:&T| id.requires((row,)),
    ensures out matches Ok(d) ==> d.valid(),
        exists|states:Seq<ContextState<'a,T,S>>, last:ContextState<'a,T,S>|
            #[trigger] context_scan(nodes@,head,protected,state,names@,apps,shared,start,project,read,id,states,last,out),
{
    let ghost mut states = seq![start];
    let mut d = start;
    let mut i = 0;
    while i < nodes.len()
        invariant i <= nodes.len(), d.valid(), hash_map_inv(apps),
            states.len() == i+1, d == states.last(),
            context_prefix(nodes@,head,protected,state,names@,apps,shared,start,project,read,id,states),
            forall|node:&'a T| project.requires((node,)),
            forall|s:S,n:u64,k:&str,o:(&T,&T),p:&T| read.requires((s,n,k,o,p)),
            forall|a:&T,b:&T| equal.requires((a,b)),
            forall|a:&T,b:&T,v:bool| equal.ensures((a,b),v) ==> v == (*a == *b),
            forall|row:&T| id.requires((row,)),
        decreases nodes.len()-i,
    {
        let input = project(&nodes[i]);
        let (next,result) = context_step(input,head,protected,state,names,apps,shared,d,read,equal,id);
        assert(projected_step(&nodes@[i as int],head,protected,state,names@,apps,shared,&d,&next,project,read,id,result));
        if let Err(e) = result {
            assert(context_scan(nodes@,head,protected,state,names@,apps,shared,start,project,read,id,states,next,Err(e)));
            return Err(e);
        }
        proof {
            let before = states;
            states = states.push(next);
            assert forall|j:int| 0 <= j < states.len()-1 implies
                #[trigger] projected_step(&nodes@[j],head,protected,state,names@,apps,shared,
                    &states[j],&states[j+1],project,read,id,Ok(())) by {
                if j < i {
                    assert(projected_step(&nodes@[j],head,protected,state,names@,apps,shared,
                        &before[j],&before[j+1],project,read,id,Ok(())));
                }
            }
        }
        d = next;
        i += 1;
    }
    assert(context_scan(nodes@,head,protected,state,names@,apps,shared,start,project,read,id,states,d,Ok(d)));
    Ok(d)
}

pub open spec fn origin_spec(required: Option<u64>, app: Option<u64>, status: bool,
    has_run: bool, valid_run: bool, shared: bool, pr_event: bool) -> Result<Origin, &'static str>
{
    if !status && app.is_none() {
        Err("missing required check App")
    } else if required.is_some() && (status || required != app) { Ok(Origin::Ignore) }
    else if has_run != (app == Some(15368u64)) || (has_run && !valid_run) { Err("inconsistent Actions identity") }
    else if shared && has_run && !pr_event { Err("ambiguous Actions event") }
    else if has_run && pr_event { Ok(Origin::PullRequest) }
    else { Ok(Origin::Commit) }
}

pub open spec fn positive(raw: Option<u64>) -> Option<u64> {
    match raw { Some(id) if id > 0 => Some(id), _ => None }
}

impl<'a> CheckSource<'a> {
    pub open spec fn decision(&self, required: Option<u64>, shared: bool) -> Result<Origin,&'static str> {
        origin_spec(required, positive(self.app), self.status, self.has_run,
            positive(self.workflow).is_some() && positive(self.run).is_some() && positive(self.attempt).is_some()
                && self.event.is_some() && self.event.unwrap()@.len() > 0,
            shared, self.event.is_some() && self.event.unwrap()@ == "pull_request"@)
    }
}

pub open spec fn source_result<'a>(
    rows:Seq<RequiredRow<'a>>, ids:Set<u64>, after:Seq<RequiredRow<'a>>, added:Set<u64>,
    required:Option<u64>, shared:bool, source:CheckSource, slot:usize, name:&'a str, state:&'a str,
    empty:bool, out:Result<(),&'static str>,
) -> bool {
    match source.decision(required,shared) {
        Err(reason) => out == Err(reason) && after == rows && added == ids,
        Ok(Origin::Ignore) => out == Ok(()) && after == rows && added == ids,
        Ok(origin) => out == Ok(()) && after == rows.push(RequiredRow {
            slot, name, state, empty, origin, workflow: positive(source.workflow), suite: source.suite,
            run: source.run, attempt: source.attempt, check: source.check,
        }) && added == if origin == Origin::PullRequest {
            ids.insert(source.workflow.unwrap())
        } else { ids },
    }
}

/// A foreign App contributes neither a row nor a listing. Only PR events
/// add workflow IDs, and the row keeps the source that made that decision.
pub(crate) fn select_source<'a>(
    selected: &mut Vec<RequiredRow<'a>>, workflows: &mut BTreeSet<u64>,
    required: Option<u64>, shared: bool, source: CheckSource, slot: usize, name: &'a str, state: &'a str, empty: bool,
) -> (out: Result<(),&'static str>)
    requires btree_set_inv(old(workflows)),
    ensures btree_set_inv(final(workflows)),
        source_result(old(selected)@,old(workflows)@,final(selected)@,final(workflows)@,
            required,shared,source,slot,name,state,empty,out),
{
    let workflow = positive_id(source.workflow);
    let valid_run = workflow.is_some() && positive_id(source.run).is_some()
        && positive_id(source.attempt).is_some() && match source.event {
            Some(event) => !event.is_empty(), None => false,
        };
    let pr_event = match source.event { Some(event) => same_text(event,"pull_request"), None => false };
    let origin = match check_origin(required, positive_id(source.app), source.status,
        source.has_run, valid_run, shared, pr_event) {
        Err(reason) => return Err(reason),
        Ok(origin) => origin,
    };
    match origin {
        Origin::Ignore => return Ok(()),
        Origin::Commit => (),
        Origin::PullRequest => {
            let id = match workflow { Some(id) => id, None => return Err("missing Actions workflow") };
            workflows.insert(id);
        }
    }
    selected.push(RequiredRow { slot, name, state, empty, origin, workflow, suite: source.suite,
        run: source.run, attempt: source.attempt, check: source.check });
    Ok(())
}

/// A shared commit cannot attribute a push or an unidentified Actions check to a PR.
pub(crate) fn check_origin(required: Option<u64>, app: Option<u64>, status: bool,
    has_run: bool, valid_run: bool, shared: bool, pr_event: bool) -> (decision: Result<Origin, &'static str>)
    ensures decision == origin_spec(required,app,status,has_run,valid_run,shared,pr_event),
{
    if !status && app.is_none() { return Err("missing required check App"); }
    if required.is_some() && (status || required != app) { return Ok(Origin::Ignore); }
    if has_run != from_actions(app) || (has_run && !valid_run) { return Err("inconsistent Actions identity"); }
    if shared && has_run && !pr_event { return Err("ambiguous Actions event"); }
    if has_run && pr_event { Ok(Origin::PullRequest) } else { Ok(Origin::Commit) }
}

/// The filtered Actions endpoint returns at most 1,000 results, 100 per page.
pub(crate) fn run_page(total: Option<u64>, prior: Option<u64>, seen: usize, rows: usize)
    -> (result: Result<bool, &'static str>)
    ensures result == if total.is_none() || total.unwrap() > 1000
        || (prior.is_some() && total != prior) || seen > total.unwrap()
        || rows != if total.unwrap() - seen > 100 { 100 } else { total.unwrap() - seen }
        { Err("incomplete Actions runs") }
        else { Ok(seen + rows < total.unwrap()) },
{
    let invalid = "incomplete Actions runs";
    let Some(n) = total else { return Err(invalid); };
    if n > 1000 || (prior.is_some() && total != prior) || seen > n as usize {
        return Err(invalid);
    }
    let left = n as usize - seen;
    if rows != (if left > 100 { 100 } else { left }) { return Err(invalid); }
    Ok(left > rows)
}

/// A page extends the previous index in response order. A failure is
/// determined by the first row that cannot extend the successful prefix.
#[verifier::prophetic]
pub open spec fn indexed_rows<R, I: Fn(&R) -> Option<u64>>(
    rows: Seq<R>, id: I, before: Map<u64, R>, result: Result<Map<u64, R>, String>,
) -> bool
    decreases rows.len(),
{
    if rows.len() == 0 { result == Ok::<_, String>(before) }
    else {
        exists|raw: Option<u64>| #[trigger] id.ensures((&rows[0],), raw) &&
            match raw {
                Some(n) if n > 0 => if before.contains_key(n) {
                    result matches Err(e) && e@ == "duplicate Actions ID"@
                } else {
                    indexed_rows(rows.skip(1), id, before.insert(n, rows[0]), result)
                },
                _ => result matches Err(e) && e@ == "invalid Actions ID"@,
            }
    }
}

pub(crate) fn index_action_rows<R, I: Fn(&R) -> Option<u64>>(
    initial: BTreeMap<u64, R>, rows: Vec<R>, id: I,
) -> (out: Result<BTreeMap<u64, R>, String>)
    requires btree_map_inv(&initial), forall|row: &R| id.requires((row,)),
    ensures
        indexed_rows(rows@, id, initial@, match out { Ok(m) => Ok(m@), Err(e) => Err(e) }),
        out matches Ok(m) ==> btree_map_inv(&m) && m@.dom().len() == initial@.dom().len() + rows.len(),
{
    let mut entries = initial;
    // Every solution for the remaining rows also solves the original page.
    let mut iter = rows.into_iter();
    loop
        invariant
            btree_map_inv(&entries), forall|row: &R| id.requires((row,)),
            entries@.dom().len() + iter.remaining().len() == initial@.dom().len() + rows@.len(),
            forall|end: Result<Map<u64, R>, String>|
                #[trigger] indexed_rows(iter.remaining(), id, entries@, end)
                    ==> indexed_rows(rows@, id, initial@, end),
        decreases iter.remaining().len(),
    {
        let ghost pending = iter.remaining();
        let ghost prior = entries@;
        let row = match iter.next() {
            None => {
                assert(indexed_rows(pending, id, prior, Ok(prior)));
                return Ok(entries);
            },
            Some(r) => r,
        };
        let raw = id(&row);
        assert(id.ensures((&row,), raw));
        let key = match positive_id(raw) {
            None => {
                let e = "invalid Actions ID".to_string();
                assert(indexed_rows(pending, id, prior, Err(e)));
                return Err(e);
            }
            Some(n) => n,
        };
        if entries.insert(key, row).is_some() {
            let e = "duplicate Actions ID".to_string();
            assert(indexed_rows(pending, id, prior, Err(e)));
            return Err(e);
        }
        assert forall|end: Result<Map<u64, R>, String>|
            #[trigger] indexed_rows(iter.remaining(), id, entries@, end)
                implies indexed_rows(rows@, id, initial@, end) by {
            assert(indexed_rows(pending, id, prior, end));
        }
    }
}

/// The reader returns its state (in production, the borrowed fetch callback)
/// together with the two JSON projections. No rows are copied.
pub(crate) type ActionPage<S, R> = Result<(S, Option<u64>, Option<Vec<R>>), String>;

/// Each continuation consumes exactly 100 fresh rows, so at most ten reads
/// are needed. Validate the page envelope before observing its row IDs.
#[verifier::prophetic]
pub open spec fn action_listing<S, R, F, I>(
    read: F, id: I, state: S, page: usize, prior: Option<u64>, entries: Map<u64, R>,
    result: Result<Map<u64, R>, String>,
) -> bool
    where F: Fn(S, usize) -> ActionPage<S, R>, I: Fn(&R) -> Option<u64>,
    decreases 11 - page,
{
    1 <= page <= 10 && exists|reply: ActionPage<S, R>|
        #[trigger] read.ensures((state, page), reply) && match reply {
            Err(e) => result == Err::<_, String>(e),
            Ok((_, _, None)) => result matches Err(e) && e@ == "missing Actions list"@,
            Ok((next, count, Some(rows))) => {
                let seen = (page - 1) * 100;
                if count.is_none() || count.unwrap() > 1000 || (page > 1 && prior != count)
                    || count.unwrap() < seen || rows@.len() != if count.unwrap() - seen > 100 {
                        100
                    } else { count.unwrap() - seen }
                {
                    result matches Err(e) && e@ == "incomplete Actions runs"@
                } else {
                    exists|indexed: Result<Map<u64, R>, String>|
                        #[trigger] indexed_rows(rows@, id, entries, indexed) && match indexed {
                            Err(_) => result == indexed,
                            Ok(m) => if seen + rows@.len() == count.unwrap() {
                                result == indexed
                            } else {
                                action_listing(read, id, next, (page + 1) as usize, count, m, result)
                            },
                        }
                }
            },
        }
}

pub(crate) fn collect_actions<S, R, F, I>(start: S, read: F, id: I)
    -> (out: Result<BTreeMap<u64, R>, String>)
    where F: Fn(S, usize) -> ActionPage<S, R>, I: Fn(&R) -> Option<u64> + Copy,
    requires
        forall|s: S, p: usize| 1 <= p <= 10 ==> read.requires((s, p)),
        forall|row: &R| id.requires((row,)),
    ensures
        action_listing(read, id, start, 1, None, Map::empty(),
            match out { Ok(m) => Ok(m@), Err(e) => Err(e) }),
        out matches Ok(m) ==> btree_map_inv(&m) && m@.dom().len() <= 1000,
{
    let mut state = start;
    let mut entries = BTreeMap::new();
    let mut total = None;
    let mut page = 1usize;
    // After each full page, the same reader and extended index must be
    // sufficient to finish the original request, even if the next read fails.
    loop
        invariant
            1 <= page <= 10, total.is_some() == (page > 1),
            btree_map_inv(&entries), entries@.dom().len() == 100 * (page - 1),
            forall|s: S, p: usize| 1 <= p <= 10 ==> read.requires((s, p)),
            forall|row: &R| id.requires((row,)),
            forall|end: Result<Map<u64, R>, String>|
                #[trigger] action_listing(read, id, state, page, total, entries@, end)
                    ==> action_listing(read, id, start, 1, None, Map::empty(), end),
        decreases 11 - page,
    {
        let reply = read(state, page);
        assert(read.ensures((state, page), reply));
        let (next, count, rows) = match reply {
            Err(e) => {
                assert(action_listing(read, id, state, page, total, entries@, Err(e)));
                return Err(e);
            }
            Ok((_, _, None)) => {
                let e = "missing Actions list".to_string();
                assert(action_listing(read, id, state, page, total, entries@, Err(e)));
                return Err(e);
            }
            Ok((next, count, Some(rows))) => (next, count, rows),
        };
        let more = match run_page(count, total, entries.len(), rows.len()) {
            Err(reason) => {
                let e = reason.to_string();
                assert(action_listing(read, id, state, page, total, entries@, Err(e)));
                return Err(e);
            },
            Ok(more) => more,
        };
        let updated = match index_action_rows(entries, rows, id) {
            Err(e) => {
                assert(indexed_rows(rows@, id, entries@, Err(e)));
                assert(action_listing(read, id, state, page, total, entries@, Err(e)));
                return Err(e);
            },
            Ok(updated) => updated,
        };
        assert(indexed_rows(rows@, id, entries@, Ok(updated@)));
        if !more {
            assert(action_listing(read, id, state, page, total, entries@, Ok(updated@)));
            return Ok(updated);
        }
        assert forall|end: Result<Map<u64, R>, String>|
            #[trigger] action_listing(read, id, next, (page + 1) as usize, count, updated@, end)
                implies action_listing(read, id, start, 1, None, Map::empty(), end) by {
            assert(action_listing(read, id, state, page, total, entries@, end));
        }
        entries = updated;
        total = count;
        state = next;
        page += 1;
    }
}

pub open spec fn valid_workflow_pin(oid: &str, version: &str, named: Option<(&str, &str)>) -> bool {
    sha_format(oid.spec_bytes()) && (version@ == oid@ || match named {
        Some((reference, name)) => version@ == name@ || version@ == reference@,
        None => false,
    })
}

/// Named dependencies carry a tag or branch. Without a ref the version
/// must be the exact revision. Neither identifies the triggering PR.
pub(crate) fn workflow_pin(oid: &str, version: &str, named: Option<(&str, &str)>)
    -> (valid: bool)
    ensures valid == valid_workflow_pin(oid, version, named),
{
    valid_sha_text(oid) && (same_text(version, oid) || match named {
        Some((reference, name)) => same_text(version, name) || same_text(version, reference),
        None => false,
    })
}

pub open spec fn merge_reference<'a>(prior: Option<(u64, &'a str)>, number: u64, oid: &'a str,
    local: bool) -> Result<(u64, &'a str), &'static str>
{
    if local && sha_format(oid.spec_bytes()) &&
        (prior.is_none() || (prior.unwrap().0 == number && prior.unwrap().1@ == oid@))
        { Ok((number, oid)) } else { Err("ambiguous Actions merge reference") }
}

/// A run may call multiple reusable workflows. Every local merge reference
/// must describe the same PR and revision. Other refs supply no evidence.
pub(crate) fn event_ref<'a>(prior: Option<(u64, &'a str)>, number: u64, oid: &'a str,
    local: bool) -> (result: Result<(u64, &'a str), &'static str>)
    ensures result == merge_reference(prior, number, oid, local),
{
    if local && valid_sha_text(oid) {
        match prior {
            Some((n, sha)) if n != number || !same_text(sha, oid) => {},
            _ => return Ok((number, oid)),
        }
    }
    Err("ambiguous Actions merge reference")
}

pub open spec fn event_target_result(
    pr: u64, merge: &str, event_pr: u64, event_sha: &str,
    repo_head: bool, source: bool, event: &str,
) -> Result<bool, &'static str> {
    if !repo_head || (event_pr == pr && !source) || event@ != "pull_request"@ {
        Err("Actions run identity mismatch")
    } else if event_pr != pr { Ok(false) }
    else if merge@ != event_sha@ { Err("Actions merge revision mismatch") }
    else { Ok(true) }
}

pub(crate) fn target_event(
    pr: u64, merge: &str, event_pr: u64, event_sha: &str,
    repo_head: bool, source: bool, event: &str,
) -> (result: Result<bool, &'static str>)
    ensures result == event_target_result(pr,merge,event_pr,event_sha,repo_head,source,event),
{
    if !repo_head || (event_pr == pr && !source) || !same_text(event, "pull_request") {
        Err("Actions run identity mismatch")
    } else if event_pr != pr { Ok(false) }
    else if !same_text(merge, event_sha) { Err("Actions merge revision mismatch") }
    else { Ok(true) }
}

/// The adapter supplies one decoded row at a time, in response order.
pub enum WorkflowRef<'a> {
    Dependency { oid: &'a str, version: &'a str, named: Option<(&'a str, &'a str)> },
    Merge { number: u64, oid: &'a str, owner: &'a str, version: &'a str, canonical: bool },
}

/// Borrowed pieces of the first workflow directory and version separators.
pub struct WorkflowPath<'a> {
    pub owner: &'a str,
    pub file: &'a str,
    pub version: &'a str,
    pub valid_owner: bool,
}

pub open spec fn file_suffix(bytes: Seq<u8>, suffix: Seq<u8>) -> bool {
    prefix_at(bytes, bytes.len() - suffix.len(), suffix)
}

fn ends_in(bytes: &[u8], suffix: &[u8]) -> (yes: bool)
    ensures yes == file_suffix(bytes@, suffix@),
{
    bytes.len() >= suffix.len() && has_prefix_at(bytes, bytes.len() - suffix.len(), suffix)
}

pub open spec fn workflow_file(file: Seq<u8>) -> bool {
    (file_suffix(file, ".yml".spec_bytes()) || file_suffix(file, ".yaml".spec_bytes()))
        && forall|i:int| 0 <= i < file.len() ==> #[trigger] file[i] != b'/'
}

fn single_workflow_file(file: &[u8]) -> (valid: bool)
    ensures valid == workflow_file(file@),
{
    if !ends_in(file, ".yml".as_bytes()) && !ends_in(file, ".yaml".as_bytes()) { return false; }
    let mut i = 0;
    while i < file.len()
        invariant i <= file.len(),
            forall|j:int| 0 <= j < i ==> #[trigger] file@[j] != b'/',
        decreases file.len() - i,
    {
        if file[i] == b'/' { return false; }
        i += 1;
    }
    true
}

pub open spec fn pull_digits(bytes: Seq<u8>) -> Seq<u8> {
    bytes.take(bytes.len() - "/merge".spec_bytes().len()).skip("refs/pull/".spec_bytes().len() as int)
}

pub open spec fn pull_number(bytes: Seq<u8>) -> Option<(u64, bool)> {
    let first = "refs/pull/".spec_bytes().len() as int;
    let last = bytes.len() - "/merge".spec_bytes().len();
    if first < last && file_suffix(bytes, "/merge".spec_bytes())
        && 1 <= pr_decimal(pull_digits(bytes)) <= MAX_PR_NUMBER {
        Some((pr_decimal(pull_digits(bytes)), bytes[first] != b'0'))
    } else { None }
}

/// Parse the part after the known pull prefix. A leading zero on a positive
/// number is noncanonical evidence, distinct from an invalid number or suffix.
fn workflow_pull(bytes: &[u8]) -> (out: Option<(u64, bool)>)
    ensures out == pull_number(bytes@),
{
    let start = "refs/pull/".as_bytes().len();
    let suffix = "/merge".as_bytes();
    if !ends_in(bytes, suffix) { return None; }
    let end = bytes.len() - suffix.len();
    if start >= end { return None; }
    let prefix = &bytes[..end];
    assert(prefix@ =~= bytes@.take(end as int));
    match parse_pr_number(prefix, start) {
        Some(number) => Some((number, bytes[start] != b'0')),
        None => None,
    }
}

type WorkflowResult<'a> = Result<WorkflowRef<'a>, &'static str>;
type NameCheck<'a> = Option<(&'a str, bool)>;

#[verifier::prophetic]
pub open spec fn workflow_decision<'a, N:FnOnce(&'a str,usize) -> NameCheck<'a>>(
    oid:&'a str, path:WorkflowPath<'a>, raw:Option<Option<&'a str>>, named:N, out:WorkflowResult<'a>,
) -> bool {
    let invalid = Err::<WorkflowRef,&str>("invalid Actions workflow reference");
    match raw {
        None => out == Ok::<_,&str>(WorkflowRef::Dependency { oid, version:path.version, named:None }),
        Some(None) => out == invalid,
        Some(Some(text)) => {
            let bytes = text.spec_bytes();
            if prefix_at(bytes,0,"refs/pull/".spec_bytes()) {
                out == match pull_number(bytes) {
                    None => Err("invalid Actions merge reference"),
                    Some((number,canonical)) => Ok(WorkflowRef::Merge {
                        number, oid, owner:path.owner, version:path.version, canonical }),
                }
            } else {
                let tag = "refs/tags/".spec_bytes();
                let head = "refs/heads/".spec_bytes();
                if !prefix_at(bytes,0,tag) && !prefix_at(bytes,0,head) { out == invalid }
                else { exists|i:usize,part:NameCheck<'a>| #[trigger] named.ensures((text,i),part)
                    && i == (if prefix_at(bytes,0,tag) { tag.len() } else { head.len() })
                    && out == match part {
                        Some((name,true)) => Ok(WorkflowRef::Dependency {
                            oid, version:path.version, named:Some((text,name)) }),
                        _ => invalid,
                    }
                }
            }
        },
    }
}

fn workflow_kind<'a, N:FnOnce(&'a str,usize) -> NameCheck<'a>>(
    oid:&'a str, path:WorkflowPath<'a>, raw:Option<Option<&'a str>>, named:N,
) -> (out:WorkflowResult<'a>)
    requires forall|s:&'a str, i:usize| named.requires((s,i)),
    ensures workflow_decision(oid,path,raw,named,out),
{
    let invalid = "invalid Actions workflow reference";
    let Some(value) = raw else {
        return Ok(WorkflowRef::Dependency { oid, version:path.version, named:None });
    };
    let Some(text) = value else { return Err(invalid); };
    let bytes = text.as_bytes();
    if has_prefix_at(bytes, 0, "refs/pull/".as_bytes()) {
        let Some((number,canonical)) = workflow_pull(bytes) else {
            return Err("invalid Actions merge reference");
        };
        return Ok(WorkflowRef::Merge { number, oid, owner:path.owner, version:path.version, canonical });
    }
    let tag = "refs/tags/".as_bytes();
    let head = "refs/heads/".as_bytes();
    let start = if has_prefix_at(bytes, 0, tag) { tag.len() }
        else if has_prefix_at(bytes, 0, head) { head.len() }
        else { return Err(invalid); };
    let part = named(text,start);
    assert(named.ensures((text,start),part));
    match part {
        Some((name,true)) => Ok(WorkflowRef::Dependency { oid, version:path.version, named:Some((text,name)) }),
        _ => Err(invalid),
    }
}

/// The outer option denotes presence and the inner one denotes a string.
/// The ref reader is needed only after a complete, admissible path.
pub(crate) fn decode_workflow<'a,F,P,N>(field:F, split:P, named:N) -> (out:WorkflowResult<'a>)
    where F:Fn(&'static str) -> Option<Option<&'a str>>,
          P:FnOnce(&'a str,&'static str,&'static str) -> Option<WorkflowPath<'a>>,
          N:FnOnce(&'a str,usize) -> NameCheck<'a>,
    requires
        field.requires(("sha",)),
        forall|oid:&'a str| #[trigger] field.ensures(("sha",),Some(Some(oid)))
            ==> field.requires(("path",)),
        forall|path:&'a str| split.requires((path,"/.github/workflows/","@")),
        forall|oid:&'a str, path:&'a str, p:WorkflowPath<'a>|
            #[trigger] field.ensures(("sha",),Some(Some(oid))) &&
            #[trigger] field.ensures(("path",),Some(Some(path))) &&
            #[trigger] split.ensures((path,"/.github/workflows/","@"),Some(p)) &&
            p.valid_owner && workflow_file(p.file.spec_bytes()) ==> field.requires(("ref",)),
        forall|text:&'a str,i:usize| named.requires((text,i)),
    ensures exists|sha:Option<Option<&'a str>>| #[trigger] field.ensures(("sha",),sha) &&
        match sha {
            Some(Some(oid)) => exists|path:Option<Option<&'a str>>| #[trigger] field.ensures(("path",),path) &&
                match path {
                    Some(Some(text)) => exists|parts:Option<WorkflowPath<'a>>|
                        #[trigger] split.ensures((text,"/.github/workflows/","@"),parts) &&
                        match parts {
                            Some(p) if p.valid_owner && workflow_file(p.file.spec_bytes()) =>
                                exists|raw:Option<Option<&'a str>>| #[trigger] field.ensures(("ref",),raw)
                                    && workflow_decision(oid,p,raw,named,out),
                            _ => out == Err::<WorkflowRef,&str>("invalid Actions workflow reference"),
                        },
                    _ => out == Err::<WorkflowRef,&str>("invalid remote field /path"),
                },
            _ => out == Err::<WorkflowRef,&str>("invalid remote field /sha"),
        },
{
    let sha = field("sha");
    assert(field.ensures(("sha",),sha));
    let Some(Some(oid)) = sha else { return Err("invalid remote field /sha"); };
    let path = field("path");
    assert(field.ensures(("path",),path));
    let Some(Some(text)) = path else { return Err("invalid remote field /path"); };
    let parts = split(text,"/.github/workflows/","@");
    assert(split.ensures((text,"/.github/workflows/","@"),parts));
    let invalid = "invalid Actions workflow reference";
    let Some(p) = parts else { return Err(invalid); };
    if !p.valid_owner || !single_workflow_file(p.file.as_bytes()) { return Err(invalid); }
    let raw = field("ref");
    assert(field.ensures(("ref",),raw));
    workflow_kind(oid,p,raw,named)
}

type Evidence<'a> = Option<(u64, &'a str)>;
type EvidenceResult<'a> = Result<Evidence<'a>, String>;

pub open spec fn next_evidence<'a>(prior: Evidence<'a>, repo: &str, row: WorkflowRef<'a>)
    -> Result<Evidence<'a>, &'static str>
{
    match row {
        WorkflowRef::Dependency { oid, version, named } =>
            if valid_workflow_pin(oid, version, named) { Ok(prior) }
            else { Err("invalid Actions workflow reference") },
        WorkflowRef::Merge { number, oid, owner, version, canonical } =>
            match merge_reference(prior, number, oid, owner@ == repo@ && version@ == oid@ && canonical) {
                Ok(pair) => Ok(Some(pair)),
                Err(e) => Err(e),
            },
    }
}

fn include_reference<'a>(prior: Evidence<'a>, repo: &str, row: WorkflowRef<'a>)
    -> (out: Result<Evidence<'a>, &'static str>)
    ensures out == next_evidence(prior, repo, row),
{
    match row {
        WorkflowRef::Dependency { oid, version, named } => {
            if !workflow_pin(oid, version, named) { return Err("invalid Actions workflow reference"); }
            Ok(prior)
        },
        WorkflowRef::Merge { number, oid, owner, version, canonical } => {
            let local = same_text(owner, repo) && same_text(version, oid) && canonical;
            Ok(Some(event_ref(prior, number, oid, local)?))
        },
    }
}

#[verifier::prophetic]
pub open spec fn reference_rows<'a, T:'a, F: Fn(&'a T) -> Result<WorkflowRef<'a>,String>>(
    rows: Seq<T>, read: F, repo: &str, prior: Evidence<'a>, out: EvidenceResult<'a>,
) -> bool
    decreases rows.len(),
{
    if rows.len() == 0 { out == Ok::<_,String>(prior) }
    else {
        exists|row:Result<WorkflowRef<'a>,String>| #[trigger] read.ensures((&rows[0],),row) &&
            match row {
                Err(e) => out == Err::<Evidence,String>(e),
                Ok(r) => match next_evidence(prior, repo, r) {
                    Err(reason) => out matches Err(e) && e@ == reason@,
                    Ok(next) => reference_rows(rows.skip(1), read, repo, next, out),
                },
            }
    }
}

/// A valid dependency does not terminate the scan or replace a local revision.
/// Stop at the first decoding or evidence error, even if the PR link is unique.
fn scan_references<'a,T:'a,F: Fn(&'a T) -> Result<WorkflowRef<'a>,String>>(
    rows: &'a [T], read: F, repo: &str,
) -> (out: EvidenceResult<'a>)
    requires forall|r:&'a T| read.requires((r,)),
    ensures reference_rows(rows@, read, repo, None, out),
{
    let mut prior = None;
    let mut i = 0;
    assert(rows@.skip(0) =~= rows@);
    while i < rows.len()
        invariant
            i <= rows.len(), forall|r:&'a T| read.requires((r,)),
            forall|end:EvidenceResult<'a>|
                #[trigger] reference_rows(rows@.skip(i as int), read, repo, prior, end)
                    ==> reference_rows(rows@, read, repo, None, end),
        decreases rows.len() - i,
    {
        let ghost rest = rows@.skip(i as int);
        let ghost before = prior;
        let row = read(&rows[i]);
        assert(read.ensures((&rest[0],),row));
        let item = match row {
            Err(e) => {
                assert(reference_rows(rest, read, repo, prior, Err(e)));
                return Err(e);
            },
            Ok(r) => r,
        };
        prior = match include_reference(prior, repo, item) {
            Err(reason) => {
                let e = reason.to_string();
                assert(reference_rows(rest, read, repo, prior, Err(e)));
                return Err(e);
            },
            Ok(next) => next,
        };
        assert(rest.skip(1) =~= rows@.skip(i + 1));
        assert forall|end:EvidenceResult<'a>|
            #[trigger] reference_rows(rows@.skip(i + 1), read, repo, prior, end)
                implies reference_rows(rows@, read, repo, None, end) by {
            assert(reference_rows(rest, read, repo, before, end));
        }
        i += 1;
    }
    assert(reference_rows(rows@.skip(i as int), read, repo, prior, Ok(prior)));
    Ok(prior)
}

#[verifier::prophetic]
pub open spec fn resolved_target<'a,'p,M:FnOnce() -> Result<&'p str,String>,F:FnOnce() -> Result<bool,String>>(
    evidence: EvidenceResult<'a>, pr:u64, current:M, repo_head:bool, source:bool, event:&str,
    fallback:F, out:Result<bool,String>,
) -> bool {
    match evidence {
        Err(e) => out == Err::<bool,String>(e),
        Ok(None) => fallback.ensures((),out),
        Ok(Some((number,oid))) => exists|revision:Result<&'p str,String>|
            #[trigger] current.ensures((),revision) && match revision {
                Err(e) => out == Err::<bool,String>(e),
                Ok(merge) => if !sha_format(merge.spec_bytes()) {
                    out matches Err(e) && e@ == "missing current merge revision"@
                } else {
                    match event_target_result(pr,merge,number,oid,repo_head,source,event) {
                        Err(reason) => out matches Err(e) && e@ == reason@,
                        Ok(target) => out == Ok::<bool,String>(target),
                    }
                },
            },
    }
}

/// Only a complete list without local merge evidence admits the source fallback.
pub(crate) fn resolve_run_target<'a,'p,T:'a,R,M,F>(
    rows: Option<&'a [T]>, read:R, repo:&str, pr:u64, current:M,
    repo_head:bool, source:bool, event:&str, fallback:F,
) -> (out: Result<bool,String>)
    where R:Fn(&'a T) -> Result<WorkflowRef<'a>,String>,
          M:FnOnce() -> Result<&'p str,String>, F:FnOnce() -> Result<bool,String>,
    requires
        forall|r:&'a T| read.requires((r,)),
        rows matches Some(items) ==> (
            reference_rows(items@, read, repo, None, Ok(None)) ==> fallback.requires(())),
        rows matches Some(items) ==> (forall|pair:(u64,&'a str)|
            #[trigger] reference_rows(items@, read, repo, None, Ok(Some(pair))) ==> current.requires(())),
    ensures match rows {
        None => out matches Err(e) && e@ == "missing Actions merge evidence"@,
        Some(items) => exists|evidence:EvidenceResult<'a>|
            #[trigger] reference_rows(items@, read, repo, None, evidence) &&
                resolved_target(evidence,pr,current,repo_head,source,event,fallback,out),
    },
{
    let items = match rows {
        None => return Err("missing Actions merge evidence".to_string()),
        Some(items) => items,
    };
    let evidence = scan_references(items, read, repo);
    let (number, oid) = match evidence {
        Err(e) => return Err(e),
        Ok(None) => return fallback(),
        Ok(Some(pair)) => pair,
    };
    let merge = match current() { Ok(merge) => merge, Err(e) => return Err(e) };
    if !valid_sha_text(merge) { return Err("missing current merge revision".to_string()); }
    match target_event(pr, merge, number, oid, repo_head, source, event) {
        Err(e) => Err(e.to_string()),
        Ok(target) => Ok(target),
    }
}

/// Missing repository or head means a mismatch. Neither is a field error.
pub(crate) fn run_head_matches<'a,H:FnOnce()->Option<&'a str>>(
    repository:Option<&str>, repo:&str, head:&str, read_head:H,
) -> (ok:bool)
    requires (repository matches Some(r) && r@ == repo@) ==> read_head.requires(()),
    ensures if repository matches Some(r) && r@ == repo@ {
        exists|sha:Option<&'a str>| #[trigger] read_head.ensures((),sha)
            && ok == (sha.is_some() && sha.unwrap()@ == head@)
    } else { !ok },
{
    let Some(actual) = repository else { return false; };
    if actual != repo { return false; }
    let observed = read_head();
    assert(read_head.ensures((),observed));
    match observed { Some(sha) => sha == head, None => false }
}

#[verifier::prophetic]
pub open spec fn run_event<'a,E:FnOnce()->Option<&'a str>>(
    read:E, source:bool, out:Result<(bool,&'a str),&'static str>,
) -> bool {
    exists|event:Option<&'a str>| #[trigger] read.ensures((),event) &&
        out == match event {
            None => Err("invalid remote field /event"),
            Some(name) => Ok((source,name)),
        }
}

/// Only the matching repository needs a branch. Both paths still require the event.
pub(crate) fn read_run_source<'a,B,E>(
    repository:Option<&str>, expected:&str, branch:&str, read_branch:B, read_event:E,
) -> (out:Result<(bool,&'a str),&'static str>)
    where B:FnOnce()->Option<&'a str>, E:FnOnce()->Option<&'a str>,
    requires
        (repository matches Some(r) && r@ == expected@) ==> read_branch.requires(()),
        (repository matches Some(r) && (r@ != expected@ ||
            exists|b:&'a str| #[trigger] read_branch.ensures((),Some(b)))) ==> read_event.requires(()),
    ensures match repository {
        None => out == Err::<(bool,&str),&str>("invalid remote field /head_repository/full_name"),
        Some(repo) => if repo@ != expected@ { run_event(read_event,false,out) }
            else { exists|b:Option<&'a str>| #[trigger] read_branch.ensures((),b) && match b {
                None => out == Err::<(bool,&str),&str>("invalid remote field /head_branch"),
                Some(name) => run_event(read_event,name@ == branch@,out),
            }},
    },
{
    let Some(repo) = repository else { return Err("invalid remote field /head_repository/full_name"); };
    let source = if repo == expected {
        let b = read_branch();
        assert(read_branch.ensures((),b));
        let Some(name) = b else { return Err("invalid remote field /head_branch"); };
        name == branch
    } else { false };
    let event = read_event();
    assert(read_event.ensures((),event));
    match event {
        Some(name) => Ok((source,name)),
        None => Err("invalid remote field /event"),
    }
}

pub open spec fn action_second(t: Seq<u8>) -> bool {
    t.len() == 20 && forall|i:int| 0 <= i < 20 ==> offline_contract::timestamp_byte(i,20,#[trigger] t[i])
}

/// Compare the first differing byte of two whole UTC seconds. Equality is admitted.
pub open spec fn not_before(opened: Seq<u8>, created: Seq<u8>) -> bool {
    action_second(opened) && action_second(created) &&
        forall|i:int| 0 <= i < 20 && (forall|j:int| 0 <= j < i ==> opened[j] == created[j])
            ==> opened[i] <= created[i]
}

pub(crate) fn since_open(opened:&[u8], created:&[u8]) -> (ok:bool)
    ensures ok == not_before(opened@,created@),
{
    if opened.len() != 20 || !offline_contract::timestamp_shape(opened)
        || created.len() != 20 || !offline_contract::timestamp_shape(created) { return false; }
    let mut i = 0;
    while i < 20
        invariant i <= 20, action_second(opened@), action_second(created@),
            forall|j:int| 0 <= j < i ==> opened@[j] == created@[j],
        decreases 20 - i,
    {
        if opened[i] != created[i] {
            if opened[i] > created[i] {
                assert(not_before(opened@,created@) ==> opened@[i as int] <= created@[i as int]);
                return false;
            }
            assert forall|k:int| 0 <= k < 20 && (forall|j:int| 0 <= j < k ==> opened@[j] == created@[j])
                implies opened@[k] <= created@[k] by {
                if k > i { assert(opened@[i as int] == created@[i as int]); }
            }
            return true;
        }
        i += 1;
    }
    true
}

pub(crate) type RunLink<'a> = (Option<u64>, Option<&'a str>, Option<&'a str>, Option<&'a str>);

/// The Actions readers borrow the identity of the PR currently being evaluated.
pub(crate) struct RunSource<'a> {
    pub number: u64,
    pub head: &'a str,
    pub branch: &'a str,
    pub head_repository: &'a str,
    pub actual: Option<&'a str>,
}

/// A missing potential revision cannot corroborate a recorded merge.
/// The same PR may still qualify through a fork or an explicit association.
pub(crate) fn no_potential_merge<'a,T:'a,N>(pr:&'a T, null:N) -> (absent:bool)
    where N:FnOnce(&'a T,&'static str) -> Option<bool>,
    requires null.requires((pr,"potentialMergeCommit")),
    ensures exists|v:Option<bool>| #[trigger] null.ensures((pr,"potentialMergeCommit"),v)
        && absent == (v == Some(true)),
{
    let field = null(pr,"potentialMergeCommit");
    assert(null.ensures((pr,"potentialMergeCommit"),field));
    matches!(field,Some(true))
}

/// Only called when the complete reference list yielded no local merge evidence.
/// A missing field precedes any verdict, even for a foreign or ambiguous run.
pub(crate) fn source_fallback<'a,B,O,C>(
    origin:&RunSource, repo:&str, shared:bool, no_merge:bool,
    repo_head:bool, source:bool, event:&str, links:Option<(usize,RunLink)>,
    read_base:B, read_opened:O, read_created:C,
) -> (out:Result<bool,&'static str>)
    where B:FnOnce()->Option<&'a str>, O:FnOnce()->Option<&'a str>, C:FnOnce()->Option<&'a str>,
    requires
        links.is_some() ==> read_base.requires(()),
        links.is_some() && (exists|b:&'a str| #[trigger] read_base.ensures((),Some(b)))
            ==> read_opened.requires(()),
        links.is_some() && (exists|b:&'a str| #[trigger] read_base.ensures((),Some(b)))
            && (exists|t:&'a str| #[trigger] read_opened.ensures((),Some(t)))
            ==> read_created.requires(()),
    ensures match links {
        None => out == Err::<bool,&str>("missing Actions associations"),
        Some((n,row)) => exists|b:Option<&'a str>| #[trigger] read_base.ensures((),b) && match b {
            None => out == Err::<bool,&str>("invalid remote field /baseRefName"),
            Some(base) => exists|o:Option<&'a str>| #[trigger] read_opened.ensures((),o) && match o {
                None => out == Err::<bool,&str>("invalid remote field /createdAt"),
                Some(opened) => exists|c:Option<&'a str>| #[trigger] read_created.ensures((),c) && match c {
                    None => out == Err::<bool,&str>("invalid remote field /created_at"),
                    Some(created) => out == if !repo_head || event@ != "pull_request"@ {
                        Err("Actions run identity mismatch")
                    } else if !source { Ok(false) }
                    else if !shared && (if n == 0 {
                        origin.head_repository@ != repo@ || (origin.actual.is_some() && no_merge)
                    } else {
                        n == 1 && row.0 == Some(origin.number)
                            && row.1.is_some() && row.1.unwrap()@ == origin.branch@
                            && row.2.is_some() && row.2.unwrap()@ == origin.head@
                            && row.3.is_some() && row.3.unwrap()@ == base@
                    })
                        && not_before(opened.spec_bytes(),created.spec_bytes()) { Ok(true) }
                    else { Err("missing Actions merge evidence") },
                },
            },
        },
    },
{
    let Some((count,row)) = links else { return Err("missing Actions associations"); };
    let b = read_base();
    assert(read_base.ensures((),b));
    let Some(base) = b else { return Err("invalid remote field /baseRefName"); };
    let link = source_link(count,row,(origin.number,origin.branch,origin.head,base));
    let unique = source_association(shared,link,origin.head_repository != repo,origin.actual.is_some(),no_merge);
    let o = read_opened();
    assert(read_opened.ensures((),o));
    let Some(opened) = o else { return Err("invalid remote field /createdAt"); };
    let c = read_created();
    assert(read_created.ensures((),c));
    let Some(created) = c else { return Err("invalid remote field /created_at"); };
    source_event(repo_head,event == "pull_request",source,unique,
        since_open(opened.as_bytes(),created.as_bytes()))
}

/// No links permits a fork or merged-PR fallback. A malformed or ambiguous
/// link must not be treated as absent.
pub(crate) fn source_link(count: usize,
    first: RunLink,
    expected: (u64, &str, &str, &str),
) -> (link: Option<bool>)
    ensures link == if count == 0 { None } else { Some(count == 1
        && first.0 == Some(expected.0) && first.1.is_some() && first.1.unwrap()@ == expected.1@
        && first.2.is_some() && first.2.unwrap()@ == expected.2@
        && first.3.is_some() && first.3.unwrap()@ == expected.3@) },
{
    if count == 0 { return None; }
    if count != 1 || !matches_pr_number(first.0, expected.0) { return Some(false); }
    match (first.1, first.2, first.3) {
        (Some(branch), Some(head), Some(base)) => Some(same_text(branch, expected.1)
            && same_text(head, expected.2) && same_text(base, expected.3)),
        _ => Some(false),
    }
}

/// An empty run list of PRs is permitted on a fork or after an actual merge.
/// A reported link must still match and shared heads always need a merge ref.
pub(crate) fn source_association(shared: bool, link: Option<bool>, fork: bool,
    recorded_merge: bool, no_potential_merge: bool) -> (accepted: bool)
    ensures accepted == (!shared && match link {
        Some(matches) => matches,
        None => fork || (recorded_merge && no_potential_merge),
    }),
{
    !shared && match link {
        Some(matches) => matches,
        None => fork || (recorded_merge && no_potential_merge),
    }
}

/// Without a merge reference the run's own source and creation time must
/// corroborate a unique PR. A different source cannot supply this PR's job.
pub(crate) fn source_event(repo_head: bool, pr_event: bool, source: bool,
    unique: bool, since_open: bool) -> (result: Result<bool, &'static str>)
    ensures result == if !repo_head || !pr_event { Err("Actions run identity mismatch") }
        else if !source { Ok(false) }
        else if !unique || !since_open { Err("missing Actions merge evidence") }
        else { Ok(true) },
{
    if !repo_head || !pr_event { Err("Actions run identity mismatch") }
    else if !source { Ok(false) }
    else if !unique || !since_open { Err("missing Actions merge evidence") }
    else { Ok(true) }
}

/// A foreign run supplies no evidence. An older target run identifies a
/// required workflow and name but cannot supply the latest job's result.
pub(crate) fn current_run(expected: (u64,u64,u64), observed: (u64,u64,u64),
    number: u64, latest: Option<u64>, target: bool, completed: bool)
    -> (result: Result<Option<LatestCheck>, &'static str>)
    ensures result == if observed != expected {
        Err("Actions suite or attempt mismatch")
    } else if !target { Ok(None) }
    else if latest != Some(number) { Ok(Some(LatestCheck::Superseded)) }
    else if expected.2 > 1 && !completed { Ok(Some(LatestCheck::Unresolved)) }
    else { Ok(Some(LatestCheck::Current)) },
{
    if observed.0 != expected.0 || observed.1 != expected.1 || observed.2 != expected.2 {
        Err("Actions suite or attempt mismatch")
    } else if !target { Ok(None) }
    else if latest != Some(number) { Ok(Some(LatestCheck::Superseded)) }
    else if expected.2 > 1 && !completed { Ok(Some(LatestCheck::Unresolved)) }
    else { Ok(Some(LatestCheck::Current)) }
}

pub open spec fn slot_result(names:Seq<String>, name:&str, empty:bool, slot:Option<usize>) -> bool {
    match slot {
        Some(i) => i <= names.len() && (if i == names.len() { empty }
            else { names[i as int]@ == name@ })
            && forall|j:int| 0 <= j < i ==> (#[trigger] names[j])@ != name@,
        None => !empty && forall|j:int| 0 <= j < names.len() ==> (#[trigger] names[j])@ != name@,
    }
}

/// Use the first exact required name as the grouping key. Only empty
/// suites may pass the filter without a match. Such rows can create a
/// hold, but cannot supply a result for any required name.
pub(crate) fn required_slot(names: &[String], name: &str, empty: bool) -> (slot: Option<usize>)
    ensures slot_result(names@,name,empty,slot),
{
    let mut i = 0;
    while i < names.len()
        invariant i <= names.len(),
            forall|j:int| 0 <= j < i ==> (#[trigger] names@[j])@ != name@,
        decreases names.len() - i,
    {
        if same_text(names[i].as_str(), name) { return Some(i); }
        i += 1;
    }
    if empty { Some(i) } else { None }
}

pub(crate) fn needs_attempt_job(selection: &LatestCheck, empty: bool, attempt: u64)
    -> (read: bool)
    ensures read == (*selection == LatestCheck::Current && !empty && attempt > 1),
{
    matches!(selection, LatestCheck::Current) && !empty && attempt > 1
}

pub open spec fn keep_job(selection: LatestCheck, empty: bool, attempt: u64, found: bool) -> bool {
    selection != LatestCheck::Superseded && (empty ||
        (selection == LatestCheck::Current && (attempt <= 1 || found)))
}

/// Return whether the check still participates in the rollup. A superseded
/// row establishes a requirement but cannot erase a newer job. Unfinished
/// or missing reruns block their name even if another workflow succeeds.
pub(crate) fn track_job(jobs: &mut BTreeMap<(usize,u64),bool>,
    unresolved: &mut BTreeSet<usize>, key: (usize,u64), selection: LatestCheck,
    empty: bool, attempt: u64, found: bool,
) -> (keep: bool)
    requires btree_map_inv(old(jobs)), btree_set_inv(old(unresolved)),
    ensures btree_map_inv(final(jobs)), btree_set_inv(final(unresolved)),
        keep == keep_job(selection, empty, attempt, found),
        final(unresolved)@ == if selection != LatestCheck::Superseded && !keep {
            old(unresolved)@.insert(key.0)
        } else { old(unresolved)@ },
        final(jobs)@ == old(jobs)@.insert(key, if keep { !empty }
            else { old(jobs)@.contains_key(key) && old(jobs)@[key] }),
{
    let older = matches!(selection, LatestCheck::Superseded);
    let waiting = !empty && matches!(selection, LatestCheck::Unresolved)
        || (needs_attempt_job(&selection, empty, attempt) && !found);
    if older || waiting {
        if !jobs.contains_key(&key) { jobs.insert(key, false); }
        if waiting { unresolved.insert(key.0); }
        return false;
    }
    jobs.insert(key, !empty);
    true
}

/// All workflows must be visible, including those after a successful one.
pub(crate) fn missing_workflows(jobs: &BTreeMap<(usize,u64),bool>,
    unresolved: &mut BTreeSet<usize>)
    requires btree_map_inv(jobs), btree_set_inv(old(unresolved)),
    ensures btree_set_inv(final(unresolved)),
        forall|name: usize| #[trigger] final(unresolved)@.contains(name) ==
            (old(unresolved)@.contains(name) || exists|w:u64|
                jobs@.contains_key((name,w)) && !jobs@[(name,w)]),
{
    let mut iter = jobs.iter();
    loop
        invariant
            btree_set_inv(unresolved),
            forall|name:usize| old(unresolved)@.contains(name) ==> #[trigger] unresolved@.contains(name),
            forall|name:usize| #[trigger] unresolved@.contains(name) ==> old(unresolved)@.contains(name)
                || exists|w:u64| jobs@.contains_key((name,w)) && !jobs@[(name,w)],
            forall|k:(usize,u64)| #[trigger] jobs@.contains_key(k) && !jobs@[k] ==>
                unresolved@.contains(k.0) || iter.remaining().contains((&k,&false)),
            forall|i:int| 0 <= i < iter.remaining().len() ==> {
                let row = #[trigger] iter.remaining()[i];
                jobs@.contains_key(*row.0) && jobs@[*row.0] == *row.1
            },
        decreases iter.remaining().len(),
    {
        let ghost rows = iter.remaining();
        let row = match iter.next() {
            None => { assert(rows.len() == 0); return; },
            Some(row) => row,
        };
        if !*row.1 {
            assert(jobs@.contains_key((row.0.0,row.0.1)) && !jobs@[(row.0.0,row.0.1)]);
            assert(exists|w:u64| jobs@.contains_key((row.0.0,w)) && !jobs@[(row.0.0,w)]);
            unresolved.insert(row.0.0);
        }
        proof {
            assert(row == rows[0]);
            assert forall|k:(usize,u64)| #[trigger] jobs@.contains_key(k) && !jobs@[k]
                implies unresolved@.contains(k.0) || iter.remaining().contains((&k,&false)) by {
                if !unresolved@.contains(k.0) {
                    let i = rows.index_of((&k,&false));
                    assert(0 < i && iter.remaining()[i-1] == (&k,&false));
                }
            }
            assert forall|i:int| 0 <= i < iter.remaining().len() implies
                #[trigger] iter.remaining()[i] == rows[i+1] by {}
        }
    }
}

pub open spec fn fold_ascii(b: u8) -> int {
    if 65 <= b <= 90 { b + 32 } else { b as int }
}

fn lower_ascii(b: u8) -> (lower: u8)
    ensures lower == fold_ascii(b),
{
    if b >= b'A' && b <= b'Z' { b + 32 } else { b }
}

pub open spec fn same_conclusion(a: Seq<u8>, b: Seq<u8>) -> bool {
    a.len() == b.len() && forall|i:int| 0 <= i < a.len() ==>
        fold_ascii(#[trigger] a[i]) == fold_ascii(b[i])
}

fn job_conclusion(a: &[u8], b: &[u8]) -> (same: bool)
    ensures same == same_conclusion(a@, b@),
{
    if a.len() != b.len() { return false; }
    let mut i = 0;
    while i < a.len()
        invariant i <= a.len() == b.len(),
            forall|j:int| 0 <= j < i ==> fold_ascii(#[trigger] a@[j]) == fold_ascii(b@[j]),
        decreases a.len() - i,
    {
        if lower_ascii(a[i]) != lower_ascii(b[i]) { return false; }
        i += 1;
    }
    true
}

type JobFields<'a> = (Option<&'a str>, Option<&'a str>, Option<&'a str>);

/// A missing job blocks this name. For a present job, name and status
/// mismatches take precedence over a missing or non-text conclusion.
pub open spec fn rerun_result(name: &str, state: &str, row: Option<JobFields>)
    -> Result<bool, &'static str>
{
    match row {
        None => Ok(false),
        Some((n,s,c)) => if n.is_none() || n.unwrap()@ != name@
            || s.is_none() || s.unwrap()@ != "completed"@ {
            Err("Actions job conclusion mismatch")
        } else if c.is_none() { Err("invalid remote field /conclusion") }
        else if same_conclusion(c.unwrap().spec_bytes(), state.spec_bytes()) { Ok(true) }
        else { Err("Actions job conclusion mismatch") },
    }
}

pub(crate) fn rerun_job(name: &str, state: &str, row: Option<JobFields>)
    -> (out: Result<bool, &'static str>)
    ensures out == rerun_result(name, state, row),
{
    let mismatch = "Actions job conclusion mismatch";
    let (n,s,c) = match row { None => return Ok(false), Some(row) => row };
    match (n,s) {
        (Some(actual), Some(status)) if same_text(actual, name) && same_text(status, "completed") => {},
        _ => return Err(mismatch),
    }
    let conclusion = match c { None => return Err("invalid remote field /conclusion"), Some(c) => c };
    if !job_conclusion(conclusion.as_bytes(), state.as_bytes()) { return Err(mismatch); }
    Ok(true)
}

/// A completed rerun needs a job from that exact attempt, even if the
/// suite's latest checks still include jobs from an earlier attempt.
pub(crate) fn attempt_job(expected: (u64,u64), observed: (Option<u64>,Option<u64>),
    head: bool) -> (valid: bool)
    ensures valid == (head && observed == (Some(expected.0), Some(expected.1))),
{
    head && observed.0 == Some(expected.0) && observed.1 == Some(expected.1)
}

type AttemptKey = (u64, u64);
type JobIdentity = (Option<u64>, Option<u64>, bool);

/// The attempt endpoint supplies an ID index. Check every row (in ID
/// order), including unrelated names, before trusting any conclusion.
#[verifier::prophetic]
pub open spec fn checked_jobs<'a, R: 'a, I: Fn(&'a R) -> JobIdentity>(
    jobs: Map<u64, R>, key: AttemptKey, identity: I, rows: Seq<(&'a u64, &'a R)>, n: int,
) -> bool {
    &&& rows.len() == jobs.dom().len()
    &&& forall|id:u64| #[trigger] jobs.contains_key(id) ==> rows.contains((&id, &jobs[id]))
    &&& increasing_seq(rows.map_values(|kv: (&u64, &R)| *kv.0))
    &&& 0 <= n <= rows.len()
    &&& forall|i:int| 0 <= i < n ==>
        #[trigger] identity.ensures((rows[i].1,), (Some(key.0), Some(key.1), true))
}

#[verifier::prophetic]
pub open spec fn attempt_scan<'a, R: 'a, I: Fn(&'a R) -> JobIdentity>(
    jobs: Map<u64, R>, key: AttemptKey, identity: I, ok: bool,
) -> bool {
    exists|rows: Seq<(&'a u64, &'a R)>, n: int|
        #[trigger] checked_jobs(jobs, key, identity, rows, n) &&
        if ok { n == rows.len() } else {
            n < rows.len() && exists|bad: JobIdentity|
                #[trigger] identity.ensures((rows[n].1,), bad)
                && bad != (Some(key.0), Some(key.1), true)
        }
}

fn valid_attempt<'a, R: 'a, I: Fn(&'a R) -> JobIdentity>(
    jobs: &'a BTreeMap<u64, R>, key: AttemptKey, identity: I,
) -> (ok: bool)
    requires btree_map_inv(jobs), forall|row: &'a R| identity.requires((row,)),
    ensures attempt_scan(jobs@, key, identity, ok),
{
    let mut iter = jobs.iter();
    let ghost rows = iter.remaining();
    let ghost mut n = 0int;
    loop
        invariant
            forall|row: &'a R| identity.requires((row,)),
            checked_jobs(jobs@, key, identity, rows, n),
            iter.remaining() == rows.skip(n),
        decreases iter.remaining().len(),
    {
        let row = match iter.next() {
            None => {
                assert(n == rows.len());
                assert(attempt_scan(jobs@, key, identity, true));
                return true;
            },
            Some((_, row)) => row,
        };
        assert(row == rows[n].1);
        let raw = identity(row);
        assert(identity.ensures((rows[n].1,), raw));
        if !attempt_job(key, (raw.0, raw.1), raw.2) {
            assert(attempt_scan(jobs@, key, identity, false));
            return false;
        }
        proof {
            assert(iter.remaining() =~= rows.skip(n+1));
            assert(checked_jobs(jobs@, key, identity, rows, n+1));
            n = n + 1;
        }
    }
}

type AttemptCache<R> = BTreeMap<AttemptKey, BTreeMap<u64, R>>;

// Thread the borrowed reader through cache misses without cloning rows or
// sharing a mutable callback. A skipped read preserves the reader itself.
type JobPage<S, R> = (S, Result<BTreeMap<u64, R>, String>);

/// Keep the original index on success. A transport or identity error
/// takes precedence over a missing check ID and never fills the cache.
#[verifier::prophetic]
pub open spec fn attempt_loaded<S, R, L, I>(
    before: Map<AttemptKey, BTreeMap<u64, R>>, after: Map<AttemptKey, BTreeMap<u64, R>>,
    key: AttemptKey, source: S, read: L, identity: I, out: (S, Result<(), String>),
) -> bool
    where L: FnOnce(S, u64, u64) -> JobPage<S, R>, I: Fn(&R) -> JobIdentity,
{
    if before.contains_key(key) { after == before && out == (source, Ok::<(),String>(())) }
    else {
        exists|result: JobPage<S, R>|
            #[trigger] read.ensures((source, key.0, key.1), result)
            && out.0 == result.0 && match result.1 {
                Err(e) => after == before && out.1 == Err::<(), String>(e),
                Ok(jobs) => match out.1 {
                    Err(e) => after == before && e@ == "Actions job attempt mismatch"@
                        && attempt_scan(jobs@, key, identity, false),
                    Ok(()) => after == before.insert(key, jobs)
                        && attempt_scan(jobs@, key, identity, true),
                },
            }
    }
}

fn load_attempt<S, R, L, I>(
    cache: &mut AttemptCache<R>, key: AttemptKey, source: S, read: L, identity: I,
) -> (out: (S, Result<(), String>))
    where L: FnOnce(S, u64, u64) -> JobPage<S, R>, I: Fn(&R) -> JobIdentity,
    requires btree_map_inv(old(cache)), !old(cache)@.contains_key(key) ==> read.requires((source,key.0,key.1)),
        !old(cache)@.contains_key(key) ==> (forall|next:S,jobs:BTreeMap<u64,R>|
            read.ensures((source,key.0,key.1),(next,Ok(jobs))) ==> btree_map_inv(&jobs)),
        forall|row:&R| identity.requires((row,)),
    ensures btree_map_inv(final(cache)),
        out.1.is_ok() ==> final(cache)@.contains_key(key),
        out.1.is_ok() && !old(cache)@.contains_key(key) ==> btree_map_inv(&final(cache)@[key]),
        attempt_loaded(old(cache)@, final(cache)@, key, source, read, identity, out),
{
    if cache.contains_key(&key) { return (source, Ok(())); }
    let loaded = read(source, key.0, key.1);
    assert(read.ensures((source, key.0, key.1), loaded));
    let jobs = match loaded.1 { Ok(rows) => rows, Err(e) => return (loaded.0, Err(e)) };
    if !valid_attempt(&jobs, key, identity) {
        return (loaded.0, Err("Actions job attempt mismatch".to_string()));
    }
    cache.insert(key, jobs);
    (loaded.0, Ok(()))
}

#[verifier::prophetic]
pub open spec fn job_lookup<R, P: Fn(&R) -> JobFields<'_>>(
    jobs: Map<u64, R>, check: Option<u64>, name: &str, state: &str, project: P,
    out: Result<bool, String>,
) -> bool {
    match check {
        None => out matches Err(e) && e@ == "missing check ID"@,
        Some(id) => if !jobs.contains_key(id) { out == Ok::<bool,String>(false) }
            else {
                exists|row: JobFields| #[trigger] project.ensures((&jobs[id],), row)
                    && match rerun_result(name, state, Some(row)) {
                        Ok(found) => out == Ok::<bool,String>(found),
                        Err(error) => out matches Err(e) && e@ == error@,
                    }
            },
    }
}

#[verifier::prophetic]
pub open spec fn attempt_result<S, R, L, I, P>(
    before: Map<AttemptKey, BTreeMap<u64, R>>, after: Map<AttemptKey, BTreeMap<u64, R>>,
    key: AttemptKey, selection: LatestCheck, empty: bool, check: Option<u64>, name: &str, state: &str,
    source: S, read: L, identity: I, project: P, out: (S, Result<bool, String>),
) -> bool
    where L: FnOnce(S, u64, u64) -> JobPage<S, R>,
        I: Fn(&R) -> JobIdentity, P: Fn(&R) -> JobFields<'_>,
{
    if selection != LatestCheck::Current || empty || key.1 <= 1 {
        after == before && out == (source, Ok::<bool,String>(false))
    } else {
        exists|load: (S, Result<(), String>)|
            #[trigger] attempt_loaded(before, after, key, source, read, identity, load)
            && out.0 == load.0 && match load.1 {
                Err(e) => out.1 == Err::<bool,String>(e),
                Ok(()) => after.contains_key(key) && btree_map_inv(&after[key])
                    && job_lookup(after[key]@, check, name, state, project, out.1),
            }
    }
}

/// A cached attempt has already passed the full identity scan. On a miss,
/// finish that scan before looking up exactly the requested check.
pub(crate) fn find_attempt_job<S, R, L, I, P>(
    cache: &mut AttemptCache<R>, key: AttemptKey, selection: &LatestCheck, empty: bool,
    check: Option<u64>, name: &str, state: &str,
    source: S, read: L, identity: I, project: P,
) -> (out: (S, Result<bool, String>))
    where L: FnOnce(S, u64, u64) -> JobPage<S, R>,
        I: Fn(&R) -> JobIdentity, P: Fn(&R) -> JobFields<'_>,
    requires btree_map_inv(old(cache)),
        old(cache)@.contains_key(key) ==> btree_map_inv(&old(cache)@[key]),
        *selection == LatestCheck::Current && !empty && key.1 > 1
            && !old(cache)@.contains_key(key) ==> read.requires((source,key.0,key.1)),
        *selection == LatestCheck::Current && !empty && key.1 > 1
            && !old(cache)@.contains_key(key) ==> (forall|next:S,jobs:BTreeMap<u64,R>|
                read.ensures((source,key.0,key.1),(next,Ok(jobs))) ==> btree_map_inv(&jobs)),
        forall|row:&R| identity.requires((row,)),
        forall|row:&R| project.requires((row,)),
    ensures btree_map_inv(final(cache)),
        attempt_result(old(cache)@, final(cache)@, key, *selection, empty, check, name, state,
            source, read, identity, project, out),
{
    if !needs_attempt_job(selection, empty, key.1) { return (source, Ok(false)); }
    let (next, result) = load_attempt(cache, key, source, read, identity);
    if let Err(e) = result { return (next, Err(e)); }
    let id = match check {
        Some(id) => id,
        None => return (next, Err("missing check ID".to_string())),
    };
    let jobs = cache.get(&key).unwrap();
    let row = match jobs.get(&id) {
        Some(job) => {
            let fields = project(job);
            assert(project.ensures((job,), fields));
            Some(fields)
        },
        None => None,
    };
    match rerun_job(name, state, row) {
        Ok(found) => (next, Ok(found)),
        Err(e) => (next, Err(e.to_string())),
    }
}

/// The PR snapshot may supply a pinned workflow and attempt.
pub(crate) fn matches_attempt(pin: Option<(u64,u64)>, workflow: u64, attempt: u64) -> (ok: bool)
    ensures ok == (pin.is_none() || pin == Some((workflow,attempt))),
{
    match pin { None => true, Some((w,a)) => w == workflow && a == attempt }
}

/// Run numbers are unique within a workflow, including runs for other PRs.
/// Only the target PR contributes to the latest required run.
pub(crate) fn target_sequence(number: u64, fresh: bool, target: bool)
    -> (result: Result<Option<u64>, &'static str>)
    ensures result == if !fresh { Err("duplicate Actions run number") }
        else if target { Ok(Some(number)) } else { Ok(None) },
{
    if !fresh { return Err("duplicate Actions run number"); }
    if target { Ok(Some(number)) } else { Ok(None) }
}

/// A bad workflow status takes precedence over a duplicate number. Even a
/// foreign PR must have a unique number before we read the suite and attempt.
pub(crate) fn action_event<N, F, I>(
    workflow: u64, target: bool, outcome: Result<&'static str, &'static str>,
    number: N, insert: F, identity: I,
) -> (out: Result<ActionEvent, &'static str>)
    where N: FnOnce() -> Result<u64, &'static str>,
          F: FnOnce((u64, u64)) -> bool,
          I: FnOnce() -> Result<(u64, u64), &'static str>,
    requires
        outcome.is_ok() ==> number.requires(()),
        forall|n: u64| outcome.is_ok() && #[trigger] number.ensures((), Ok(n))
            ==> insert.requires(((workflow, n),)),
        forall|n: u64| outcome.is_ok() && #[trigger] number.ensures((), Ok(n))
            && insert.ensures(((workflow, n),), true) ==> identity.requires(()),
    ensures match outcome {
        Err(e) => out == Err::<ActionEvent, &str>(e),
        Ok(state) => exists|seq: Result<u64, &'static str>| #[trigger] number.ensures((), seq)
            && match seq {
                Err(e) => out == Err::<ActionEvent, &str>(e),
                Ok(n) => exists|fresh: bool| #[trigger] insert.ensures(((workflow, n),), fresh)
                    && if !fresh { out == Err::<ActionEvent, &str>("duplicate Actions run number") }
                    else { exists|ids: Result<(u64,u64), &'static str>| #[trigger] identity.ensures((), ids)
                        && match ids {
                            Err(e) => out == Err::<ActionEvent, &str>(e),
                            Ok((suite, attempt)) => out == Ok::<ActionEvent, &str>(ActionEvent {
                                suite, workflow, sequence: n, attempt, target,
                                completed: state@ != "pending"@,
                            }),
                        }
                    },
            },
    },
{
    let state = match outcome { Err(e) => return Err(e), Ok(s) => s };
    let seq = number();
    assert(number.ensures((), seq));
    let sequence = match seq { Err(e) => return Err(e), Ok(n) => n };
    let fresh = insert((workflow, sequence));
    assert(insert.ensures(((workflow, sequence),), fresh));
    let selected = match target_sequence(sequence, fresh, target) {
        Err(e) => return Err(e), Ok(value) => value,
    };
    let ids = identity();
    assert(identity.ensures((), ids));
    let (suite, attempt) = match ids { Err(e) => return Err(e), Ok(pair) => pair };
    Ok(ActionEvent { suite, workflow, sequence, attempt, target: selected.is_some(),
        completed: !wait_for_pr(state) })
}

pub(crate) fn next_sequence(previous: Option<u64>, number: u64) -> (next: u64)
    ensures next == if previous.is_some() && previous.unwrap() > number { previous.unwrap() } else { number },
{
    match previous { Some(n) if n > number => n, _ => number }
}

impl Events {
    pub(crate) closed spec fn valid(&self) -> bool {
        btree_map_inv(&self.runs) && btree_map_inv(&self.latest)
    }
}

/// Both consumers use the selected run's own workflow, never the run ID,
/// suite ID or a newer run belonging to some other workflow.
fn indexed_run(events: &Events, id: u64) -> (row: Option<(&ActionEvent, Option<u64>)>)
    requires events.valid(),
    ensures match row {
        None => !events.runs@.contains_key(id),
        Some((event, last)) => events.runs@.contains_key(id) && *event == events.runs@[id]
            && last == if events.latest@.contains_key(event.workflow) {
                Some(events.latest@[event.workflow])
            } else { None },
    },
{
    let event = match events.runs.get(&id) {
        None => return None,
        Some(event) => event,
    };
    let last = match events.latest.get(&event.workflow) {
        Some(sequence) => Some(*sequence),
        None => None,
    };
    Some((event, last))
}

pub open spec fn run_result(events: &Events, id: u64, workflow: Option<u64>,
    suite: Option<u64>, attempt: Option<u64>,
) -> Result<Option<(LatestCheck, u64, u64)>, &'static str>
{
    if !events.runs@.contains_key(id) { Err("missing Actions run") }
    else if workflow.is_none() { Err("missing Actions workflow") }
    else if suite.is_none() { Err("invalid suite") }
    else if attempt.is_none() { Err("missing run attempt") }
    else {
        let e = events.runs@[id];
        if (suite, workflow, attempt) != (Some(e.suite), Some(e.workflow), Some(e.attempt)) {
            Err("Actions suite or attempt mismatch")
        } else if !e.target { Ok(None) }
        else {
            let state = if !events.latest@.contains_key(e.workflow)
                || events.latest@[e.workflow] != e.sequence { LatestCheck::Superseded }
            else if e.attempt > 1 && !e.completed { LatestCheck::Unresolved }
            else { LatestCheck::Current };
            Ok(Some((state, e.workflow, e.attempt)))
        }
    }
}

/// Identity errors precede filtering a foreign or superseded check. Hand
/// the caller the same workflow and attempt for grouping and job lookup.
pub(crate) fn required_run(events: &Events, id: u64, workflow: Option<u64>,
    suite: Option<u64>, attempt: Option<u64>,
) -> (out: Result<Option<(LatestCheck, u64, u64)>, &'static str>)
    requires events.valid(),
    ensures out == run_result(events, id, workflow, suite, attempt),
{
    let (event, last) = match indexed_run(events, id) {
        None => return Err("missing Actions run"),
        Some(row) => row,
    };
    let w = match workflow { Some(w) => w, None => return Err("missing Actions workflow") };
    let s = match suite { Some(s) => s, None => return Err("invalid suite") };
    let a = match attempt { Some(a) => a, None => return Err("missing run attempt") };
    match current_run((s, w, a), (event.suite, event.workflow, event.attempt),
        event.sequence, last, event.target, event.completed) {
        Err(e) => Err(e),
        Ok(None) => Ok(None),
        Ok(Some(state)) => Ok(Some((state, event.workflow, event.attempt))),
    }
}

pub open spec fn pin_result(events: &Events, id: u64) -> Result<(u64,u64), &'static str> {
    if !events.runs@.contains_key(id) { Err("missing selected Actions run") }
    else {
        let e = events.runs@[id];
        if e.target && events.latest@.contains_key(e.workflow)
            && events.latest@[e.workflow] == e.sequence { Ok((e.workflow, e.attempt)) }
        else { Err("selected Actions run does not belong to the current PR") }
    }
}

/// Pin the exact attempt, even when the selected run is still pending.
pub(crate) fn selected_run_pin(events: &Events, id: u64) -> (out: Result<(u64, u64), &'static str>)
    requires events.valid(),
    ensures out == pin_result(events, id),
{
    let (event, last) = match indexed_run(events, id) {
        None => return Err("missing selected Actions run"),
        Some(row) => row,
    };
    if !event.target || last != Some(event.sequence) {
        return Err("selected Actions run does not belong to the current PR");
    }
    Ok((event.workflow, event.attempt))
}

pub(crate) fn start_actions() -> (out: (Events, BTreeSet<(u64, u64)>))
    ensures out.0.valid(), btree_set_inv(&out.1),
        out.0.runs@ == Map::<u64,ActionEvent>::empty(),
        out.0.latest@ == Map::<u64,u64>::empty(),
        out.1@ == Set::<(u64,u64)>::empty(),
{
    (Events { runs: BTreeMap::new(), latest: BTreeMap::new() }, BTreeSet::new())
}

/// Only a target run may advance the maximum for its own workflow.
pub open spec fn latest_after(before: Map<u64, u64>, w: u64, n: u64, target: bool)
    -> Map<u64, u64> {
    if !target { before }
    else { before.insert(w, if before.contains_key(w) && before[w] > n { before[w] } else { n }) }
}

fn index_action(events: &mut Events, run: u64, event: ActionEvent)
    requires old(events).valid(),
    ensures final(events).valid(),
        final(events).runs@ == old(events).runs@.insert(run, event),
        final(events).latest@ == latest_after(old(events).latest@, event.workflow,
            event.sequence, event.target),
{
    if event.target {
        let previous = match events.latest.get(&event.workflow) {
            Some(n) => Some(*n),
            None => None,
        };
        let last = next_sequence(previous, event.sequence);
        events.latest.insert(event.workflow, last);
    }
    events.runs.insert(run, event);
}

/// Explicit JSON null means an empty conclusion. Absence and type errors do not.
/// Read the status and head in order before classifying even an unknown status.
pub(crate) fn action_outcome<'a, F>(expected: &str, field: F)
    -> (out: Result<&'static str, &'static str>)
    where F: Fn(&'static str) -> (bool, Option<&'a str>),
    requires
        field.requires(("conclusion",)),
        forall|c: (bool, Option<&'a str>)| #[trigger] field.ensures(("conclusion",), c)
            && (c.0 || c.1.is_some()) ==> field.requires(("status",)),
        forall|c: (bool, Option<&'a str>), s: (bool, Option<&'a str>)|
            #[trigger] field.ensures(("conclusion",), c) && (c.0 || c.1.is_some())
            && #[trigger] field.ensures(("status",), s) && s.1.is_some() ==> field.requires(("head_sha",)),
    ensures exists|c: (bool, Option<&'a str>)| #[trigger] field.ensures(("conclusion",), c) &&
        if !c.0 && c.1.is_none() { out == Err::<&str,&str>("invalid remote field /conclusion") }
        else { exists|s: (bool, Option<&'a str>)| #[trigger] field.ensures(("status",), s) &&
            match s.1 {
                None => out == Err::<&str,&str>("invalid remote field /status"),
                Some(status) => exists|h: (bool, Option<&'a str>)| #[trigger] field.ensures(("head_sha",), h)
                    && match h.1 {
                        None => out == Err::<&str,&str>("invalid remote field /head_sha"),
                        Some(head) => workflow_result(status, if c.0 { "" } else { c.1.unwrap() },
                            head, expected, out),
                    },
            }
        },
{
    let c = field("conclusion");
    assert(field.ensures(("conclusion",), c));
    let conclusion = match c {
        (true, _) => "",
        (false, Some(value)) => value,
        _ => return Err("invalid remote field /conclusion"),
    };
    let s = field("status");
    assert(field.ensures(("status",), s));
    let Some(status) = s.1 else { return Err("invalid remote field /status"); };
    let h = field("head_sha");
    assert(field.ensures(("head_sha",), h));
    let Some(head) = h.1 else { return Err("invalid remote field /head_sha"); };
    workflow_outcome(status, conclusion, head, expected)
}

pub(crate) fn action_number<F: FnOnce(&'static str) -> Option<u64>>(field: F)
    -> (out: Result<u64, &'static str>)
    requires field.requires(("run_number",)),
    ensures exists|raw: Option<u64>| #[trigger] field.ensures(("run_number",), raw) &&
        out == match raw { Some(n) if n > 0 => Ok(n), _ => Err("invalid Actions run ID") },
{
    let raw = field("run_number");
    assert(field.ensures(("run_number",), raw));
    match positive_id(raw) { Some(n) => Ok(n), None => Err("invalid Actions run ID") }
}

/// A duplicate sequence never reaches either identity read.
pub(crate) fn action_identity<F: Fn(&'static str) -> Option<u64>>(field: F)
    -> (out: Result<(u64,u64), &'static str>)
    requires field.requires(("check_suite_id",)),
        forall|n: u64| n > 0 && #[trigger] field.ensures(("check_suite_id",), Some(n))
            ==> field.requires(("run_attempt",)),
    ensures exists|raw: Option<u64>| #[trigger] field.ensures(("check_suite_id",), raw) &&
        match raw {
            Some(suite) if suite > 0 => exists|a: Option<u64>| #[trigger] field.ensures(("run_attempt",), a)
                && out == match a {
                    Some(n) if n > 0 => Ok((suite,n)), _ => Err("invalid Actions run ID"),
                },
            _ => out == Err::<(u64,u64),&str>("invalid Actions run ID"),
        },
{
    let raw = field("check_suite_id");
    assert(field.ensures(("check_suite_id",), raw));
    let Some(suite) = positive_id(raw) else { return Err("invalid Actions run ID"); };
    let a = field("run_attempt");
    assert(field.ensures(("run_attempt",), a));
    let Some(attempt) = positive_id(a) else { return Err("invalid Actions run ID"); };
    Ok((suite, attempt))
}

#[verifier::prophetic]
pub open spec fn recorded_action<N, I>(
    events: &Events, seen: &BTreeSet<(u64,u64)>, run: u64, workflow: u64,
    target: bool, outcome: Result<&'static str, &'static str>, number: N, identity: I,
    next: &Events, keys: &BTreeSet<(u64,u64)>, out: Result<(), &'static str>,
) -> bool
    where N: FnOnce() -> Result<u64, &'static str>,
          I: FnOnce() -> Result<(u64,u64), &'static str>,
{
    match outcome {
        Err(e) => out == Err::<(), &str>(e),
        Ok(state) => exists|seq: Result<u64, &'static str>| #[trigger] number.ensures((), seq)
            && match seq {
                Err(e) => out == Err::<(), &str>(e),
                Ok(n) => if seen@.contains((workflow, n)) {
                    out == Err::<(), &str>("duplicate Actions run number")
                } else {
                    exists|ids: Result<(u64, u64), &'static str>| #[trigger] identity.ensures((), ids)
                        && match ids {
                            Err(e) => out == Err::<(), &str>(e),
                            Ok((suite, attempt)) => out.is_ok()
                                && keys@ == seen@.insert((workflow, n))
                                && next.latest@ == latest_after(events.latest@, workflow, n, target)
                                && next.runs@ == events.runs@.insert(run, ActionEvent {
                                    suite, workflow, sequence: n, attempt, target,
                                    completed: state@ != "pending"@,
                                }),
                        }
                },
            },
    }
}

/// Check freshness at the original decision point. Publish the key and
/// both indexes together only after the suite and attempt have succeeded.
pub(crate) fn record_action<N, I>(
    events: &mut Events, seen: &mut BTreeSet<(u64, u64)>, run: u64, workflow: u64,
    target: bool, outcome: Result<&'static str, &'static str>, number: N, identity: I,
) -> (out: Result<(), &'static str>)
    where N: FnOnce() -> Result<u64, &'static str>,
          I: FnOnce() -> Result<(u64, u64), &'static str>,
    requires
        old(events).valid(), btree_set_inv(old(seen)),
        outcome.is_ok() ==> number.requires(()),
        forall|n: u64| outcome.is_ok() && #[trigger] number.ensures((), Ok(n))
            && !old(seen)@.contains((workflow, n)) ==> identity.requires(()),
    ensures
        final(events).valid(), btree_set_inv(final(seen)),
        out.is_err() ==> *final(events) == *old(events) && *final(seen) == *old(seen),
        recorded_action(old(events), old(seen), run, workflow, target,
            outcome, number, identity, final(events), final(seen), out),
{
    let prior = &*seen;
    let fresh = |key: (u64, u64)| -> (yes: bool)
        ensures yes == !prior@.contains(key),
    {
        !prior.contains(&key)
    };
    let event = match action_event(workflow, target, outcome, number, fresh, identity) {
        Err(error) => return Err(error),
        Ok(event) => event,
    };
    seen.insert((event.workflow, event.sequence));
    index_action(events, run, event);
    Ok(())
}

/// Target errors retain their original text and bypass all remaining fields.
/// Otherwise pass this row's classification and readers to the same transaction.
pub(crate) fn record_observation<O, N, I>(
    events: &mut Events, seen: &mut BTreeSet<(u64,u64)>, run: u64, workflow: u64,
    target: Result<bool,String>, observe: O, number: N, identity: I,
) -> (out: Result<(),String>)
    where O: FnOnce() -> Result<&'static str, &'static str>,
          N: FnOnce() -> Result<u64, &'static str>,
          I: FnOnce() -> Result<(u64,u64), &'static str>,
    requires old(events).valid(), btree_set_inv(old(seen)),
        target.is_ok() ==> observe.requires(()),
        forall|s: Result<&'static str,&'static str>| target.is_ok() && s.is_ok() && #[trigger] observe.ensures((), s)
            ==> number.requires(()),
        forall|s: Result<&'static str,&'static str>, n: u64| target.is_ok() && s.is_ok() && #[trigger] observe.ensures((), s)
            && #[trigger] number.ensures((), Ok(n)) && !old(seen)@.contains((workflow,n))
            ==> identity.requires(()),
    ensures final(events).valid(), btree_set_inv(final(seen)),
        out.is_err() ==> *final(events) == *old(events) && *final(seen) == *old(seen),
        match target {
            Err(e) => out == Err::<(),String>(e),
            Ok(selected) => exists|state: Result<&'static str,&'static str>, result: Result<(),&'static str>|
                observe.ensures((),state) &&
                #[trigger] recorded_action(old(events), old(seen), run, workflow, selected,
                    state, number, identity, final(events), final(seen), result)
                && match result {
                    Err(reason) => out matches Err(e) && e@ == reason@,
                    Ok(()) => out.is_ok(),
                },
        },
{
    let selected = match target { Err(e) => return Err(e), Ok(value) => value };
    let state = observe();
    assert(observe.ensures((),state));
    let result = record_action(events, seen, run, workflow, selected, state, number, identity);
    match result { Err(reason) => Err(reason.to_string()), Ok(()) => Ok(()) }
}

/// A workflow ID is mandatory even on an unrelated row. Only selected
/// workflows can contribute a run or fail the remaining field observations.
#[verifier::prophetic]
pub open spec fn action_step<'a, R: 'a, S, W, A>(
    row: (&'a u64, &'a R), selected: Set<u64>, workflow: W, apply: A, before: S,
    after: Result<S, String>,
) -> bool
    where W: Fn(&'a R) -> Option<u64>, A: Fn(S, u64, u64, &'a R) -> Result<S, String>,
{
    exists|id: Option<u64>| #[trigger] workflow.ensures((row.1,), id) &&
        match id {
            Some(w) if w > 0 => if selected.contains(w) {
                apply.ensures((before, *row.0, w, row.1), after)
            } else { after == Ok::<S, String>(before) },
            _ => after matches Err(e) && e@ == "invalid Actions run ID"@,
        }
}

pub(crate) fn visit_action<'a, R: 'a, S, W, A>(
    row: (&'a u64, &'a R), selected: &BTreeSet<u64>, workflow: W, apply: A, state: S,
) -> (out: Result<S, String>)
    where W: Fn(&'a R) -> Option<u64>, A: Fn(S, u64, u64, &'a R) -> Result<S, String>,
    requires btree_set_inv(selected), workflow.requires((row.1,)),
        forall|w: u64| selected@.contains(w) ==> apply.requires((state, *row.0, w, row.1)),
    ensures action_step(row, selected@, workflow, apply, state, out),
{
    let raw = workflow(row.1);
    assert(workflow.ensures((row.1,), raw));
    let w = match positive_id(raw) {
        Some(w) => w,
        None => return Err("invalid Actions run ID".to_string()),
    };
    if !selected.contains(&w) { return Ok(state); }
    apply(state, *row.0, w, row.1)
}

/// Each successful row, including a skipped workflow, contributes one state.
/// A failed row must immediately follow that successful prefix.
#[verifier::prophetic]
pub open spec fn action_prefix<'a, R: 'a, S, W, A>(
    rows: Seq<(&'a u64, &'a R)>, selected: Set<u64>, workflow: W, apply: A,
    start: S, states: Seq<S>,
) -> bool
    where W: Fn(&'a R) -> Option<u64>, A: Fn(S, u64, u64, &'a R) -> Result<S, String>,
{
    &&& 0 < states.len() <= rows.len() + 1
    &&& states[0] == start
    &&& forall|i: int| 0 <= i < states.len() - 1 ==>
        #[trigger] action_step(rows[i], selected, workflow, apply, states[i], Ok(states[i+1]))
}

#[verifier::prophetic]
pub open spec fn action_scan<'a, R: 'a, S, W, A>(
    runs: Map<u64, R>, selected: Set<u64>, workflow: W, apply: A, start: S,
    rows: Seq<(&'a u64, &'a R)>, states: Seq<S>, out: Result<S, String>,
) -> bool
    where W: Fn(&'a R) -> Option<u64>, A: Fn(S, u64, u64, &'a R) -> Result<S, String>,
{
    &&& rows.len() == runs.dom().len()
    &&& forall|k:u64| #[trigger] runs.contains_key(k) ==> rows.contains((&k, &runs[k]))
    &&& increasing_seq(rows.map_values(|kv: (&u64, &R)| *kv.0))
    &&& action_prefix(rows, selected, workflow, apply, start, states)
    &&& match out {
        Ok(s) => states.len() == rows.len() + 1 && states.last() == s,
        Err(e) => states.len() <= rows.len() && action_step(rows[states.len()-1],
            selected, workflow, apply, states.last(), Err(e)),
    }
}

/// Walk the existing index once. The row and state histories are ghost values.
pub(crate) fn scan_actions<'a, R: 'a, S, W, A>(
    runs: &'a BTreeMap<u64, R>, selected: &BTreeSet<u64>, start: S, workflow: W, apply: A,
) -> (out: Result<S, String>)
    where W: Fn(&'a R) -> Option<u64> + Copy, A: Fn(S, u64, u64, &'a R) -> Result<S, String> + Copy,
    requires btree_map_inv(runs), btree_set_inv(selected),
        forall|r: &'a R| workflow.requires((r,)),
        forall|s:S, id:u64, w:u64, r:&'a R| selected@.contains(w) ==> apply.requires((s,id,w,r)),
    ensures exists|rows: Seq<(&'a u64, &'a R)>, states: Seq<S>|
        #[trigger] action_scan(runs@, selected@, workflow, apply, start, rows, states, out),
{
    let mut iter = runs.iter();
    let ghost rows = iter.remaining();
    let ghost mut states = seq![start];
    let mut state = start;
    loop
        invariant
            btree_set_inv(selected),
            forall|r: &'a R| workflow.requires((r,)),
            forall|s:S, id:u64, w:u64, r:&'a R| selected@.contains(w) ==> apply.requires((s,id,w,r)),
            rows.len() == runs@.dom().len(),
            forall|k:u64| #[trigger] runs@.contains_key(k) ==> rows.contains((&k, &runs@[k])),
            increasing_seq(rows.map_values(|kv: (&u64, &R)| *kv.0)),
            action_prefix(rows, selected@, workflow, apply, start, states),
            state == states.last(),
            iter.remaining() == rows.skip((states.len()-1) as int),
        decreases iter.remaining().len(),
    {
        let row = match iter.next() {
            None => {
                assert(action_scan(runs@, selected@, workflow, apply, start, rows, states, Ok(state)));
                return Ok(state);
            },
            Some(pair) => pair,
        };
        let ghost i = states.len() - 1;
        assert(row == rows[i]);
        let next = match visit_action(row, selected, workflow, apply, state) {
            Err(e) => {
                assert(action_scan(runs@, selected@, workflow, apply, start, rows, states, Err(e)));
                return Err(e);
            },
            Ok(s) => s,
        };
        proof {
            let before = states;
            states = states.push(next);
            assert forall|j:int| 0 <= j < states.len()-1 implies
                #[trigger] action_step(rows[j], selected@, workflow, apply, states[j], Ok(states[j+1])) by {
                if j < i {
                    assert(action_step(rows[j], selected@, workflow, apply, before[j], Ok(before[j+1])));
                }
            }
            assert(iter.remaining() =~= rows.skip(i+1));
        }
        state = next;
    }
}

/// An absent required job is pending even before its workflow is known.
/// The optional wake-up run has no bearing on a terminal PR result.
pub(crate) fn pending_actions(outcome: &str, shared: bool, foreign: bool,
    unresolved: bool, listed: bool, requested: bool) -> (actions: (bool,bool))
    ensures actions.0 == (outcome@ == "pending"@ && (shared || foreign || unresolved)),
        actions.1 == (outcome@ == "pending"@ && requested && (shared || listed)),
{
    let pending = wait_for_pr(outcome);
    (pending && (shared || foreign || unresolved), pending && requested && (shared || listed))
}

pub fn compatible_required_success(
    previous: &str, next: &str, first_workflow: Option<u64>,
    workflow: Option<u64>, new_suite: bool,
) -> (accepted: bool)
    ensures accepted == (previous@ == "SUCCESS"@ && next@ == "SUCCESS"@
        && workflow.is_some() && first_workflow == workflow && new_suite),
{
    same_text(previous, "SUCCESS") && same_text(next, "SUCCESS") && new_suite
        && match workflow { Some(id) => matches_pr_number(first_workflow, id), None => false }
}

pub fn missing_check_state(observed: Option<&str>) -> (state: &str)
    ensures state == match observed { Some(raw) => raw, None => "MISSING" },
{
    match observed { Some(state) => state, None => "MISSING" }
}

pub open spec fn receipt_state_spec(state: Seq<char>, legacy: bool) -> Seq<char> {
    if legacy && (state == "NEUTRAL"@ || state == "SKIPPED"@) { "SUCCESS"@ } else { state }
}

/// The legacy consumer accepts GitHub's two non-failing completed check conclusions.
pub fn receipt_state(state: &str, legacy: bool) -> (effective: &str)
    ensures effective@ == receipt_state_spec(state@, legacy),
{
    if legacy && (same_text(state, "NEUTRAL") || same_text(state, "SKIPPED")) { "SUCCESS" } else { state }
}

pub open spec fn required_state_spec(observed: Option<&str>, any_empty: bool,
    same_name_empty: bool, legacy: bool) -> &str
{
    match observed {
        Some(raw) => if !any_empty || (!same_name_empty
            && check_class_spec(receipt_state_spec(raw@, legacy)) == CheckClass::Failed)
            { raw } else { "MISSING" },
        None => "MISSING",
    }
}

/// An unresolved suite prevents green. Keep the raw conclusion of a failure
/// only when its name is independent and the selected policy considers it red.
pub(crate) fn required_check_state(
    observed: Option<&str>, any_empty: bool, same_name_empty: bool, legacy: bool,
) -> (state: &str)
    ensures state == required_state_spec(observed, any_empty, same_name_empty, legacy),
{
    if !any_empty { return missing_check_state(observed); }
    if let Some(raw) = observed {
        if !same_name_empty && matches!(classify_check(receipt_state(raw, legacy)), CheckClass::Failed) {
            return raw;
        }
    }
    "MISSING"
}

/// A legacy wait can resume when GitHub again reports the requested PR revision.
pub fn receipt_wait_outcome(outcome: &str, legacy: bool) -> (effective: &str)
    ensures effective@ == (if legacy && outcome@ == "stale"@ { "pending"@ } else { outcome@ }),
{
    if legacy && same_text(outcome, "stale") { "pending" } else { outcome }
}

pub fn watch_green(outcome: &str, expected: &str, observed: &str, complete: bool, states: &[&str])
    -> (green: bool)
    ensures green == (outcome@ == "passed"@ && expected@ == observed@ && complete
        && states@.len() > 0 && forall|i: int| 0 <= i < states@.len() ==> (#[trigger] states@[i])@ == "SUCCESS"@),
{
    if !same_text(outcome, "passed") || !same_text(expected, observed) || !complete || states.is_empty() {
        return false;
    }
    let mut i = 0;
    while i < states.len()
        invariant i <= states.len(),
            forall|j: int| 0 <= j < i ==> (#[trigger] states@[j])@ == "SUCCESS"@,
        decreases states.len() - i,
    {
        if !same_text(states[i], "SUCCESS") { return false; }
        i += 1;
    }
    true
}

pub fn watch_receipt_exit(outcome: &str) -> (code: u8)
    ensures code == (if outcome@ == "green"@ { 0u8 } else if outcome@ == "red"@ { 1u8 }
        else if outcome@ == "stale"@ || outcome@ == "closed"@ { 4u8 }
        else if outcome@ == "timeout"@ { 124u8 } else { 69u8 }),
{
    if same_text(outcome, "green") { 0 } else if same_text(outcome, "red") { 1 }
    else if same_text(outcome, "stale") || same_text(outcome, "closed") { 4 }
    else if same_text(outcome, "timeout") { 124 } else { 69 }
}

pub fn fold_required_checks(states: &[&str]) -> (outcome: SnapshotOutcome)
    ensures outcome == snapshot_outcome_spec(false, false,
        exists|i: int| 0 <= i < states@.len() && check_class_spec((#[trigger] states@[i])@) == CheckClass::Failed,
        exists|i: int| 0 <= i < states@.len() && check_class_spec((#[trigger] states@[i])@) == CheckClass::Pending),
{
    let mut failed = false;
    let mut pending = false;
    let mut i = 0;
    while i < states.len()
        invariant
            i <= states.len(),
            failed == (exists|j: int| 0 <= j < i && check_class_spec((#[trigger] states@[j])@) == CheckClass::Failed),
            pending == (exists|j: int| 0 <= j < i && check_class_spec((#[trigger] states@[j])@) == CheckClass::Pending),
        decreases states.len() - i,
    {
        match classify_check(states[i]) {
            CheckClass::Failed => failed = true,
            CheckClass::Pending => pending = true,
            _ => {},
        }
        i += 1;
    }
    snapshot_outcome(false, false, failed, pending)
}

pub fn snapshot_mergeability(
    state: &str, mergeable: &str, checks: SnapshotOutcome,
) -> (outcome: SnapshotOutcome)
    ensures outcome == (if state@ == "OPEN"@ && mergeable@ == "UNKNOWN"@
        && checks == SnapshotOutcome::Passed { SnapshotOutcome::Unknown } else { checks }),
{
    if pull_request_open(state) && same_text(mergeable, "UNKNOWN")
        && matches!(checks, SnapshotOutcome::Passed) {
        SnapshotOutcome::Unknown
    } else {
        checks
    }
}

mod rollup_inputs {
use std::collections::{BTreeMap, BTreeSet};

/// Each output uses the required slot, never the map's iteration order.
pub struct RequiredChecks<'a> {
    pub observed: BTreeMap<usize, &'a str>,
    pub empty: BTreeSet<usize>,
    pub unresolved: BTreeSet<usize>,
}

pub enum LatestCheck { Current, Superseded, Unresolved }
pub enum Origin { Ignore, Commit, PullRequest }

pub struct ActionEvent {
    pub suite: u64,
    pub workflow: u64,
    pub sequence: u64,
    pub attempt: u64,
    pub target: bool,
    pub completed: bool,
}

#[cfg_attr(not(verus_keep_ghost), derive(Default))]
pub struct Events {
    pub runs: BTreeMap<u64, ActionEvent>,
    pub latest: BTreeMap<u64, u64>,
}

/// The original workflow and suite still identify the source at registration.
/// Only PR runs need to consult the attempt index.
pub struct RequiredRow<'a> {
    pub slot: usize,
    pub name: &'a str,
    pub state: &'a str,
    pub empty: bool,
    pub origin: Origin,
    pub workflow: Option<u64>,
    pub suite: Option<u64>,
    pub run: Option<u64>,
    pub attempt: Option<u64>,
    pub check: Option<u64>,
}

pub struct PrSnapshot<T> {
    pub number: u64,
    pub node_id: Option<String>,
    pub url: String,
    pub head: String,
    pub branch: String,
    pub head_repository: String,
    pub base_oid: String,
    pub mergeable: String,
    pub pr_base_oid: String,
    pub pr_head_oid: String,
    pub state: String,
    pub draft: bool,
    pub auto_merge_enabled: bool,
    pub merge_commit: Option<String>,
    pub checks: Vec<T>,
    pub empty_latest: bool,
    pub defer_queue: bool,
    pub run_pin: Option<(u64, u64)>,
    pub outcome: &'static str,
}

/// The first snapshot supplies both the live and recorded heads. A missing
/// rollup is a protocol error, while a present null supplies no check rows.
pub struct RollupInput<'a,T> {
    pub observed: &'a str,
    pub state: &'a str,
    pub mergeable: &'a str,
    pub allow_conflict: bool,
    pub commit: Option<&'a str>,
    pub rollup: Option<(bool,&'a T)>,
    pub base: Option<&'a str>,
    pub number: u64,
    pub repo: &'a str,
    pub head: &'a str,
    pub recorded: &'a str,
    pub protected: bool,
    pub auto: bool,
}

pub struct Target<'a> {
    pub number: u64,
    pub repo: &'a str,
    pub head: &'a str,
    pub base: &'a str,
    pub recorded: &'a str,
    pub protected: bool,
    pub auto: bool,
}

pub struct Association<'a> {
    pub count: Option<u64>,
    pub more: Option<bool>,
    pub rows: Option<usize>,
    pub number: Option<u64>,
    pub repo: Option<&'a str>,
    pub head: Option<&'a str>,
    pub base: Option<&'a str>,
}

/// Compare whole fields, including absent or null values as projected by JSON indexing.
pub struct PageIdentity<'a,T> {
    pub created: &'a T,
    pub merge: &'a T,
    pub branch_prs: &'a T,
    pub commit_prs: &'a T,
}

pub struct ContextPage<'a,T> {
    pub identity: PageIdentity<'a,T>,
    pub commit: Option<&'a str>,
    pub recorded: Option<&'a str>,
    pub number: Option<u64>,
    pub base: Option<&'a str>,
}

pub struct Eligibility {
    pub state: bool,
    pub head: bool,
    pub branch: bool,
    pub repo: bool,
    pub draft: bool,
    pub mergeable: bool,
    pub queue: bool,
}

pub struct SuitePage<'a,T> {
    pub app: &'a T,
    pub run: &'a T,
    pub node: Option<&'a str>,
    pub id: Option<u64>,
    pub commit: Option<&'a str>,
    pub repo: Option<&'a str>,
}

/// Projected fields for a named check that reached a required slot.
pub struct CheckSource<'a> {
    pub app: Option<u64>,
    pub status: bool,
    pub has_run: bool,
    pub event: Option<&'a str>,
    pub workflow: Option<u64>,
    pub suite: Option<u64>,
    pub run: Option<u64>,
    pub attempt: Option<u64>,
    pub check: Option<u64>,
}

/// Raw check fields. An explicit null is distinct from an absent conclusion.
pub struct RunInput<'a> {
    pub check: Option<u64>,
    pub name: Option<&'a str>,
    pub status: Option<&'a str>,
    pub conclusion: Option<&'a str>,
    pub explicit_null: bool,
    pub commit: Option<&'a str>,
    pub suite: Option<u64>,
}

/// Fields projected from a top-level or suite check connection. A present
/// but malformed total is different from an absent one on a single page.
pub struct CheckPage<T> {
    pub nodes: Option<Vec<T>>,
    pub count: Option<Option<u64>>,
    pub more: Option<bool>,
    pub cursor: Option<String>,
}

pub struct MemberPage<'a,T> {
    pub key: Option<&'a str>,
    pub origin: (&'a T,&'a T),
    pub first: &'a T,
    pub more: Option<bool>,
    pub rows: Option<&'a [T]>,
    pub count: Option<Option<u64>>,
    pub null_cursor: bool,
}

pub struct StatusInput<'a> {
    pub commit: Option<&'a str>,
    pub state: Option<&'a str>,
    pub context: Option<&'a str>,
}

pub struct ContextInput<'a,T> {
    pub kind: Option<&'a str>,
    pub status: StatusInput<'a>,
    pub run: RunInput<'a>,
    pub page: MemberPage<'a,T>,
    pub app: Option<u64>,
    pub legacy: bool,
    pub has_run: bool,
    pub event: Option<&'a str>,
    pub workflow: Option<u64>,
    pub run_id: Option<u64>,
    pub attempt: Option<u64>,
}

pub struct ContextState<'a,T,S> {
    pub source: S,
    pub owners: BTreeMap<u64,u64>,
    pub suites: super::SuiteIndex<'a>,
    pub origins: super::SuiteOrigins<'a,T>,
    pub cache: super::SuiteCache<'a,T>,
    pub rows: Vec<RequiredRow<'a>>,
    pub workflows: BTreeSet<u64>,
}

pub struct RunRevision<'a> {
    pub pr_head: &'a str,
    pub live: &'a str,
    pub shared: bool,
    pub merge: Option<&'a str>,
}

pub struct Selection<R> {
    pub select: bool,
    pub events: Events,
    pub listing: Option<BTreeMap<u64,R>>,
}

pub struct Delivery<'a, S, R> {
    pub source: S,
    pub cache: super::AttemptCache<R>,
    pub jobs: BTreeMap<(usize,u64),bool>,
    pub checks: RequiredChecks<'a>,
    pub first: BTreeMap<usize,Option<u64>>,
    pub seen: BTreeSet<(usize,u64)>,
}
}
pub(crate) use self::rollup_inputs::{ActionEvent, Delivery, Events, Target, PrSnapshot, RollupInput, Association, PageIdentity, ContextPage, Eligibility, SuitePage, CheckSource, RunInput, MemberPage, CheckPage, StatusInput, ContextInput, ContextState, RunRevision, Selection, LatestCheck, Origin, RequiredChecks, RequiredRow};

impl<'a> RequiredChecks<'a> {
    pub open spec fn valid(&self) -> bool {
        btree_map_inv(&self.observed) && btree_set_inv(&self.empty) && btree_set_inv(&self.unresolved)
    }

    pub open spec fn raw(&self, i: usize, legacy: bool) -> &'a str {
        let waiting = self.unresolved@.contains(i);
        required_state_spec(
            if self.observed@.contains_key(i) { Some(self.observed@[i]) } else { None },
            !self.empty@.is_empty() || waiting, self.empty@.contains(i) || waiting, legacy)
    }

    pub open spec fn class(&self, i: usize, legacy: bool) -> CheckClass {
        check_class_spec(receipt_state_spec(self.raw(i, legacy)@, legacy))
    }

    pub open spec fn has(&self, n: nat, legacy: bool, class: CheckClass) -> bool {
        exists|j: int| 0 <= j < n && #[trigger] self.class(j as usize, legacy) == class
    }

    pub open spec fn verdict(&self, n: nat, legacy: bool,
        state: Seq<char>, mergeable: Seq<char>) -> Seq<char>
    {
        if self.has(n, legacy, CheckClass::Failed) {
            "failed"@
        } else if self.has(n, legacy, CheckClass::Pending) {
            "pending"@
        } else if state == "OPEN"@ && mergeable == "UNKNOWN"@ { "unknown"@ }
        else { "passed"@ }
    }
}

pub(crate) fn start_required<'a>() -> (out: (
    RequiredChecks<'a>, BTreeMap<usize, Option<u64>>, BTreeSet<(usize, u64)>,
))
    ensures
        out.0.valid(), btree_map_inv(&out.1), btree_set_inv(&out.2),
        out.0.observed@ == Map::<usize, &'a str>::empty(),
        out.0.empty@ == Set::<usize>::empty(),
        out.0.unresolved@ == Set::<usize>::empty(),
        out.1@ == Map::<usize, Option<u64>>::empty(),
        out.2@ == Set::<(usize, u64)>::empty(),
{
    let checks = RequiredChecks {
        observed: BTreeMap::new(), empty: BTreeSet::new(), unresolved: BTreeSet::new(),
    };
    (checks, BTreeMap::new(), BTreeSet::new())
}

pub open spec fn accepts_source<'a>(
    prior: Map<usize, &'a str>, first: Map<usize, Option<u64>>, seen: Set<(usize, u64)>,
    slot: usize, state: &'a str, workflow: Option<u64>, suite: Option<u64>,
) -> bool {
    !prior.contains_key(slot) || (prior[slot]@ == "SUCCESS"@ && state@ == "SUCCESS"@
        && workflow.is_some() && first.contains_key(slot) && first[slot] == workflow
        && suite.is_some() && !seen.contains((slot, suite.unwrap())))
}

/// The first observation fixes the workflow for this required name.
/// A later row may repeat success only from a different suite of that
/// workflow. Empty suites signal a gap without supplying a source.
pub(crate) fn record_required<'a>(
    checks: &mut RequiredChecks<'a>, first: &mut BTreeMap<usize, Option<u64>>,
    seen: &mut BTreeSet<(usize, u64)>, slot: usize, state: &'a str,
    workflow: Option<u64>, suite: Option<u64>, empty: bool,
) -> (out: Result<(), &'static str>)
    requires old(checks).valid(), btree_map_inv(old(first)), btree_set_inv(old(seen)),
    ensures
        final(checks).valid(), btree_map_inv(final(first)), btree_set_inv(final(seen)),
        final(checks).unresolved@ == old(checks).unresolved@,
        final(checks).empty@ == if empty { old(checks).empty@.insert(slot) }
            else { old(checks).empty@ },
        ({
            let prior = old(checks).observed@;
            let repeat = prior.contains_key(slot);
            let accept = accepts_source(prior, old(first)@, old(seen)@, slot, state, workflow, suite);
            let record = !empty && accept;
            &&& out == if empty || accept { Ok(()) } else { Err("empty or ambiguous check name") }
            &&& final(checks).observed@ == if record { prior.insert(slot, state) } else { prior }
            &&& final(first)@ == if record && !repeat { old(first)@.insert(slot, workflow) }
                else { old(first)@ }
            &&& final(seen)@ == if record && suite.is_some() {
                old(seen)@.insert((slot, suite.unwrap()))
            } else { old(seen)@ }
        }),
{
    if empty {
        checks.empty.insert(slot);
        return Ok(());
    }
    if let Some(previous) = checks.observed.get(&slot) {
        let original = match first.get(&slot) { Some(id) => *id, None => None };
        let fresh = match suite { Some(id) => !seen.contains(&(slot, id)), None => false };
        if !compatible_required_success(*previous, state, original, workflow, fresh) {
            return Err("empty or ambiguous check name");
        }
    } else {
        first.insert(slot, workflow);
    }
    if let Some(id) = suite { seen.insert((slot, id)); }
    checks.observed.insert(slot, state);
    Ok(())
}

impl<'a, S, R> Delivery<'a, S, R> {
    pub open spec fn valid(&self) -> bool {
        &&& self.checks.valid()
        &&& btree_map_inv(&self.first) && btree_set_inv(&self.seen)
        &&& btree_map_inv(&self.jobs) && btree_map_inv(&self.cache)
        &&& forall|k:AttemptKey| self.cache@.contains_key(k) ==>
            btree_map_inv(&#[trigger] self.cache@[k])
    }

    pub open spec fn empty(&self, source:S) -> bool {
        &&& self.source == source && self.cache@.is_empty() && self.jobs@.is_empty()
        &&& self.checks.observed@.is_empty() && self.checks.empty@.is_empty()
        &&& self.checks.unresolved@.is_empty() && self.first@.is_empty() && self.seen@.is_empty()
    }
}

pub(crate) fn start_delivery<'a, S, R>(source: S) -> (d: Delivery<'a, S, R>)
    ensures d.valid(), d.empty(source),
{
    let (checks, first, seen) = start_required();
    Delivery { source, cache: BTreeMap::new(), jobs: BTreeMap::new(), checks, first, seen }
}

/// The first error does not supply a check. Skipping a source preserves every
/// observation, including the first workflow and all already recorded suites.
pub open spec fn registration<'a, S, R>(
    row: &RequiredRow<'a>, before: &Delivery<'a,S,R>, after: &Delivery<'a,S,R>,
    keep: Result<bool, String>, out: Result<(), String>,
) -> bool {
    let slot = row.slot;
    let prior = before.checks.observed@;
    let repeat = prior.contains_key(slot);
    let accept = accepts_source(prior, before.first@, before.seen@, slot, row.state,
        row.workflow, row.suite);
    let record = keep == Ok::<bool,String>(true) && !row.empty && accept;
    &&& match keep {
        Err(e) => out == Err::<(),String>(e),
        Ok(true) if !row.empty && !accept => out matches Err(e) && e@ == "empty or ambiguous check name"@,
        _ => out.is_ok(),
    }
    &&& after.checks.empty@ == if keep == Ok::<bool,String>(true) && row.empty {
        before.checks.empty@.insert(slot)
    } else { before.checks.empty@ }
    &&& after.checks.observed@ == if record { prior.insert(slot, row.state) } else { prior }
    &&& after.first@ == if record && !repeat { before.first@.insert(slot, row.workflow) }
        else { before.first@ }
    &&& after.seen@ == if record && row.suite.is_some() {
        before.seen@.insert((slot, row.suite.unwrap()))
    } else { before.seen@ }
}

pub open spec fn unchanged_jobs<'a,S,R>(
    before: &Delivery<'a,S,R>, after: &Delivery<'a,S,R>,
) -> bool {
    after.jobs@ == before.jobs@ && after.checks.unresolved@ == before.checks.unresolved@
}

#[verifier::prophetic]
pub open spec fn tracked_result<'a,S,R,L,I,P>(
    row: &RequiredRow<'a>, before: &Delivery<'a,S,R>, after: &Delivery<'a,S,R>,
    selection: LatestCheck, workflow:u64, attempt:u64, read:L, identity:I, project:P,
    reply: (S, Result<bool, String>), out: Result<(), String>,
) -> bool
    where L: FnOnce(S, u64, u64) -> JobPage<S,R>,
        I: Fn(&R) -> JobIdentity, P: Fn(&R) -> JobFields<'_>,
{
    let key = (row.slot, workflow);
    attempt_result(before.cache@, after.cache@,
        (row.run.unwrap(), attempt), selection, row.empty, row.check, row.name,
        row.state, before.source, read, identity, project, reply)
    && reply.0 == after.source && match reply.1 {
        Err(e) => unchanged_jobs(before, after)
            && registration(row, before, after, Err(e), out),
        Ok(found) => {
            let keep = keep_job(selection, row.empty, attempt, found);
            &&& after.checks.unresolved@ == if selection != LatestCheck::Superseded && !keep {
                before.checks.unresolved@.insert(row.slot)
            } else { before.checks.unresolved@ }
            &&& after.jobs@ == before.jobs@.insert(key, if keep { !row.empty }
                else { before.jobs@.contains_key(key) && before.jobs@[key] })
            &&& registration(row, before, after, Ok(keep), out)
        }
    }
}

#[verifier::prophetic]
pub open spec fn required_step<'a,S,R,L,I,P>(
    events: &Events, row: &RequiredRow<'a>, before: &Delivery<'a,S,R>, after: &Delivery<'a,S,R>,
    read: L, identity: I, project: P, out: Result<(), String>,
) -> bool
    where L: FnOnce(S, u64, u64) -> JobPage<S,R>,
        I: Fn(&R) -> JobIdentity, P: Fn(&R) -> JobFields<'_>,
{
    let untouched = before.source == after.source && before.cache@ == after.cache@
        && unchanged_jobs(before, after);
    if row.origin != Origin::PullRequest {
        untouched && registration(row, before, after, Ok(row.origin == Origin::Commit), out)
    } else {
        let run = match row.run {
            Some(id) => run_result(events, id, row.workflow, row.suite, row.attempt),
            None => Err("invalid Actions run"),
        };
        match run {
            Err(e) => untouched && registration(row, before, after, Ok(false), Ok(()))
                && (out matches Err(error) && error@ == e@),
            Ok(None) => untouched && registration(row, before, after, Ok(false), out),
            Ok(Some((selection, workflow, attempt))) => {
                // A lookup error must be the original error. A successful lookup
                // may still be rejected by registration.
                ||| tracked_result(row, before, after, selection, workflow, attempt,
                        read, identity, project, (after.source, Ok(false)), out)
                ||| tracked_result(row, before, after, selection, workflow, attempt,
                        read, identity, project, (after.source, Ok(true)), out)
                ||| out.is_err() && tracked_result(row, before, after, selection, workflow, attempt,
                        read, identity, project, (after.source, Err(out.unwrap_err())), out)
            },
        }
    }
}

#[verifier::prophetic]
pub open spec fn job_reader<S,R,L,I,P>(read: L, identity: I, project: P) -> bool
    where L: FnOnce(S, u64, u64) -> JobPage<S,R>,
        I: Fn(&R) -> JobIdentity, P: Fn(&R) -> JobFields<'_>,
{
    &&& forall|s:S,run:u64,a:u64| read.requires((s,run,a))
    &&& forall|s:S,run:u64,a:u64,next:S,jobs:BTreeMap<u64,R>|
        read.ensures((s,run,a),(next,Ok(jobs))) ==> btree_map_inv(&jobs)
    &&& forall|job:&R| identity.requires((job,))
    &&& forall|job:&R| project.requires((job,))
}

/// A foreign run never contributes a requirement. A local gap is tracked
/// even when no observation may be registered for it.
pub(crate) fn deliver_row<'a,S,R,L,I,P>(
    events: &Events, row: &RequiredRow<'a>, mut d: Delivery<'a,S,R>,
    read: L, identity: I, project: P,
) -> (out: (Delivery<'a,S,R>, Result<(), String>))
    where L: FnOnce(S, u64, u64) -> JobPage<S,R>,
        I: Fn(&R) -> JobIdentity, P: Fn(&R) -> JobFields<'_>,
    requires events.valid(), d.valid(), job_reader(read, identity, project),
    ensures out.0.valid(), required_step(events, row, &d, &out.0, read, identity, project, out.1),
{
    match row.origin {
        Origin::Ignore => return (d, Ok(())),
        Origin::Commit => {},
        Origin::PullRequest => {
            let id = match row.run {
                Some(id) => id,
                None => return (d, Err("invalid Actions run".to_string())),
            };
            let (selection, workflow, attempt) = match required_run(
                events, id, row.workflow, row.suite, row.attempt,
            ) {
                Err(e) => return (d, Err(e.to_string())),
                Ok(None) => return (d, Ok(())),
                Ok(Some(current)) => current,
            };
            let (next, lookup) = find_attempt_job(&mut d.cache, (id, attempt), &selection,
                row.empty, row.check, row.name, row.state, d.source, read, identity, project);
            d.source = next;
            let found = match lookup {
                Err(e) => return (d, Err(e)),
                Ok(found) => found,
            };
            if !track_job(&mut d.jobs, &mut d.checks.unresolved, (row.slot, workflow),
                selection, row.empty, attempt, found) {
                return (d, Ok(()));
            }
        },
    }
    match record_required(&mut d.checks, &mut d.first, &mut d.seen, row.slot, row.state,
        row.workflow, row.suite, row.empty) {
        Err(e) => (d, Err(e.to_string())),
        Ok(()) => (d, Ok(())),
    }
}

/// States are proof-only. Every row before a failure succeeded in context
/// order, including skipped rows. Only the failing row can supply the error.
#[verifier::prophetic]
pub open spec fn required_prefix<'a,S,R,L,I,P>(
    events: &Events, rows: Seq<RequiredRow<'a>>, start: Delivery<'a,S,R>,
    read: L, identity: I, project: P, states: Seq<Delivery<'a,S,R>>,
) -> bool
    where L: Fn(S, u64, u64) -> JobPage<S,R>,
        I: Fn(&R) -> JobIdentity, P: Fn(&R) -> JobFields<'_>,
{
    &&& 0 < states.len() <= rows.len()+1
    &&& states[0] == start
    &&& forall|j:int| 0 <= j < states.len()-1 ==>
        #[trigger] required_step(events, &rows[j], &states[j], &states[j+1],
            read, identity, project, Ok(()))
}

#[verifier::prophetic]
pub open spec fn required_scan<'a,S,R,L,I,P>(
    events: &Events, rows: Seq<RequiredRow<'a>>, start: Delivery<'a,S,R>,
    read: L, identity: I, project: P, states: Seq<Delivery<'a,S,R>>,
    last: Delivery<'a,S,R>, out: Result<Delivery<'a,S,R>,String>,
) -> bool
    where L: Fn(S, u64, u64) -> JobPage<S,R>,
        I: Fn(&R) -> JobIdentity, P: Fn(&R) -> JobFields<'_>,
{
    &&& required_prefix(events, rows, start, read, identity, project, states)
    &&& match out {
        Ok(d) => states.len() == rows.len()+1 && states.last() == d && last == d,
        Err(e) => states.len() <= rows.len() && required_step(events, &rows[states.len()-1],
            &states.last(), &last, read, identity, project, Err(e)),
    }
}

pub(crate) fn deliver_required<'a,S,R,L,I,P>(
    events: &Events, rows: &[RequiredRow<'a>], start: Delivery<'a,S,R>,
    read: L, identity: I, project: P,
) -> (out: Result<Delivery<'a,S,R>,String>)
    where L: Fn(S, u64, u64) -> JobPage<S,R> + Copy,
        I: Fn(&R) -> JobIdentity + Copy, P: Fn(&R) -> JobFields<'_> + Copy,
    requires events.valid(), start.valid(), job_reader(read, identity, project),
    ensures out matches Ok(d) ==> d.valid(),
        exists|states:Seq<Delivery<'a,S,R>>, last:Delivery<'a,S,R>|
            #[trigger] required_scan(events, rows@, start, read, identity, project, states, last, out),
{
    let ghost mut states = seq![start];
    let mut d = start;
    let mut i = 0;
    while i < rows.len()
        invariant
            i <= rows.len(), events.valid(), d.valid(), job_reader(read, identity, project),
            states.len() == i+1, d == states.last(),
            required_prefix(events, rows@, start, read, identity, project, states),
        decreases rows.len() - i,
    {
        let (next, result) = deliver_row(events, &rows[i], d, read, identity, project);
        if let Err(e) = result {
            assert(required_scan(events, rows@, start, read, identity, project, states, next, Err(e)));
            return Err(e);
        }
        proof {
            let before = states;
            states = states.push(next);
            assert forall|j:int| 0 <= j < states.len()-1 implies
                #[trigger] required_step(events, &rows@[j], &states[j], &states[j+1],
                    read, identity, project, Ok(())) by {
                if j < i {
                    assert(required_step(events, &rows@[j], &before[j], &before[j+1],
                        read, identity, project, Ok(())));
                }
            }
        }
        d = next;
        i += 1;
    }
    assert(required_scan(events, rows@, start, read, identity, project, states, d, Ok(d)));
    Ok(d)
}

#[verifier::prophetic]
pub open spec fn check_row<'a, R, F: Fn(&String, &'a str) -> R>(
    name: &String, raw: &'a str, row: R, project: F,
) -> bool {
    check_class_spec(raw@) != CheckClass::Unknown && project.ensures((name, raw), row)
}

#[verifier::prophetic]
pub open spec fn ordered_rows<'a, R, F: Fn(&String, &'a str) -> R>(
    names: Seq<String>, checks: &RequiredChecks<'a>, legacy: bool,
    before: Seq<R>, rows: Seq<R>, project: F,
) -> bool {
    &&& rows.take(before.len() as int) == before
    &&& before.len() <= rows.len() <= before.len() + names.len()
    &&& forall|j: int| before.len() <= j < rows.len() ==>
        check_row(&names[j - before.len()], checks.raw((j - before.len()) as usize, legacy),
            #[trigger] rows[j], project)
}

/// Append raw rows in configured order. Fold the effective state of those same
/// rows, including every row after a pending check. Report the first unknown.
pub(crate) fn required_rollup<'a, R, F: Fn(&String, &'a str) -> R>(
    names: &[String], checks: &RequiredChecks<'a>, legacy: bool, state: &str, mergeable: &str,
    rows: &mut Vec<R>, project: F,
) -> (out: (bool, Result<&'static str, &'a str>))
    requires checks.valid(), forall|name: &String, raw: &'a str| project.requires((name, raw)),
    ensures
        out.0 == !checks.empty@.is_empty(),
        ordered_rows(names@, checks, legacy, old(rows)@, final(rows)@, project),
        match out.1 {
            Ok(label) => final(rows)@.len() == old(rows)@.len() + names.len()
                && label@ == checks.verdict(names@.len(), legacy, state@, mergeable@),
            Err(raw) => {
                let i = final(rows)@.len() - old(rows)@.len();
                &&& i < names.len()
                &&& raw == checks.raw(i as usize, legacy)
                &&& check_class_spec(raw@) == CheckClass::Unknown
            },
        },
{
    let any_empty = !checks.empty.is_empty();
    let mut states = Vec::with_capacity(names.len());
    assert(rows@.take(rows@.len() as int) =~= rows@);
    let mut i = 0;
    while i < names.len()
        invariant
            checks.valid(), any_empty == !checks.empty@.is_empty(),
            forall|name: &String, raw: &'a str| project.requires((name, raw)),
            i <= names.len(), states@.len() == i, rows@.len() == old(rows)@.len() + i,
            ordered_rows(names@, checks, legacy, old(rows)@, rows@, project),
            forall|j: int| 0 <= j < i ==> (#[trigger] states@[j])@
                == receipt_state_spec(checks.raw(j as usize, legacy)@, legacy),
        decreases names.len() - i,
    {
        let waiting = checks.unresolved.contains(&i);
        let observed = match checks.observed.get(&i) { Some(s) => Some(*s), None => None };
        let raw = required_check_state(observed, any_empty || waiting,
            checks.empty.contains(&i) || waiting, legacy);
        assert(raw == checks.raw(i, legacy));
        if matches!(classify_check(raw), CheckClass::Unknown) { return (any_empty, Err(raw)); }
        states.push(receipt_state(raw, legacy));
        let row = project(&names[i], raw);
        assert(project.ensures((&names@[i as int], raw), row));
        let ghost prev = rows@;
        rows.push(row);
        proof {
            let n = old(rows)@.len();
            assert(rows@.take(n as int) =~= old(rows)@);
            assert forall|j: int| n <= j < rows@.len() implies
                check_row(&names@[j-n], checks.raw((j-n) as usize, legacy), #[trigger] rows@[j], project) by {
                if j < prev.len() {
                    assert(check_row(&names@[j-n], checks.raw((j-n) as usize, legacy), prev[j], project));
                }
            }
        }
        i += 1;
    }
    proof {
        assert forall|class: CheckClass| (exists|j: int| 0 <= j < names.len()
            && check_class_spec((#[trigger] states@[j])@) == class)
            == #[trigger] checks.has(names@.len(), legacy, class) by {
            if exists|j: int| 0 <= j < names.len() && check_class_spec((#[trigger] states@[j])@) == class {
                let j = choose|j: int| 0 <= j < names.len() && check_class_spec((#[trigger] states@[j])@) == class;
                assert(checks.class(j as usize, legacy) == class);
            }
            if exists|j: int| 0 <= j < names.len() && #[trigger] checks.class(j as usize, legacy) == class {
                let j = choose|j: int| 0 <= j < names.len() && #[trigger] checks.class(j as usize, legacy) == class;
                assert(check_class_spec(states@[j]@) == class);
            }
        }
    }
    let folded = fold_required_checks(&states);
    let outcome = snapshot_mergeability(state, mergeable, folded);
    (any_empty, Ok(snapshot_outcome_label(outcome)))
}

/// Queue deferral considers every indexed run, including runs from
/// other workflows that did not supply a required check.
fn has_foreign(events: &Events) -> (found: bool)
    requires events.valid(),
    ensures found == exists|id:u64| events.runs@.contains_key(id) && !events.runs@[id].target,
{
    let mut iter = events.runs.iter();
    loop
        invariant
            forall|id:u64| events.runs@.contains_key(id) && !events.runs@[id].target ==>
                iter.remaining().contains((&id, &events.runs@[id])),
            forall|i:int| 0 <= i < iter.remaining().len() ==> {
                let row = #[trigger] iter.remaining()[i];
                events.runs@.contains_key(*row.0) && events.runs@[*row.0] == *row.1
            },
        decreases iter.remaining().len(),
    {
        let ghost rows = iter.remaining();
        match iter.next() {
            None => { assert(iter.remaining().len() == 0); return false; },
            Some((_id, event)) => if !event.target {
                assert(events.runs@.contains_key(*_id) && !events.runs@[*_id].target);
                return true;
            },
        }
        proof {
            assert forall|id:u64| #[trigger] events.runs@.contains_key(id) && !events.runs@[id].target
                implies iter.remaining().contains((&id, &events.runs@[id])) by {
                let item = (&id, &events.runs@[id]);
                let i = rows.index_of(item);
                assert(0 < i && iter.remaining()[i-1] == item);
            }
        }
    }
}

#[verifier::prophetic]
pub open spec fn required_report<'a,R,T,F: Fn(&String, &'a str) -> T>(
    names: &[String], jobs: &BTreeMap<(usize,u64),bool>,
    before: &RequiredChecks<'a>, checks: &RequiredChecks<'a>,
    legacy: bool, state: &str, mergeable: &str, prefix: Seq<T>, rows: Seq<T>, project: F,
    empty: bool, previous: &'static str, outcome: &'static str, held: bool, defer: bool,
    shared: bool, requested: bool, events: Events, listing: Option<BTreeMap<u64,R>>,
    result: Result<Selection<R>, &'a str>,
) -> bool {
    &&& checks.valid() && checks.observed == before.observed && checks.empty == before.empty
    &&& forall|i:usize| #[trigger] checks.unresolved@.contains(i) ==
        (before.unresolved@.contains(i)
            || exists|w:u64| jobs@.contains_key((i,w)) && !jobs@[(i,w)])
    &&& empty == !before.empty@.is_empty()
    &&& ordered_rows(names@, checks, legacy, prefix, rows, project)
    &&& match result {
        Err(raw) => {
            let i = rows.len() - prefix.len();
            &&& i < names.len() && raw == checks.raw(i as usize, legacy)
            &&& check_class_spec(raw@) == CheckClass::Unknown
            &&& outcome == previous && defer == held
        },
        Ok(s) => {
            let pending = outcome@ == "pending"@;
            let foreign = exists|id:u64| events.runs@.contains_key(id) && !events.runs@[id].target;
            &&& rows.len() == prefix.len() + names.len()
            &&& outcome@ == checks.verdict(names@.len(), legacy, state@, mergeable@)
            &&& defer == (pending && (shared || foreign || !checks.unresolved@.is_empty()))
            &&& s.select == (pending && requested && (shared || listing.is_some()))
            &&& s.events == events && s.listing == listing
        },
    }
}

/// Finish the required report before consulting the optional wake-up run.
/// Keep its index and listing together across the snapshot borrow boundary.
pub(crate) fn finish_required<'a, R, T, F: Fn(&String, &'a str) -> T>(
    names: &[String], jobs: &BTreeMap<(usize,u64),bool>, checks: &mut RequiredChecks<'a>,
    legacy: bool, state: &str, mergeable: &str, rows: &mut Vec<T>, project: F,
    empty: &mut bool, outcome: &mut &'static str, defer: &mut bool,
    shared: bool, requested: bool, events: Events, listing: Option<BTreeMap<u64,R>>,
) -> (out: Result<Selection<R>, &'a str>)
    requires old(checks).valid(), btree_map_inv(jobs), events.valid(),
        forall|name: &String, raw: &'a str| project.requires((name, raw)),
    ensures required_report(names,jobs,old(checks),final(checks),legacy,state,mergeable,
        old(rows)@,final(rows)@,project,*final(empty),*old(outcome),*final(outcome),
        *old(defer),*final(defer),shared,requested,events,listing,out),
{
    missing_workflows(jobs, &mut checks.unresolved);
    let (any_empty, report) = required_rollup(names, checks, legacy, state, mergeable, rows, project);
    *empty = any_empty;
    *outcome = match report { Err(raw) => return Err(raw), Ok(label) => label };
    let (hold, select) = pending_actions(*outcome, shared, has_foreign(&events),
        !checks.unresolved.is_empty(), listing.is_some(), requested);
    *defer = hold;
    Ok(Selection { select, events, listing })
}

type Pin = Option<(u64,u64)>;
type PinResult = Result<Pin, String>;

/// The page reader distinguishes a terminal PR from an empty connection.
/// Only a successful evaluation can replace the binding used by run-watch.
pub(crate) fn deliver_rollup<'a,T,S,F>(
    opened: (S, Result<Option<(Target<'a>,Vec<T>)>,String>), pin: &mut Pin, evaluate: F,
) -> (out: Result<(),String>)
    where F: FnOnce(S,Target<'a>,Vec<T>,Pin) -> PinResult,
    requires opened.1 matches Ok(Some((target,rows))) ==>
        evaluate.requires((opened.0,target,rows,*old(pin))),
    ensures match opened.1 {
        Err(e) => out == Err::<(),String>(e) && *final(pin) == *old(pin),
        Ok(None) => out.is_ok() && *final(pin) == *old(pin),
        Ok(Some((target,rows))) => match out {
            Err(e) => *final(pin) == *old(pin)
                && evaluate.ensures((opened.0,target,rows,*old(pin)),Err(e)),
            Ok(()) => evaluate.ensures((opened.0,target,rows,*old(pin)),Ok(*final(pin))),
        },
    },
{
    let (target,rows) = match opened.1 {
        Err(e) => return Err(e),
        Ok(None) => return Ok(()),
        Ok(Some(pair)) => pair,
    };
    let reply = evaluate(opened.0,target,rows,*pin);
    match reply {
        Err(e) => Err(e),
        Ok(selected) => {
            *pin = selected;
            Ok(())
        },
    }
}

pub open spec fn pinned(events: &Events, id: u64, result: PinResult) -> bool {
    match pin_result(events, id) {
        Ok(pair) => result == Ok::<Pin,String>(Some(pair)),
        Err(reason) => result matches Err(e) && e@ == reason@,
    }
}

/// Look up the selected ID before examining the other rows. In particular
/// a present zero goes through the normal workflow scan, not the missing-field path.
#[verifier::prophetic]
pub open spec fn pin_from_rows<R, W, A>(
    rows: &BTreeMap<u64,R>, id: u64, shared: bool, workflow: W, scan: A, result: PinResult,
) -> bool
    where W: FnOnce(&R) -> Option<u64>,
          A: FnOnce(bool, &BTreeSet<u64>, &BTreeMap<u64,R>) -> Result<Events,String>,
{
    if !rows@.contains_key(id) {
        result matches Err(e) && e@ == "missing selected Actions workflow"@
    } else { exists|w:Option<u64>| #[trigger] workflow.ensures((&rows@[id],),w) && match w {
        None => result matches Err(e) && e@ == "missing selected Actions workflow"@,
        Some(key) => exists|keys:BTreeSet<u64>, index:Result<Events,String>|
            btree_set_inv(&keys) && keys@ == Set::<u64>::empty().insert(key)
            && #[trigger] scan.ensures((shared,&keys,rows),index)
            && match index {
                Err(e) => result == Err::<Pin,String>(e),
                Ok(events) => pinned(&events, id, result),
            },
    }}
}

fn checked_pin(events: &Events, id: u64) -> (result: PinResult)
    requires events.valid(),
    ensures pinned(events, id, result),
{
    match selected_run_pin(events, id) {
        Ok(pair) => Ok(Some(pair)),
        Err(e) => Err(e.to_string()),
    }
}

fn listed_pin<R, W, A>(rows: &BTreeMap<u64,R>, id: u64, shared: bool, workflow: W, scan: A)
    -> (result: PinResult)
    where W: FnOnce(&R) -> Option<u64>,
          A: FnOnce(bool, &BTreeSet<u64>, &BTreeMap<u64,R>) -> Result<Events,String>,
    requires btree_map_inv(rows), forall|row:&R| workflow.requires((row,)),
        forall|keys:&BTreeSet<u64>, data:&BTreeMap<u64,R>|
            btree_set_inv(keys) && btree_map_inv(data) ==> scan.requires((shared,keys,data)),
        forall|keys:&BTreeSet<u64>, data:&BTreeMap<u64,R>, events:Events|
            scan.ensures((shared,keys,data),Ok(events)) ==> events.valid(),
    ensures pin_from_rows(rows, id, shared, workflow, scan, result),
{
    let w = match rows.get(&id) { Some(row) => workflow(row), None => None };
    assert(rows@.contains_key(id) ==> workflow.ensures((&rows@[id],),w));
    let key = match w {
        None => return Err("missing selected Actions workflow".to_string()),
        Some(key) => key,
    };
    let mut keys = BTreeSet::new();
    keys.insert(key);
    let index = scan(shared, &keys, rows);
    let result = match index {
        Err(e) => Err(e),
        Ok(events) => checked_pin(&events, id),
    };
    assert(scan.ensures((shared,&keys, rows),index));
    assert(keys@ == Set::<u64>::empty().insert(key));
    result
}

pub open spec fn members_match(suite: u64, ids: Seq<u64>, owners: Map<u64,u64>) -> bool {
    forall|i:int| 0 <= i < ids.len() ==> owners.contains_key(#[trigger] ids[i]) && owners[ids[i]] == suite
}

fn check_members(suite: u64, ids: &[u64], owners: &BTreeMap<u64,u64>) -> (ok: bool)
    requires btree_map_inv(owners),
    ensures ok == members_match(suite, ids@, owners@),
{
    let mut observed = Vec::with_capacity(ids.len());
    while observed.len() < ids.len()
        invariant
            btree_map_inv(owners), observed.len() <= ids.len(),
            forall|j:int| 0 <= j < observed.len() ==> (#[trigger] observed@[j])
                == if owners@.contains_key(ids@[j]) { Some(owners@[ids@[j]]) } else { None },
        decreases ids.len() - observed.len(),
    {
        let i = observed.len();
        let id = ids[i];
        let owner = match owners.get(&id) { Some(n) => Some(*n), None => None };
        observed.push(owner);
    }
    let valid = latest_members_belong(suite, &observed);
    proof {
        if valid {
            assert forall|i:int| 0 <= i < ids.len() implies
                owners@.contains_key(#[trigger] ids@[i]) && owners@[ids@[i]] == suite by {
                assert(observed@[i] == Some(suite));
            }
        } else if members_match(suite, ids@, owners@) {
            assert forall|j:int| 0 <= j < observed.len() implies (#[trigger] observed@[j]) == Some(suite) by {
                assert(owners@.contains_key(ids@[j]) && owners@[ids@[j]] == suite);
            }
        }
    }
    valid
}

pub open spec fn suites_complete<K>(suites: Map<u64,(K,Vec<u64>)>, owners: Map<u64,u64>) -> bool {
    forall|id:u64| #[trigger] suites.contains_key(id) ==> members_match(id, suites[id].1@, owners)
}

/// A suite is required to be complete even if none of its checks is required.
fn complete_suites<K>(suites: &BTreeMap<u64,(K,Vec<u64>)>, owners: &BTreeMap<u64,u64>) -> (ok: bool)
    requires btree_map_inv(suites), btree_map_inv(owners),
    ensures ok == suites_complete(suites@, owners@),
{
    let mut iter = suites.iter();
    loop
        invariant
            btree_map_inv(owners),
            forall|id:u64| #[trigger] suites@.contains_key(id) && !members_match(id, suites@[id].1@, owners@)
                ==> iter.remaining().contains((&id, &suites@[id])),
            forall|i:int| 0 <= i < iter.remaining().len() ==> {
                let row = #[trigger] iter.remaining()[i];
                suites@.contains_key(*row.0) && suites@[*row.0] == *row.1
            },
        decreases iter.remaining().len(),
    {
        let ghost before = iter.remaining();
        match iter.next() {
            None => { assert(iter.remaining().len() == 0); return true; },
            Some((id, row)) => if !check_members(*id, &row.1, owners) {
                assert(suites@.contains_key(*id) && !members_match(*id, suites@[*id].1@, owners@));
                return false;
            },
        }
        proof {
            assert forall|id:u64| #[trigger] suites@.contains_key(id) && !members_match(id, suites@[id].1@, owners@)
                implies iter.remaining().contains((&id, &suites@[id])) by {
                let item = (&id, &suites@[id]);
                let i = before.index_of(item);
                assert(0 < i && iter.remaining()[i-1] == item);
            }
        }
    }
}

impl<'a> RunRevision<'a> {
    pub open spec fn current(&self) -> bool {
        self.pr_head@ == self.live@ && (!self.shared
            || (self.merge matches Some(oid) && sha_format(oid.spec_bytes())))
    }
}

/// Check the observed heads at the point where a listing is needed, including a late pin.
fn read_runs<R,S,L>(rev: &RunRevision, source: S, read: L)
    -> (out: (S,Result<BTreeMap<u64,R>,String>))
    where L: FnOnce(S) -> (S,Result<BTreeMap<u64,R>,String>),
    requires rev.current() ==> read.requires((source,)),
    ensures if rev.current() { read.ensures((source,),out) }
        else { out.0 == source && (out.1 matches Err(e) && e@ == "missing current merge revision"@) },
{
    if rev.pr_head != rev.live || (rev.shared && !match rev.merge {
        Some(oid) => valid_sha_text(oid),
        None => false,
    }) {
        return (source, Err("missing current merge revision".to_string()));
    }
    read(source)
}

type InitialRuns<S,R> = (S,Result<(Events,Option<BTreeMap<u64,R>>),String>);

#[verifier::prophetic]
pub open spec fn initial_observation<K,R,S,L,A>(
    suites: &BTreeMap<u64,(K,Vec<u64>)>, owners: &BTreeMap<u64,u64>,
    workflows: &BTreeSet<u64>, rev: &RunRevision, source: S, read: L, scan: A, out: InitialRuns<S,R>,
) -> bool
    where L: FnOnce(S) -> (S,Result<BTreeMap<u64,R>,String>),
          A: FnOnce(bool, &BTreeSet<u64>,&BTreeMap<u64,R>) -> Result<Events,String>,
{
    if !suites_complete(suites@,owners@) {
        out.0 == source && (out.1 matches Err(e) && e@ == "latest check missing from complete rollup"@)
    } else if workflows@.is_empty() {
        out.0 == source && (out.1 matches Ok((ev,None)) && ev.runs@.is_empty() && ev.latest@.is_empty())
    } else if !rev.current() {
        out.0 == source && (out.1 matches Err(e) && e@ == "missing current merge revision"@)
    } else {
        match out.1 {
            Ok((events,Some(rows))) => read.ensures((source,),(out.0,Ok(rows)))
                && scan.ensures((rev.shared,workflows,&rows),Ok(events)),
            Ok((_,None)) => false,
            Err(e) => read.ensures((source,),(out.0,Err(e))) ||
                exists|rows:BTreeMap<u64,R>| #[trigger] read.ensures((source,),(out.0,Ok(rows)))
                    && scan.ensures((rev.shared,workflows,&rows),Err(e)),
        }
    }
}

/// Check every suite before requesting Actions. Retain exactly the rows used to build the index.
pub(crate) fn initial_runs<K,R,S,L,A>(
    suites: &BTreeMap<u64,(K,Vec<u64>)>, owners: &BTreeMap<u64,u64>,
    workflows: &BTreeSet<u64>, rev: &RunRevision, source: S, read: L, scan: A,
) -> (out: InitialRuns<S,R>)
    where L: FnOnce(S) -> (S,Result<BTreeMap<u64,R>,String>),
          A: FnOnce(bool, &BTreeSet<u64>,&BTreeMap<u64,R>) -> Result<Events,String>,
    requires btree_map_inv(suites), btree_map_inv(owners), btree_set_inv(workflows),
        suites_complete(suites@,owners@) && !workflows@.is_empty() && rev.current() ==> read.requires((source,)),
        forall|next:S, rows:BTreeMap<u64,R>| read.ensures((source,),(next,Ok(rows)))
            ==> btree_map_inv(&rows) && scan.requires((rev.shared,workflows,&rows)),
        forall|rows:&BTreeMap<u64,R>, events:Events| scan.ensures((rev.shared,workflows,rows),Ok(events)) ==> events.valid(),
    ensures
        out.1 matches Ok((events,m)) ==> events.valid() && (m matches Some(rows) ==> btree_map_inv(&rows)),
        initial_observation(suites,owners,workflows,rev,source,read,scan,out),
{
    if !complete_suites(suites, owners) {
        return (source, Err("latest check missing from complete rollup".to_string()));
    }
    if workflows.is_empty() {
        return (source, Ok((start_actions().0, None)));
    }
    assert(!workflows@.is_empty());
    let (next, page) = read_runs(rev, source, read);
    let rows = match page {
        Err(e) => return (next, Err(e)),
        Ok(rows) => rows,
    };
    assert(read.ensures((source,),(next,Ok(rows))));
    let index = scan(rev.shared, workflows, &rows);
    assert(scan.ensures((rev.shared,workflows,&rows),index));
    (next, match index {
        Err(e) => Err(e),
        Ok(events) => Ok((events,Some(rows))),
    })
}

/// The initial listing and its event index stay paired through every required row.
/// Only a successful scan gives the report builder its updated reader and jobs.
#[verifier::prophetic]
pub open spec fn required_delivery<'a,S,R,J,I,P,F>(
    rows: Seq<RequiredRow<'a>>, rev: &RunRevision, initial: InitialRuns<S,R>,
    jobs:J, identity:I, project:P, finish:F, out:PinResult,
) -> bool
    where J: Fn(S,u64,u64) -> JobPage<S,R>, I: Fn(&R) -> JobIdentity,
          P: Fn(&R) -> JobFields<'_>,
          F: FnOnce(Delivery<'a,S,R>,Events,Option<BTreeMap<u64,R>>,&RunRevision) -> PinResult,
{
    match initial.1 {
        Err(e) => out == Err::<Pin,String>(e),
        Ok((events,listing)) => exists|start:Delivery<'a,S,R>, states:Seq<Delivery<'a,S,R>>,
            last:Delivery<'a,S,R>, result:Result<Delivery<'a,S,R>,String>|
            #[trigger] required_scan(&events,rows,start,jobs,identity,project,states,last,result)
            && (listing matches Some(m) ==> btree_map_inv(&m))
            && start.valid() && start.empty(initial.0)
            && match result {
                Err(e) => out == Err::<Pin,String>(e),
                Ok(d) => d.valid() && finish.requires((d,events,listing,rev)) && finish.ensures((d,events,listing,rev),out),
            },
    }
}

pub(crate) fn evaluate_required<'a,T,S,R,L,A,J,I,P,F>(
    contexts: Result<ContextState<'a,T,S>,String>, rev:&RunRevision, read:L, scan:A,
    jobs:J, identity:I, project:P, finish:F,
) -> (out: PinResult)
    where L: FnOnce(S) -> (S,Result<BTreeMap<u64,R>,String>),
          A: FnOnce(bool, &BTreeSet<u64>,&BTreeMap<u64,R>) -> Result<Events,String>,
          J: Fn(S,u64,u64) -> JobPage<S,R> + Copy, I: Fn(&R) -> JobIdentity + Copy,
          P: Fn(&R) -> JobFields<'_> + Copy,
          F: FnOnce(Delivery<'a,S,R>,Events,Option<BTreeMap<u64,R>>,&RunRevision) -> PinResult,
    requires
        contexts matches Ok(c) ==> c.valid(),
        forall|s:S| read.requires((s,)),
        forall|s:S,t:S,m:BTreeMap<u64,R>| read.ensures((s,),(t,Ok(m))) ==> btree_map_inv(&m),
        forall|k:&BTreeSet<u64>,m:&BTreeMap<u64,R>|
            btree_set_inv(k) && btree_map_inv(m) ==> scan.requires((rev.shared,k,m)),
        forall|k:&BTreeSet<u64>,m:&BTreeMap<u64,R>,ev:Events| scan.ensures((rev.shared,k,m),Ok(ev)) ==> ev.valid(),
        job_reader(jobs,identity,project),
        forall|d:Delivery<'a,S,R>, ev:Events, m:Option<BTreeMap<u64,R>>|
            d.valid() && ev.valid() && (m matches Some(page) ==> btree_map_inv(&page))
                ==> finish.requires((d,ev,m,rev)),
    ensures match contexts {
        Err(e) => out == Err::<Pin,String>(e),
        Ok(c) => exists|initial:InitialRuns<S,R>|
            #[trigger] initial_observation(&c.suites,&c.owners,&c.workflows,rev,c.source,read,scan,initial)
            && required_delivery(c.rows@,rev,initial,jobs,identity,project,finish,out),
    },
{
    let ContextState { source, owners, suites, rows, workflows, .. } = match contexts {
        Err(e) => return Err(e),
        Ok(c) => c,
    };
    let initial = initial_runs(&suites,&owners,&workflows,rev,source,read,scan);
    let (events,listing) = match initial.1 {
        Err(e) => return Err(e),
        Ok(pair) => pair,
    };
    let start = start_delivery(initial.0);
    match deliver_required(&events,&rows,start,jobs,identity,project) {
        Err(e) => Err(e),
        Ok(d) => finish(d,events,listing,rev),
    }
}

#[verifier::prophetic]
pub open spec fn pin_lookup<R,S,L,W,A>(
    s: &Selection<R>, id: u64, rev: &RunRevision, source: S, read: L, workflow: W, scan: A, out: (S, PinResult),
) -> bool
    where L: FnOnce(S) -> (S,Result<BTreeMap<u64,R>,String>),
          W: FnOnce(&R) -> Option<u64>,
          A: FnOnce(bool, &BTreeSet<u64>, &BTreeMap<u64,R>) -> Result<Events,String>,
{
    if s.events.runs@.contains_key(id) {
        out.0 == source && pinned(&s.events, id, out.1)
    } else { match s.listing {
        Some(rows) => out.0 == source && pin_from_rows(&rows, id, rev.shared, workflow, scan, out.1),
        None if !rev.current() => out.0 == source && (out.1 matches Err(e) && e@ == "missing current merge revision"@),
        None => exists|page: Result<BTreeMap<u64,R>,String>|
            #[trigger] read.ensures((source,),(out.0,page)) && match page {
                Err(e) => out.1 == Err::<Pin,String>(e),
                Ok(rows) => pin_from_rows(&rows, id, rev.shared, workflow, scan, out.1),
            },
    }}
}

#[verifier::prophetic]
pub open spec fn pin_resolution<R,S,I,L,W,A>(
    s: &Selection<R>, prior: Pin, get_id: I, rev: &RunRevision, source: S, read: L, workflow: W, scan: A,
    out: (S, PinResult),
) -> bool
    where I: FnOnce() -> Result<u64,String>,
          L: FnOnce(S) -> (S,Result<BTreeMap<u64,R>,String>),
          W: FnOnce(&R) -> Option<u64>,
          A: FnOnce(bool, &BTreeSet<u64>, &BTreeMap<u64,R>) -> Result<Events,String>,
{
    if !s.select { out == (source, Ok::<Pin,String>(prior)) }
    else { exists|request:Result<u64,String>| #[trigger] get_id.ensures((),request)
        && match request {
            Err(e) => out == (source, Err::<Pin,String>(e)),
            Ok(id) => pin_lookup(s, id, rev, source, read, workflow, scan, out),
        }
    }
}

/// A hit is authoritative even when it rejects a foreign or stale run.
/// Consume the reader only on a double miss. No selection preserves the pin.
pub(crate) fn resolve_pin<R,S,I,L,W,A>(
    s: Selection<R>, prior: Pin, get_id: I, rev: &RunRevision, source: S, read: L, workflow: W, scan: A,
) -> (out: (S, PinResult))
    where I: FnOnce() -> Result<u64,String>,
          L: FnOnce(S) -> (S,Result<BTreeMap<u64,R>,String>),
          W: FnOnce(&R) -> Option<u64>,
          A: FnOnce(bool, &BTreeSet<u64>, &BTreeMap<u64,R>) -> Result<Events,String>,
    requires s.events.valid(), s.listing matches Some(m) ==> btree_map_inv(&m),
        s.select ==> get_id.requires(()),
        forall|id:u64| s.select && s.listing.is_none() && get_id.ensures((),Ok(id))
            && !s.events.runs@.contains_key(id) && rev.current() ==> read.requires((source,)),
        forall|next:S, m:BTreeMap<u64,R>| read.ensures((source,),(next,Ok(m))) ==> btree_map_inv(&m),
        forall|row:&R| workflow.requires((row,)),
        forall|keys:&BTreeSet<u64>, data:&BTreeMap<u64,R>|
            btree_set_inv(keys) && btree_map_inv(data) ==> scan.requires((rev.shared,keys,data)),
        forall|keys:&BTreeSet<u64>, data:&BTreeMap<u64,R>, events:Events|
            scan.ensures((rev.shared,keys,data),Ok(events)) ==> events.valid(),
    ensures pin_resolution(&s,prior,get_id,rev,source,read,workflow,scan,out),
{
    if !s.select { return (source, Ok(prior)); }
    let id = match get_id() {
        Err(e) => return (source, Err(e)),
        Ok(id) => id,
    };
    if s.events.runs.contains_key(&id) {
        return (source, checked_pin(&s.events, id));
    }
    let (next, rows) = match s.listing {
        Some(rows) => (source, rows),
        None => match read_runs(rev, source, read) {
            (next, Err(e)) => return (next, Err(e)),
            (next, Ok(rows)) => (next, rows),
        },
    };
    assert(get_id.ensures((), Ok(id)));
    assert(s.listing.is_none() ==> rev.current() && read.ensures((source,),(next,Ok(rows))));
    let result = listed_pin(&rows, id, rev.shared, workflow, scan);
    assert(pin_from_rows(&rows, id, rev.shared, workflow, scan, result));
    assert(pin_lookup(&s, id, rev, source, read, workflow, scan, (next, result)));
    (next, result)
}

/// Build the required rows before consulting the selected run. The exact
/// reader, inventory and event index that supplied those jobs determine the pin.
pub(crate) fn report_pin<'a,S,R,T,F,I,L,W,A>(
    delivered: Delivery<'a,S,R>, events: Events, listing: Option<BTreeMap<u64,R>>,
    names: &[String], legacy: bool, state: &str, mergeable: &str, rows: &mut Vec<T>, project: F,
    empty: &mut bool, outcome: &mut &'static str, defer: &mut bool,
    requested: bool, prior: Pin, get_id: I, rev: &RunRevision, read: L, workflow: W, scan: A,
) -> (out: PinResult)
    where F: Fn(&String, &'a str) -> T,
          I: FnOnce() -> Result<u64,String>,
          L: FnOnce(S) -> (S,Result<BTreeMap<u64,R>,String>),
          W: FnOnce(&R) -> Option<u64>,
          A: FnOnce(bool, &BTreeSet<u64>, &BTreeMap<u64,R>) -> Result<Events,String>,
    requires delivered.valid(), events.valid(), listing matches Some(m) ==> btree_map_inv(&m),
        forall|name: &String, raw: &'a str| project.requires((name,raw)),
        get_id.requires(()), read.requires((delivered.source,)),
        forall|next:S, m:BTreeMap<u64,R>| read.ensures((delivered.source,),(next,Ok(m))) ==> btree_map_inv(&m),
        forall|row:&R| workflow.requires((row,)),
        forall|keys:&BTreeSet<u64>, data:&BTreeMap<u64,R>|
            btree_set_inv(keys) && btree_map_inv(data) ==> scan.requires((rev.shared,keys,data)),
        forall|keys:&BTreeSet<u64>, data:&BTreeMap<u64,R>, events:Events|
            scan.ensures((rev.shared,keys,data),Ok(events)) ==> events.valid(),
    ensures exists|checks:RequiredChecks<'a>, report:Result<Selection<R>, &'a str>|
        #[trigger] required_report(names,&delivered.jobs,&delivered.checks,&checks,legacy,state,mergeable,
            old(rows)@,final(rows)@,project,*final(empty),*old(outcome),*final(outcome),
            *old(defer),*final(defer),rev.shared,requested,events,listing,report)
        && match report {
            Err(raw) => out matches Err(e) && e@ == "unknown check conclusion "@ + raw@,
            Ok(s) => exists|next:S| #[trigger] pin_resolution(&s,prior,get_id,rev,delivered.source,
                read,workflow,scan,(next,out)),
        },
{
    let mut checks = delivered.checks;
    let report = finish_required(names,&delivered.jobs,&mut checks,legacy,state,mergeable,rows,project,
        empty,outcome,defer,rev.shared,requested,events,listing);
    let selection = match report {
        Err(raw) => {
            let mut error = "unknown check conclusion ".to_string();
            error.push_str(raw);
            return Err(error);
        },
        Ok(s) => s,
    };
    let (_, pin) = resolve_pin(selection,prior,get_id,rev,delivered.source,read,workflow,scan);
    pin
}

pub fn wait_for_pr(outcome: &str) -> (wait: bool)
    ensures wait == (outcome@ == "pending"@),
{
    same_text(outcome, "pending")
}

pub fn finish_pr_wait(outcome: &str, checks_changed: bool, before: &str, after: &str) -> (finish: bool)
    ensures finish == (outcome@ != "pending"@ || checks_changed || before@ != after@),
{
    !wait_for_pr(outcome) || checks_changed || !same_text(before, after)
}

/// Progress subscribers may return on a new observation. Terminal subscribers
/// retain the same target and deadline for all pending observations.
pub fn finish_watch_mode(until_terminal: bool, outcome: &str, base_changed: bool, progress: bool) -> (done: bool)
    ensures done == (if until_terminal { outcome@ != "pending"@ } else { base_changed || progress }),
{
    if until_terminal { !wait_for_pr(outcome) } else { base_changed || progress }
}

pub enum ClientAction { MergeWatch, RunWatch, Open, Snapshot(bool) }

pub(crate) fn client_action(command: &str) -> (action: ClientAction)
    ensures action == if command@ == "pr-merge-watch"@ { ClientAction::MergeWatch }
        else if command@ == "run-watch"@ { ClientAction::RunWatch }
        else if command@ == "pr-open"@ { ClientAction::Open }
        else { ClientAction::Snapshot(command@ == "pr-status"@) },
{
    if same_text(command, "pr-merge-watch") { ClientAction::MergeWatch }
    else if same_text(command, "run-watch") { ClientAction::RunWatch }
    else if same_text(command, "pr-open") { ClientAction::Open }
    else { ClientAction::Snapshot(same_text(command, "pr-status")) }
}

/// The client also uses this dispatch after a successful parse. Do not
/// treat its fallback snapshot mode as permission for unknown commands.
pub(crate) fn parse_action(command: &str) -> (result: Result<ClientAction, &'static str>)
    ensures result == if command@ == "pr-open"@ { Ok(ClientAction::Open) }
        else if command@ == "pr-watch"@ { Ok(ClientAction::Snapshot(false)) }
        else if command@ == "pr-status"@ { Ok(ClientAction::Snapshot(true)) }
        else if command@ == "pr-merge-watch"@ { Ok(ClientAction::MergeWatch) }
        else if command@ == "run-watch"@ { Ok(ClientAction::RunWatch) }
        else { Err("unknown command; use --help") },
{
    let action = client_action(command);
    if matches!(action, ClientAction::Snapshot(false)) && !same_text(command, "pr-watch") {
        Err("unknown command; use --help")
    } else { Ok(action) }
}

// The OS adapter decodes spellings and supplies the current field or map entry.
pub(crate) enum Switch { Open, Conflict, Terminal, NoDeadline }
pub(crate) enum ValueKey { Common, Open, Base, Pr, Run, Repository, Timeout, ApiTimeout, Interval, Unknown }
pub(crate) enum OptionError { Unknown, Receipt, Duplicate, Missing, Invalid }

/// Both receipt spellings select the protected wait. Only the legacy spelling
/// changes which completed checks count as green. An error leaves both bits alone.
pub(crate) fn receipt_switch(action: &ClientAction, flag: &str, active: &mut bool, legacy: &mut bool)
    -> (out: Result<bool, OptionError>)
    ensures
        out == if flag@ != "--protected-receipt"@ && flag@ != "--legacy-receipt"@ { Ok(false) }
            else if *action != ClientAction::Snapshot(false) { Err(OptionError::Unknown) }
            else if *old(active) { Err(OptionError::Receipt) }
            else { Ok(true) },
        *final(active) == (*old(active) || out == Ok(true)),
        *final(legacy) == if out == Ok(true) { flag@ == "--legacy-receipt"@ } else { *old(legacy) },
{
    let legacy_flag = same_text(flag, "--legacy-receipt");
    if !legacy_flag && !same_text(flag, "--protected-receipt") { return Ok(false); }
    if !matches!(action, ClientAction::Snapshot(false)) { return Err(OptionError::Unknown); }
    if *active { return Err(OptionError::Receipt); }
    *active = true;
    *legacy = legacy_flag;
    Ok(true)
}

pub(crate) fn check_switch(action: &ClientAction, key: Switch, set: bool)
    -> (result: Result<(), OptionError>)
    ensures ({
        let allowed = match *action {
            ClientAction::Open => key == Switch::Open || key == Switch::Conflict,
            ClientAction::Snapshot(true) => key == Switch::Conflict,
            ClientAction::Snapshot(false) => key == Switch::Conflict || key == Switch::Terminal,
            ClientAction::MergeWatch => key == Switch::NoDeadline,
            ClientAction::RunWatch => false,
        };
        result == if !allowed { Err(OptionError::Unknown) }
            else if !set { Ok(()) }
            else { Err(OptionError::Duplicate) }
    }),
{
    let allowed = match key {
        Switch::Open => matches!(action, ClientAction::Open),
        Switch::Conflict => matches!(action, ClientAction::Open | ClientAction::Snapshot(_)),
        Switch::Terminal => matches!(action, ClientAction::Snapshot(false)),
        Switch::NoDeadline => matches!(action, ClientAction::MergeWatch),
    };
    if !allowed { Err(OptionError::Unknown) }
    else if !set { Ok(()) }
    else { Err(OptionError::Duplicate) }
}

pub(crate) fn check_value<'a>(action: &ClientAction, key: ValueKey, seen: bool, next: Option<&'a str>,
    contains_nul: bool) -> (result: Result<&'a str, OptionError>)
    ensures ({
        let allowed = key == ValueKey::Common || match *action {
            ClientAction::RunWatch => key == ValueKey::Run,
            ClientAction::MergeWatch => key == ValueKey::Pr || key == ValueKey::Repository
                || key == ValueKey::Timeout,
            ClientAction::Snapshot(true) => key == ValueKey::Pr || key == ValueKey::Base,
            ClientAction::Snapshot(false) => key == ValueKey::Pr || key == ValueKey::Run
                || key == ValueKey::Base || key == ValueKey::Repository || key == ValueKey::Timeout
                || key == ValueKey::ApiTimeout || key == ValueKey::Interval,
            ClientAction::Open => key == ValueKey::Open || key == ValueKey::Base
                || key == ValueKey::Repository || key == ValueKey::Timeout
                || key == ValueKey::ApiTimeout || key == ValueKey::Interval,
        };
        result == if !allowed { Err(OptionError::Unknown) }
            else if next.is_none() { Err(OptionError::Missing) }
            else if seen || contains_nul || next.unwrap().spec_bytes().len() == 0 ||
                (next.unwrap().spec_bytes().len() >= 2 && next.unwrap().spec_bytes()[0] == b'-' && next.unwrap().spec_bytes()[1] == b'-') {
                Err(OptionError::Invalid)
            } else { Ok(next.unwrap()) }
    }),
{
    let allowed = match key {
        ValueKey::Common => true,
        ValueKey::Open => matches!(action, ClientAction::Open),
        ValueKey::Base => matches!(action, ClientAction::Open | ClientAction::Snapshot(_)),
        ValueKey::Pr => matches!(action, ClientAction::Snapshot(_) | ClientAction::MergeWatch),
        ValueKey::Run => matches!(action, ClientAction::RunWatch | ClientAction::Snapshot(false)),
        ValueKey::Repository | ValueKey::Timeout => matches!(action,
            ClientAction::Open | ClientAction::MergeWatch | ClientAction::Snapshot(false)),
        ValueKey::ApiTimeout | ValueKey::Interval =>
            matches!(action, ClientAction::Open | ClientAction::Snapshot(false)),
        ValueKey::Unknown => false,
    };
    if !allowed { return Err(OptionError::Unknown); }
    let Some(value) = next else { return Err(OptionError::Missing); };
    let bytes = value.as_bytes();
    if seen || bytes.is_empty() || contains_nul
        || (bytes.len() >= 2 && bytes[0] == b'-' && bytes[1] == b'-') {
        Err(OptionError::Invalid)
    } else { Ok(value) }
}

pub(crate) fn cli_interval(bytes: &[u8], parsed: Option<u64>) -> (value: Option<u64>)
    ensures value == if bytes.len() > 0 && b'1' <= bytes@[0] <= b'9'
        && (parsed matches Some(n) && 60 <= n <= 3600) { parsed } else { None },
{
    if bytes.is_empty() || bytes[0] < b'1' || bytes[0] > b'9' { return None; }
    match parsed {
        Some(n) if valid_watch_interval(n) => Some(n),
        _ => None,
    }
}

pub(crate) enum InitialId { Run, SelectedRun, Merge, None }

pub(crate) fn initial_id(action: &ClientAction, has_run: bool, no_deadline: bool, timeout: bool)
    -> (result: Result<InitialId, &'static str>)
    ensures result == if *action == ClientAction::MergeWatch {
            if no_deadline && timeout { Err("choose either --no-deadline or --timeout-seconds") }
            else { Ok(InitialId::Merge) }
        } else if *action == ClientAction::RunWatch { Ok(InitialId::Run) }
        else if *action == ClientAction::Snapshot(false) && has_run { Ok(InitialId::SelectedRun) }
        else { Ok(InitialId::None) },
{
    match action {
        ClientAction::RunWatch => Ok(InitialId::Run),
        ClientAction::MergeWatch if no_deadline && timeout =>
            Err("choose either --no-deadline or --timeout-seconds"),
        ClientAction::MergeWatch => Ok(InitialId::Merge),
        ClientAction::Snapshot(false) if has_run => Ok(InitialId::SelectedRun),
        _ => Ok(InitialId::None),
    }
}

/// Merge and run lookups allow an unpinned head, after validating their IDs.
pub(crate) fn cli_head(action: &ClientAction, resolve: bool, supplied: bool)
    -> (read: Result<bool, &'static str>)
    ensures read == if *action == ClientAction::MergeWatch || *action == ClientAction::RunWatch {
            Ok(supplied)
        } else if resolve && supplied { Err("choose either --resolve-head or --head-sha") }
        else { Ok(!resolve) },
{
    match action {
        ClientAction::MergeWatch | ClientAction::RunWatch => Ok(supplied),
        _ => head_options(resolve, supplied),
    }
}

/// True selects the timed loop. A selected run instead wakes exactly one PR
/// readback. Propagate a failure from either command with its updated client.
pub(crate) fn begin_wait<S, W, R>(
    state: S, status_only: bool, outcome: &str, legacy: bool, has_run: bool, wait: W, read: R,
) -> (out: (S, Result<bool, String>))
    where W: FnOnce(S) -> (S, Result<(), String>),
          R: FnOnce(S) -> (S, Result<(), String>),
    requires wait.requires((state,)), forall|s: S| read.requires((s,)),
    ensures if status_only || !(outcome@ == "pending"@ || (legacy && outcome@ == "stale"@)) {
        out == (state, Ok::<bool, String>(false))
    } else if !has_run {
        out == (state, Ok::<bool, String>(true))
    } else {
        exists|wake: (S, Result<(), String>)| #[trigger] wait.ensures((state,), wake) &&
            match wake.1 {
                Err(e) => out == (wake.0, Err::<bool, String>(e)),
                Ok(()) => exists|last: (S, Result<(), String>)|
                    #[trigger] read.ensures((wake.0,), last) &&
                    out.0 == last.0 && out.1 == match last.1 {
                        Err(e) => Err::<bool, String>(e),
                        Ok(()) => Ok::<bool, String>(false),
                    },
            }
    },
{
    if status_only || !wait_for_pr(receipt_wait_outcome(outcome, legacy)) {
        return (state, Ok(false));
    }
    if !has_run { return (state, Ok(true)); }
    let ghost start = state;
    let (state, wake) = wait(state);
    assert(wait.ensures((start,), (state, wake)));
    if let Err(e) = wake { return (state, Err(e)); }
    let ghost next = state;
    let (state, result) = read(state);
    assert(read.ensures((next,), (state, result)));
    match result {
        Err(e) => (state, Err(e)),
        Ok(()) => (state, Ok(false)),
    }
}

pub enum Readback { Continue, Return, Changed }

/// Only a progress subscriber may replace the observed outcome with "changed".
pub(crate) fn after_readback(
    terminal: bool, protected: bool, legacy: bool, outcome: &str, base_changed: bool,
    checks_changed: bool, before: &str, after: &str,
) -> (step: Readback)
    ensures step == if terminal || protected {
        if outcome@ == "pending"@ || (legacy && outcome@ == "stale"@) {
            Readback::Continue
        } else { Readback::Return }
    } else if base_changed { Readback::Changed }
    else if outcome@ != "pending"@ || checks_changed || before@ != after@ { Readback::Return }
    else { Readback::Continue },
{
    let progress = finish_pr_wait(outcome, checks_changed, before, after);
    let done = finish_watch_mode(terminal || protected, receipt_wait_outcome(outcome, legacy),
        base_changed, progress);
    if !done { Readback::Continue }
    else if base_changed && !(terminal || protected) { Readback::Changed }
    else { Readback::Return }
}


/// Publish only an accepted open result, including a red observation. The
/// caller keeps the original JSON and error on any failed execution.
pub(crate) fn should_publish(requested: bool, outcome: &str) -> (yes: bool)
    ensures yes == (requested && (outcome@ == "opened"@ || outcome@ == "existing"@
        || outcome@ == "conflict"@ || outcome@ == "failed"@ || outcome@ == "pending"@)),
{
    requested && (opened_or_existing(outcome) || same_text(outcome, "conflict")
        || same_text(outcome, "failed") || same_text(outcome, "pending"))
}

pub enum Published { Conflict, Draft(bool), Watch }

/// A failed write takes precedence over any draft, conflict or wait result.
pub(crate) fn publish_opened<E, P: FnOnce(u64) -> Result<(), E>>(
    number: u64, outcome: &str, requested_draft: bool, observed_draft: bool, publish: P,
) -> (result: Result<Published, E>)
    requires publish.requires((number,)),
    ensures exists|written: Result<(), E>| #[trigger] publish.ensures((number,), written)
        && match written {
            Err(error) => result == Err::<Published, E>(error),
            Ok(()) => result == Ok::<Published, E>(
                if outcome@ == "conflict"@ { Published::Conflict }
                else if requested_draft || observed_draft { Published::Draft(outcome@ == "failed"@) }
                else { Published::Watch }),
        },
{
    let written = publish(number);
    assert(publish.ensures((number,), written));
    match written {
        Err(error) => Err(error),
        Ok(()) => if same_text(outcome, "conflict") { Ok(Published::Conflict) }
            else if requested_draft || observed_draft {
                Ok(Published::Draft(same_text(outcome, "failed")))
            } else { Ok(Published::Watch) },
    }
}

/// Use the earliest failure in the caller's ordered, mode-adjusted check list.
pub(crate) fn first_failed_check(states: &[&str]) -> (index: Option<usize>)
    ensures match index {
        Some(i) => i < states.len() && check_class_spec(states@[i as int]@) == CheckClass::Failed
            && forall|j: int| 0 <= j < i ==> check_class_spec((#[trigger] states@[j])@) != CheckClass::Failed,
        None => forall|j: int| 0 <= j < states.len() ==>
            check_class_spec((#[trigger] states@[j])@) != CheckClass::Failed,
    },
{
    let mut i = 0;
    while i < states.len()
        invariant i <= states.len(),
            forall|j: int| 0 <= j < i ==> check_class_spec((#[trigger] states@[j])@) != CheckClass::Failed,
        decreases states.len() - i,
    {
        if matches!(classify_check(states[i]), CheckClass::Failed) { return Some(i); }
        i += 1;
    }
    None
}
}
