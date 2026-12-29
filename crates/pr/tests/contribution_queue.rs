#![allow(unexpected_cfgs)]
#[cfg(not(verus_keep_ghost))]
use verus_builtin_macros::verus;
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

#[cfg(verus_keep_ghost)]
use super::policy;
#[cfg(not(verus_keep_ghost))]
use chrono_pr::verified_snapshot as policy;

verus! {
#[cfg_attr(not(verus_keep_ghost), test)]
fn contribution_queue_requires_refreshed_identity_and_bound_evidence() {
    let value = policy::queue_checks_supported(true, true, true, true);
    assert(value);
    let value = policy::queue_checks_supported(true, false, true, true);
    assert(!value);
    let value = policy::queue_rule_supported(true, false, true, true);
    assert(!value);
    let value = policy::queue_check_passed(true, false);
    assert(!value);
    let (policy_changed, checks_changed, identity_changed, ready) =
        policy::queue_refresh(false, false, true);
    assert(policy_changed && !checks_changed && !identity_changed && !ready);
    let (_, _, changed, eligible) = policy::queue_refresh(true, true, false);
    assert(changed && !eligible);
    let (_, _, _, passed) = policy::queue_refresh(true, true, true);
    assert(passed);
    let (grew, incomplete, complete) = policy::queue_page_state(99, Some(100), true);
    assert(!grew && incomplete && !complete);
    let (_, _, exact) = policy::queue_page_state(100, Some(100), false);
    assert(exact);
}

/// The same non-short page cannot erase an earlier count, and a present
/// ID takes priority over the other available identities.
#[cfg(verus_keep_ghost)]
fn page_totals_and_identity_priority() {
    let first = policy::page_total(true, None, Some(0));
    assert(first == Ok::<Option<u64>, ()>(Some(0)));
    let same = policy::page_total(true, Some(201), Some(201));
    assert(same == Ok::<Option<u64>, ()>(Some(201)));
    let changed = policy::page_total(true, Some(202), Some(201));
    assert(changed.is_err());
    let absent = policy::page_total(true, Some(201), None);
    assert(absent.is_err());
    let plain = policy::page_total(false, None, None);
    assert(plain == Ok::<Option<u64>, ()>(None));
    let id = policy::page_identity(Some(1u64), Some(2), Some(3));
    assert(id == Some(1));
    let login = policy::page_identity(None, Some(2u64), Some(3));
    assert(login == Some(2));
    let number = policy::page_identity(None, None, Some(3u64));
    assert(number == Some(3));
    let fallback = policy::page_identity::<u64>(None, None, None);
    assert(fallback.is_none());
}

#[cfg(verus_keep_ghost)]
fn only_the_latest_orderable_status_can_block_a_verified_check() {
    use policy::client::contribution_queue::evidence::status_conflict;
    let empty = status_conflict(&[]);
    assert(empty == Ok::<Option<usize>, ()>(None));
    let older = status_conflict(&[(2, true), (1, false)]);
    assert(older == Ok::<Option<usize>, ()>(None));
    let later = status_conflict(&[(2, true), (3, false), (1, true)]);
    assert(later == Ok::<Option<usize>, ()>(Some(1)));
    let tie = status_conflict(&[(3, true), (3, false)]);
    assert(tie == Ok::<Option<usize>, ()>(Some(1)));
    let unknown = status_conflict(&[(2, true), (0, false)]);
    assert(unknown.is_err());
}

#[cfg(verus_keep_ghost)]
fn changed_reread_preserves_earlier_reasons() {
    use policy::client::contribution_queue::evidence::finish_ci;
    let mut reasons = Vec::new();
    reasons.push(1u8);
    finish_ci(true, &mut reasons, || -> (r: u8) ensures r == 2, { 2 });
    assert(reasons@ == seq![1u8]);
    finish_ci(false, &mut reasons, || -> (r: u8) ensures r == 3, { 3 });
    assert(reasons@ == seq![1u8, 3u8]);
}

#[cfg(verus_keep_ghost)]
fn every_rule_and_source_must_match_the_protected_set() {
    use policy::client::contribution_queue::evidence::{
        all_rows, from_actions, policy_failures, protected_set, required_run,
    };
    let first_only = |i: usize| -> (ok: bool)
        ensures ok == (i == 0),
    { i == 0 };
    let later_bad = all_rows(2, first_only);
    assert(later_bad ==> first_only.ensures((1usize,), true));
    assert(!later_bad);
    let ok = all_rows(2, |i: usize| -> (ok: bool)
        ensures ok == (i < 2),
    { i < 2 });
    assert(ok);
    let unbound = from_actions(None);
    assert(!unbound);
    let wrong = required_run(true, Some(9), Some(15368));
    let other = required_run(false, Some(15368), Some(15368));
    let matched = required_run(true, Some(15368), Some(15368));
    assert(!wrong && !other && matched);
    let duplicate = protected_set(2, Some(1), true, true, true);
    let good = protected_set(2, Some(2), true, true, true);
    assert(!duplicate && good);
    let all = policy_failures(2, duplicate, ok, None);
    assert(all == (true, true, true));
    let rules = policy_failures(2, good, later_bad, Some(false));
    assert(rules == (true, false, false));
}

#[cfg(verus_keep_ghost)]
fn addressed_owners_and_unaddressed_list_entries_differ() {
    use policy::client::contribution_queue::{pull_target, pull_detail, issue_route, IssueRoute};
    let list = pull_target(true, None, None);
    assert(list == Ok::<Option<(u64, bool)>, ()>(None));
    let missing = pull_target(true, None, Some(7));
    let wrong = pull_target(true, Some(8), Some(7));
    assert(missing.is_err() && wrong.is_err());
    let focus = pull_target(false, Some(7), Some(7));
    let stub = pull_target(false, Some(7), None);
    assert(focus == Ok::<_, ()>(Some((7u64, false))));
    assert(stub == Ok::<_, ()>(Some((7u64, true))));
    let other = pull_detail(true, Some(8), 7, false);
    let owner = pull_detail(true, Some(7), 7, false);
    assert(other == policy::Contribution::RejectChanged && owner == policy::Contribution::ExcludeOwner);
    let pull = issue_route::<u8,u8>(true, Err(3), None, true);
    assert(pull == Ok::<_,u8>(IssueRoute::<u8>::Skip));
    let issue = issue_route(false, Ok::<_,u8>((4u8,false)), Some(11), true);
    assert(issue == Ok::<_,u8>(IssueRoute::Triage(11,4u8)));
}

#[cfg(verus_keep_ghost)]
fn blocked_review_preserves_reasons_and_never_becomes_a_candidate() {
    use policy::client::contribution_queue::{review_stage, retain_candidate, recheck_ci};
    let mut reasons = Vec::new();
    reasons.push(3u8);
    let stage = review_stage(reasons, || -> (r: Result<Vec<u8>,u8>) ensures r == Err(8u8), { Err(8u8) });
    assert(stage.is_ok());
    let mut candidates = Vec::new();
    let blocked = retain_candidate(7u64, 5u8, stage.unwrap(), &mut candidates);
    assert(candidates.len() == 0 && blocked.is_some() && blocked.unwrap().1@ == seq![3u8]);
    let clear = retain_candidate(8u64, 6u8, Vec::<u8>::new(), &mut candidates);
    assert(clear.is_none() && candidates@ == seq![(8u64, 6u8)]);
    let skip = recheck_ci(false, || -> (r: Result<(usize,bool),u8>) ensures r == Err(1u8), { Err(1) });
    let failed = recheck_ci(true, || -> (r: Result<(usize,bool),u8>) ensures r == Ok((1usize,true)), { Ok((1,true)) });
    assert(skip == Ok::<bool,u8>(false) && failed == Ok::<bool,u8>(false));
}

#[cfg(verus_keep_ghost)]
fn refresh_distinguishes_the_two_repositories_on_the_same_pull<'a>(author:String) {
    use policy::client::contribution_queue::pr_identity;
    proof { reveal_strlit("/head/repo/id"); reveal_strlit("/base/repo/id"); reveal_strlit("/number"); }
    let field = |pr:&'a u64, k:&'static str| -> (r:&'a u64)
        ensures *r == if *pr != 7 { 0u64 } else if k@ == "/head/repo/id"@ { 2u64 }
            else if k@ == "/base/repo/id"@ { 1u64 } else if k@ == "/number"@ { 7u64 } else { 0u64 },
    {
        if *pr != 7 { &0u64 } else if policy::same_text(k,"/head/repo/id") { &2u64 }
        else if policy::same_text(k,"/base/repo/id") { &1u64 }
        else if policy::same_text(k,"/number") { pr } else { &0u64 }
    };
    let number = |v:&'a u64| -> (r:Option<u64>) ensures r == Some(*v), { Some(*v) };
    let (fork,row) = pr_identity(&7u64,author,field,number);
    assert(fork == Some(2u64) && *row.base_repo == 1 && *row.number == 7 && row.author == author);
}

#[cfg(verus_keep_ghost)]
fn fresh_buckets_keep_the_prior_rows_and_explain_only_the_rejected_one() {
    use policy::client::contribution_queue::{QueueRow, place_refreshed};
    let mut ready = Vec::new();
    let mut waiting = Vec::new();
    let explain = |v:u64,p:bool,c:bool,s:bool| -> (code:u64)
        ensures code == if v == 7 && !p && !c && s { 17u64 }
            else if v == 8 && p && !c && s { 28u64 }
            else if v == 9 && !p && c && !s { 39u64 } else { 0u64 },
    {
        if v == 7 && !p && !c && s { 17 } else if v == 8 && p && !c && s { 28 }
        else if v == 9 && !p && c && !s { 39 } else { 0 }
    };
    place_refreshed(true, true, Some(2), Some(2), true, 0,
        QueueRow {number:5, fields:6u64}, &mut ready, &mut waiting, explain);
    place_refreshed(true, true, Some(2), Some(3), true, 0,
        QueueRow {number:7, fields:7u64}, &mut ready, &mut waiting, explain);
    place_refreshed(false, false, Some(2), Some(2), true, 1,
        QueueRow {number:19, fields:8u64}, &mut ready, &mut waiting, explain);
    place_refreshed(true, false, Some(2), Some(2), true, 0,
        QueueRow {number:20, fields:9u64}, &mut ready, &mut waiting, explain);
    assert(ready.len() == 1 && ready@[0].number == 5 && ready@[0].fields == 6);
    assert(waiting.len() == 3 && waiting@[0].number == 7 && waiting@[0].fields == 17);
    assert(waiting@[1].number == 19 && waiting@[1].fields == 28);
    assert(waiting@[2].number == 20 && waiting@[2].fields == 39);
}

#[cfg(verus_keep_ghost)]
fn queue_receipts_keep_the_number_with_its_payload() {
    use policy::client::contribution_queue::{QueueRow, ordered_rows};
    let mut rows = Vec::new();
    rows.push(QueueRow {number:20, fields:4u64});
    rows.push(QueueRow {number:7, fields:9u64});
    let sorted = ordered_rows(rows);
    assert(sorted.len() == 2 && sorted@[0].number <= sorted@[1].number);
    proof {
        let x = QueueRow {number:20u64, fields:4u64};
        let y = QueueRow {number:7u64, fields:9u64};
        rows@.to_multiset_ensures(); sorted@.to_multiset_ensures();
        assert(rows@[0] == x && rows@[1] == y);
        assert(rows@.contains(x) && rows@.contains(y));
        assert(sorted@.to_multiset().count(x)>0 && sorted@.to_multiset().count(y)>0);
        assert(sorted@.contains(x) && sorted@.contains(y));
        assert(sorted@[0] == y && sorted@[1] == x);
    }
}

#[cfg(verus_keep_ghost)]
fn inline_values_and_failed_receipts_are_bound_to_the_current_request() {
    use policy::client::contribution_queue::{queue_argument, queue_option, queue_receipt, scan_target};
    let inline = queue_argument(Some("--repo"), Some(""), || -> Option<&str> { Some("--pr") });
    assert(inline == Ok::<_,&str>(("--repo", "")));
    let value = queue_option("a/b", Some(3), "--pr", "0", Some(0));
    assert(value == Ok::<_,&str>(("a/b", Some(0i64))));
    let invalid = scan_target(false, true, Some(0));
    assert(invalid == Err::<Option<u64>,_>(("invalid_repository", "Use an organization/repository name on github.com")));
    let failed = queue_receipt(Err::<u8,u8>(5), |e: u8| -> (r: u8) ensures r == e, { e });
    assert(failed == (2u8, 5u8));
}

}

