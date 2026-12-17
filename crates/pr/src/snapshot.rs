#[cfg(not(verus_keep_ghost))]
use crate::protected_policy::ProtectedPolicy;
#[cfg(not(verus_keep_ghost))]
use crate::verified_snapshot::{self, CheckClass, CheckContext, CheckRunState};
#[cfg(not(verus_keep_ghost))]
use serde_json::{Value, json};
#[cfg(not(verus_keep_ghost))]
use std::collections::{BTreeMap, BTreeSet};

#[cfg(not(verus_keep_ghost))]
pub(crate) const QUERY: &str = r#"query($owner:String!,$name:String!,$number:Int!,$head:GitObjectID!,$cursor:String) {
  repository(owner:$owner,name:$name) {
    nameWithOwner
    pullRequest(number:$number) {
      id number url state headRefOid headRefName baseRefOid baseRefName mergeable isDraft
      headRepository { nameWithOwner }
      baseRef { target { oid } }
      headRef { target { oid } }
      mergeCommit { oid }
      autoMergeRequest { enabledAt }
    }
    object(oid:$head) { ... on Commit {
      oid statusCheckRollup { contexts(first:100,after:$cursor) {
        totalCount pageInfo { hasNextPage endCursor }
        nodes {
          __typename
          ... on CheckRun {
            databaseId name status conclusion
            checkSuite {
              id databaseId
              app { databaseId }
              workflowRun { workflow { databaseId } }
              commit { oid }
              checkRuns(first:100,filterBy:{checkType:LATEST}) {
                totalCount pageInfo { hasNextPage endCursor }
                nodes { databaseId }
              }
            }
          }
          ... on StatusContext { context state commit { oid } }
        }
      } }
    } }
  }
}"#;

#[cfg(not(verus_keep_ghost))]
const SUITE_QUERY: &str = r#"query($owner:String!,$name:String!,$suite:ID!,$cursor:String!) {
  repository(owner:$owner,name:$name) { nameWithOwner }
  node(id:$suite) { ... on CheckSuite {
    id databaseId app { databaseId } commit { oid repository { nameWithOwner } }
    checkRuns(first:100,after:$cursor,filterBy:{checkType:LATEST}) {
      totalCount pageInfo { hasNextPage endCursor } nodes { databaseId }
    }
  } }
}"#;

/// Concatenate a GitHub connection only after all pages agree on its size.
#[cfg(not(verus_keep_ghost))]
fn read_pages(
    first: &Value,
    mut next: impl FnMut(&str) -> Result<Value, String>,
) -> Result<Vec<Value>, String> {
    let nodes = |page: &Value| {
        page["nodes"]
            .as_array()
            .cloned()
            .ok_or("invalid check page nodes")
    };
    let more = |page: &Value| {
        page.pointer("/pageInfo/hasNextPage")
            .and_then(Value::as_bool)
            .ok_or("missing check page information")
    };
    let mut rows = nodes(first)?;
    if !more(first)? {
        if first.get("totalCount").is_some()
            && first["totalCount"].as_u64() != Some(rows.len() as u64)
        {
            return Err("incomplete check page".into());
        }
        return Ok(rows);
    }
    let count = first["totalCount"]
        .as_u64()
        .ok_or("missing check page count")?;
    let mut page = first;
    let mut following;
    let mut cursors = BTreeSet::new();
    while more(page)? {
        if !verified_snapshot::page_count_agrees(rows.len(), count, true) {
            return Err("inconsistent check page count".into());
        }
        let cursor = field(page, "/pageInfo/endCursor")?;
        if cursor.is_empty() || !cursors.insert(cursor.to_owned()) {
            return Err("check page cursor did not advance".into());
        }
        following = next(cursor)?;
        if following["totalCount"].as_u64() != Some(count) {
            return Err("check page count changed".into());
        }
        let entries = nodes(&following)?;
        if entries.is_empty() {
            return Err("empty check continuation".into());
        }
        rows.extend(entries);
        page = &following;
    }
    if !verified_snapshot::page_count_agrees(rows.len(), count, false) {
        return Err("incomplete check connection".into());
    }
    Ok(rows)
}

#[cfg(not(verus_keep_ghost))]
fn text_at<'a>(value: &'a Value, pointer: &str) -> Option<&'a str> {
    value.pointer(pointer).and_then(Value::as_str)
}

#[cfg(not(verus_keep_ghost))]
pub(crate) fn field<'a>(value: &'a Value, pointer: &str) -> Result<&'a str, String> {
    text_at(value, pointer).ok_or_else(|| format!("invalid remote field {pointer}"))
}

