#[cfg(not(verus_keep_ghost))]
use crate::verified_snapshot::{self, CheckClass, CheckContext, CheckRunState, LatestCheck};
#[cfg(not(verus_keep_ghost))]
use serde_json::{Value, json};
#[cfg(not(verus_keep_ghost))]
use std::collections::{BTreeMap, BTreeSet};

#[cfg(not(verus_keep_ghost))]
pub(crate) const QUERY: &str = r#"query($owner:String!,$name:String!,$number:Int!,$head:GitObjectID!,$cursor:String) {
  repository(owner:$owner,name:$name) {
    nameWithOwner
    pullRequest(number:$number) {
      id number url state createdAt headRefOid headRefName baseRefOid baseRefName mergeable isDraft
      headRepository { nameWithOwner }
      baseRef { target { oid } }
      headRef {
        target { oid }
        associatedPullRequests(first:1,states:[OPEN,CLOSED,MERGED]) {
          totalCount pageInfo { hasNextPage } nodes { number headRefOid baseRefName repository { nameWithOwner } }
        }
      }
      potentialMergeCommit { oid }
      mergeCommit { oid }
      autoMergeRequest { enabledAt }
    }
    object(oid:$head) { ... on Commit {
      oid associatedPullRequests(first:1) {
        totalCount pageInfo { hasNextPage } nodes { number headRefOid baseRefName repository { nameWithOwner } }
      }
      statusCheckRollup { contexts(first:100,after:$cursor) {
        totalCount pageInfo { hasNextPage endCursor }
        nodes {
          __typename
          ... on CheckRun {
            databaseId name status conclusion
            checkSuite {
              id databaseId
              app { databaseId }
              workflowRun { databaseId event runAttempt workflow { databaseId } }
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
    id databaseId commit { oid repository { nameWithOwner } }
    app { databaseId }
    workflowRun { databaseId event runAttempt workflow { databaseId } }
    checkRuns(first:100,after:$cursor,filterBy:{checkType:LATEST}) {
      totalCount pageInfo { hasNextPage endCursor } nodes { databaseId }
    }
  } }
}"#;

#[cfg(not(verus_keep_ghost))]
pub(crate) enum Query {
    Graphql(&'static str, Vec<(&'static str, String)>),
    Runs(usize),
    Jobs(u64, u64, usize),
}

/// Concatenate a GitHub connection only after all pages agree on its size.
#[cfg(not(verus_keep_ghost))]
// verus-boundary 2a74514321891d0d3904fbba15a750223edf8c2e1a46b737a7dfa82618022674 Follow GraphQL cursors with page_count_agrees and a seen-cursor set.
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
        if !verified_snapshot::single_page_count(
            first.get("totalCount").is_some(),
            first["totalCount"].as_u64(),
            rows.len(),
        ) {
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
        if !verified_snapshot::advancing_cursor(cursor, cursors.insert(cursor.to_owned())) {
            return Err("check page cursor did not advance".into());
        }
        following = next(cursor)?;
        if !verified_snapshot::continuation_count(following["totalCount"].as_u64(), count) {
            return Err("check page count changed".into());
        }
        let entries = nodes(&following)?;
        if !verified_snapshot::continuation_nodes(entries.len()) {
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
// verus-boundary 862a07eb38e3d0ae90407a237199c52aa92dda6d123768607386fe90ea7c5741 Borrow text at a JSON pointer.
fn text_at<'a>(value: &'a Value, pointer: &str) -> Option<&'a str> {
    value.pointer(pointer).and_then(Value::as_str)
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary 734f87bfec84052d9a6aee6576d4940f2c83c86525f781c661745b4772e73883 Report missing or mistyped GraphQL string fields.
pub(crate) fn field<'a>(value: &'a Value, pointer: &str) -> Result<&'a str, String> {
    text_at(value, pointer).ok_or_else(|| format!("invalid remote field {pointer}"))
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary eb20a485a94aa62f4c788023adcfc42fef6b8e657ae574b71cd6000529bbbc7e Decode GraphQL errors and object shape for repository_envelope.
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
// verus-boundary 3bb933c8c7cf00668d87063315433878fc98249eb6ae7bcd794b9c4733ee5eeb Pass borrowed text to valid_sha_text.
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
    pub empty_latest: bool,
    pub defer_queue: bool,
    pub run_pin: Option<(u64, u64)>,
    pub outcome: &'static str,
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary b4b67b4045159ca6ea90acbdcfda5f896bf8186a62cc85389b2dd1b775070bc9 Decode PR JSON for state, SHA, repository and mergeability validators.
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
    let merge_commit = verified_snapshot::recorded_merge(
        state,
        pr.get("mergeCommit").is_some_and(Value::is_null),
        text_at(pr, "/mergeCommit/oid"),
    )?
    .map(str::to_owned);
    let auto_merge_enabled = verified_snapshot::auto_merge_request(
        pr.get("autoMergeRequest").is_some_and(Value::is_null),
        text_at(pr, "/autoMergeRequest/enabledAt").map(str::trim),
    )?;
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
        empty_latest: false,
        defer_queue: false,
        run_pin: None,
        outcome: "pending",
    })
}

#[cfg(not(verus_keep_ghost))]
struct Event {
    suite: u64,
    workflow: u64,
    sequence: u64,
    attempt: u64,
    target: bool,
    completed: bool,
}

#[cfg(not(verus_keep_ghost))]
#[derive(Default)]
struct Events {
    runs: BTreeMap<u64, Event>,
    latest: BTreeMap<u64, u64>,
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary c522cad3bc6922faac7c2daf0a4274689935d3e69ea20f458212eb8761df822b Decode reusable workflow pins and project repository-local merge refs into event_ref.
fn merge_evidence<'a>(run: &'a Value, repo: &str) -> Result<Option<(u64, &'a str)>, String> {
    let mut evidence = None;
    let references = run["referenced_workflows"]
        .as_array()
        .ok_or("missing Actions merge evidence")?;
    for item in references {
        let invalid = "invalid Actions workflow reference";
        let oid = field(item, "/sha")?;
        let (owner_repo, workflow) = field(item, "/path")?
            .split_once("/.github/workflows/")
            .ok_or(invalid)?;
        let (file, version) = workflow.split_once('@').ok_or(invalid)?;
        if !crate::valid_repository(owner_repo)
            || file.contains('/')
            || !(file.ends_with(".yml") || file.ends_with(".yaml"))
        {
            return Err(invalid.into());
        }
        let raw = item
            .get("ref")
            .map(|value| value.as_str().ok_or(invalid))
            .transpose()?;
        let Some(reference) = raw.and_then(|s| s.strip_prefix("refs/pull/")) else {
            let named = raw
                .map(|s| {
                    s.strip_prefix("refs/tags/")
                        .or_else(|| s.strip_prefix("refs/heads/"))
                        .filter(|name| crate::branch(name))
                        .map(|name| (s, name))
                        .ok_or(invalid)
                })
                .transpose()?;
            if !verified_snapshot::workflow_pin(oid, version, named) {
                return Err(invalid.into());
            }
            continue;
        };
        let number = reference
            .strip_suffix("/merge")
            .and_then(|s| verified_snapshot::parse_pr_number(s.as_bytes(), 0))
            .ok_or("invalid Actions merge reference")?;
        evidence = Some(verified_snapshot::event_ref(
            evidence,
            number,
            oid,
            owner_repo == repo && version == oid && reference == format!("{number}/merge"),
        )?);
    }
    Ok(evidence)
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary ff6169cbe23c0c41b5634e84be38f4a2bb381cb39f6ec6050d3995f3babe62e5 Decode bounded Actions lists using run_page and positive_id, rejecting duplicate IDs.
fn action_rows(
    key: &str,
    query: impl Fn(usize) -> Query,
    fetch: &mut impl FnMut(Query) -> Result<Value, String>,
) -> Result<BTreeMap<u64, Value>, String> {
    let mut entries = BTreeMap::new();
    let mut total = None;
    let mut page = 1;
    loop {
        let mut reply = fetch(query(page))?;
        let count = reply["total_count"].as_u64();
        let rows = reply[key].as_array_mut().ok_or("missing Actions list")?;
        let more = verified_snapshot::run_page(count, total, entries.len(), rows.len())?;
        total = count;
        for row in rows.drain(..) {
            let id =
                verified_snapshot::positive_id(row["id"].as_u64()).ok_or("invalid Actions ID")?;
            if entries.insert(id, row).is_some() {
                return Err("duplicate Actions ID".into());
            }
        }
        if !more {
            return Ok(entries);
        }
        page += 1;
    }
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary 215da14679fb5b25c560428c080906f4dcd5dddb8ba6482eb83238c415fd4506 Decode run sources, UTC seconds and merge_evidence for source_event or target_event.
fn run_target(
    pr: &Value,
    result: &Snapshot,
    repo: &str,
    shared: bool,
    run: &Value,
) -> Result<bool, String> {
    let repo_head = run["repository"]["full_name"] == repo && run["head_sha"] == result.head;
    let source = field(run, "/head_repository/full_name")? == result.head_repository
        && field(run, "/head_branch")? == result.branch;
    let event = field(run, "/event")?;
    if let Some((number, oid)) = merge_evidence(run, repo)? {
        let merge = field(pr, "/potentialMergeCommit/oid")?;
        if !sha(merge) {
            return Err("missing current merge revision".into());
        }
        return Ok(verified_snapshot::target_event(
            result.number,
            merge,
            number,
            oid,
            repo_head,
            source,
            event,
        )?);
    }
    let links = run["pull_requests"]
        .as_array()
        .ok_or("missing Actions associations")?;
    let link = match links.as_slice() {
        [] => None,
        [link] => Some(
            link["number"] == result.number
                && link["head"]["ref"] == result.branch
                && link["head"]["sha"] == result.head
                && link["base"]["ref"] == pr["baseRefName"],
        ),
        _ => Some(false),
    };
    let unique = verified_snapshot::source_association(
        shared,
        link,
        result.head_repository != repo,
        result.merge_commit.is_some(),
        pr.get("potentialMergeCommit").is_some_and(Value::is_null),
    );
    let opened = field(pr, "/createdAt")?;
    let created = field(run, "/created_at")?;
    let utc =
        |time: &str| time.len() == 20 && crate::offline_contract::timestamp_shape(time.as_bytes());
    Ok(verified_snapshot::source_event(
        repo_head,
        event == "pull_request",
        source,
        unique,
        utc(opened) && utc(created) && created >= opened,
    )?)
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary 06a00c16d537fbf45da17152b688edd0bcd0f9c6949d6f5aaba09f613f9f7212 Decode workflow runs and supply BTreeSet insertion and per-workflow maxima to target_sequence and next_sequence.
fn action_events(
    pr: &Value,
    result: &Snapshot,
    repo: &str,
    shared: bool,
    workflows: &BTreeSet<u64>,
    runs: &BTreeMap<u64, Value>,
) -> Result<Events, String> {
    let id = |row: &Value, key: &str| {
        verified_snapshot::positive_id(row[key].as_u64()).ok_or("invalid Actions run ID")
    };
    let mut events = Events::default();
    let mut sequences = BTreeSet::new();
    for (&run_id, run) in runs {
        let workflow = id(run, "workflow_id")?;
        if !workflows.contains(&workflow) {
            continue;
        }
        let target = run_target(pr, result, repo, shared, run)?;
        let conclusion = match run.get("conclusion") {
            Some(Value::Null) => "",
            _ => field(run, "/conclusion")?,
        };
        let outcome = verified_snapshot::workflow_outcome(
            field(run, "/status")?,
            conclusion,
            field(run, "/head_sha")?,
            &result.head,
        )?;
        let sequence = id(run, "run_number")?;
        let fresh = sequences.insert((workflow, sequence));
        if let Some(number) = verified_snapshot::target_sequence(sequence, fresh, target)? {
            let last =
                verified_snapshot::next_sequence(events.latest.get(&workflow).copied(), number);
            events.latest.insert(workflow, last);
        }
        events.runs.insert(
            run_id,
            Event {
                suite: id(run, "check_suite_id")?,
                workflow,
                sequence,
                attempt: id(run, "run_attempt")?,
                target,
                completed: !verified_snapshot::wait_for_pr(outcome),
            },
        );
    }
    Ok(events)
}

#[cfg(not(verus_keep_ghost))]
pub(crate) struct CheckPolicy<'a> {
    pub required: &'a [String],
    pub apps: &'a BTreeMap<String, u64>,
    pub protected: bool,
    pub args: &'a crate::Args,
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary 5cb3e0a1fca41289e04ceebc1991cbe7728dcae18bbd972c23c09909fd51b79d Project JSON, page cache and name indexes into latest_check, check_origin, current_run and required_check_state.
pub(crate) fn evaluate_checks(
    value: &Value,
    result: &mut Snapshot,
    head: &str,
    policy: CheckPolicy<'_>,
    repo: &str,
    fetch: &mut impl FnMut(Query) -> Result<Value, String>,
) -> Result<(), String> {
    let CheckPolicy {
        required,
        apps,
        protected,
        args,
    } = policy;
    let legacy_receipt = args.legacy_receipt;
    let observed = result.head.as_str();
    let state = result.state.as_str();
    if verified_snapshot::observed_head_is_stale(observed, head) {
        result.outcome = "stale";
        return Ok(());
    }
    if verified_snapshot::pull_request_closed(state) {
        result.outcome = "closed";
        return Ok(());
    }
    if verified_snapshot::open_conflict(state, &result.mergeable, args.allow_conflict) {
        result.outcome = "conflict";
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
    let mut suites: BTreeMap<u64, (Option<&str>, Vec<u64>)> = BTreeMap::new();
    let pr = &value["data"]["repository"]["pullRequest"];
    let base = field(pr, "/baseRefName")?;
    let unique = |connection: &Value, allow_empty| {
        let row = &connection["nodes"][0];
        verified_snapshot::unique_association(
            connection["totalCount"].as_u64(),
            connection["pageInfo"]["hasNextPage"].as_bool(),
            connection["nodes"].as_array().map(Vec::len),
            row["number"] == result.number
                && row["repository"]["nameWithOwner"] == repo
                && row["headRefOid"] == head
                && row["baseRefName"] == base,
            allow_empty,
        )
    };
    let shared = !unique(&pr["headRef"]["associatedPullRequests"], false)
        || !unique(
            &commit["associatedPullRequests"],
            result.head_repository != repo,
        );
    let mut selected = Vec::new();
    let mut workflows = BTreeSet::new();
    let nodes;
    if !rollup.is_null() {
        let contexts = &rollup["contexts"];
        nodes = read_pages(contexts, |cursor| {
            let mut raw = fetch(Query::Graphql(
                QUERY,
                vec![
                    ("number", result.number.to_string()),
                    ("head", head.into()),
                    ("cursor", cursor.into()),
                ],
            ))?;
            let base = field(value, "/data/repository/pullRequest/baseRefName")?;
            let pr = &raw["data"]["repository"]["pullRequest"];
            let initial = &value["data"]["repository"]["pullRequest"];
            if pr["createdAt"] != initial["createdAt"]
                || pr["potentialMergeCommit"] != initial["potentialMergeCommit"]
                || pr["headRef"]["associatedPullRequests"]
                    != initial["headRef"]["associatedPullRequests"]
                || raw["data"]["repository"]["object"]["associatedPullRequests"]
                    != commit["associatedPullRequests"]
            {
                return Err("check continuation identity mismatch".into());
            }
            if verified_snapshot::context_page(
                field(&raw, "/data/repository/object/oid")?,
                head,
                text_at(pr, "/headRefOid"),
                &result.pr_head_oid,
                pr["number"].as_u64(),
                result.number,
                text_at(pr, "/baseRefName"),
                base,
                protected,
                args.auto_merge,
            )? {
                let page = pull_request(&raw, repo, base, result.number)?;
                verified_snapshot::continuation(
                    page.state == result.state,
                    page.head == head,
                    page.branch == result.branch,
                    page.head_repository == result.head_repository,
                    page.draft == result.draft,
                    page.mergeable == result.mergeable,
                    page.auto_merge_enabled == result.auto_merge_enabled,
                )?;
            }
            Ok(raw["data"]["repository"]["object"]["statusCheckRollup"]["contexts"].take())
        })?;
        let mut origins = BTreeMap::new();
        let mut suite_pages: BTreeMap<u64, (&Value, Vec<Value>)> = BTreeMap::new();
        for node in &nodes {
            let mut empty_suite = false;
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
                    let run_state = match verified_snapshot::check_run_state(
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
                    let origin = (&suite["app"], &suite["workflowRun"]);
                    if origins
                        .insert(suite_id, origin)
                        .is_some_and(|seen| seen != origin)
                    {
                        return Err("inconsistent check suite origin".into());
                    }
                    let key = text_at(suite, "/id");
                    let previous = suites.get(&suite_id);
                    let page_key = verified_snapshot::suite_page_key(
                        previous.map(|(node, _)| *node),
                        key,
                        latest
                            .pointer("/pageInfo/hasNextPage")
                            .and_then(Value::as_bool),
                        suite_pages
                            .get(&suite_id)
                            .map(|(first, _)| *first == latest),
                    )?;
                    let rows = if let Some(key) = page_key {
                        let (_, all) = match suite_pages.entry(suite_id) {
                            std::collections::btree_map::Entry::Occupied(entry) => entry.into_mut(),
                            std::collections::btree_map::Entry::Vacant(entry) => {
                                let all = read_pages(latest, |cursor| {
                                    let mut reply = fetch(Query::Graphql(
                                        SUITE_QUERY,
                                        vec![("suite", key.into()), ("cursor", cursor.into())],
                                    ))?;
                                    let page = &mut reply["data"]["node"];
                                    if (&page["app"], &page["workflowRun"]) != origin {
                                        return Err("check suite origin changed".into());
                                    }
                                    verified_snapshot::suite_page(
                                        field(page, "/id")?,
                                        key,
                                        page["databaseId"].as_u64(),
                                        suite_id,
                                        text_at(page, "/commit/oid"),
                                        head,
                                        text_at(page, "/commit/repository/nameWithOwner"),
                                        repo,
                                    )?;
                                    Ok(page["checkRuns"].take())
                                })?;
                                entry.insert((latest, all))
                            }
                        };
                        all.as_slice()
                    } else {
                        complete(latest)?;
                        let rows = latest["nodes"].as_array().ok_or("invalid latest checks")?;
                        if !verified_snapshot::single_page_count(
                            latest.get("totalCount").is_some(),
                            latest["totalCount"].as_u64(),
                            rows.len(),
                        ) {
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
                    let selection = verified_snapshot::latest_check(
                        &latest_ids,
                        id,
                        protected,
                        state,
                        latest["totalCount"].as_u64(),
                        latest
                            .pointer("/pageInfo/endCursor")
                            .is_some_and(Value::is_null),
                    )?;
                    suites_by_check.insert(id, suite_id);
                    if let Some((_, previous)) = previous {
                        if !verified_snapshot::canonical_set_equal(previous, &latest_ids) {
                            return Err("inconsistent latest check set".into());
                        }
                    }
                    suites.entry(suite_id).or_insert((key, latest_ids));
                    match selection {
                        LatestCheck::Superseded => continue,
                        LatestCheck::Unresolved => empty_suite = true,
                        LatestCheck::Current => {}
                    }
                    (name, run_state)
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
            if !empty_suite
                && !required
                    .iter()
                    .any(|required_name| verified_snapshot::same_text(required_name, name))
            {
                continue;
            }
            let suite = &node["checkSuite"];
            let run = &suite["workflowRun"];
            let app = verified_snapshot::positive_id(suite["app"]["databaseId"].as_u64());
            let workflow = verified_snapshot::positive_id(run["workflow"]["databaseId"].as_u64());
            let valid_run = workflow.is_some()
                && verified_snapshot::positive_id(run["databaseId"].as_u64()).is_some()
                && verified_snapshot::positive_id(run["runAttempt"].as_u64()).is_some()
                && text_at(run, "/event").is_some_and(|event| !event.is_empty());
            let origin = verified_snapshot::check_origin(
                apps.get(name).copied(),
                app,
                suite.is_null(),
                !run.is_null(),
                valid_run,
                shared,
                run["event"] == "pull_request",
            )?;
            match origin {
                verified_snapshot::Origin::Ignore => continue,
                verified_snapshot::Origin::Commit => {}
                verified_snapshot::Origin::PullRequest => {
                    workflows.insert(workflow.ok_or("missing Actions workflow")?);
                }
            }
            selected.push((name, state, node, empty_suite, workflow, origin));
        }
    }
    for (&suite, (_, ids)) in &suites {
        let observed_suites: Vec<_> = ids
            .iter()
            .map(|id| suites_by_check.get(id).copied())
            .collect();
        if !verified_snapshot::latest_members_belong(suite, &observed_suites) {
            return Err("latest check missing from complete rollup".into());
        }
    }
    let mut listing = None;
    let mut events = Events::default();
    let read_runs = |fetch: &mut _| {
        if result.pr_head_oid != result.head
            || (shared && !text_at(pr, "/potentialMergeCommit/oid").is_some_and(sha))
        {
            return Err("missing current merge revision".to_owned());
        }
        action_rows("workflow_runs", Query::Runs, fetch)
    };
    if !workflows.is_empty() {
        let rows = read_runs(fetch)?;
        events = action_events(pr, result, repo, shared, &workflows, &rows)?;
        listing = Some(rows);
    }
    let mut attempts = BTreeMap::new();
    let mut unresolved = BTreeSet::new();
    let mut target_jobs = BTreeMap::new();
    for (name, state, node, empty, workflow, origin) in selected {
        let suite = &node["checkSuite"];
        if let verified_snapshot::Origin::PullRequest = origin {
            let run = &suite["workflowRun"];
            let id = run["databaseId"].as_u64().ok_or("invalid Actions run")?;
            let event = events.runs.get(&id).ok_or("missing Actions run")?;
            let workflow = workflow.ok_or("missing Actions workflow")?;
            let expected = (
                suite["databaseId"].as_u64().ok_or("invalid suite")?,
                workflow,
                run["runAttempt"].as_u64().ok_or("missing run attempt")?,
            );
            let Some(selection) = verified_snapshot::current_run(
                expected,
                (event.suite, event.workflow, event.attempt),
                event.sequence,
                events.latest.get(&workflow).copied(),
                event.target,
                event.completed,
            )?
            else {
                continue;
            };
            // A different workflow's success cannot fill a gap in this one's latest run.
            let visible = target_jobs.entry((name, workflow)).or_insert(false);
            match selection {
                LatestCheck::Superseded => continue,
                LatestCheck::Unresolved if !empty => {
                    unresolved.insert(name);
                    continue;
                }
                LatestCheck::Current | LatestCheck::Unresolved => {}
            }
            if event.attempt > 1 && !empty {
                let key = (id, event.attempt);
                let jobs = match attempts.entry(key) {
                    std::collections::btree_map::Entry::Occupied(entry) => entry.into_mut(),
                    std::collections::btree_map::Entry::Vacant(entry) => {
                        let rows = action_rows(
                            "jobs",
                            |page| Query::Jobs(id, event.attempt, page),
                            fetch,
                        )?;
                        for job in rows.values() {
                            if !verified_snapshot::attempt_job(
                                key,
                                (job["run_id"].as_u64(), job["run_attempt"].as_u64()),
                                job["head_sha"] == head,
                            ) {
                                return Err("Actions job attempt mismatch".into());
                            }
                        }
                        entry.insert(rows)
                    }
                };
                let check = node["databaseId"].as_u64().ok_or("missing check ID")?;
                let Some(job) = jobs.get(&check) else {
                    unresolved.insert(name);
                    continue;
                };
                if job["name"] != name
                    || job["status"] != "completed"
                    || !field(job, "/conclusion")?.eq_ignore_ascii_case(state)
                {
                    return Err("Actions job conclusion mismatch".into());
                }
            }
            *visible = !empty;
        }
        if empty {
            empty_names.insert(name);
            continue;
        }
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
    for ((name, _), visible) in target_jobs {
        if !visible {
            unresolved.insert(name);
        }
    }
    result.empty_latest = !empty_names.is_empty();
    let mut states = Vec::with_capacity(required.len());
    for name in required {
        let waiting = unresolved.contains(name.as_str());
        let state = verified_snapshot::required_check_state(
            current.get(name.as_str()).copied(),
            result.empty_latest || waiting,
            empty_names.contains(name.as_str()) || waiting,
            legacy_receipt,
        );
        if let CheckClass::Unknown = verified_snapshot::classify_check(state) {
            return Err(format!("unknown check conclusion {state}"));
        }
        states.push(verified_snapshot::receipt_state(state, legacy_receipt));
        result.checks.push(json!({"name":name,"state":state}));
    }
    let checks = verified_snapshot::fold_required_checks(&states);
    result.outcome = verified_snapshot::snapshot_outcome_label(
        verified_snapshot::snapshot_mergeability(state, &result.mergeable, checks),
    );
    let (hold, select_run) = verified_snapshot::pending_actions(
        result.outcome,
        shared,
        events.runs.values().any(|event| !event.target),
        !unresolved.is_empty(),
        listing.is_some(),
        args.values.contains_key("--run"),
    );
    result.defer_queue = hold;
    if select_run {
        let id = args.run_id()?;
        if !events.runs.contains_key(&id) {
            let rows = match listing {
                Some(rows) => rows,
                None => read_runs(fetch)?,
            };
            let workflow = rows
                .get(&id)
                .and_then(|row| row["workflow_id"].as_u64())
                .ok_or("missing selected Actions workflow")?;
            events = action_events(pr, result, repo, shared, &BTreeSet::from([workflow]), &rows)?;
        }
        let event = events.runs.get(&id).ok_or("missing selected Actions run")?;
        if !event.target || events.latest.get(&event.workflow) != Some(&event.sequence) {
            return Err("selected Actions run does not belong to the current PR".into());
        }
        result.run_pin = Some((event.workflow, event.attempt));
    }
    Ok(())
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary 6c64aa4dcbdf818e563f19ca73e94bda72adc64c393f0195687f80cc864d57e4 Read page metadata for complete_check_page.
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
// verus-boundary a5e050e096635792327bcf803c9901b7623a5a76743398c6eff5174c0efbf9a9 Supply serde decoding and json-syntax's first redundant key across all objects to checked_response.
pub(crate) fn response(bytes: &[u8]) -> Result<Value, String> {
    use json_syntax::{JsonFragment, JsonParse, JsonValue};
    verified_snapshot::checked_response(
        bytes,
        |input| serde_json::from_slice(input).map_err(|e| e.to_string()),
        |input| {
            let (syntax, _) = JsonValue::parse_slice(input).map_err(|e| e.to_string())?;
            for (_, fragment) in syntax.traverse() {
                if let JsonFragment::Value(JsonValue::Object(object)) = fragment {
                    for (key, _) in object.entries() {
                        if object.redundant_index_of(key).is_some() {
                            return Ok(Some(key.to_string()));
                        }
                    }
                }
            }
            Ok(None)
        },
    )
}