#[cfg(all(feature = "test-gh", not(verus_keep_ghost)))]
use serde_json::{Value, json};
#[cfg(all(feature = "test-gh", not(verus_keep_ghost)))]
use std::{collections::BTreeSet, fs, os::unix::fs::symlink, path::Path, process::Command};
#[cfg(all(feature = "test-gh", not(verus_keep_ghost)))]
use tempfile::tempdir;

#[cfg(all(feature = "test-gh", not(verus_keep_ghost)))]
const REPO: &str = "the-omega-institute/trureturing";
#[cfg(all(feature = "test-gh", not(verus_keep_ghost)))]
const ROOT: &str = "/repos/the-omega-institute/trureturing";
#[cfg(all(feature = "test-gh", not(verus_keep_ghost)))]
fn fixture() -> Value {
    serde_json::from_str(include_str!("fixtures/contribution-queue.json")).unwrap()
}
#[cfg(all(feature = "test-gh", not(verus_keep_ghost)))]
fn run(changes: impl Fn(&str, usize, &mut Value), focused: bool) -> (i32, Value, Vec<String>) {
    run_responses(changes, focused, Through::Refresh, |_| None)
}

#[cfg(all(feature = "test-gh", not(verus_keep_ghost)))]
enum Through {
    Pull,
    Policy,
    Checks,
    ChangedPolicy,
    Refresh,
}

