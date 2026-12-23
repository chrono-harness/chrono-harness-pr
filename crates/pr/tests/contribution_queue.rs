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
    Policy,
    Checks,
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
    paths.extend([pr.as_str(), &protect, &rules]);
    if !matches!(through, Through::Policy) {
        paths.extend([checks.as_str(), &status, &checks]);
    }
    if !focused {
        paths.push(&issues);
    }
    if matches!(through, Through::Refresh) {
        paths.extend([protect.as_str(), &rules, &checks, &status, &checks, &pr]);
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
