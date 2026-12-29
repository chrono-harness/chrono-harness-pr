#[cfg(verus_keep_ghost)]
use super::super::{Contribution, contribution, matches_pr_number, positive_id, same_text};
#[cfg(not(verus_keep_ghost))]
use crate::verified_snapshot::{
    Contribution, contribution, matches_pr_number, positive_id, same_text, valid_sha_text,
};
#[cfg(not(verus_keep_ghost))]
use verus_builtin_macros::verus;
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

verus! {
/// Keep conflict and unknown mutually exclusive, including a stale "dirty" state.
pub struct QueueRejections {
    pub closed: bool,
    pub draft: bool,
    pub conflict: bool,
    pub unknown: bool,
    pub candidate: bool,
    pub identity: bool,
}

pub fn queue_rejections(open: bool, draft: Option<bool>, mergeable: Option<bool>, dirty: bool,
    candidate_sha: bool, head_sha: bool, same_base: bool, head_repo: bool) -> (r: QueueRejections)
    ensures
        r.closed == !open,
        r.draft == (draft != Some(false)),
        r.conflict == (dirty || mergeable == Some(false)),
        r.unknown == (!dirty && mergeable.is_none()),
        !(r.conflict && r.unknown),
        r.candidate == !candidate_sha,
        r.identity == !(head_sha && same_base && head_repo),
        (!(r.closed || r.draft || r.conflict || r.unknown || r.candidate || r.identity))
            == (open && draft == Some(false) && mergeable == Some(true) && !dirty
                && candidate_sha && head_sha && same_base && head_repo),
{
    let (conflict, unknown) = match mergeable {
        Some(can_merge) => (dirty || !can_merge, false),
        None => (dirty, !dirty),
    };
    QueueRejections {
        closed: !open, draft: draft != Some(false), conflict,
        unknown, candidate: !candidate_sha,
        identity: !head_sha || !same_base || !head_repo,
    }
}

impl QueueRejections {
    /// The first read publishes the ordered codes. The second read needs only
    /// their count to decide whether a previously eligible PR is still eligible.
    fn codes(self) -> (codes: Vec<&'static str>)
        ensures
            codes@ == ({
                let c = Seq::<&str>::empty();
                let c = if self.closed { c.push("not_open") } else { c };
                let c = if self.draft { c.push("draft") } else { c };
                let c = if self.conflict { c.push("conflict") }
                    else if self.unknown { c.push("mergeability_unknown") } else { c };
                let c = if self.candidate { c.push("merge_candidate_unknown") } else { c };
                if self.identity { c.push("pr_identity_unknown") } else { c }
            }),
            codes.len() == 0 <==> !(self.closed || self.draft || self.conflict || self.unknown
                || self.candidate || self.identity),
    {
        let mut codes = Vec::new();
        if self.closed { codes.push("not_open"); }
        if self.draft { codes.push("draft"); }
        if self.conflict { codes.push("conflict"); }
        else if self.unknown { codes.push("mergeability_unknown"); }
        if self.candidate { codes.push("merge_candidate_unknown"); }
        if self.identity { codes.push("pr_identity_unknown"); }
        codes
    }
}

fn can_list_owners(active: bool, member: bool, admin: bool) -> (permitted: bool)
    ensures permitted == (active && (member || admin)),
{ active && (member || admin) }

fn visible_owners(active: bool, member: bool, admin: bool, empty: bool, includes_actor: bool)
    -> (ok: bool)
    ensures ok == (active && (member || admin) && !empty && (!admin || includes_actor)),
{
    can_list_owners(active, member, admin) && !empty && (!admin || includes_actor)
}

fn matches_focused_pr(id: u64, requested: Option<i64>) -> (ok: bool)
    ensures ok == (id > 0 && (requested.is_none() || requested.unwrap() as int == id as int)),
{
    id > 0 && match requested {
        Some(n) => n > 0 && id == n as u64,
        None => true,
    }
}

pub(crate) fn scan_target(org: bool, project: bool, number: Option<i64>)
    -> (out: std::result::Result<Option<u64>, (&'static str, &'static str)>)
    ensures out == if !org || !project {
        Err(("invalid_repository", "Use an organization/repository name on github.com"))
    } else { match number {
        Some(n) if n <= 0 => Err(("invalid_pr", "PR number must be a positive integer")),
        Some(n) => Ok(Some(n as u64)),
        None => Ok(None),
    } },
{
    if !org || !project {
        return Err(("invalid_repository", "Use an organization/repository name on github.com"));
    }
    match number {
        None => Ok(None),
        Some(n) if n > 0 => Ok(Some(n as u64)),
        Some(_) => Err(("invalid_pr", "PR number must be a positive integer")),
    }
}

pub(crate) fn repository_identity(organization: bool, id: Option<u64>, named: bool)
    -> (out: std::result::Result<(), (&'static str, &'static str)>)
    ensures out == if !organization || id.is_none() || id.unwrap() == 0 {
        Err(("owner_visibility_unknown", "An organization-owned repository is required"))
    } else if !named {
        Err(("repository_changed", "Repository identity differs from requested repository"))
    } else { Ok(()) },
{
    if !organization || positive_id(id).is_none() {
        Err(("owner_visibility_unknown", "An organization-owned repository is required"))
    } else if !named {
        Err(("repository_changed", "Repository identity differs from requested repository"))
    } else { Ok(()) }
}

/// A list entry can be excluded immediately. A targeted response must first
/// account for the requested number, even if its author is an administrator.
pub(crate) fn pull_target(owner: bool, observed: Option<u64>, focus: Option<i64>)
    -> (out: std::result::Result<Option<(u64, bool)>, ()>)
    ensures out == if owner && focus.is_none() { Ok(None) }
        else if observed.is_none() || observed.unwrap() == 0 ||
            (focus.is_some() && focus.unwrap() as int != observed.unwrap() as int) { Err(()) }
        else if owner { Ok(None) }
        else { Ok(Some((observed.unwrap(), focus.is_none()))) },
{
    if owner && focus.is_none() { return Ok(None); }
    match observed {
        Some(id) if matches_focused_pr(id, focus) =>
            if owner { Ok(None) } else { Ok(Some((id, focus.is_none()))) },
        _ => Err(()),
    }
}

pub(crate) fn pull_detail(owner: bool, observed: Option<u64>, id: u64, same_author: bool)
    -> (out: Contribution)
    ensures
        (out == Contribution::RejectChanged) == (observed != Some(id) || (!owner && !same_author)),
        (out == Contribution::ExcludeOwner) == (observed == Some(id) && owner),
        (out == Contribution::Inspect) == (observed == Some(id) && !owner && same_author),
{
    if !matches_pr_number(observed, id) { return Contribution::RejectChanged; }
    contribution(owner, observed, id, same_author)
}

/// Skip pull requests and closed external issues. Only owners enter the count.
pub enum IssueRoute<A> { Skip, Owner, Invalid, Triage(u64, A) }

pub(crate) fn issue_route<A,E>(pull: bool, user: std::result::Result<(A,bool), E>,
    observed: Option<u64>, open: bool) -> (out: std::result::Result<IssueRoute<A>, E>)
    ensures out == if pull { Ok(IssueRoute::Skip) } else { match user {
        Err(e) => Err(e),
        Ok((author, owner)) => if owner { Ok(IssueRoute::Owner) }
            else if observed.is_none() || observed.unwrap() == 0 { Ok(IssueRoute::Invalid) }
            else if open { Ok(IssueRoute::Triage(observed.unwrap(), author)) }
            else { Ok(IssueRoute::Skip) },
    } },
{
    if pull { return Ok(IssueRoute::Skip); }
    let (author, owner) = match user { Ok(pair) => pair, Err(e) => return Err(e) };
    if owner { return Ok(IssueRoute::Owner); }
    Ok(match positive_id(observed) {
        None => IssueRoute::Invalid,
        Some(id) => if open { IssueRoute::Triage(id, author) } else { IssueRoute::Skip },
    })
}

/// Preserve the first blocking stage, including its reason order. A later
/// stage can supply a result (or an API error) only after an empty stage.
pub(crate) fn review_stage<T, E, F: FnOnce() -> std::result::Result<Vec<T>, E>>(
    reasons: Vec<T>, read: F,
) -> (out: std::result::Result<Vec<T>, E>)
    requires read.requires(()),
    ensures if reasons.len() > 0 { out == Ok(reasons) } else { read.ensures((), out) },
{
    if reasons.is_empty() { read() } else { Ok(reasons) }
}

pub(crate) fn retain_candidate<P, R, T>(pr: P, row: R, reasons: Vec<T>, candidates: &mut Vec<(P,R)>)
    -> (waiting: Option<(R, Vec<T>)>)
    ensures if reasons.len() == 0 {
        waiting.is_none() && final(candidates)@ == old(candidates)@.push((pr, row))
    } else { waiting == Some((row, reasons)) && final(candidates)@ == old(candidates)@ },
{
    if reasons.is_empty() {
        candidates.push((pr, row));
        None
    } else { Some((row, reasons)) }
}

pub(crate) fn recheck_ci<E, F: FnOnce() -> std::result::Result<(usize, bool), E>>(
    policy_stable: bool, read: F,
) -> (out: std::result::Result<bool, E>)
    requires read.requires(()),
    ensures if !policy_stable { out == Ok(false) } else {
        exists|result: std::result::Result<(usize, bool), E>| #[trigger] read.ensures((), result)
            && out == match result { Err(e) => Err(e), Ok((n, same)) => Ok(n == 0 && same) }
    },
{
    if !policy_stable { return Ok(false); }
    let result = read();
    assert(read.ensures((), result));
    match result {
        Err(e) => Err(e),
        Ok((failures, same)) => Ok(failures == 0 && same),
    }
}

/// Borrow the nine non-fork fields compared at refresh. The base commit can
/// advance independently and is reported from the final read instead.
#[cfg_attr(not(verus_keep_ghost), derive(PartialEq))]
pub(crate) struct Identity<'a,T> {
    pub number: &'a T,
    pub author: String,
    pub head: &'a T,
    pub branch: &'a T,
    pub base_repo: &'a T,
    pub state: &'a T,
    pub draft: &'a T,
    pub mergeable: &'a T,
    pub merge_sha: &'a T,
}

pub(crate) fn pr_identity<'a,T:'a, F: Fn(&'a T, &'static str) -> &'a T, N: FnOnce(&'a T) -> Option<u64>>(
    pr: &'a T, author: String, field: F, number: N,
) -> (out: (Option<u64>, Identity<'a,T>))
    requires forall|path:&'static str| field.requires((pr,path,)),
        forall|value:&'a T| number.requires((value,)),
    ensures
        exists|repo:&'a T| #[trigger] field.ensures((pr,"/head/repo/id",),repo)
            && number.ensures((repo,),out.0),
        field.ensures((pr,"/number",),out.1.number),
        out.1.author == author,
        field.ensures((pr,"/head/sha",),out.1.head),
        field.ensures((pr,"/base/ref",),out.1.branch),
        field.ensures((pr,"/base/repo/id",),out.1.base_repo),
        field.ensures((pr,"/state",),out.1.state),
        field.ensures((pr,"/draft",),out.1.draft),
        field.ensures((pr,"/mergeable",),out.1.mergeable),
        field.ensures((pr,"/merge_commit_sha",),out.1.merge_sha),
{
    let fork = field(pr,"/head/repo/id");
    assert(field.ensures((pr,"/head/repo/id",),fork));
    (number(fork),Identity {
        number: field(pr,"/number"), author, head: field(pr,"/head/sha"),
        branch: field(pr,"/base/ref"), base_repo: field(pr,"/base/repo/id"),
        state: field(pr,"/state"), draft: field(pr,"/draft"), mergeable: field(pr,"/mergeable"),
        merge_sha: field(pr,"/merge_commit_sha"),
    })
}

/// The sort key is also the number published in the receipt.
#[cfg_attr(not(verus_keep_ghost), derive(serde::Serialize))]
pub(crate) struct QueueRow<T> {
    pub number: u64,
    #[cfg_attr(not(verus_keep_ghost), serde(flatten))]
    pub fields: T,
}

/// Keys are the validated PR or issue numbers. Keep even equal-number rows
/// intact, without reading a second key back out of the JSON payload.
pub(crate) fn ordered_rows<T>(mut rows: Vec<QueueRow<T>>) -> (out: Vec<QueueRow<T>>)
    ensures
        out.len() == rows.len(),
        out@.to_multiset() == rows@.to_multiset(),
        forall|i:int,j:int| #![trigger out@[i], out@[j]]
            0 <= i < j < out.len() ==> out@[i].number <= out@[j].number,
{
    let key = |row: &QueueRow<T>| -> (id: u64) ensures id == row.number, { row.number };
    rows.as_mut_slice().sort_by_key(key);
    proof {
        assert forall|i:int,j:int| #![trigger rows@[i], rows@[j]]
            0 <= i < j < rows.len() implies rows@[i].number <= rows@[j].number by {
            assert(key.ensures((&rows@[i],),rows@[i].number));
            assert(key.ensures((&rows@[j],),rows@[j].number));
        }
    }
    rows
}

/// Only an unchanged eligible row enters ready. When several checks change,
/// preserve the policy/CI/snapshot flags for this row's waiting receipt.
pub(crate) fn place_refreshed<T, F: FnOnce(T,bool,bool,bool) -> T>(
    policy: bool, checks: bool, original: Option<u64>, refreshed: Option<u64>,
    same_fields: bool, failures: usize, row: QueueRow<T>,
    ready: &mut Vec<QueueRow<T>>, waiting: &mut Vec<QueueRow<T>>, explain: F,
)
    requires forall|a:bool,b:bool,c:bool| explain.requires((row.fields,a,b,c)),
    ensures ({
        let same = original.is_some() && original == refreshed && same_fields && failures == 0;
        if policy && checks && same {
            &&& final(ready)@ == old(ready)@.push(row)
            &&& final(waiting)@ == old(waiting)@
        } else {
            &&& final(ready)@ == old(ready)@
            &&& final(waiting)@.len() == old(waiting)@.len() + 1
            &&& final(waiting)@ == old(waiting)@.push(final(waiting)@.last())
            &&& final(waiting)@.last().number == row.number
            &&& explain.ensures((row.fields,!policy,policy && !checks,!same),final(waiting)@.last().fields)
        }
    }),
{
    let fork = match original { Some(id) => refreshed == Some(id), None => false };
    let stable = refreshed_identity(fork && same_fields, failures);
    let (p, c, s, accepted) = queue_refresh(policy, checks, stable);
    if accepted {
        ready.push(row);
    } else {
        let value = explain(row.fields,p,c,s);
        assert(explain.ensures((row.fields,p,c,s),value));
        waiting.push(QueueRow { number: row.number, fields: value });
    }
}

fn refreshed_identity(same: bool, reasons: usize) -> (ok: bool)
    ensures ok == (same && reasons == 0),
{ same && reasons == 0 }

fn finish_scan<T>(stable: bool, snapshot: T) -> (out: std::result::Result<T, &'static str>)
    ensures out == if stable { Ok(snapshot) } else { Err("owner_snapshot_changed") },
{
    if stable { Ok(snapshot) } else { Err("owner_snapshot_changed") }
}

pub(crate) fn queue_help<F: Fn(usize) -> bool>(len: usize, ordinary: F) -> (help: bool)
    requires forall|i: usize| i < len ==> ordinary.requires((i,)),
    ensures
        help ==> exists|i: usize| i < len && ordinary.ensures((i,), false),
        !help ==> forall|i: usize| i < len ==> ordinary.ensures((i,), true),
{
    !evidence::all_rows(len, ordinary)
}

/// An inline value (even "") never consumes the following option.
pub(crate) fn queue_argument<'a, F: FnOnce() -> Option<&'a str>>(flag: Option<&'a str>,
    inline: Option<&'a str>, next: F)
    -> (out: std::result::Result<(&'a str, &'a str), &'static str>)
    requires next.requires(()),
    ensures match flag {
        None => out == Err("Options must be valid UTF-8"),
        Some(key) => match inline {
            Some(v) => out == Ok((key, v)),
            None => exists|value: Option<&'a str>| #[trigger] next.ensures((), value)
                && out == match value {
                    Some(v) => Ok((key, v)), None => Err("A repository or PR argument is missing"),
                },
        },
    },
{
    let key = match flag { Some(s) => s, None => return Err("Options must be valid UTF-8") };
    if let Some(v) = inline { return Ok((key, v)); }
    let value = next();
    assert(next.ensures((), value));
    match value {
        None => Err("A repository or PR argument is missing"),
        Some(v) => Ok((key, v)),
    }
}

pub(crate) fn queue_option<'a>(repo: &'a str, number: Option<i64>, key: &str, value: &'a str,
    parsed: Option<i64>) -> (out: std::result::Result<(&'a str, Option<i64>), &'static str>)
    ensures out == if key@ == "--repo"@ { Ok((value, number)) }
        else if key@ != "--pr"@ { Err("Unknown contribution queue option") }
        else if parsed.is_none() { Err("PR number must be an integer") }
        else { Ok((repo, parsed)) },
{
    if same_text(key, "--repo") { return Ok((value, number)); }
    if !same_text(key, "--pr") { return Err("Unknown contribution queue option"); }
    if parsed.is_none() { return Err("PR number must be an integer"); }
    Ok((repo, parsed))
}

pub(crate) fn queue_receipt<T,E,F: FnOnce(E) -> T>(scan: std::result::Result<T,E>, error: F)
    -> (out: (u8,T))
    requires forall|e: E| error.requires((e,)),
    ensures match scan {
        Ok(snapshot) => out == (0u8, snapshot),
        Err(e) => out.0 == 2 && error.ensures((e,), out.1),
    },
{
    match scan {
        Ok(snapshot) => (0, snapshot),
        Err(e) => (2, error(e)),
    }
}

/// Invalidate the previously eligible PR for exactly the evidence that changed.
pub fn queue_refresh(policy_stable: bool, checks_stable: bool, identity_stable: bool) -> (flags: (bool,bool,bool,bool))
    ensures
        flags.0 == !policy_stable,
        flags.1 == (policy_stable && !checks_stable),
        flags.2 == !identity_stable,
        flags.3 == (policy_stable && checks_stable && identity_stable),
        flags.3 == !(flags.0 || flags.1 || flags.2),
{
    (!policy_stable, policy_stable && !checks_stable, !identity_stable,
        policy_stable && checks_stable && identity_stable)
}
}

#[path = "contribution_queue/evidence.rs"]
pub(crate) mod evidence;
#[path = "contribution_queue/transport.rs"]
pub(crate) mod transport;

#[cfg(not(verus_keep_ghost))]
use crate::CliOutput;
#[cfg(not(verus_keep_ghost))]
use serde_json::{Value, json};
#[cfg(not(verus_keep_ghost))]
use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::OsString,
};
#[cfg(not(verus_keep_ghost))]
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
#[cfg(not(verus_keep_ghost))]
use transport::GitHub;

#[cfg(not(verus_keep_ghost))]
type Result<T> = std::result::Result<T, Error>;
#[cfg(not(verus_keep_ghost))]
struct Error {
    code: &'static str,
    message: String,
}
#[cfg(not(verus_keep_ghost))]
impl Error {
    // verus-boundary 737971ee034600d38184becc4c4ad2fa0b94eaf354f0c5c238d1ba6b070e7647 Convert diagnostic text into owned storage.
    fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
    // verus-boundary e52506501822fa8432cfe0e4f0a056fda41c35c352f607b7cbef27e90055c353 Build the JSON schema error reported to CLI users.
    fn response() -> Self {
        Self::new(
            "invalid_api_response",
            "GitHub evidence shape was incomplete; retry or inspect API permissions",
        )
    }
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary 1067696aad2b601824124575062480280d79ab7ff9f68b3639bbde7d9523a0c2 Obtain and format the OS clock as RFC3339.
fn now() -> String {
    OffsetDateTime::now_utc()
        .format(&Rfc3339)
        .expect("UTC timestamp")
}
#[cfg(not(verus_keep_ghost))]
// verus-boundary 77664baa6fb74b774f238b0a2a02cd0381cc1a4c543cd215b8c015fcc7757f17 Borrow a string from serde_json.
fn text(value: &Value) -> Result<&str> {
    value.as_str().ok_or_else(Error::response)
}
#[cfg(not(verus_keep_ghost))]
// verus-boundary eb818c00f9eff8578ea3460237b1cd07db7b4775ca39fc273663378f5ee7cb49 Decode a JSON integer for positive_id.
fn positive(value: &Value) -> bool {
    crate::verified_snapshot::positive_id(value.as_u64()).is_some()
}
#[cfg(not(verus_keep_ghost))]
// verus-boundary 05febcdbf6fcb4abe80ea8b267b2723e5bc40d3e4f906b4ac5185a1fe936ac4d Extract GitHub login bytes for the identity grammar.
fn login(user: &Value) -> Result<&str> {
    user["login"]
        .as_str()
        .filter(|s| {
            crate::verified_snapshot::github_name(
                s.as_bytes(),
                crate::verified_snapshot::NameKind::Login,
            )
        })
        .ok_or_else(|| {
            Error::new(
                "author_identity_unknown",
                "A GitHub user identity is unavailable; no classification is safe",
            )
        })
}
#[cfg(not(verus_keep_ghost))]
// verus-boundary 8601318a7161c53112f3fdc4512ba2ebb08955314bb85f797753fe7f77855b5e Read GitHub membership and admin pages for visible_owners.
fn owners(api: &GitHub, org: &str) -> Result<BTreeSet<String>> {
    let actor = login(&api.get("/user", &[])?)?.to_ascii_lowercase();
    let membership = api.get(&format!("/user/memberships/orgs/{org}"), &[])?;
    let active = membership["state"] == "active";
    let member = membership["role"] == "member";
    let admin = membership["role"] == "admin";
    if !can_list_owners(active, member, admin) {
        return Err(Error::new(
            "owner_visibility_unknown",
            "Active organization membership with Members read visibility is required",
        ));
    }
    let users = api.pages(
        &format!("/orgs/{org}/members"),
        None,
        &[("role", "admin"), ("filter", "all")],
    )?;
    let roster = users
        .iter()
        .map(|u| login(u).map(str::to_ascii_lowercase))
        .collect::<Result<BTreeSet<_>>>()?;
    if !visible_owners(
        active,
        member,
        admin,
        roster.is_empty(),
        roster.contains(&actor),
    ) {
        return Err(Error::new(
            "owner_visibility_unknown",
            "Full organization admin enumeration could not be verified",
        ));
    }
    Ok(roster)
}
#[cfg(not(verus_keep_ghost))]
// verus-boundary 65081fa5c314a228a4d7203cdca362228bd8289dc2f66d80e113b00fff9b2d2c Read JSON fields for valid_sha_text, queue_rejections and its ordered codes.
fn pr_reasons(pr: &Value, repo_id: &Value) -> Vec<&'static str> {
    queue_rejections(
        pr["state"] == "open",
        pr["draft"].as_bool(),
        pr["mergeable"].as_bool(),
        pr["mergeable_state"] == "dirty",
        pr["merge_commit_sha"].as_str().is_some_and(valid_sha_text),
        pr["head"]["sha"].as_str().is_some_and(valid_sha_text),
        &pr["base"]["repo"]["id"] == repo_id,
        positive(&pr["head"]["repo"]["id"]),
    )
    .codes()
}
#[cfg(not(verus_keep_ghost))]
// verus-boundary 86ae7db4d008aefcda7ef20262e14224f85910c3e5e3ebffec25335644ffb3f6 Create the timestamped JSON envelope used by both CLI outcomes.
fn snapshot(repo: &str, number: Option<i64>) -> Value {
    json!({"schema_version":"contribution-queue.v1","status":"ok","repo":repo,
        "snapshot":{"started_at":now(),"completed_at":null,"focused_pr":number,"atomic":false,"owner_visibility":"unverified","issues_scanned":number.is_none()},
        "prs":{"ready":[],"waiting":[]},"issues":{"triage":[]},"excluded_owners":{"prs":0,"issues":0}})
}
#[cfg(not(verus_keep_ghost))]
// verus-boundary f26b215d47a4aeb3462ec8ac605f66f463fe05e0bad45900316d93ed1e9680bf Serialize initial reason codes. Read GitHub pages, cache branch policies and project scan_target, pull_detail, review_stage, issue_route and place_refreshed. Serialize the numbered rows from ordered_rows.
fn scan(api: &GitHub, repo: &str, number: Option<i64>) -> Result<Value> {
    let (org, project) = repo.split_once('/').unwrap_or(("", ""));
    use crate::verified_snapshot::{NameKind, github_name};
    let valid_org = github_name(org.as_bytes(), NameKind::Organization);
    let valid_project = github_name(project.as_bytes(), NameKind::Project);
    let target = scan_target(valid_org, valid_project, number)
        .map_err(|(code, message)| Error::new(code, message))?;
    let root = format!("/repos/{repo}");
    let roster = owners(api, org)?;
    let repository = api.get(&root, &[])?;
    let repo_id = &repository["id"];
    repository_identity(
        repository["owner"]["type"] == "Organization",
        repo_id.as_u64(),
        repository["full_name"]
            .as_str()
            .is_some_and(|name| name.eq_ignore_ascii_case(repo)),
    )
    .map_err(|(code, message)| Error::new(code, message))?;
    let mut result = snapshot(repo, number);
    result["snapshot"]["repository_id"] = repo_id.clone();
    let list_params = [("state", "open"), ("sort", "created"), ("direction", "asc")];
    let pulls = match target {
        Some(n) => vec![api.get(&format!("{root}/pulls/{n}"), &[])?],
        None => api.pages(&format!("{root}/pulls"), None, &list_params)?,
    };
    let mut excluded_prs = 0;
    let mut excluded_issues = 0;
    let mut policies = BTreeMap::new();
    let mut candidates = Vec::new();
    let mut ready = Vec::new();
    let mut waiting = Vec::new();
    let mut triage = Vec::new();
    for stub in pulls {
        let author = login(&stub["user"])?.to_ascii_lowercase();
        let Some((id, fetch)) =
            pull_target(roster.contains(&author), stub["number"].as_u64(), number)
                .map_err(|()| Error::new("invalid_api_response", "Invalid PR number"))?
        else {
            excluded_prs += 1;
            continue;
        };
        let pr = if fetch {
            api.get(&format!("{root}/pulls/{id}"), &[])?
        } else {
            stub
        };
        let observed = login(&pr["user"])?;
        match pull_detail(
            roster.contains(&observed.to_ascii_lowercase()),
            pr["number"].as_u64(),
            id,
            observed.eq_ignore_ascii_case(&author),
        ) {
            Contribution::ExcludeOwner => {
                excluded_prs += 1;
                continue;
            }
            Contribution::RejectChanged => {
                return Err(Error::new(
                    "pr_identity_changed",
                    "PR identity changed during observation",
                ));
            }
            Contribution::Inspect => {}
        }
        let head = pr
            .get("head")
            .and_then(|value| value.get("sha"))
            .ok_or_else(Error::response)?;
        let branch = text(&pr["base"]["ref"])?;
        let mut row = json!({"url":format!("https://github.com/{repo}/pull/{id}"),"author":observed,"title":pr.get("title").cloned().unwrap_or(json!("")),
            "head_sha":head,"observed_merge_sha":pr["merge_commit_sha"],"base_ref":branch,"base_sha":pr["base"]["sha"],
            "observed_at":now(),"policy":null,"ci":null,"reasons":[]});
        let initial = pr_reasons(&pr, repo_id)
            .into_iter()
            .map(|code| json!({"code":code}))
            .collect();
        let reasons = review_stage(initial, || -> Result<_> {
            if !policies.contains_key(branch) {
                policies.insert(branch.to_owned(), evidence::policy(api, &root, branch)?);
            }
            let policy = &policies[branch];
            row["policy"] = policy.clone();
            Ok(policy["reasons"].as_array().unwrap().clone())
        })?;
        let reasons = review_stage(reasons, || -> Result<_> {
            let (ci, failures) = evidence::ci(api, &root, &pr, &row["policy"])?;
            row["ci"] = ci;
            Ok(failures)
        })?;
        if let Some((mut row, reasons)) = retain_candidate(
            pr,
            QueueRow {
                number: id,
                fields: row,
            },
            reasons,
            &mut candidates,
        ) {
            row.fields["reasons"] = json!(reasons);
            waiting.push(row);
        }
    }
    if target.is_none() {
        for issue in api.pages(&format!("{root}/issues"), None, &list_params)? {
            let user = login(&issue["user"])
                .map(|author| (author, roster.contains(&author.to_ascii_lowercase())));
            match issue_route(issue.get("pull_request").is_some(), user, issue["number"].as_u64(), issue["state"] == "open")? {
                IssueRoute::Skip => {}
                IssueRoute::Owner => excluded_issues += 1,
                IssueRoute::Invalid => return Err(Error::new("invalid_api_response", "Invalid Issue number")),
                IssueRoute::Triage(id, author) => triage.push(QueueRow { number:id, fields:json!({"url":format!("https://github.com/{repo}/issues/{id}"),"author":author,
                "title":issue.get("title").cloned().unwrap_or(json!("")),"reasons":[{"code":"needs_triage"}]})}),
            }
        }
    }
    let mut fresh = BTreeMap::new();
    for (pr, _) in &candidates {
        let branch = text(&pr["base"]["ref"])?;
        if !fresh.contains_key(branch) {
            fresh.insert(branch.to_owned(), evidence::policy(api, &root, branch)?);
        }
    }
    for (pr, mut row) in candidates {
        let branch = text(&pr["base"]["ref"])?;
        let policy_stable = fresh[branch] == row.fields["policy"];
        let checks_stable = recheck_ci(policy_stable, || -> Result<_> {
            let (ci, failures) = evidence::ci(api, &root, &pr, &row.fields["policy"])?;
            Ok((failures.len(), ci == row.fields["ci"]))
        })?;
        let updated = api.get(&format!("{root}/pulls/{}", row.number), &[])?;
        let (after, current) = pr_identity(
            &updated,
            login(&updated["user"])?.to_ascii_lowercase(),
            |pr, path| pr.pointer(path).unwrap_or(&Value::Null),
            Value::as_u64,
        );
        let (before, original) = pr_identity(
            &pr,
            login(&pr["user"])?.to_ascii_lowercase(),
            |pr, path| pr.pointer(path).unwrap_or(&Value::Null),
            Value::as_u64,
        );
        let failures = pr_reasons(&updated, repo_id).len();
        row.fields["base_sha"] = updated["base"]["sha"].clone();
        row.fields["validated_at"] = json!(now());
        place_refreshed(
            policy_stable,
            checks_stable,
            before,
            after,
            current == original,
            failures,
            row,
            &mut ready,
            &mut waiting,
            |mut fields, policy, checks, snapshot| {
                let mut reasons = Vec::new();
                if policy {
                    reasons.push(json!({"code":"policy_changed"}));
                }
                if checks {
                    reasons.push(json!({"code":"ci_changed"}));
                }
                if snapshot {
                    reasons.push(json!({"code":"snapshot_changed"}));
                }
                fields["reasons"] = json!(reasons);
                fields
            },
        );
    }
    let mut result = finish_scan(owners(api, org)? == roster, result).map_err(|code| {
        Error::new(
            code,
            "Organization ownership changed during scan; retry without classifying submissions",
        )
    })?;
    result["excluded_owners"] = json!({"prs":excluded_prs,"issues":excluded_issues});
    result["prs"] = json!({"ready":ordered_rows(ready),"waiting":ordered_rows(waiting)});
    result["issues"] = json!({"triage":ordered_rows(triage)});
    result["snapshot"]["completed_at"] = json!(now());
    result["snapshot"]["owner_visibility"] =
        json!("active_membership_and_admin_enumeration_rechecked");
    Ok(result)
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary 73486ffdf3e177c53ad8a75a29daf325d033297f1bfd6208a8e80bb998407e35 Decode OS strings and integers for queue_argument and queue_option, then serialize queue_receipt or localized help.
pub(super) fn run(args: &[OsString]) -> CliOutput {
    if queue_help(args.len(), |i| args[i] != "--help" && args[i] != "-h") {
        let description = if crate::chinese() {
            "读取最新的外部贡献快照。使用 --pr 只查询指定的拉取请求，跳过事项列表。"
        } else {
            "Read a fresh external contribution snapshot. Use --pr to select one pull request without listing issues."
        };
        return CliOutput {
            exit_code: 0,
            stdout: format!(
                "chrono-pr contribution-queue --repo ORGANIZATION/REPOSITORY [--pr NUMBER]\n{description}\n"
            ),
            stderr: String::new(),
        };
    }
    let mut repo = "";
    let mut number = None;
    let parsed = (|| {
        let mut args = args.iter();
        while let Some(value) = args.next() {
            let raw = value.to_str();
            let (flag, inline) = raw
                .and_then(|s| s.split_once('='))
                .map_or((raw, None), |(f, v)| (Some(f), Some(v)));
            let invalid = |message| Error::new("invalid_arguments", message);
            let (key, argument) =
                queue_argument(flag, inline, || args.next().and_then(|v| v.to_str()))
                    .map_err(invalid)?;
            (repo, number) = queue_option(repo, number, key, argument, argument.parse().ok())
                .map_err(invalid)?;
        }
        scan(&GitHub::new()?, repo, number)
    })();
    let (code, receipt) = queue_receipt(parsed, |error| {
        let mut value = snapshot(repo, number);
        value["status"] = json!("error");
        value["error"] = json!({"code":error.code,"message":error.message});
        value["snapshot"]["completed_at"] = json!(now());
        value
    });
    CliOutput {
        exit_code: code,
        stdout: format!("{}\n", serde_json::to_string_pretty(&receipt).unwrap()),
        stderr: String::new(),
    }
}