#[cfg(all(feature = "test-gh", not(verus_keep_ghost)))]
fn run_responses(
    changes: impl Fn(&str, usize, &mut Value),
    focused: bool,
    through: Through,
    edit: impl FnOnce(&mut [Value]) -> Option<usize>,
) -> (i32, Value, Vec<String>) {
    let data = fixture();
    let pulls = format!("{ROOT}/pulls");
    let pr = format!("{pulls}/7");
    let issues = format!("{ROOT}/issues");
    let protect = format!("{ROOT}/branches/dev/protection");
    let rules = format!("{ROOT}/rules/branches/dev");
    let checks = format!("{ROOT}/commits/{}/check-runs", "a".repeat(40));
    let status = format!("{ROOT}/commits/{}/status", "a".repeat(40));
    let owner = [
        "/user",
        "/user/memberships/orgs/the-omega-institute",
        "/orgs/the-omega-institute/members",
    ];
    let mut paths = owner.to_vec();
    paths.push(ROOT);
    if !focused {
        paths.push(&pulls);
    }
    paths.push(&pr);
    if !matches!(through, Through::Pull) {
        paths.extend([protect.as_str(), &rules]);
        if !matches!(through, Through::Policy) {
            paths.extend([checks.as_str(), &status, &checks]);
        }
    }
    if !focused {
        paths.push(&issues);
    }
    if matches!(through, Through::Refresh) {
        paths.extend([protect.as_str(), &rules, &checks, &status, &checks, &pr]);
    } else if matches!(through, Through::ChangedPolicy) {
        paths.extend([protect.as_str(), &rules, &pr]);
    }
    paths.extend(owner);
    let mut steps = vec![];
    for (i, path) in paths.iter().enumerate() {
        let mut value = data[path].clone();
        let count = paths[..i]
            .iter()
            .filter(|previous| *previous == path)
            .count();
        changes(path, count, &mut value);
        steps.push(json!({"prefix":["api","--hostname"],"stdout":value.to_string()}));
    }
    let expected = edit(&mut steps).unwrap_or(paths.len());
    replay_prefix(&paths, steps, focused, expected)
}

#[cfg(all(feature = "test-gh", not(verus_keep_ghost)))]
fn replay(paths: &[&str], steps: Vec<Value>, focused: bool) -> (i32, Value, Vec<String>) {
    replay_prefix(paths, steps, focused, paths.len())
}