#[cfg(not(verus_keep_ghost))]
pub(crate) fn repository(value: &Value, expected: &str) -> Result<(), String> {
    let errors = value.get("errors").is_some_and(|errors| {
        verified_snapshot::graphql_errors(errors.is_null(), errors.as_array().map(Vec::len))
    });
    if !verified_snapshot::repository_envelope(value.is_object(), errors)
        || !verified_snapshot::same_text(field(value, "/data/repository/nameWithOwner")?, expected)
    {
        return Err("GitHub returned errors or a different repository".into());
    }
    Ok(())
}

#[cfg(not(verus_keep_ghost))]
pub(crate) fn sha(value: &str) -> bool {
    verified_snapshot::valid_sha_text(value)
}

#[cfg(not(verus_keep_ghost))]
pub(crate) struct Snapshot {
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
    pub checks: Vec<Value>,
    pub required_suite_ids: BTreeSet<u64>,
    pub empty_latest: bool,
    pub outcome: &'static str,
}

#[cfg(not(verus_keep_ghost))]
pub(crate) fn pull_request(
    value: &Value,
    repo: &str,
    base: &str,
    number: u64,
) -> Result<Snapshot, String> {
    repository(value, repo)?;
    let pr = &value["data"]["repository"]["pullRequest"];
    if !verified_snapshot::matches_pr_number(pr["number"].as_u64(), number)
        || !verified_snapshot::same_text(field(pr, "/baseRefName")?, base)
    {
        return Err("PR number, base or head repository mismatch".into());
    }
    let head_repository = field(pr, "/headRepository/nameWithOwner")?;
    if !verified_snapshot::head_repository_name(head_repository.as_bytes()) {
        return Err("invalid PR head repository".into());
    }
    let base_oid = field(pr, "/baseRefOid")?;
    let mergeable = field(pr, "/mergeable")?;
    if !verified_snapshot::valid_base_and_mergeability(base_oid, mergeable) {
        return Err("invalid PR base SHA or mergeability".into());
    }
    let observed = field(pr, "/headRefOid")?;
    if !verified_snapshot::valid_sha_text(observed) {
        return Err("invalid PR head SHA".into());
    }
    let state = field(pr, "/state")?;
    if !verified_snapshot::valid_pr_state(state) {
        return Err("unknown PR state".into());
    }
    let (selected_base, selected_head) = verified_snapshot::snapshot_branch_oids(
        state,
        base_oid,
        observed,
        text_at(pr, "/baseRef/target/oid"),
        text_at(pr, "/headRef/target/oid"),
    )?;
    let url = field(pr, "/url")?;
    let expected_url = format!("https://github.com/{repo}/pull/{number}");
    if !verified_snapshot::same_text(url, &expected_url) {
        return Err("PR URL mismatch (only github.com is supported)".into());
    }
    let merge_commit = if pull_request_merged(state) {
        let oid = field(pr, "/mergeCommit/oid")?;
        if !verified_snapshot::valid_sha_text(oid) {
            return Err("invalid actual merge commit".into());
        }
        Some(oid.to_owned())
    } else {
        if !pr.get("mergeCommit").is_some_and(Value::is_null) {
            return Err("unmerged PR has a merge commit".into());
        }
        None
    };
    let auto_merge_enabled = match pr.get("autoMergeRequest") {
        Some(Value::Null) => false,
        Some(request) if field(request, "/enabledAt").is_ok_and(|at| !at.trim().is_empty()) => true,
        _ => return Err("invalid auto-merge request state".into()),
    };
    Ok(Snapshot {
        number,
        node_id: pr["id"].as_str().map(str::to_owned),
        url: url.into(),
        head: selected_head.into(),
        pr_head_oid: observed.into(),
        pr_base_oid: base_oid.into(),
        branch: field(pr, "/headRefName")?.into(),
        head_repository: head_repository.into(),
        base_oid: selected_base.into(),
        mergeable: mergeable.into(),
        state: state.into(),
        merge_commit,
        draft: pr["isDraft"].as_bool().ok_or("invalid draft state")?,
        auto_merge_enabled,
        checks: vec![],
        required_suite_ids: BTreeSet::new(),
        empty_latest: false,
        outcome: "pending",
    })
}

