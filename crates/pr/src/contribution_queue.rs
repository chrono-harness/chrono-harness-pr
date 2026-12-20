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
// verus-boundary 35aac6905ec2fc61b4c323767b19b8f6ac19e4e2920f96a26512ad12d26f1c1d Borrow the JSON SHA for valid_sha_text.
fn valid_sha(value: &Value) -> bool {
    value.as_str().is_some_and(crate::snapshot::sha)
}
#[cfg(not(verus_keep_ghost))]
// verus-boundary 89dd922fbe11f4ea283e40f2d4da342564530f15125b861e05c5a016746640c3 Project queue_rejections onto ordered JSON reason codes.
fn pr_reasons(pr: &Value, repo_id: &Value) -> Vec<Value> {
    let mut reasons = Vec::new();
    let mut add = |code| reasons.push(json!({"code":code}));
    let rejected = queue_rejections(
        pr["state"] == "open",
        pr["draft"].as_bool(),
        pr["mergeable"].as_bool(),
        pr["mergeable_state"] == "dirty",
        valid_sha(&pr["merge_commit_sha"]),
        valid_sha(&pr["head"]["sha"]),
        &pr["base"]["repo"]["id"] == repo_id,
        positive(&pr["head"]["repo"]["id"]),
    );
    if rejected.closed {
        add("not_open");
    }
    if rejected.draft {
        add("draft");
    }
    if rejected.conflict {
        add("conflict");
    } else if rejected.unknown {
        add("mergeability_unknown");
    }
    if rejected.candidate {
        add("merge_candidate_unknown");
    }
    if rejected.identity {
        add("pr_identity_unknown");
    }
    reasons
}
#[cfg(not(verus_keep_ghost))]
// verus-boundary 57ae47962a0afba4ae4008a9a05aa264fd1b8f5f0cdd0c6e7eb47d0a2411999a Serialize the fields compared across GitHub reads.
fn pr_identity(pr: &Value) -> Result<Value> {
    Ok(json!([
        pr["number"],
        login(&pr["user"])?.to_ascii_lowercase(),
        pr["head"]["sha"],
        pr["head"]["repo"]["id"],
        pr["base"]["ref"],
        pr["base"]["repo"]["id"],
        pr["state"],
        pr["draft"],
        pr["mergeable"],
        pr["merge_commit_sha"]
    ]))
}
#[cfg(not(verus_keep_ghost))]
// verus-boundary 86ae7db4d008aefcda7ef20262e14224f85910c3e5e3ebffec25335644ffb3f6 Create the timestamped JSON envelope used by both CLI outcomes.
fn snapshot(repo: &str, number: Option<i64>) -> Value {
    json!({"schema_version":"contribution-queue.v1","status":"ok","repo":repo,
        "snapshot":{"started_at":now(),"completed_at":null,"focused_pr":number,"atomic":false,"owner_visibility":"unverified","issues_scanned":number.is_none()},
        "prs":{"ready":[],"waiting":[]},"issues":{"triage":[]},"excluded_owners":{"prs":0,"issues":0}})
}
#[cfg(not(verus_keep_ghost))]
// verus-boundary a8a420545ce4e35c829498f9ff563768cf4f313e359be4901bb328e7f9c43f98 Read GitHub pages and serialize contribution, queue_rejections, select_check and queue_refresh decisions.
fn scan(api: &GitHub, repo: &str, number: Option<i64>) -> Result<Value> {
    let (org, project) = repo.split_once('/').unwrap_or(("", ""));
    use crate::verified_snapshot::{NameKind, github_name};
    let valid_org = github_name(org.as_bytes(), NameKind::Organization);
    let valid_project = github_name(project.as_bytes(), NameKind::Project);
    if !valid_org || !valid_project {
        return Err(Error::new(
            "invalid_repository",
            "Use an organization/repository name on github.com",
        ));
    }
    if number.is_some_and(|n| n <= 0) {
        return Err(Error::new(
            "invalid_pr",
            "PR number must be a positive integer",
        ));
    }
    let root = format!("/repos/{repo}");
    let roster = owners(api, org)?;
    let repository = api.get(&root, &[])?;
    let repo_id = &repository["id"];
    if repository["owner"]["type"] != "Organization" || !positive(repo_id) {
        return Err(Error::new(
            "owner_visibility_unknown",
            "An organization-owned repository is required",
        ));
    }
    if !repository
        .get("full_name")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .eq_ignore_ascii_case(repo)
    {
        return Err(Error::new(
            "repository_changed",
            "Repository identity differs from requested repository",
        ));
    }
    let mut result = snapshot(repo, number);
    result["snapshot"]["repository_id"] = repo_id.clone();
    let list_params = [("state", "open"), ("sort", "created"), ("direction", "asc")];
    let pulls = match number {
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
        if roster.contains(&author) {
            excluded_prs += 1;
            continue;
        }
        let id = stub["number"]
            .as_u64()
            .filter(|&n| matches_focused_pr(n, number))
            .ok_or_else(|| Error::new("invalid_api_response", "Invalid PR number"))?;
        let pr = if number.is_some() {
            stub
        } else {
            api.get(&format!("{root}/pulls/{id}"), &[])?
        };
        let observed = login(&pr["user"])?;
        use crate::verified_snapshot::{Contribution, contribution};
        match contribution(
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
        let mut row = json!({"number":id,"url":format!("https://github.com/{repo}/pull/{id}"),"author":observed,"title":pr.get("title").cloned().unwrap_or(json!("")),
            "head_sha":head,"observed_merge_sha":pr["merge_commit_sha"],"base_ref":branch,"base_sha":pr["base"]["sha"],
            "observed_at":now(),"policy":null,"ci":null,"reasons":[]});
        let mut reasons = pr_reasons(&pr, repo_id);
        if reasons.is_empty() {
            if !policies.contains_key(branch) {
                policies.insert(branch.to_owned(), evidence::policy(api, &root, branch)?);
            }
            let policy = &policies[branch];
            row["policy"] = policy.clone();
            reasons.extend_from_slice(policy["reasons"].as_array().unwrap());
            if reasons.is_empty() {
                let (ci, failures) = evidence::ci(api, &root, &pr, policy)?;
                row["ci"] = ci;
                reasons = failures;
            }
        }
        if reasons.is_empty() {
            candidates.push((pr, row));
        } else {
            row["reasons"] = json!(reasons);
            waiting.push(row);
        }
    }
    if number.is_none() {
        for issue in api.pages(&format!("{root}/issues"), None, &list_params)? {
            if issue.get("pull_request").is_some() {
                continue;
            }
            let author = login(&issue["user"])?;
            if roster.contains(&author.to_ascii_lowercase()) {
                excluded_issues += 1;
                continue;
            }
            let id = issue["number"]
                .as_u64()
                .filter(|n| *n > 0)
                .ok_or_else(|| Error::new("invalid_api_response", "Invalid Issue number"))?;
            if issue["state"] == "open" {
                triage.push(json!({"number":id,"url":format!("https://github.com/{repo}/issues/{id}"),"author":author,
                "title":issue.get("title").cloned().unwrap_or(json!("")),"reasons":[{"code":"needs_triage"}]}));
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
        let mut reasons = Vec::new();
        let branch = text(&pr["base"]["ref"])?;
        let policy_stable = fresh[branch] == row["policy"];
        let checks_stable = if policy_stable {
            let (ci, failures) = evidence::ci(api, &root, &pr, &row["policy"])?;
            failures.is_empty() && ci == row["ci"]
        } else {
            false
        };
        let updated = api.get(&format!("{root}/pulls/{}", pr["number"]), &[])?;
        let identity_stable =
            pr_identity(&updated)? == pr_identity(&pr)? && pr_reasons(&updated, repo_id).is_empty();
        let (policy_changed, checks_changed, snapshot_changed, accepted) =
            queue_refresh(policy_stable, checks_stable, identity_stable);
        if policy_changed {
            reasons.push(json!({"code":"policy_changed"}));
        }
        if checks_changed {
            reasons.push(json!({"code":"ci_changed"}));
        }
        if snapshot_changed {
            reasons.push(json!({"code":"snapshot_changed"}));
        }
        row["base_sha"] = updated["base"]["sha"].clone();
        row["validated_at"] = json!(now());
        if accepted {
            ready.push(row);
        } else {
            row["reasons"] = json!(reasons);
            waiting.push(row);
        }
    }
    if owners(api, org)? != roster {
        return Err(Error::new(
            "owner_snapshot_changed",
            "Organization ownership changed during scan; retry without classifying submissions",
        ));
    }
    for rows in [&mut ready, &mut waiting, &mut triage] {
        rows.sort_by_key(|r| r["number"].as_u64());
    }
    result["excluded_owners"] = json!({"prs":excluded_prs,"issues":excluded_issues});
    result["prs"] = json!({"ready":ready,"waiting":waiting});
    result["issues"] = json!({"triage":triage});
    result["snapshot"]["completed_at"] = json!(now());
    result["snapshot"]["owner_visibility"] =
        json!("active_membership_and_admin_enumeration_rechecked");
    Ok(result)
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary 9299ff3f6b545dfe1f7cf7d5d94cfb675548e3a493aac6cf3dcebab1fe5f676c Parse OS options and write the contribution queue response.
pub(super) fn run(args: &[OsString]) -> CliOutput {
    if args.iter().any(|s| s == "--help" || s == "-h") {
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
    let mut repo = String::new();
    let mut number = None;
    let parsed = (|| {
        let mut args = args.iter();
        while let Some(value) = args.next() {
            let raw = value
                .to_str()
                .ok_or_else(|| Error::new("invalid_arguments", "Options must be valid UTF-8"))?;
            let (flag, inline) = raw
                .split_once('=')
                .map_or((raw, None), |(f, v)| (f, Some(v)));
            let argument = inline
                .or_else(|| args.next().and_then(|v| v.to_str()))
                .ok_or_else(|| {
                    Error::new(
                        "invalid_arguments",
                        "A repository or PR argument is missing",
                    )
                })?;
            match flag {
                "--repo" => repo = argument.to_owned(),
                "--pr" => {
                    number = Some(argument.parse::<i64>().map_err(|_| {
                        Error::new("invalid_arguments", "PR number must be an integer")
                    })?)
                }
                _ => {
                    return Err(Error::new(
                        "invalid_arguments",
                        "Unknown contribution queue option",
                    ));
                }
            }
        }
        scan(&GitHub::new()?, &repo, number)
    })();
    let (code, receipt) = match parsed {
        Ok(snapshot) => (0, snapshot),
        Err(error) => {
            let mut value = snapshot(&repo, number);
            value["status"] = json!("error");
            value["error"] = json!({"code":error.code,"message":error.message});
            value["snapshot"]["completed_at"] = json!(now());
            (2, value)
        }
    };
    CliOutput {
        exit_code: code,
        stdout: format!("{}\n", serde_json::to_string_pretty(&receipt).unwrap()),
        stderr: String::new(),
    }
}