#[cfg(all(feature = "test-gh", not(verus_keep_ghost)))]
fn replay_prefix(
    paths: &[&str],
    steps: Vec<Value>,
    focused: bool,
    expected: usize,
) -> (i32, Value, Vec<String>) {
    let tmp = tempdir().unwrap();
    let source = Path::new(env!("CARGO_BIN_EXE_chrono-pr-test-gh"));
    symlink(source, tmp.path().join("gh")).unwrap();
    fs::write(
        tmp.path().join("steps.json"),
        serde_json::to_vec(&steps).unwrap(),
    )
    .unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_chrono-pr"));
    command
        .current_dir(tmp.path())
        .env("PATH", tmp.path())
        .args(["contribution-queue", "--repo", REPO]);
    if focused {
        command.args(["--pr", "7"]);
    }
    let result = command.output().unwrap();
    assert!(result.stderr.is_empty(), "{result:?}");
    let report: Value = serde_json::from_slice(&result.stdout).unwrap();
    let mut nonces = BTreeSet::new();
    let calls = fs::read_to_string(tmp.path().join("calls.jsonl"))
        .unwrap()
        .lines()
        .enumerate()
        .map(|(i, line)| {
            let call: Value = serde_json::from_str(line).unwrap();
            assert_eq!(call["stdin"], "");
            let argv = call["args"].as_array().unwrap();
            assert_eq!(
                &argv[..argv.len() - 1],
                &json!([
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
                    "Cache-Control: no-cache"
                ])
                .as_array()
                .unwrap()[..]
            );
            let (path, query) = argv
                .last()
                .unwrap()
                .as_str()
                .unwrap()
                .split_once('?')
                .unwrap();
            let nonce = query
                .split('&')
                .find_map(|p| p.strip_prefix("_cq_observation="))
                .unwrap();
            assert!(nonce.len() == 32 && nonces.insert(nonce.to_owned()));
            if path.ends_with("/check-runs") {
                let page = 1 + paths[..i].iter().rev().take_while(|p| **p == path).count();
                assert_eq!(
                    query,
                    format!("filter=all&per_page=100&page={page}&_cq_observation={nonce}")
                );
            }
            path.to_string()
        })
        .collect::<Vec<_>>();
    assert_eq!(calls.as_slice(), &paths[..expected], "{report}");
    (result.status.code().unwrap(), report, calls)
}
#[cfg(all(feature = "test-gh", not(verus_keep_ghost)))]
#[test]
fn incomplete_and_ambiguous_pr_responses_stop_before_policy_reads() {
    let path = format!("{ROOT}/pulls/7");
    let mut missing = fixture()[&path].clone();
    missing["head"].as_object_mut().unwrap().remove("sha");
    let raw = fixture()[&path].to_string();
    let ambiguous = raw.replace(
        r#""login":"contributor""#,
        r#""login":"owner","lo\u0067in":"contributor""#,
    );
    assert_ne!(raw, ambiguous);
    let invalid = format!("GitHub GET returned invalid JSON: {path}");
    for (response, message) in [
        (
            missing.to_string(),
            "GitHub evidence shape was incomplete; retry or inspect API permissions",
        ),
        ("{".to_string(), invalid.as_str()),
        (ambiguous, invalid.as_str()),
    ] {
        let (code, result, _) = run_responses(
            |_, _, _| {},
            true,
            Through::Refresh,
            |steps| {
                assert_eq!(steps[4]["stdout"], raw);
                steps[4]["stdout"] = json!(response);
                Some(5)
            },
        );
        assert_eq!(code, 2);
        assert_eq!(result["schema_version"], "contribution-queue.v1");
        assert_eq!(result["status"], "error");
        assert_eq!(
            result["error"],
            json!({"code":"invalid_api_response","message":message})
        );
        assert_eq!(result["prs"], json!({"ready":[],"waiting":[]}));
        assert_eq!(result["issues"]["triage"], json!([]));
    }
}

#[cfg(all(feature = "test-gh", not(verus_keep_ghost)))]
#[test]
fn unavailable_gh_discards_queue_classifications() {
    let tmp = tempdir().unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_chrono-pr"))
        .current_dir(tmp.path())
        .env("PATH", tmp.path())
        .args(["contribution-queue", "--repo", REPO, "--pr", "7"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stderr.is_empty());
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["error"]["code"], "api_unavailable");
    assert_eq!(report["prs"], json!({"ready":[],"waiting":[]}));
    assert_eq!(report["issues"]["triage"], json!([]));
}

#[cfg(all(feature = "test-gh", not(verus_keep_ghost)))]
#[test]
fn queue_never_consumes_valid_json_from_a_failed_command() {
    for (failure, message) in [
        (
            json!({"signal":"TERM"}),
            "GitHub GET failed: /user. gh terminated by signal 15.",
        ),
        (
            json!({"exit":9}),
            "GitHub GET failed: /user; check repository, Members/read:org, Actions, Checks and Administration read rights",
        ),
    ] {
        let mut step = failure;
        step["prefix"] = json!(["api", "--hostname"]);
        step["stdout"] = json!(fixture()["/user"].to_string());
        let (code, result, _) = replay(&["/user"], vec![step], true);
        assert_eq!(code, 2);
        assert_eq!(
            result["error"],
            json!({"code":"api_error","message":message})
        );
        assert_eq!(result["prs"], json!({"ready":[],"waiting":[]}));
        assert_eq!(result["issues"]["triage"], json!([]));
    }
}

#[cfg(all(feature = "test-gh", not(verus_keep_ghost)))]
#[test]
fn invalid_commit_fields_stop_before_policy_and_keep_distinct_reasons() {
    for (pointer, reason) in [
        ("/merge_commit_sha", "merge_candidate_unknown"),
        ("/head/sha", "pr_identity_unknown"),
    ] {
        let (exit, report, _) = run_responses(
            |path, _, pr| {
                if path.ends_with("/pulls/7") {
                    *pr.pointer_mut(pointer).unwrap() = json!("A".repeat(40));
                }
            },
            true,
            Through::Pull,
            |_| None,
        );
        assert_eq!(exit, 0, "{report}");
        assert_eq!(report["prs"]["ready"], json!([]));
        let waiting = report["prs"]["waiting"].as_array().unwrap();
        assert_eq!(waiting.len(), 1);
        assert_eq!(waiting[0]["reasons"], json!([{"code":reason}]));
    }
}

#[cfg(all(feature = "test-gh", not(verus_keep_ghost)))]
#[test]
fn all_initial_reasons_keep_their_order_and_stop_before_policy_reads() {
    for (state, reason) in [("dirty", "conflict"), ("unknown", "mergeability_unknown")] {
        let (exit, report, _) = run_responses(
            |path, _, pr| {
                if path.ends_with("/pulls/7") {
                    pr["state"] = json!("closed");
                    pr["draft"] = Value::Null;
                    pr["mergeable"] = Value::Null;
                    pr["mergeable_state"] = json!(state);
                    pr["merge_commit_sha"] = Value::Null;
                    pr["head"]["sha"] = Value::Null;
                }
            },
            true,
            Through::Pull,
            |_| None,
        );
        assert_eq!(exit, 0, "{report}");
        assert_eq!(report["prs"]["ready"], json!([]));
        let waiting = report["prs"]["waiting"].as_array().unwrap();
        assert_eq!(waiting.len(), 1);
        assert_eq!(
            waiting[0]["reasons"],
            json!([
                {"code":"not_open"}, {"code":"draft"}, {"code":reason},
                {"code":"merge_candidate_unknown"}, {"code":"pr_identity_unknown"}
            ])
        );
    }
}