#[cfg(not(verus_keep_ghost))]
pub(crate) fn evaluate_checks(
    value: &Value,
    result: &mut Snapshot,
    head: &str,
    required: &[String],
    allow_conflict: bool,
    legacy_receipt: bool,
    protected: bool,
    auto_merge: bool,
    open_watch_handoff: bool,
    policy: Option<&ProtectedPolicy>,
    repo: &str,
    fetch: &mut impl FnMut(&str, Vec<(&'static str, String)>) -> Result<Value, String>,
) -> Result<(), String> {
    let observed = result.head.as_str();
    let state = result.state.as_str();
    let allow_empty_latest = protected && verified_snapshot::pull_request_open(state);
    if verified_snapshot::observed_head_is_stale(observed, head) {
        result.outcome = "stale";
        return Ok(());
    }
    if verified_snapshot::pull_request_closed(state) {
        result.outcome = "closed";
        return Ok(());
    }
    if verified_snapshot::open_conflict(state, &result.mergeable, allow_conflict) {
        result.outcome = "conflict";
        return Ok(());
    }
    // A non-draft open hands off after validating PR identity. The watcher
    // evaluates checks once it has read the live required policy.
    if open_watch_handoff {
        return Ok(());
    }
    let commit = &value["data"]["repository"]["object"];
    if !verified_snapshot::same_text(field(commit, "/oid")?, head) {
        return Err("check commit does not match expected head".into());
    }
    let rollup = commit
        .get("statusCheckRollup")
        .ok_or("missing check rollup field")?;
    let mut current = BTreeMap::new();
    let mut empty_names = BTreeSet::new();
    let mut required_suites: BTreeMap<&str, (Option<u64>, BTreeSet<u64>)> = BTreeMap::new();
    let mut suites_by_check = BTreeMap::new();
    let mut suites: BTreeMap<u64, Vec<u64>> = BTreeMap::new();
    let nodes;
    if !rollup.is_null() {
        let contexts = &rollup["contexts"];
        nodes = read_pages(contexts, |cursor| {
            let mut raw = fetch(
                QUERY,
                vec![
                    ("number", result.number.to_string()),
                    ("head", head.into()),
                    ("cursor", cursor.into()),
                ],
            )?;
            if field(&raw, "/data/repository/object/oid")? != head
                || field(&raw, "/data/repository/pullRequest/headRefOid")? != result.pr_head_oid
                || raw
                    .pointer("/data/repository/pullRequest/number")
                    .and_then(Value::as_u64)
                    != Some(result.number)
            {
                return Err("check continuation identity mismatch".into());
            }
            if protected || auto_merge {
                let base = field(value, "/data/repository/pullRequest/baseRefName")?;
                let page = pull_request(&raw, repo, base, result.number)?;
                if page.state != result.state
                    || page.head != head
                    || page.branch != result.branch
                    || page.head_repository != result.head_repository
                {
                    return Err("check continuation PR branch mismatch".into());
                }
                if page.draft != result.draft
                    || page.mergeable != result.mergeable
                    || page.auto_merge_enabled != result.auto_merge_enabled
                {
                    return Err("check continuation PR merge eligibility changed".into());
                }
            }
            Ok(raw["data"]["repository"]["object"]["statusCheckRollup"]["contexts"].take())
        })?;
        let mut suite_pages = BTreeMap::new();
        let mut suite_apps = BTreeMap::new();
        for node in &nodes {
            let mut empty_suite = None;
            let mut app_id = None;
            let (name, state) = match verified_snapshot::check_context(field(node, "/__typename")?)
            {
                CheckContext::Run => {
                    let id = verified_snapshot::positive_id(node["databaseId"].as_u64())
                        .ok_or("invalid check ID")?;
                    if !verified_snapshot::new_check_id(suites_by_check.get(&id).copied()) {
                        return Err("duplicate check ID".into());
                    }
                    let name = field(node, "/name")?;
                    let status = field(node, "/status")?;
                    let state = match verified_snapshot::check_run_state(
                        status,
                        node.get("conclusion").is_some_and(Value::is_null),
                    ) {
                        CheckRunState::Completed => {
                            let conclusion = field(node, "/conclusion")?;
                            if !verified_snapshot::supported_run_conclusion(conclusion) {
                                return Err("invalid completed check conclusion".into());
                            }
                            conclusion
                        }
                        CheckRunState::Pending => status,
                        CheckRunState::PendingWithConclusion => {
                            return Err("pending check has a conclusion".into());
                        }
                        CheckRunState::Unknown => return Err("unknown check status".into()),
                    };
                    if !verified_snapshot::same_text(field(node, "/checkSuite/commit/oid")?, head) {
                        return Err("check suite commit mismatch".into());
                    }
                    let latest = &node["checkSuite"]["checkRuns"];
                    let suite = &node["checkSuite"];
                    let suite_id = verified_snapshot::positive_id(suite["databaseId"].as_u64())
                        .ok_or("invalid check suite ID")?;
                    if policy.is_some() {
                        app_id = suite_app_id(suite);
                        if suite_apps
                            .insert(suite_id, app_id)
                            .is_some_and(|previous| previous != app_id)
                        {
                            return Err("inconsistent App identity for check suite".into());
                        }
                    }
                    let rows = if latest.pointer("/pageInfo/hasNextPage")
                        == Some(&Value::Bool(true))
                    {
                        let key = field(suite, "/id")?;
                        let (first, all) = match suite_pages.entry(suite_id) {
                            std::collections::btree_map::Entry::Occupied(entry) => entry.into_mut(),
                            std::collections::btree_map::Entry::Vacant(entry) => {
                                let all = read_pages(latest, |cursor| {
                                    let mut reply = fetch(
                                        SUITE_QUERY,
                                        vec![("suite", key.into()), ("cursor", cursor.into())],
                                    )?;
                                    let page = &mut reply["data"]["node"];
                                    if field(page, "/id")? != key
                                        || page["databaseId"].as_u64() != Some(suite_id)
                                        || (policy.is_some() && suite_app_id(page) != app_id)
                                        || field(page, "/commit/oid")? != head
                                        || field(page, "/commit/repository/nameWithOwner")? != repo
                                    {
                                        return Err(
                                            "check suite continuation identity mismatch".into()
                                        );
                                    }
                                    Ok(page["checkRuns"].take())
                                })?;
                                entry.insert(((key, latest), all))
                            }
                        };
                        if *first != (key, latest) {
                            return Err("inconsistent first check suite page".into());
                        }
                        all.as_slice()
                    } else {
                        complete(latest)?;
                        let rows = latest["nodes"].as_array().ok_or("invalid latest checks")?;
                        if latest.get("totalCount").is_some()
                            && latest["totalCount"].as_u64() != Some(rows.len() as u64)
                        {
                            return Err("incomplete suite check page".into());
                        }
                        rows.as_slice()
                    };
                    let mut latest_ids = BTreeSet::new();
                    for row in rows {
                        let latest_id = verified_snapshot::positive_id(row["databaseId"].as_u64())
                            .ok_or("invalid latest check ID")?;
                        if !verified_snapshot::new_check_id(latest_ids.get(&latest_id).copied()) {
                            return Err("duplicate latest check ID".into());
                        }
                        latest_ids.insert(latest_id);
                    }
                    let latest_ids: Vec<_> = latest_ids.into_iter().collect();
                    let empty = !verified_snapshot::nonempty_latest_ids(&latest_ids);
                    if empty {
                        if !allow_empty_latest {
                            return Err("empty latest check set".into());
                        }
                        if latest["totalCount"].as_u64() != Some(0)
                            || !latest
                                .pointer("/pageInfo/endCursor")
                                .is_some_and(Value::is_null)
                        {
                            return Err("incomplete empty latest check page".into());
                        }
                    }
                    suites_by_check.insert(id, suite_id);
                    if let Some(previous) = suites.get(&suite_id) {
                        if !verified_snapshot::canonical_set_equal(previous, &latest_ids) {
                            return Err("inconsistent latest check set".into());
                        }
                    }
                    let latest = verified_snapshot::contains_check_id(&latest_ids, id);
                    suites.entry(suite_id).or_insert(latest_ids);
                    if !latest && !empty {
                        continue;
                    }
                    empty_suite = empty.then_some(suite_id);
                    (name, state)
                }
                CheckContext::Status => {
                    if !verified_snapshot::same_text(field(node, "/commit/oid")?, head) {
                        return Err("status commit mismatch".into());
                    }
                    let state = field(node, "/state")?;
                    if !verified_snapshot::supported_commit_status(state) {
                        return Err("unknown commit status".into());
                    }
                    (field(node, "/context")?, state)
                }
                CheckContext::Unknown => return Err("unknown check context type".into()),
            };
            if !verified_snapshot::nonempty_check_name(name) {
                return Err("empty or ambiguous check name".into());
            }
            if let Some(policy) = policy {
                if !policy.accepts(name, app_id)? {
                    continue;
                }
            }
            if let Some(suite_id) = empty_suite {
                // Every unresolved suite can trigger another readback.
                result.required_suite_ids.insert(suite_id);
                empty_names.insert(name);
                continue;
            }
            if !required
                .iter()
                .any(|required_name| verified_snapshot::same_text(required_name, name))
            {
                continue;
            }
            let suite = &node["checkSuite"];
            let workflow = verified_snapshot::positive_id(
                suite
                    .pointer("/workflowRun/workflow/databaseId")
                    .and_then(Value::as_u64),
            );
            let (first_workflow, sources) = required_suites.entry(name).or_default();
            let new_suite = suite["databaseId"]
                .as_u64()
                .is_some_and(|id| sources.insert(id));
            if let Some(previous) = current.insert(name, state) {
                if !verified_snapshot::compatible_required_success(
                    previous,
                    state,
                    *first_workflow,
                    workflow,
                    new_suite,
                ) {
                    return Err("empty or ambiguous check name".into());
                }
            } else {
                *first_workflow = workflow;
            }
        }
    }
    for (&suite, ids) in &suites {
        let observed_suites: Vec<_> = ids
            .iter()
            .map(|id| suites_by_check.get(id).copied())
            .collect();
        if !verified_snapshot::latest_members_belong(suite, &observed_suites) {
            return Err("latest check missing from complete rollup".into());
        }
    }
    result.empty_latest = !empty_names.is_empty();
    if result.empty_latest {
        // An unresolved suite prevents green, but cannot erase an independent failure.
        current.retain(|name, state| {
            !empty_names.contains(name)
                && matches!(
                    verified_snapshot::classify_check(verified_snapshot::receipt_state(
                        state,
                        legacy_receipt
                    )),
                    CheckClass::Failed
                )
        });
    }
    let mut states = Vec::with_capacity(required.len());
    for name in required {
        let state = verified_snapshot::missing_check_state(current.get(name.as_str()).copied());
        if let CheckClass::Unknown = verified_snapshot::classify_check(state) {
            return Err(format!("unknown check conclusion {state}"));
        }
        states.push(verified_snapshot::receipt_state(state, legacy_receipt));
        result.checks.push(json!({"name":name,"state":state}));
    }
    result
        .required_suite_ids
        .extend(required_suites.into_values().flat_map(|(_, ids)| ids));
    let checks = verified_snapshot::fold_required_checks(&states);
    result.outcome = verified_snapshot::snapshot_outcome_label(
        verified_snapshot::snapshot_mergeability(state, &result.mergeable, checks),
    );
    Ok(())
}

#[cfg(not(verus_keep_ghost))]
fn suite_app_id(suite: &Value) -> Option<u64> {
    verified_snapshot::positive_id(suite.pointer("/app/databaseId").and_then(Value::as_u64))
}

#[cfg(not(verus_keep_ghost))]
fn complete(value: &Value) -> Result<(), String> {
    let has_next = value
        .pointer("/pageInfo/hasNextPage")
        .and_then(Value::as_bool);
    if !verified_snapshot::complete_check_page(has_next) {
        return Err("missing or truncated check page; complete facts required".into());
    }
    Ok(())
}

#[cfg(verus_keep_ghost)]
use super::super::same_text;
#[cfg(not(verus_keep_ghost))]
use crate::verified_snapshot::same_text;
#[cfg(not(verus_keep_ghost))]
use verus_builtin_macros::verus;
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;
#[cfg(verus_keep_ghost)]
use vstd::string::StringSliceAdditionalSpecFns;

verus! {
pub fn pull_request_merged(state: &str) -> (merged: bool)
    ensures merged == (state@ == "MERGED"@),
{ same_text(state, "MERGED") }
}

/// Keep serde_json's depth and number limits; inspect object entries before
/// accepting a response, because selecting one of two remote facts is ambiguous.
#[cfg(not(verus_keep_ghost))]
pub(crate) fn response(bytes: &[u8]) -> Result<Value, String> {
    use json_syntax::{JsonFragment, JsonParse, JsonValue};
    let parsed = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
    let (syntax, _) = JsonValue::parse_slice(bytes).map_err(|e| e.to_string())?;
    for (_, fragment) in syntax.traverse() {
        if let JsonFragment::Value(JsonValue::Object(object)) = fragment {
            for (key, _) in object.entries() {
                if object.redundant_index_of(key).is_some() {
                    return Err(format!("duplicate JSON member {key}"));
                }
            }
        }
    }
    Ok(parsed)
}
