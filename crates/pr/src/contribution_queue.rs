#[cfg(not(verus_keep_ghost))]
use verus_builtin_macros::verus;
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

verus! {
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
    fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
    fn response() -> Self {
        Self::new(
            "invalid_api_response",
            "GitHub evidence shape was incomplete; retry or inspect API permissions",
        )
    }
}

#[cfg(not(verus_keep_ghost))]
fn now() -> String {
    OffsetDateTime::now_utc()
        .format(&Rfc3339)
        .expect("UTC timestamp")
}
#[cfg(not(verus_keep_ghost))]
fn text(value: &Value) -> Result<&str> {
    value.as_str().ok_or_else(Error::response)
}
#[cfg(not(verus_keep_ghost))]
fn positive(value: &Value) -> bool {
    value.as_u64().is_some_and(|v| v > 0)
}
#[cfg(not(verus_keep_ghost))]
fn login(user: &Value) -> Result<&str> {
    user["login"]
        .as_str()
        .filter(|s| {
            s.as_bytes().first().is_some_and(u8::is_ascii_alphanumeric)
                && s.bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"-[]".contains(&c))
        })
        .ok_or_else(|| {
            Error::new(
                "author_identity_unknown",
                "A GitHub user identity is unavailable; no classification is safe",
            )
        })
}
#[cfg(not(verus_keep_ghost))]
fn owners(api: &GitHub, org: &str) -> Result<BTreeSet<String>> {
    let actor = login(&api.get("/user", &[])?)?.to_ascii_lowercase();
    let membership = api.get(&format!("/user/memberships/orgs/{org}"), &[])?;
    if membership["state"] != "active"
        || !matches!(membership["role"].as_str(), Some("member" | "admin"))
    {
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
    if roster.is_empty() || (membership["role"] == "admin" && !roster.contains(&actor)) {
        return Err(Error::new(
            "owner_visibility_unknown",
            "Full organization admin enumeration could not be verified",
        ));
    }
    Ok(roster)
}
#[cfg(not(verus_keep_ghost))]
fn valid_sha(value: &Value) -> bool {
    value.as_str().is_some_and(crate::snapshot::sha)
}
#[cfg(not(verus_keep_ghost))]
fn pr_reasons(pr: &Value, repo_id: &Value) -> Vec<Value> {
    let mut reasons = Vec::new();
    let mut add = |code| reasons.push(json!({"code":code}));
    if pr["state"] != "open" {
        add("not_open");
    }
    if pr["draft"] != false {
        add("draft");
    }
    if pr["mergeable"] == false || pr["mergeable_state"] == "dirty" {
        add("conflict");
    } else if pr["mergeable"] != true {
        add("mergeability_unknown");
    }
    if !valid_sha(&pr["merge_commit_sha"]) {
        add("merge_candidate_unknown");
    }
    if !valid_sha(&pr["head"]["sha"])
        || &pr["base"]["repo"]["id"] != repo_id
        || !positive(&pr["head"]["repo"]["id"])
    {
        add("pr_identity_unknown");
    }
    reasons
}
#[cfg(not(verus_keep_ghost))]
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
fn snapshot(repo: &str, number: Option<i64>) -> Value {
    json!({"schema_version":"contribution-queue.v1","status":"ok","repo":repo,
        "snapshot":{"started_at":now(),"completed_at":null,"focused_pr":number,"atomic":false,"owner_visibility":"unverified","issues_scanned":number.is_none()},
        "prs":{"ready":[],"waiting":[]},"issues":{"triage":[]},"excluded_owners":{"prs":0,"issues":0}})
}
#[cfg(not(verus_keep_ghost))]
fn scan(api: &GitHub, repo: &str, number: Option<i64>) -> Result<Value> {
    let (org, project) = repo.split_once('/').unwrap_or(("", ""));
    let valid_org = org
        .as_bytes()
        .first()
        .is_some_and(u8::is_ascii_alphanumeric)
        && org.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    let valid_project = !project.is_empty()
        && project
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b));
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
            .filter(|&n| n > 0 && number.is_none_or(|v| n == v as u64))
            .ok_or_else(|| Error::new("invalid_api_response", "Invalid PR number"))?;
        let pr = if number.is_some() {
            stub
        } else {
            api.get(&format!("{root}/pulls/{id}"), &[])?
        };
        let observed = login(&pr["user"])?;
        if roster.contains(&observed.to_ascii_lowercase()) {
            excluded_prs += 1;
            continue;
        }
        if pr["number"].as_u64() != Some(id) || !observed.eq_ignore_ascii_case(&author) {
            return Err(Error::new(
                "pr_identity_changed",
                "PR identity changed during observation",
            ));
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