#[cfg(all(feature = "test-gh", not(verus_keep_ghost)))]
#[test]
fn a_different_positive_fork_id_alone_revokes_readiness() {
    let (exit, report, calls) = run(
        |path, seen, pr| {
            if path.ends_with("/pulls/7") && seen == 1 {
                assert_eq!(pr["head"]["repo"]["id"], 2);
                pr["head"]["repo"]["id"] = json!(3);
            }
        },
        true,
    );
    assert_eq!(exit, 0, "{report}");
    assert_eq!(report["snapshot"]["focused_pr"], 7);
    assert_eq!(report["snapshot"]["issues_scanned"], false);
    assert!(!calls.iter().any(|path| path.ends_with("/issues")));
    assert_eq!(report["prs"]["ready"], json!([]));
    let waiting = report["prs"]["waiting"].as_array().unwrap();
    assert_eq!(waiting.len(), 1);
    assert_eq!(waiting[0]["number"], 7);
    assert_eq!(waiting[0]["reasons"], json!([{"code":"snapshot_changed"}]));
    assert!(waiting[0]["validated_at"].is_string());
}

#[cfg(all(feature = "test-gh", not(verus_keep_ghost)))]
#[test]
fn queue_sorts_whole_rows_in_each_bucket_and_reuses_branch_policy() {
    let mut data = fixture();
    let list = format!("{ROOT}/pulls");
    let detail = format!("{list}/7");
    let mut pulls = vec![];
    for (id, title) in [(20, "x"), (17, "y"), (7, "seven"), (12, "twelve")] {
        let mut pr = data[&detail].clone();
        pr["number"] = json!(id);
        pr["title"] = json!(title);
        pr["draft"] = json!(id == 17);
        pr["mergeable"] = json!(id != 12);
        data[format!("{list}/{id}")] = pr.clone();
        pulls.push(pr);
    }
    data[&list] = json!(pulls);
    let issues = format!("{ROOT}/issues");
    data[&issues].as_array_mut().unwrap().insert(
        0,
        json!({"number":19,"title":"z","state":"open","user":{"login":"other"}}),
    );
    let owner = [
        "/user",
        "/user/memberships/orgs/the-omega-institute",
        "/orgs/the-omega-institute/members",
    ];
    let policy = format!("{ROOT}/branches/dev/protection");
    let rules = format!("{ROOT}/rules/branches/dev");
    let runs = format!("{ROOT}/commits/{}/check-runs", "a".repeat(40));
    let status = format!("{ROOT}/commits/{}/status", "a".repeat(40));
    let twenty = format!("{list}/20");
    let seventeen = format!("{list}/17");
    let twelve = format!("{list}/12");
    let mut paths = owner.to_vec();
    paths.extend([
        ROOT, &list, &twenty, &policy, &rules, &runs, &status, &runs, &seventeen, &detail, &runs,
        &status, &runs, &twelve, &issues, &policy, &rules, &runs, &status, &runs, &twenty, &runs,
        &status, &runs, &detail,
    ]);
    paths.extend(owner);
    let steps = paths
        .iter()
        .map(|path| json!({"prefix":["api","--hostname"],"stdout":data[*path].to_string()}))
        .collect();
    let (exit, report, _) = replay(&paths, steps, false);
    assert_eq!(exit, 0, "{report}");
    let rows = |bucket: &Value| {
        bucket
            .as_array()
            .unwrap()
            .iter()
            .map(|row| json!([row["number"], row["title"], row["reasons"]]))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        json!(rows(&report["prs"]["ready"])),
        json!([[7, "seven", []], [20, "x", []]])
    );
    assert_eq!(
        json!(rows(&report["prs"]["waiting"])),
        json!([
            [12,"twelve",[{"code":"conflict"}]],[17,"y",[{"code":"draft"}]]
        ])
    );
    assert_eq!(
        json!(rows(&report["issues"]["triage"])),
        json!([
            [11,"A question",[{"code":"needs_triage"}]],[19,"z",[{"code":"needs_triage"}]]
        ])
    );
    assert_eq!(report["excluded_owners"], json!({"prs":0,"issues":1}));
}

#[cfg(all(feature = "test-gh", not(verus_keep_ghost)))]
#[test]
fn full_snapshot_separates_external_issues_and_ready_prs() {
    let (code, v, _) = run(|_, _, _| {}, false);
    assert_eq!(code, 0);
    assert_eq!(v["schema_version"], "contribution-queue.v1");
    assert_eq!(v["excluded_owners"], json!({"prs":1,"issues":1}));
    assert_eq!(v["prs"]["ready"][0]["number"], 7);
    assert_eq!(v["prs"]["waiting"], json!([]));
    assert_eq!(v["issues"]["triage"][0]["number"], 11);
}
#[cfg(all(feature = "test-gh", not(verus_keep_ghost)))]
#[test]
fn focused_snapshot_invalidates_an_identity_change() {
    let (code, v, calls) = run(
        |path, ordinal, val| {
            if path.ends_with("/pulls/7") && ordinal == 1 {
                val["draft"] = json!(true);
            }
        },
        true,
    );
    assert_eq!(code, 0);
    assert_eq!(v["prs"]["ready"], json!([]));
    assert_eq!(
        v["prs"]["waiting"][0]["reasons"],
        json!([{"code":"snapshot_changed"}])
    );
    assert_eq!(v["snapshot"]["issues_scanned"], false);
    assert!(!calls.iter().any(|p| p.ends_with("/issues")));
}
#[cfg(all(feature = "test-gh", not(verus_keep_ghost)))]
#[test]
fn changed_owner_roster_discards_completed_classifications() {
    let (code, v, _) = run(
        |path, ordinal, val| {
            if path.ends_with("/members") && ordinal == 1 {
                val.as_array_mut()
                    .unwrap()
                    .push(json!({"login":"second-owner"}));
            }
        },
        true,
    );
    assert_eq!(code, 2);
    assert_eq!(v["error"]["code"], "owner_snapshot_changed");
    assert_eq!(v["prs"], json!({"ready":[],"waiting":[]}));
    assert_eq!(v["issues"]["triage"], json!([]));
}

