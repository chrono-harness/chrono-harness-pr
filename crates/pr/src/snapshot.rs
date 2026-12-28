#[cfg(not(verus_keep_ghost))]
use crate::verified_snapshot::{self, Events, RunSource};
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
// verus-boundary 91cb7aad59300ffd112b93a543a8eefa8d09ed0bbae9318cda74b89d53b54326 Bind JSON field readers and owned rows to project_check_page and forward each requested cursor.
fn read_pages(
    first: &Value,
    mut next: impl FnMut(&str) -> Result<Value, String>,
) -> Result<Vec<Value>, String> {
    let project = |page: &Value| {
        verified_snapshot::project_check_page(
            page,
            |v, k| v[k].as_array().cloned(),
            Value::pointer,
            Value::as_u64,
            Value::as_bool,
            |v, k| text_at(v, k).map(str::to_owned),
        )
    };
    let (_, result) = verified_snapshot::check_pages(project(first), &mut next, |next, key| {
        let page = next(key).map(|raw| project(&raw));
        (next, page)
    });
    result
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary 2b5fb1416ace748c78d5d5acc8c1d1559b448f7c2d8bdb6ea2473414846ae03a Borrow text at a JSON pointer.
pub(crate) fn text_at<'a>(value: &'a Value, pointer: &str) -> Option<&'a str> {
    value.pointer(pointer).and_then(Value::as_str)
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary 80d41f728750c11a5765af8935c21e266d9ebd995b678bd5eaf5d6ff8b265ded Supply the object shape, null and array observations for errors and borrowed JSON strings to repository_response.
pub(crate) fn repository(value: &Value, expected: &str) -> Result<(), String> {
    verified_snapshot::repository_response(
        value,
        expected,
        value.is_object(),
        value
            .get("errors")
            .map(|e| (e.is_null(), e.as_array().map(Vec::as_slice))),
        text_at,
    )
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary 3bb933c8c7cf00668d87063315433878fc98249eb6ae7bcd794b9c4733ee5eeb Pass borrowed text to valid_sha_text.
pub(crate) fn sha(value: &str) -> bool {
    verified_snapshot::valid_sha_text(value)
}

#[cfg(not(verus_keep_ghost))]
pub(crate) type Snapshot = verified_snapshot::PrSnapshot<Value>;

#[cfg(not(verus_keep_ghost))]
// verus-boundary 1c1816dc466360ad5543e163690a1f9152105f8343a7fe75151639c7c422b47f Supply JSON observations, the expected URL and trimmed queue time to the identity validators and check_details.
pub(crate) fn pull_request(
    value: &Value,
    repo: &str,
    base: &str,
    number: u64,
) -> Result<Snapshot, String> {
    repository(value, repo)?;
    let pr = &value["data"]["repository"]["pullRequest"];
    if !verified_snapshot::matches_pr_number(pr["number"].as_u64(), number)
        || !verified_snapshot::same_text(
            verified_snapshot::field(pr, "/baseRefName", text_at)?,
            base,
        )
    {
        return Err("PR number, base or head repository mismatch".into());
    }
    let head_repository = verified_snapshot::field(pr, "/headRepository/nameWithOwner", text_at)?;
    if !verified_snapshot::head_repository_name(head_repository.as_bytes()) {
        return Err("invalid PR head repository".into());
    }
    let base_oid = verified_snapshot::field(pr, "/baseRefOid", text_at)?;
    let mergeable = verified_snapshot::field(pr, "/mergeable", text_at)?;
    if !verified_snapshot::valid_base_and_mergeability(base_oid, mergeable) {
        return Err("invalid PR base SHA or mergeability".into());
    }
    let observed = verified_snapshot::field(pr, "/headRefOid", text_at)?;
    if !verified_snapshot::valid_sha_text(observed) {
        return Err("invalid PR head SHA".into());
    }
    let state = verified_snapshot::field(pr, "/state", text_at)?;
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
    let details = verified_snapshot::check_details(
        verified_snapshot::PrDetails {
            url: text_at(pr, "/url"),
            merge_null: pr.get("mergeCommit").is_some_and(Value::is_null),
            merge_oid: text_at(pr, "/mergeCommit/oid"),
            queue_null: pr.get("autoMergeRequest").is_some_and(Value::is_null),
            enabled_at: text_at(pr, "/autoMergeRequest/enabledAt").map(str::trim),
            branch: text_at(pr, "/headRefName"),
            draft: pr["isDraft"].as_bool(),
        },
        &format!("https://github.com/{repo}/pull/{number}"),
        state,
    )?;
    Ok(Snapshot {
        number,
        node_id: pr["id"].as_str().map(str::to_owned),
        url: details.url.into(),
        head: selected_head.into(),
        pr_head_oid: observed.into(),
        pr_base_oid: base_oid.into(),
        branch: details.branch.into(),
        head_repository: head_repository.into(),
        base_oid: selected_base.into(),
        mergeable: mergeable.into(),
        state: state.into(),
        merge_commit: details.merge_commit.map(str::to_owned),
        draft: details.draft,
        auto_merge_enabled: details.auto_merge_enabled,
        checks: vec![],
        empty_latest: false,
        defer_queue: false,
        run_pin: None,
        outcome: "pending",
    })
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary 58bc6e20764c525b34a6917e748c7e51278ea375e3280e9b11a5af914328d267 Bind JSON text, Rust path splits, repository and branch checks, and UTF-8 suffix slices to decode_workflow.
fn workflow_reference(item: &Value) -> Result<verified_snapshot::WorkflowRef<'_>, String> {
    verified_snapshot::decode_workflow(
        |key| item.get(key).map(Value::as_str),
        |path, directory, separator| {
            let (owner, workflow) = path.split_once(directory)?;
            let (file, version) = workflow.split_once(separator)?;
            Some(verified_snapshot::WorkflowPath {
                owner,
                file,
                version,
                valid_owner: crate::valid_repository(owner),
            })
        },
        |raw, start| raw.get(start..).map(|name| (name, crate::branch(name))),
    )
    .map_err(String::from)
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary 3ef16fbd899fbe8a1b02ffb6e83b542e1be741e852dac8258ed83d582a63be61 Project Actions counts, arrays and IDs into collect_actions with the shared GitHub reader.
fn action_rows(
    key: &str,
    query: impl Fn(usize) -> Query,
    fetch: &mut impl FnMut(Query) -> Result<Value, String>,
) -> Result<BTreeMap<u64, Value>, String> {
    verified_snapshot::collect_actions(
        fetch,
        |fetch, page| {
            let mut reply = fetch(query(page))?;
            let count = reply["total_count"].as_u64();
            let rows = reply[key].as_array_mut().map(std::mem::take);
            Ok((fetch, count, rows))
        },
        |row: &Value| row["id"].as_u64(),
    )
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary 5eb08883531deb41df4acd426427f78cae3ef3aa3c25ff2fe89516b4c9f0343d Project GitHub JSON for run_head_matches, read_run_source and resolve_run_target. Supply the first link, count, explicit null and lazy time fields to source_fallback.
fn run_target(
    pr: &Value,
    origin: &RunSource<'_>,
    repo: &str,
    shared: bool,
    run: &Value,
) -> Result<bool, String> {
    let repo_head = verified_snapshot::run_head_matches(
        text_at(run, "/repository/full_name"),
        repo,
        origin.head,
        || text_at(run, "/head_sha"),
    );
    let (source, event) = verified_snapshot::read_run_source(
        text_at(run, "/head_repository/full_name"),
        origin.head_repository,
        origin.branch,
        || text_at(run, "/head_branch"),
        || text_at(run, "/event"),
    )?;
    verified_snapshot::resolve_run_target(
        run["referenced_workflows"].as_array().map(Vec::as_slice),
        workflow_reference,
        repo,
        origin.number,
        || verified_snapshot::field(pr, "/potentialMergeCommit/oid", text_at),
        repo_head,
        source,
        event,
        || {
            let links = run["pull_requests"].as_array().map(|rows| {
                let first = rows.first().unwrap_or(&Value::Null);
                (
                    rows.len(),
                    (
                        first["number"].as_u64(),
                        first["head"]["ref"].as_str(),
                        first["head"]["sha"].as_str(),
                        first["base"]["ref"].as_str(),
                    ),
                )
            });
            Ok(verified_snapshot::source_fallback(
                origin,
                repo,
                shared,
                pr.get("potentialMergeCommit").is_some_and(Value::is_null),
                repo_head,
                source,
                event,
                links,
                || text_at(pr, "/baseRefName"),
                || text_at(pr, "/createdAt"),
                || text_at(run, "/created_at"),
            )?)
        },
    )
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary 42f0897cb8183515d281df9b246efc8b5bb8cdac3da39f65dec4d2c01f50c892 Bind the selected GitHub row to its target and JSON field readers.
fn action_events(
    pr: &Value,
    origin: &RunSource<'_>,
    repo: &str,
    shared: bool,
    workflows: &BTreeSet<u64>,
    runs: &BTreeMap<u64, Value>,
) -> Result<Events, String> {
    let (events, _) = verified_snapshot::scan_actions(
        runs,
        workflows,
        verified_snapshot::start_actions(),
        |run| run["workflow_id"].as_u64(),
        |(mut events, mut sequences), run_id, workflow, run| {
            let id = |key: &str| run[key].as_u64();
            verified_snapshot::record_observation(
                &mut events,
                &mut sequences,
                run_id,
                workflow,
                run_target(pr, origin, repo, shared, run),
                || {
                    verified_snapshot::action_outcome(origin.head, |key| {
                        let value = run.get(key);
                        (
                            value.is_some_and(Value::is_null),
                            value.and_then(Value::as_str),
                        )
                    })
                },
                || verified_snapshot::action_number(id),
                || verified_snapshot::action_identity(id),
            )?;
            Ok((events, sequences))
        },
    )?;
    Ok(events)
}

#[cfg(not(verus_keep_ghost))]
pub(crate) struct CheckPolicy<'a> {
    pub required: &'a [String],
    pub apps: &'a verified_snapshot::AppBindings,
    pub protected: bool,
    pub args: &'a crate::Args,
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary 0d66dc175fd39bd0955b61de375b411eb9b13cb49139e8f4fd95b54f7e0b9fcd Supply serde projections, whole-value equality, PR parsing, checked path moves, fetch and output adapters for the verified rollup.
pub(crate) fn evaluate_checks<'a, 'b>(
    value: &'b Value,
    result: &mut Snapshot,
    head: &str,
    policy: CheckPolicy<'_>,
    repo: &str,
    fetch: &'a mut impl FnMut(Query) -> Result<Value, String>,
) -> Result<(), String> {
    let CheckPolicy {
        required,
        apps,
        protected,
        args,
    } = policy;
    let legacy_receipt = args.legacy_receipt;
    let state = result.state.as_str();
    let commit = &value["data"]["repository"]["object"];
    let pr = &value["data"]["repository"]["pullRequest"];
    let first =
        verified_snapshot::project_context_page(value, |v, k| &v[k], text_at, Value::as_u64);
    let mut outcome = result.outcome;
    let opened = verified_snapshot::open_checks(
        verified_snapshot::RollupInput {
            observed: &result.head,
            state,
            mergeable: &result.mergeable,
            allow_conflict: args.allow_conflict,
            commit: first.commit,
            rollup: commit
                .get("statusCheckRollup")
                .map(|r| (r.is_null(), &r["contexts"])),
            base: first.base,
            number: result.number,
            repo,
            head,
            recorded: &result.pr_head_oid,
            protected,
            auto: args.auto_merge,
        },
        &mut outcome,
        fetch,
        |fetch, target, contexts| {
            let loaded = read_pages(contexts, |cursor| {
                verified_snapshot::read_context(
                    target,
                    &first.identity,
                    cursor,
                    |number, head, cursor| {
                        fetch(Query::Graphql(
                            QUERY,
                            vec![
                                ("number", number.to_string()),
                                ("head", head.into()),
                                ("cursor", cursor.into()),
                            ],
                        ))
                    },
                    |raw| {
                        verified_snapshot::project_context_page(
                            raw,
                            |v, k| &v[k],
                            text_at,
                            Value::as_u64,
                        )
                    },
                    |a, b| a == b,
                    |raw, t| verified_snapshot::context_eligibility(raw, t, result, pull_request),
                    |mut raw, path| raw.pointer_mut(path).map(Value::take),
                    Value::Null,
                )
            });
            (fetch, loaded)
        },
    );
    result.outcome = outcome;
    verified_snapshot::deliver_rollup(
        opened,
        &mut result.run_pin,
        |fetch, target, nodes, prior| {
            let origin = RunSource {
                number: result.number,
                head: &result.head,
                branch: &result.branch,
                head_repository: &result.head_repository,
                merged: result.merge_commit.is_some(),
            };
            let association = |connection: &'b Value| {
                let row = &connection["nodes"][0];
                verified_snapshot::Association {
                    count: connection["totalCount"].as_u64(),
                    more: connection["pageInfo"]["hasNextPage"].as_bool(),
                    rows: connection["nodes"].as_array().map(Vec::len),
                    number: row["number"].as_u64(),
                    repo: text_at(row, "/repository/nameWithOwner"),
                    head: text_at(row, "/headRefOid"),
                    base: text_at(row, "/baseRefName"),
                }
            };
            let shared = verified_snapshot::shared_head(
                &target,
                &result.head_repository,
                association(first.identity.branch_prs),
                association(first.identity.commit_prs),
            );
            let contexts = verified_snapshot::collect_contexts(
                &nodes,
                target.head,
                target.protected,
                state,
                required,
                apps,
                shared,
                verified_snapshot::start_contexts(&mut *fetch),
                |node| {
                    verified_snapshot::project_context(
                        node,
                        |value, key| &value[key],
                        text_at,
                        |value, key| value[key].as_u64(),
                        Value::is_null,
                        |value, key| value.get(key).map(Value::is_null),
                        member_page,
                    )
                },
                |fetch, suite_id, key, origin, latest| {
                    let loaded = read_pages(latest, |cursor| {
                        verified_snapshot::read_suite(
                            &target,
                            suite_id,
                            key,
                            cursor,
                            origin,
                            |key, cursor| {
                                fetch(Query::Graphql(
                                    SUITE_QUERY,
                                    vec![("suite", key.into()), ("cursor", cursor.into())],
                                ))
                            },
                            |raw| {
                                verified_snapshot::project_suite(
                                    raw,
                                    |value, key| &value[key],
                                    text_at,
                                    Value::as_u64,
                                )
                            },
                            |a, b| a == b,
                            |mut reply, data, node, checks| reply[data][node][checks].take(),
                        )
                    });
                    (fetch, loaded)
                },
                |a, b| a == b,
                |row| row["databaseId"].as_u64(),
            );
            let revision = verified_snapshot::RunRevision {
                pr_head: &result.pr_head_oid,
                live: &result.head,
                shared,
                merge: text_at(pr, "/potentialMergeCommit/oid"),
            };
            let read = |fetch: &'a mut _| {
                let rows = action_rows("workflow_runs", Query::Runs, fetch);
                (fetch, rows)
            };
            verified_snapshot::evaluate_required(
                contexts,
                &revision,
                read,
                |keys, rows| action_events(pr, &origin, repo, shared, keys, rows),
                |fetch, run, attempt| {
                    let page = action_rows("jobs", |page| Query::Jobs(run, attempt, page), fetch);
                    (fetch, page)
                },
                |job| {
                    (
                        job["run_id"].as_u64(),
                        job["run_attempt"].as_u64(),
                        job["head_sha"] == head,
                    )
                },
                |job| {
                    (
                        job["name"].as_str(),
                        job["status"].as_str(),
                        job["conclusion"].as_str(),
                    )
                },
                |delivered, events, listing| {
                    verified_snapshot::report_pin(
                        delivered,
                        events,
                        listing,
                        required,
                        legacy_receipt,
                        state,
                        &result.mergeable,
                        &mut result.checks,
                        |name, state| json!({"name":name,"state":state}),
                        &mut result.empty_latest,
                        &mut result.outcome,
                        &mut result.defer_queue,
                        args.values.contains_key("--run"),
                        prior,
                        || args.run_id(),
                        &revision,
                        read,
                        |row| row["workflow_id"].as_u64(),
                        |workflows, rows| action_events(pr, &origin, repo, shared, workflows, rows),
                    )
                },
            )
        },
    )
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary 26d576d7b2e9686a14b9d9ee4bdf41a04d5fa3ffbe9f61003418bf0283fdb642 Bind suite, typed JSON fields and borrowed member rows to project_members.
fn member_page(suite: &Value) -> verified_snapshot::MemberPage<'_, Value> {
    verified_snapshot::project_members(
        suite,
        |v, k| &v[k],
        text_at,
        |v, k| v[k].as_array().map(Vec::as_slice),
        Value::pointer,
        Value::as_u64,
        Value::as_bool,
        Value::is_null,
    )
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