#[cfg(all(feature = "test-gh", not(verus_keep_ghost)))]
#[test]
fn changed_policy_skips_ci_but_still_checks_current_rejections() {
    let (code, report, _) = run_responses(
        |path, ordinal, value| {
            if path.ends_with("/protection") && ordinal == 1 {
                value["required_status_checks"]["strict"] = json!(true);
            }
            if path.ends_with("/pulls/7") && ordinal == 1 {
                // This changes the rejection set without changing pr_identity.
                value["mergeable_state"] = json!("dirty");
            }
        },
        true,
        Through::ChangedPolicy,
        |_| None,
    );
    assert_eq!(code, 0);
    assert_eq!(report["prs"]["ready"], json!([]));
    assert_eq!(
        report["prs"]["waiting"][0]["reasons"],
        json!([{"code":"policy_changed"},{"code":"snapshot_changed"}])
    );
}

#[cfg(all(feature = "test-gh", not(verus_keep_ghost)))]
#[test]
fn repository_and_issue_faults_stop_at_the_first_unusable_response() {
    for (kind, id, expected) in [
        ("User", 1, "owner_visibility_unknown"),
        ("Organization", 0, "owner_visibility_unknown"),
        ("Organization", 1, "repository_changed"),
    ] {
        let (code, report, _) = run_responses(
            |path, _, value| {
                if path == ROOT {
                    *value = json!({"id":id,"owner":{"type":kind},"full_name":"other/repo"});
                }
            },
            false,
            Through::Policy,
            |_| Some(4),
        );
        assert_eq!(code, 2);
        assert_eq!(report["error"]["code"], expected);
    }
    let (code, report, _) = run_responses(
        |path, _, value| {
            if path.ends_with("/issues") {
                *value = json!([
                    {"pull_request":{}},
                    {"user":{"login":"Owner"},"number":9},
                    {"user":{"login":"alice"},"number":11,"state":"open"},
                    {"user":{"login":"bob"},"number":0,"state":"closed"}
                ]);
            }
        },
        false,
        Through::Refresh,
        |_| Some(12),
    );
    assert_eq!(code, 2);
    assert_eq!(
        report["error"],
        json!({"code":"invalid_api_response","message":"Invalid Issue number"})
    );
    assert_eq!(report["prs"], json!({"ready":[],"waiting":[]}));
    assert_eq!(report["issues"]["triage"], json!([]));
    assert_eq!(report["excluded_owners"], json!({"prs":0,"issues":0}));
}

#[cfg(all(feature = "test-gh", not(verus_keep_ghost)))]
#[test]
fn counted_pages_stop_at_the_first_invalid_observation() {
    let data = fixture();
    let checks = format!("{ROOT}/commits/{}/check-runs", "a".repeat(40));
    let pulls = format!("{ROOT}/pulls/7");
    let protection = format!("{ROOT}/branches/dev/protection");
    let rules = format!("{ROOT}/rules/branches/dev");
    let paths = [
        "/user",
        "/user/memberships/orgs/the-omega-institute",
        "/orgs/the-omega-institute/members",
        ROOT,
        &pulls,
        &protection,
        &rules,
        &checks,
        &checks,
    ];
    let first: Vec<_> = (0..100)
        .map(|id| json!({"id":id, "login":"same"}))
        .collect();
    // Page two repeats ID 0 under another login and also overruns the first count.
    let repeated = json!([{"id":0,"login":"other"},{"id":100}]);
    for (last, reason) in [
        (
            json!({"check_runs":repeated}),
            "List count missing or changed: ",
        ),
        (
            json!({"check_runs":repeated,"total_count":102}),
            "List count missing or changed: ",
        ),
        (
            json!({"check_runs":repeated,"total_count":101}),
            "Duplicate item while paginating ",
        ),
        (
            json!({"total_count":101,"check_runs":[{"id":null,"login":"x"},{"id":null,"login":"y"}]}),
            "Duplicate item while paginating ",
        ),
    ] {
        let mut steps: Vec<_> = paths[..7]
            .iter()
            .map(|path| json!({"prefix":["api","--hostname"],"stdout":data[*path].to_string()}))
            .collect();
        for response in [json!({"total_count":101,"check_runs":first}), last] {
            steps.push(json!({"prefix":["api","--hostname"],"stdout":response.to_string()}));
        }
        let (code, report, _) = replay(&paths, steps, true);
        assert_eq!(code, 2, "{report}");
        assert_eq!(report["status"], "error");
        assert_eq!(report["schema_version"], "contribution-queue.v1");
        assert_eq!(
            report["error"],
            json!({"code":"pagination_changed",
            "message":format!("{reason}{checks}; retry scan")})
        );
        assert_eq!(report["prs"], json!({"ready":[],"waiting":[]}));
        assert_eq!(report["issues"]["triage"], json!([]));
    }
}

#[cfg(all(feature = "test-gh", not(verus_keep_ghost)))]
#[test]
fn an_unordered_required_status_cannot_be_hidden_by_a_green_one() {
    for bad in [Value::Null, json!(0), json!("702"), json!(-1)] {
        let (code, report, _) = run_responses(
            |path, _, response| {
                if path.ends_with("/status") {
                    *response = json!({"total_count":2,"statuses":[
                        {"context":"current","id":700,"state":"success"},
                        {"context":"current","id":bad,"state":"failure"}
                    ]});
                }
            },
            true,
            Through::Refresh,
            |_| Some(9),
        );
        assert_eq!(code, 2);
        assert_eq!(report["schema_version"], "contribution-queue.v1");
        assert_eq!(report["status"], "error");
        assert_eq!(report["error"]["code"], "invalid_api_response");
        assert_eq!(report["prs"], json!({"ready":[],"waiting":[]}));
        assert_eq!(report["issues"]["triage"], json!([]));
    }
}

#[cfg(all(feature = "test-gh", not(verus_keep_ghost)))]
fn mirror_rule() -> Value {
    json!({"type":"required_status_checks","parameters":{
        "strict_required_status_checks_policy":false,
        "required_status_checks":[
            {"context":"tests-fixture","integration_id":15368},
            {"context":"current","integration_id":15368}
        ]
    }})
}

#[cfg(all(feature = "test-gh", not(verus_keep_ghost)))]
#[test]
fn all_protection_entries_and_rules_participate_before_ci() {
    let mut invalid = mirror_rule();
    invalid["parameters"]["required_status_checks"][1]["integration_id"] = json!(7);
    for (context, app, strict, rules, expected) in [
        (
            json!("tests-fixture"),
            15368,
            json!(true),
            json!([]),
            json!([{"code":"unsupported_strict_policy"}]),
        ),
        (
            json!(""),
            15368,
            json!(false),
            json!([]),
            json!([{"code":"unsupported_required_checks"}]),
        ),
        (
            json!("current"),
            15368,
            json!(false),
            json!([]),
            json!([{"code":"unsupported_required_checks"}]),
        ),
        (
            json!("tests-fixture"),
            15368,
            json!(false),
            json!([mirror_rule(), invalid]),
            json!([{"code":"unsupported_rulesets"}]),
        ),
        (
            json!("tests-fixture"),
            9,
            Value::Null,
            json!([mirror_rule()]),
            json!([{"code":"unsupported_rulesets"},{"code":"unsupported_strict_policy"},
                {"code":"unsupported_required_checks"}]),
        ),
    ] {
        let (code, report, _) = run_responses(
            |path, _, body| {
                if path.ends_with("/protection") {
                    let required = &mut body["required_status_checks"];
                    required["contexts"][1] = context.clone();
                    required["checks"][1] = json!({"context":context,"app_id":app});
                    required["strict"] = strict.clone();
                } else if path.ends_with("/rules/branches/dev") {
                    *body = rules.clone();
                }
            },
            true,
            Through::Policy,
            |_| None,
        );
        assert_eq!(code, 0);
        assert_eq!(report["prs"]["ready"], json!([]));
        let row = &report["prs"]["waiting"][0];
        assert_eq!(row["number"], 7);
        assert_eq!(row["reasons"], expected);
        assert_eq!(row["policy"]["reasons"], expected);
        assert_eq!(row["ci"], Value::Null);
    }
}

#[cfg(all(feature = "test-gh", not(verus_keep_ghost)))]
#[test]
fn bound_check_ignores_other_apps_and_older_or_unrelated_statuses() {
    let (code, report, _) = run(
        |path, _, body| {
            if path.ends_with("/rules/branches/dev") {
                *body = json!([mirror_rule()]);
            } else if path.ends_with("/check-runs") {
                body["check_runs"].as_array_mut().unwrap().push(json!({
                    "name":"current","id":60,"app":{"id":9},
                    "head_sha":"another","status":"completed","conclusion":"failure"
                }));
                body["total_count"] = json!(3);
            } else if path.ends_with("/status") {
                *body = json!({"total_count":3,"statuses":[
                    {"context":"current","id":702,"state":"success"},
                    {"context":"current","id":701,"state":"failure"},
                    {"context":"optional","id":null,"state":"error"}
                ]});
            }
        },
        true,
    );
    assert_eq!(code, 0);
    assert_eq!(report["prs"]["waiting"], json!([]));
    let row = &report["prs"]["ready"][0];
    assert_eq!(row["number"], 7);
    assert_eq!(row["policy"]["active_rules_count"], 1);
    assert_eq!(row["ci"]["checks"][0]["check_run_id"], 50);
}

#[cfg(all(feature = "test-gh", not(verus_keep_ghost)))]
#[test]
fn each_required_check_needs_a_completed_success_on_the_selected_run() {
    for (status, expected, count) in [
        (None, "required_check_missing", 1),
        (Some("in_progress"), "required_check_not_successful", 2),
        (Some("completed"), "required_check_not_successful", 2),
    ] {
        let (code, report, _) = run_responses(
            |path, _, body| {
                if path.ends_with("/check-runs") {
                    let mut current = body["check_runs"][0].clone();
                    match status {
                        None => body["check_runs"][0]["name"] = json!("unrelated"),
                        Some("completed") => {
                            // The old success cannot supply the newer run's verdict.
                            current["id"] = json!(60);
                            current["conclusion"] = json!("failure");
                            body["check_runs"].as_array_mut().unwrap().push(current);
                            body["total_count"] = json!(3);
                        }
                        Some(state) => body["check_runs"][0]["status"] = json!(state),
                    }
                }
            },
            true,
            Through::Checks,
            |_| None,
        );
        assert_eq!(code, 0, "{report}");
        assert_eq!(report["prs"]["ready"], json!([]));
        let row = &report["prs"]["waiting"][0];
        assert_eq!(
            row["reasons"],
            json!([{"code":expected, "context":"current"}])
        );
        assert_eq!(row["ci"]["checks"].as_array().unwrap().len(), count);
        if status == Some("completed") {
            let selected = &row["ci"]["checks"][0];
            assert_eq!(selected["check_run_id"], 60);
            assert_eq!(selected["conclusion"], "failure");
        }
    }
}

#[cfg(all(feature = "test-gh", not(verus_keep_ghost)))]
#[test]
fn check_status_and_changed_reread_failures_keep_their_order() {
    let (code, report, _) = run_responses(
        |path, ordinal, body| {
            if path.ends_with("/check-runs") {
                body["check_runs"][0]["head_sha"] = json!("b".repeat(40));
                if ordinal == 1 {
                    body["check_runs"][1]["id"] = json!(80);
                }
            } else if path.ends_with("/status") {
                *body = json!({"total_count":2,"statuses":[
                    {"context":"current","id":704,"state":"pending"},
                    {"context":"current","id":703,"state":"success"}
                ]});
            }
        },
        true,
        Through::Checks,
        |_| None,
    );
    assert_eq!(code, 0);
    assert_eq!(report["prs"]["ready"], json!([]));
    let row = &report["prs"]["waiting"][0];
    assert_eq!(
        row["reasons"],
        json!([
            {"code":"required_check_source_mismatch","context":"current"},
            {"code":"required_status_not_successful","context":"current","status_id":704,"state":"pending"},
            {"code":"ci_changed"}
        ])
    );
    assert_eq!(row["ci"]["checks"].as_array().unwrap().len(), 1);
    assert_eq!(row["ci"]["checks"][0]["check_run_id"], 51);
}

#[cfg(all(feature = "test-gh", not(verus_keep_ghost)))]
fn owner_detail_for_seven(focused: bool, number: u64, stop: Option<usize>) -> (i32, Value) {
    let data = fixture();
    let pulls = format!("{ROOT}/pulls");
    let pr = format!("{pulls}/7");
    let issues = format!("{ROOT}/issues");
    let owner = [
        "/user",
        "/user/memberships/orgs/the-omega-institute",
        "/orgs/the-omega-institute/members",
    ];
    let mut paths = owner.to_vec();
    paths.push(ROOT);
    if !focused {
        paths.push(&pulls);
    }
    paths.push(&pr);
    if !focused {
        paths.push(&issues);
    }
    paths.extend(owner);
    let steps = paths
        .iter()
        .map(|path| {
            let mut body = data[*path].clone();
            if *path == pr {
                body["number"] = json!(number);
                body["user"]["login"] = json!("Owner");
            }
            json!({"prefix":["api","--hostname"],"stdout":body.to_string()})
        })
        .collect();
    let (code, report, _) = replay_prefix(&paths, steps, focused, stop.unwrap_or(paths.len()));
    (code, report)
}

#[cfg(all(feature = "test-gh", not(verus_keep_ghost)))]
#[test]
fn focused_owner_must_be_the_requested_pr() {
    let (code, ok) = owner_detail_for_seven(true, 7, None);
    assert_eq!(code, 0);
    assert_eq!(ok["excluded_owners"]["prs"], 1);
    assert_eq!(ok["snapshot"]["focused_pr"], 7);
    let (code, error) = owner_detail_for_seven(true, 8, Some(5));
    assert_eq!(code, 2);
    assert_eq!(error["schema_version"], "contribution-queue.v1");
    assert_eq!(error["snapshot"]["focused_pr"], 7);
    assert_eq!(error["error"]["code"], "invalid_api_response");
    assert_eq!(error["prs"], json!({"ready":[],"waiting":[]}));
    assert_eq!(error["excluded_owners"]["prs"], 0);
}

#[cfg(all(feature = "test-gh", not(verus_keep_ghost)))]
#[test]
fn full_scan_rejects_a_different_number_before_owner_exclusion() {
    let (code, ok) = owner_detail_for_seven(false, 7, None);
    assert_eq!(code, 0);
    assert_eq!(ok["excluded_owners"]["prs"], 2);
    assert_eq!(ok["issues"]["triage"][0]["number"], 11);
    let (code, error) = owner_detail_for_seven(false, 8, Some(6));
    assert_eq!(code, 2);
    assert_eq!(error["error"]["code"], "pr_identity_changed");
    assert_eq!(error["status"], "error");
    assert_eq!(error["prs"], json!({"ready":[],"waiting":[]}));
    assert_eq!(error["issues"]["triage"], json!([]));
    assert_eq!(error["excluded_owners"], json!({"prs":0,"issues":0}));
}

#[cfg(all(feature = "test-gh", not(verus_keep_ghost)))]
#[test]
fn argument_errors_keep_only_previously_accepted_fields() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let tmp = tempdir().unwrap();
    let bad = OsStr::from_bytes(&[0xff]);
    for (more, code, message) in [
        (
            vec![bad],
            "invalid_arguments",
            "Options must be valid UTF-8",
        ),
        (
            vec![OsStr::new("--pr"), bad],
            "invalid_arguments",
            "A repository or PR argument is missing",
        ),
        (
            vec![OsStr::new("--unknown")],
            "invalid_arguments",
            "A repository or PR argument is missing",
        ),
        (
            vec![OsStr::new("--unknown=v")],
            "invalid_arguments",
            "Unknown contribution queue option",
        ),
        (
            vec![OsStr::new("--pr=9223372036854775808")],
            "invalid_arguments",
            "PR number must be an integer",
        ),
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_chrono-pr"))
            .current_dir(tmp.path())
            .env("PATH", tmp.path())
            .args(["contribution-queue", "--repo=example/repo", "--pr", "7"])
            .args(more)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(2));
        assert!(output.stderr.is_empty());
        let report: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(report["repo"], "example/repo");
        assert_eq!(report["snapshot"]["focused_pr"], 7);
        assert_eq!(report["error"], json!({"code":code,"message":message}));
        assert_eq!(report["prs"], json!({"ready":[],"waiting":[]}));
    }
}
