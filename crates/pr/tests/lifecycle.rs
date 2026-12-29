#![allow(unexpected_cfgs)]

#[cfg(not(verus_keep_ghost))]
use verus_builtin_macros::verus;
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;
#[cfg(verus_keep_ghost)]
use vstd::vpanic as panic;

verus! {
#[cfg(verus_keep_ghost)]
fn error_status_and_permission_precedence(code: u32, body: &str, message: &[u8]) {
    use super::policy::{diagnose_github, client::GithubFailure};
    let (status, failure) = diagnose_github(code, body, message);
    proof {
        if body@ == "429"@ {
            assert(status == Some("429") && failure == GithubFailure::RateLimit);
        }
        if body@ == "401"@ {
            assert(failure == GithubFailure::RateLimit || failure == GithubFailure::Authentication);
        }
        if code == 4 && status.is_none() {
            assert(failure == GithubFailure::RateLimit || failure == GithubFailure::Authentication);
        }
        if body@ == "403"@ {
            assert(status.is_some() && failure != GithubFailure::Other);
        }
    }
}

#[cfg(verus_keep_ghost)]
fn request_diagnostics_separate_repository_names_and_endpoints(
    repo: &[u8], endpoint: &str, query: &str,
) {
    use super::policy::request_identity;
    use vstd::string::StringSliceAdditionalSpecFns;
    let other = Some(("contributor", "branches"));
    let rest = request_identity("api", endpoint, repo, "", false, other);
    let head = request_identity("api", "graphql", repo, query, true, other);
    let checks = request_identity("api", "graphql", repo, query, false, other);
    proof {
        let bytes = endpoint.spec_bytes();
        let start = "repos/".spec_bytes().len() as int;
        let end = start + repo@.len();
        let stop = end + "/branches/".spec_bytes().len();
        // Classify only the segment after the entire repository, even if its name is branches.
        assert(rest.1.is_none());
        if endpoint@ != "graphql"@ {
            if bytes.len() >= stop && bytes.take(start) == "repos/".spec_bytes()
                && bytes.subrange(start, end) == repo@
                && bytes.subrange(end, stop) == "/branches/".spec_bytes() {
                assert(rest.0@ == "gh api (read branch protection)"@);
            } else if super::policy::repo_endpoint(bytes, repo@, "/actions/runs?".spec_bytes()) {
                assert(rest.0@ == "gh api (read Actions runs)"@);
            } else if super::policy::repo_endpoint(bytes, repo@, "/actions/runs/".spec_bytes()) {
                assert(rest.0@ == "gh api (read Actions attempt jobs)"@);
            } else {
                assert(rest.0@ == "gh api (read PR merge state)"@);
            }
        }
        let n = "query=mutation".spec_bytes().len() as int;
        if query.spec_bytes().len() >= n && query.spec_bytes().take(n) == "query=mutation".spec_bytes() {
            assert(head.0@ == "gh api graphql (enable auto-merge)"@ && head.1.is_none());
            assert(checks.0@ == head.0@ && checks.1.is_none());
        } else {
            assert(head.0@ == "gh api graphql (read head branch)"@ && head.1 == other);
            assert(checks.0@ == "gh api graphql (read PR and checks)"@ && checks.1.is_none());
        }
    }
}

#[cfg(verus_keep_ghost)]
fn option_names_and_negative_zero_are_not_prefix_matches() {
    use super::policy::client::offline_contract::{help_word, numeric, Numeric};
    let flags = help_word((false,false), "--profile");
    let repo = help_word(flags, "--repo");
    let both = help_word(repo, "--pr");
    assert(!flags.0 && !flags.1 && repo.0 && !repo.1 && both.0 && both.1);
    let zero = numeric(&[45,48]);
    let signed = numeric(&[45,48,46,48]);
    let exponent = numeric(&[49,69,48]);
    assert(zero == Numeric::Zero && signed == Numeric::Decimal && exponent == Numeric::Decimal);
}

#[cfg(verus_keep_ghost)]
fn malformed_receipts_and_nonzero_status_never_yield_help() {
    use super::policy::client::offline_contract::{check_log, LogError, output, Output, ProcessObservation};
    let bad = |i:usize| -> (r:Result<String,u8>) ensures r == Err(8u8), { Err(8) };
    let mismatch = check_log(false, 1, bad);
    assert(mismatch == Err::<(), LogError<u8>>(LogError::Delivery));
    assert forall|p:Seq<Seq<char>>| #[trigger] super::policy::client::offline_contract::valid_calls(bad, p) implies p.len() == 0 by {
        if p.len() > 0 {
            assert(super::policy::client::offline_contract::observed(bad, 0, p[0]));
            assert forall|k:String| ! #[trigger] bad.ensures((0usize,), Ok::<String,u8>(k)) by {}
        }
    }
    let corrupt = check_log(true, 1, bad);
    assert(corrupt == Err::<(), LogError<u8>>(LogError::Invalid(8u8)));
    let missing = output(ProcessObservation::Collected, true, false, true);
    assert(missing == Output::MissingOptions);
    let failed = output(ProcessObservation::WrongExit, true, true, true);
    assert(failed == Output::Failure(ProcessObservation::WrongExit));
}

#[cfg(verus_keep_ghost)]
fn driver_requires_explicit_history_and_matching_snapshots() {
    use super::policy::client::offline_contract::{driver, Driver, expectation, Expected, complete_case};
    let embedded = driver(1, false, false);
    let malformed = driver(4, false, true);
    let historical = expectation(true, None::<u8>, Some(3u8));
    let custom = expectation(false, None::<u8>, Some(3u8));
    let first = expectation(false, Some(4u8), Some(3u8));
    assert(embedded == Some(Driver::Embedded) && malformed.is_none());
    assert(historical.is_none() && custom == Some(Expected::<u8,u8>::Focused(3)));
    assert(first == Some(Expected::<u8,u8>::Digest(4)));
    let wrong = || -> (e:u8) ensures e == 8, { 8 };
    let fail = complete_case(7, false, wrong);
    let correct = complete_case(7, true, wrong);
    let other = complete_case(8, true, wrong);
    assert(fail == Err::<bool,u8>(8u8) && correct == Ok::<bool,u8>(true) && other == Ok::<bool,u8>(false));
}

#[cfg(verus_keep_ghost)]
fn replay_rejects_the_second_value_and_keeps_the_first_bad_field() {
    use super::policy::client::offline_contract::{mock_parameters, first_bad_field, mock_target, Target};
    let good = mock_parameters(2, &[(1,true), (1,true)]);
    let twice = mock_parameters(2, &[(1,true), (2,true)]);
    let missing = mock_parameters(2, &[(1,true)]);
    let wrong = mock_parameters(1, &[(1,false)]);
    assert(good && !twice && !missing && !wrong);
    let assigned = |i:usize| -> (ok:bool) ensures ok == (i == 0), { i == 0 };
    let field = first_bad_field(3, assigned);
    assert(field.is_none() || field.unwrap() > 1 ==> assigned.ensures((1usize,), true));
    assert(field == Some(1usize));
    let bad_method = mock_target(false, false, false, false, Err::<bool,u8>(4));
    assert(bad_method == Ok::<Target,u8>(Target::Invalid));
}

#[cfg(verus_keep_ghost)]
fn replay_and_readback_keep_their_own_first_failure() {
    use super::policy::client::offline_contract::{validate_request, replay_result, fixture_exit};
    let bad_url = || -> (r:Result<u8,u8>) ensures r == Err(2u8), { Err(2) };
    let input = || -> (r:u8) ensures r == 3, { 3 };
    let live = validate_request(false, false, bad_url, input);
    let log = validate_request(true, false, bad_url, input);
    assert(live == Err::<u8,u8>(2u8) && log == Err::<u8,u8>(3u8));
    let write = |e:u8| -> (r:Result<(),u8>) ensures r == Err(e), { Err(e) };
    let failed = replay_result(Err(Ok(4u8)), write);
    let plain = replay_result(Err(Err(5u8)), write);
    assert(failed == Err::<i32,u8>(4u8) && plain == Err::<i32,u8>(5u8));
    let ignored = fixture_exit(false, || -> Result<i32,u8> { Err(1) });
    assert(ignored.is_none());
}

#[cfg(verus_keep_ghost)]
fn failure_before_or_after_flush_cannot_report_delivery() {
    use super::policy::client::offline_contract::{deliver, MockReply};
    let write = |r:MockReply| -> (out:Result<(),u8>)
        ensures out == if r == MockReply::ApiFault { Err(2u8) } else { Ok(()) },
    { match r { MockReply::ApiFault => Err(2), _ => Ok(()) } };
    let record = |c:i32| -> (out:Result<(),u8>) ensures out == Err(3u8), { Err(3) };
    let failed = deliver(true, true, write, record);
    let unsaved = deliver(false, true, write, record);
    assert(failed == Err::<i32,u8>(2u8) && unsaved == Err::<i32,u8>(3u8));
}

fn initial_query_requires_unknown(deliberate_timeout: bool, actual_timeout: bool) -> (unknown: bool)
    ensures unknown == (deliberate_timeout || actual_timeout),
{
    deliberate_timeout || actual_timeout
}

#[cfg_attr(not(verus_keep_ghost), test)]
fn timeout_requires_a_successful_initial_observation() {
    let deliberate = initial_query_requires_unknown(true, false);
    let actual = initial_query_requires_unknown(false, true);
    let both = initial_query_requires_unknown(true, true);
    let neither = initial_query_requires_unknown(false, false);
    expect_timeout_boundary(deliberate);
    expect_timeout_boundary(actual);
    expect_timeout_boundary(both);
    expect_timeout_boundary(!neither);
}

fn expect_timeout_boundary(actual: bool)
    requires actual,
{
    if !actual {
        panic!();
    }
}
}

#[cfg(not(verus_keep_ghost))]
use serde_json::{Value, json};
#[cfg(not(verus_keep_ghost))]
use std::{fs, io::Write, process::Command, time::Duration};
#[cfg(not(verus_keep_ghost))]
use tempfile::TempDir;

#[cfg(not(verus_keep_ghost))]
const HEAD: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
#[cfg(not(verus_keep_ghost))]
const OTHER: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
#[cfg(not(verus_keep_ghost))]
const INTERVAL: Duration = Duration::from_secs(60);
#[cfg(not(verus_keep_ghost))]
const WATCH: [&str; 5] = ["pr-watch", "--pr", "42", "--head-sha", HEAD];

#[test]
#[cfg(not(verus_keep_ghost))]
fn offline_verifier_reports_failed_scenario_with_exit_one() {
    let rejected = Command::new(env!("CARGO_BIN_EXE_chrono-pr"))
        .arg("verify-contribution-queue")
        .arg(env!("CARGO_BIN_EXE_chrono-pr-test-gh"))
        .output()
        .unwrap();
    assert_eq!(rejected.status.code(), Some(1));
    assert!(rejected.stdout.is_empty());
    let diagnostic = std::str::from_utf8(&rejected.stderr).unwrap();
    assert!(
        diagnostic
            .contains("test_combined_latest_success_and_unrequired_legacy_status_are_eligible [0]")
    );
    assert!(diagnostic.contains("expected exit 0, observed Some(17)"));
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn python_contract_reports_the_first_failed_observation() {
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/contribution_queue_contract/historical.json");
    let rejected = Command::new(env!("CARGO_BIN_EXE_chrono-pr"))
        .args([
            "verify-contribution-queue",
            "--python-errors",
            "--historical",
        ])
        .arg(fixture)
        .arg(env!("CARGO_BIN_EXE_chrono-pr-test-gh"))
        .output()
        .unwrap();
    assert_eq!(rejected.status.code(), Some(1));
    assert!(rejected.stdout.is_empty());
    let message: Value = serde_json::from_slice(&rejected.stderr).unwrap();
    assert_eq!(
        message,
        json!({
            "case": "test_combined_latest_success_and_unrequired_legacy_status_are_eligible [0]",
            "exception": "AssertionError",
            "tuple": [0, 21, "", ""]
        })
    );
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn python_contract_reports_wrong_exit_after_all_expected_calls() {
    let directory = TempDir::new().unwrap();
    let fixture = directory.path().join("historical.json");
    let mut history: Value =
        serde_json::from_str(include_str!("contribution_queue_contract/historical.json")).unwrap();
    history["cases"][0]["requests"] = json!([]);
    fs::write(&fixture, serde_json::to_vec(&history).unwrap()).unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_chrono-pr"))
        .args([
            "verify-contribution-queue",
            "--python-errors",
            "--historical",
        ])
        .arg(fixture)
        .arg(env!("CARGO_BIN_EXE_chrono-pr-test-gh"))
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(1));
    assert!(result.stdout.is_empty());
    let receipt: Value = serde_json::from_slice(&result.stderr).unwrap();
    assert_eq!(
        receipt,
        json!({
            "case":"test_combined_latest_success_and_unrequired_legacy_status_are_eligible [0]",
            "exception":"AssertionError", "tuple":[17,0,"",""]
        })
    );
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn offline_verifier_reads_the_callers_historical_fixture() {
    let dir = TempDir::new().unwrap();
    let fixture = dir.path().join("historical.json");
    std::fs::write(&fixture, r#"{"requests":[],"cases":[]}"#).unwrap();
    let rejected = Command::new(env!("CARGO_BIN_EXE_chrono-pr"))
        .arg("verify-contribution-queue")
        .arg("--historical")
        .arg(&fixture)
        .arg(env!("CARGO_BIN_EXE_chrono-pr-test-gh"))
        .output()
        .unwrap();
    assert_eq!(rejected.status.code(), Some(1));
    assert!(rejected.stdout.is_empty());
    assert_eq!(
        rejected.stderr,
        b"all 50 historical snapshots are required\n"
    );
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn historical_request_cannot_address_the_additional_cases_table() {
    let dir = TempDir::new().unwrap();
    let fixture = dir.path().join("historical.json");
    let mut history: serde_json::Value =
        serde_json::from_str(include_str!("contribution_queue_contract/historical.json")).unwrap();
    let first_additional = history["requests"].as_array().unwrap().len();
    history["cases"][0]["requests"] = serde_json::json!([first_additional]);
    std::fs::write(&fixture, serde_json::to_vec(&history).unwrap()).unwrap();
    let rejected = Command::new(env!("CARGO_BIN_EXE_chrono-pr"))
        .args(["verify-contribution-queue", "--historical"])
        .arg(&fixture)
        .arg(env!("CARGO_BIN_EXE_chrono-pr-test-gh"))
        .output()
        .unwrap();
    assert_eq!(rejected.status.code(), Some(1));
    assert!(rejected.stdout.is_empty());
    assert_eq!(rejected.stderr, b"invalid fixture request index\n");
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn locale_selects_cli_guidance_and_preserves_json_failures() {
    let invoke = |locale: &str, args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_chrono-pr"))
            .env("CHRONO_CLI_LOCALE", locale)
            .args(args)
            .output()
            .unwrap()
    };
    for (locale, heading, queue) in [
        ("en", "outbound gh calls", "Read a fresh"),
        ("zh-CN", "通过 gh 出站", "读取"),
        ("other", "outbound gh calls", "Read a fresh"),
    ] {
        for (args, needle) in [
            (vec!["--help"], heading),
            (vec!["contribution-queue", "-h"], queue),
        ] {
            let help = invoke(locale, &args);
            assert!(help.status.success() && help.stderr.is_empty());
            assert!(String::from_utf8(help.stdout).unwrap().contains(needle));
        }
    }
    let error = invoke("en", &["unknown"]);
    let translated = invoke("zh-CN", &["unknown"]);
    assert_eq!(error.status.code(), Some(2));
    assert_eq!(translated.status.code(), Some(2));
    assert_eq!(error.stdout, translated.stdout);
    assert_eq!(
        serde_json::from_slice::<Value>(&error.stdout).unwrap()["outcome"],
        "unknown"
    );
}

#[test]
#[cfg(unix)]
#[cfg(not(verus_keep_ghost))]
fn cli_read_only_stdout_returns_native_publication_failure() {
    let expected = chrono_pr::run(&["--help".into()]);
    assert_eq!(expected.exit_code, 0);
    assert!(!expected.stdout.is_empty());
    assert!(expected.stderr.is_empty());
    let mut root = tempfile::tempdir().unwrap();
    root.disable_cleanup(true);
    eprintln!(
        "CLI publication failure originals: {}",
        root.path().display()
    );
    let binary = env!("CARGO_BIN_EXE_chrono-pr");
    let healthy = Command::new(binary)
        .arg("--help")
        .current_dir(root.path())
        .output()
        .unwrap();
    assert_eq!(healthy.status.code(), Some(0));
    assert_eq!(healthy.stdout, expected.stdout.as_bytes());
    assert!(healthy.stderr.is_empty());
    let descriptor = root.path().join("read-only-output");
    let original = b"caller supplied a read-only output descriptor\n";
    fs::write(&descriptor, original).unwrap();
    let actual = Command::new(binary)
        .arg("--help")
        .current_dir(root.path())
        .stdout(fs::File::open(&descriptor).unwrap())
        .output()
        .unwrap();
    assert_eq!(actual.status.code(), Some(2));
    assert!(actual.stdout.is_empty());
    assert_eq!(fs::read(descriptor).unwrap(), original);
    assert!(actual.stderr.ends_with(b"\n"));
    assert_eq!(
        std::str::from_utf8(&actual.stderr).unwrap().lines().count(),
        1
    );
    let event: Value = serde_json::from_slice(&actual.stderr).unwrap();
    assert_eq!(event["event"], "pr.output_publication_failed");
    assert_eq!(event["stream"], "stdout");
    assert_eq!(event["operation_exit_code"], 0);
    assert_eq!(event["output_bytes"], expected.stdout.len());
    assert_eq!(event["published_bytes"], 0);
    assert_eq!(event["native_code"], libc::EBADF);
    root.disable_cleanup(false);
}

#[cfg(not(verus_keep_ghost))]
fn snapshot() -> Value {
    serde_json::from_str(include_str!("fixtures/snapshot.json")).unwrap()
}
#[cfg(not(verus_keep_ghost))]
fn api(value: Value) -> Value {
    json!({"prefix":["api","graphql"],"stdout":value.to_string()})
}
#[cfg(not(verus_keep_ghost))]
fn completed_event() -> Value {
    serde_json::from_str(include_str!("fixtures/workflow_run.json")).unwrap()
}
#[cfg(not(verus_keep_ghost))]
fn pending() -> Value {
    let mut s = snapshot();
    s["data"]["repository"]["object"]["statusCheckRollup"]["contexts"]["nodes"][0]["status"] =
        json!("IN_PROGRESS");
    s["data"]["repository"]["object"]["statusCheckRollup"]["contexts"]["nodes"][0]["conclusion"] =
        Value::Null;
    s
}

#[cfg(not(verus_keep_ghost))]
const CONTEXT_NODES: &str = "/data/repository/object/statusCheckRollup/contexts/nodes";

#[cfg(not(verus_keep_ghost))]
fn empty_latest() -> Value {
    let mut value = snapshot();
    let latest = &mut value.pointer_mut(CONTEXT_NODES).unwrap()[0]["checkSuite"]["checkRuns"];
    latest["nodes"] = json!([]);
    latest["totalCount"] = json!(0);
    latest["pageInfo"]["endCursor"] = Value::Null;
    value
}

#[cfg(not(verus_keep_ghost))]
struct Host {
    root: TempDir,
}
#[cfg(not(verus_keep_ghost))]
impl Drop for Host {
    fn drop(&mut self) {
        if std::thread::panicking() {
            self.root.disable_cleanup(true);
            let _ = writeln!(
                std::io::stderr(),
                "PR test fixture retained for failure diagnosis and regression acceptance: {}",
                self.root.path().display()
            );
        }
    }
}
#[cfg(not(verus_keep_ghost))]
impl Host {
    fn new(steps: Vec<Value>) -> Self {
        Self::with_timeout(steps, 5)
    }
    fn for_wait(steps: Vec<Value>) -> Self {
        // Two complete virtual intervals and ten seconds for the last partial interval.
        Self::with_timeout(steps, 130)
    }
    fn with_timeout(steps: Vec<Value>, seconds: u64) -> Self {
        let host = Self {
            root: tempfile::tempdir().unwrap(),
        };
        fs::create_dir(host.root.path().join(".chrono-harness")).unwrap();
        host.write_config(json!({"schema":"chrono-pr-config/v3","repository":"example/host","base":"dev",
            "gh":env!("CARGO_BIN_EXE_chrono-pr-test-gh"),"required_checks":["chrono / collection"],
            "api_timeout_seconds":5,"watch_timeout_seconds":seconds,"watch_interval_seconds":60,"output_limit_bytes":1048576}));
        fs::write(
            host.root.path().join("steps.json"),
            json!(steps).to_string(),
        )
        .unwrap();
        fs::write(
            host.root.path().join("body.md"),
            "literal `echo no` $(touch nope)\n中文\n",
        )
        .unwrap();
        host
    }
    fn write_config(&self, value: Value) {
        fs::write(
            self.root.path().join(".chrono-harness/pr.json"),
            value.to_string(),
        )
        .unwrap();
    }
    fn worktree_origin(&self, program: &str, context: &str) {
        let path = self.root.path().join(".chrono-harness/pr.json");
        let mut config: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
        config["worktree_origin"] = json!({"program": program, "context": context});
        self.write_config(config);
    }
    fn run(&self, args: &[&str]) -> (i32, Value) {
        self.run_with_input(args, &[], false)
    }
    fn run_with_input(&self, args: &[&str], bytes: &[u8], keep_open: bool) -> (i32, Value) {
        use std::process::Stdio;
        let mut command = Command::new(env!("CARGO_BIN_EXE_chrono-pr"));
        if self.root.path().join("git").exists() {
            command
                .env_clear()
                .env("UNRELATED_MARKER", "synthetic")
                .env("GIT_TERMINAL_PROMPT", "1")
                .env("PATH", self.root.path())
                .env("SSH_AUTH_SOCK", "synthetic-socket")
                .env("XDG_CONFIG_HOME", "synthetic-xdg");
            let event = self.root.path().join("event.json");
            if event.exists() {
                command
                    .env("GITHUB_ACTIONS", "true")
                    .env("GITHUB_EVENT_PATH", event);
            }
        }
        let mut child = command
            .args(args)
            .arg("--host-root")
            .arg(self.root.path())
            .current_dir("/")
            .env("GH_TOKEN", "fixture-secret-never-retain")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut input = child.stdin.take().unwrap();
        input.write_all(bytes).unwrap();
        let _held_until_result = keep_open.then_some(input);
        let output = child.wait_with_output().unwrap();
        Self::json_output(args, output)
    }
    fn json_output(args: &[&str], output: std::process::Output) -> (i32, Value) {
        assert!(
            output.stderr.is_empty(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let result: Value = serde_json::from_slice(&output.stdout).unwrap();
        let schema = if args.first() == Some(&"run-watch") {
            "chrono-run-result/v1"
        } else {
            "chrono-pr-result/v3"
        };
        assert_eq!(result["schema"], schema);
        (output.status.code().unwrap(), result)
    }
    fn status(&self) -> (i32, Value) {
        self.run(&["pr-status", "--pr", "42", "--head-sha", HEAD])
    }
    fn wait_output(&self, args: &[&str], input: &[u8]) -> std::process::Output {
        use std::io::Seek;
        let root = self.root.path();
        let mut command = Command::new(env!("CARGO_BIN_EXE_chrono-pr-test-gh"));
        command
            .arg("test-watch")
            .args(args)
            .arg("--host-root")
            .arg(root)
            .current_dir(root)
            .env("PATH", root)
            .env_remove("CI")
            .env_remove("GITHUB_ACTIONS")
            .env("GH_TOKEN", "fixture-secret-never-retain");
        if input.is_empty() {
            return command.stdin(std::process::Stdio::null()).output().unwrap();
        }
        // A cloned descriptor shares its offset. Even silently discarded input
        // would move it, including bytes read by a descendant.
        let mut source = tempfile::tempfile_in(root).unwrap();
        source.write_all(input).unwrap();
        source.rewind().unwrap();
        let output = command.stdin(source.try_clone().unwrap()).output().unwrap();
        assert_eq!(source.stream_position().unwrap(), 0, "stdin was consumed");
        output
    }
    fn waits(&self) -> Vec<(usize, Duration)> {
        serde_json::from_slice(&fs::read(self.root.path().join("waits.json")).unwrap()).unwrap()
    }
    fn watch(&self, args: &[&str], input: &[u8]) -> (i32, Value) {
        Self::json_output(args, self.wait_output(args, input))
    }
    fn receipt(&self, args: &[&str], input: &[u8]) -> (i32, String) {
        let output = self.wait_output(args, input);
        let code = output.status.code().unwrap();
        let diagnostic = String::from_utf8(output.stderr).unwrap();
        if code == 69 {
            assert_eq!(diagnostic.lines().count(), 1, "{diagnostic}");
            assert!(!diagnostic.trim().is_empty());
        } else {
            assert!(diagnostic.is_empty(), "{diagnostic}");
        }
        (code, String::from_utf8(output.stdout).unwrap())
    }
    fn calls(&self) -> Vec<Value> {
        fs::read_to_string(self.root.path().join("calls.jsonl"))
            .unwrap_or_default()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }
}

#[cfg(not(verus_keep_ghost))]
fn assert_deadline(host: &Host, full_intervals: &[usize], last_call: usize) {
    // Leave ten seconds after the full intervals, minus real command time.
    let mut waits = host.waits();
    let (calls, remaining) = waits.pop().unwrap();
    assert_eq!(calls, last_call);
    assert!(!remaining.is_zero() && remaining <= Duration::from_secs(10));
    assert_eq!(
        waits,
        full_intervals
            .iter()
            .map(|&n| (n, INTERVAL))
            .collect::<Vec<_>>()
    );
}

#[cfg(not(verus_keep_ghost))]
fn branch_protection(names: &[&str]) -> Value {
    let branch = json!({"name":"dev","protected":true,"protection":{"required_status_checks":{
        "contexts":names,"checks":names.iter().map(|name| json!({"context":name})).collect::<Vec<_>>()
    }}});
    json!({"prefix":["api","repos/example/host/branches/dev"],"stdout":branch.to_string()})
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn watch_interval_is_bounded_and_controls_the_next_read() {
    for command in ["pr-open", "pr-watch"] {
        for interval in ["0", "-1", "01", "060", "1.5", "x", "", "59", "3601"] {
            let host = Host::new(vec![]);
            let (code, result) = host.run(&[command, "--interval-seconds", interval]);
            assert_eq!(code, 2);
            assert!(
                result["error"]
                    .as_str()
                    .unwrap()
                    .contains("--interval-seconds"),
                "{result}"
            );
            assert!(host.calls().is_empty());
        }
    }
    for seconds in [60, 120, 3600] {
        let host = Host::new(vec![api(pending()), api(snapshot())]);
        let (code, result) = host.watch(
            &[
                "pr-watch",
                "--pr",
                "42",
                "--head-sha",
                HEAD,
                "--interval-seconds",
                &seconds.to_string(),
                "--timeout-seconds",
                "3700",
            ],
            b"",
        );
        assert_eq!(code, 0, "{result}");
        assert_eq!(host.calls().len(), 2);
        assert_eq!(host.waits(), [(1, Duration::from_secs(seconds))]);
    }
}

#[cfg(not(verus_keep_ghost))]
fn receipt_case(mode: &str, steps: Vec<Value>, expected: &str, timeout: &str) -> (i32, String) {
    let count = steps.len();
    let host = Host::new(steps);
    let result = host.receipt(
        &[
            "pr-watch",
            mode,
            "--base",
            "dev",
            "--repository",
            "example/host",
            "--pr",
            "42",
            "--head-sha",
            expected,
            "--timeout-seconds",
            timeout,
        ],
        b"",
    );
    assert_eq!(host.calls().len(), count, "{result:?}");
    result
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn empty_latest_waits_for_exact_head_readbacks() {
    let name = "chrono / collection";
    let args = [
        "pr-watch",
        "--protected-receipt",
        "--pr",
        "42",
        "--head-sha",
        HEAD,
    ];
    for (conclusion, code, outcome) in [
        ("SUCCESS", 0, "green".to_owned()),
        ("FAILURE", 1, format!("red check={name} state=FAILURE")),
        ("CANCELLED", 1, format!("red check={name} state=CANCELLED")),
    ] {
        let mut terminal = snapshot();
        terminal.pointer_mut(CONTEXT_NODES).unwrap()[0]["conclusion"] = json!(conclusion);
        let mut steps = vec![
            branch_protection(&[name]),
            api(empty_latest()),
            api(empty_latest()),
            api(terminal),
        ];
        if code == 0 {
            steps.push(branch_protection(&[name]));
        }
        let host = Host::for_wait(steps);
        assert_eq!(
            host.receipt(&args, b""),
            (
                code,
                format!("PR_WATCH_RESULT pr=42 outcome={outcome} head_sha={HEAD}\n")
            )
        );
        let calls = host.calls();
        assert_eq!(calls.len(), if code == 0 { 5 } else { 4 });
        for call in &calls[1..4] {
            let args = call["args"].as_array().unwrap();
            assert_eq!(args[1], "graphql");
            assert!(args.contains(&json!("number=42")));
            assert!(args.contains(&json!(format!("head={HEAD}"))));
        }
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn protected_deadline_treats_closed_and_forged_stdin_alike() {
    let name = "chrono / collection";
    let mut incomplete = empty_latest();
    incomplete
        .pointer_mut(CONTEXT_NODES)
        .unwrap()
        .as_array_mut()
        .unwrap()
        .push(json!({
            "__typename":"StatusContext", "context":name, "state":"SUCCESS", "commit":{"oid":HEAD}
        }));
    for input in [String::new(), format!("{}\n", completed_event())] {
        let host = Host::new(vec![branch_protection(&[name]), api(incomplete.clone())]);
        assert_eq!(
            host.receipt(
                &[
                    "pr-watch",
                    "--protected-receipt",
                    "--pr",
                    "42",
                    "--head-sha",
                    HEAD,
                    "--timeout-seconds",
                    "10"
                ],
                input.as_bytes(),
            ),
            (
                124,
                format!(
                    "PR_WATCH_RESULT pr=42 outcome=timeout pending=0 missing=1 head_sha={HEAD}\n"
                )
            )
        );
        assert_eq!(host.calls().len(), 2);
        assert_deadline(&host, &[], 2);
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn empty_latest_does_not_allow_invalid_readbacks() {
    let name = "chrono / collection";
    let mut malformed = Vec::new();
    for (field, bad) in [
        ("/databaseId", json!(0)),
        ("/name", json!("")),
        ("/conclusion", json!("UNKNOWN")),
        ("/checkSuite/databaseId", json!(0)),
        ("/checkSuite/commit/oid", json!(OTHER)),
        ("/checkSuite/checkRuns/nodes", Value::Null),
        ("/checkSuite/checkRuns/totalCount", json!(1)),
        ("/checkSuite/checkRuns/pageInfo/hasNextPage", json!(true)),
    ] {
        let mut invalid = empty_latest();
        *invalid
            .pointer_mut(&format!("{CONTEXT_NODES}/0{field}"))
            .unwrap() = bad;
        malformed.push(invalid);
    }
    let mut inconsistent = empty_latest();
    let nodes = inconsistent
        .pointer_mut(CONTEXT_NODES)
        .unwrap()
        .as_array_mut()
        .unwrap();
    let mut other = nodes[0].clone();
    other["databaseId"] = json!(101);
    other["checkSuite"]["checkRuns"]["nodes"] = json!([{"databaseId":101}]);
    other["checkSuite"]["checkRuns"]["totalCount"] = json!(1);
    nodes.push(other);
    malformed.push(inconsistent);

    let mut wrong_commit = empty_latest();
    wrong_commit["data"]["repository"]["object"]["oid"] = json!(OTHER);
    malformed.push(wrong_commit);
    let mut mismatched = empty_latest();
    mismatched["data"]["repository"]["pullRequest"]["headRefOid"] = json!(OTHER);
    malformed.push(mismatched);
    let failures = [
        json!({"prefix":["api","graphql"],"exit":4,"stderr":"HTTP 403"}),
        json!({"prefix":["api","graphql"],"signal":"TERM","stderr":"transport"}),
        json!({"prefix":["api","graphql"],"stdout":"{broken"}),
    ];
    for failure in malformed.into_iter().map(api).chain(failures) {
        let host = Host::for_wait(vec![
            branch_protection(&[name]),
            api(empty_latest()),
            failure,
        ]);
        assert_eq!(
            host.receipt(
                &[
                    "pr-watch",
                    "--protected-receipt",
                    "--pr",
                    "42",
                    "--head-sha",
                    HEAD
                ],
                b"",
            ),
            (
                69,
                format!(
                    "PR_WATCH_RESULT pr=42 outcome=query-unavailable step=snapshot attempts=1 head_sha={HEAD}\n"
                )
            )
        );
        assert_eq!(host.calls().len(), 3);
    }
    let mut stale = empty_latest();
    let pr = &mut stale["data"]["repository"]["pullRequest"];
    pr["headRefOid"] = json!(OTHER);
    pr["headRef"]["target"]["oid"] = json!(OTHER);
    assert_eq!(
        receipt_case(
            "--protected-receipt",
            vec![branch_protection(&[name]), api(empty_latest()), api(stale)],
            HEAD,
            "130",
        ),
        (
            4,
            format!("PR_WATCH_RESULT pr=42 outcome=stale observed_head={OTHER} head_sha={HEAD}\n")
        )
    );
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn failed_open_readback_keeps_the_last_published_identity_and_rows() {
    let mut first = pending();
    let pr = &mut first["data"]["repository"]["pullRequest"];
    pr["headRefOid"] = json!(OTHER);
    pr["baseRefOid"] = json!("dddddddddddddddddddddddddddddddddddddddd");
    let mut broken = snapshot();
    let repo = &mut broken["data"]["repository"];
    let pr = &mut repo["pullRequest"];
    pr["baseRef"]["target"]["oid"] = json!(OTHER);
    pr["isDraft"] = json!(true);
    pr["headRepository"]["nameWithOwner"] = json!("other/fork");
    repo["object"] = json!({"oid":HEAD});

    let host = Host::for_wait(vec![api(first), api(broken.clone())]);
    let (exit, r) = host.watch(&WATCH, b"");
    assert_eq!(exit, 2, "{r}");
    assert_eq!(r["outcome"], "unknown");
    assert_eq!(r["error"], "missing check rollup field");
    assert_eq!(r["observed_head"], HEAD);
    assert_eq!(r["pr_head_oid"], OTHER);
    assert_eq!(
        r["observed_base"],
        "cccccccccccccccccccccccccccccccccccccccc"
    );
    assert_eq!(r["pr_base_oid"], "dddddddddddddddddddddddddddddddddddddddd");
    assert_eq!(r["draft"], false);
    assert_eq!(r["head_repository"], "example/host");
    assert_eq!(
        r["checks"],
        json!([{"name":"chrono / collection","state":"IN_PROGRESS"}])
    );
    assert_eq!(r["receipts"].as_array().unwrap().len(), 2);
    assert_eq!(host.calls().len(), 2);
    assert_eq!(host.waits(), [(1, INTERVAL)]);

    let host = Host::new(vec![api(broken)]);
    let (exit, r) = host.status();
    assert_eq!(exit, 2);
    assert_eq!(r["error"], "missing check rollup field");
    assert_eq!(r["pr"], 42);
    assert!(r["observed_head"].is_null() && r["pr_state"].is_null());
    assert!(r.get("draft").is_none() && r.get("pr_base_oid").is_none());
    assert_eq!(r["checks"], json!([]));
    assert_eq!(host.calls().len(), 1);
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn failed_merged_checks_still_retire_the_reminder_and_publish_identity() {
    let mut merged = snapshot();
    let repo = &mut merged["data"]["repository"];
    repo["pullRequest"]["state"] = json!("MERGED");
    repo["pullRequest"]["mergeCommit"] = json!({"oid":OTHER});
    repo["object"] = json!({"oid":HEAD});
    let host = Host::new(vec![
        resolve(),
        list(json!([])),
        json!({"prefix":["pr","create"],"stdout":"https://github.com/example/host/pull/42\n"}),
        api(snapshot()),
        api(merged),
    ]);
    assert_eq!(host.run(&open_args()).0, 0);
    let rows = reminders(&host);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["pr"], 42);
    let (exit, r) = host.status();
    assert_eq!(exit, 2, "{r}");
    assert_eq!(r["outcome"], "unknown");
    assert_eq!(r["error"], "missing check rollup field");
    assert_eq!(r["pr_state"], "MERGED");
    assert_eq!(r["observed_head"], HEAD);
    assert_eq!(r["merge_commit"], OTHER);
    assert_eq!(r["checks"], json!([]));
    assert!(reminders(&host).is_empty());
    assert_eq!(host.calls().len(), 5);
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn protected_source_errors_precede_check_pagination_and_keep_the_first_reason() {
    for (recorded, branch, reason) in [
        (
            OTHER,
            "bad ref",
            "recorded PR head does not match live head",
        ),
        (HEAD, "bad ref", "invalid PR head branch"),
        (HEAD, "other/topic", "PR head branch mismatch"),
    ] {
        let (mut next, last) = context_pages();
        let pr = &mut next["data"]["repository"]["pullRequest"];
        pr["headRefOid"] = json!(recorded);
        pr["headRefName"] = json!(branch);
        let host = Host::for_wait(vec![
            branch_protection(&["chrono / collection"]),
            api(pending()),
            api(next),
            api(last),
        ]);
        let mut args = WATCH.to_vec();
        args.push("--protected-receipt");
        let output = host.wait_output(&args, b"");
        assert_eq!(output.status.code(), Some(69));
        assert_eq!(
            String::from_utf8(output.stdout).unwrap(),
            format!(
                "PR_WATCH_RESULT pr=42 outcome=query-unavailable step=snapshot attempts=1 head_sha={HEAD}\n"
            )
        );
        let error = String::from_utf8(output.stderr).unwrap();
        assert!(
            error == format!("watch unavailable: {reason}\n")
                || error == format!("无法等待检查：{reason}\n"),
            "{error}"
        );
        let calls = host.calls();
        assert_eq!(calls.len(), 3);
        assert_eq!(calls[1], calls[2]);
        assert_eq!(host.waits(), [(2, INTERVAL)]);
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn protected_watch_rejects_identity_changes_on_snapshot_and_continuation() {
    let name = "chrono / collection";
    let unavailable = (
        69,
        format!(
            "PR_WATCH_RESULT pr=42 outcome=query-unavailable step=snapshot attempts=1 head_sha={HEAD}\n"
        ),
    );
    let mut mismatched = snapshot();
    mismatched["data"]["repository"]["pullRequest"]["headRefOid"] = json!(OTHER);
    for mode in ["--protected-receipt", "--legacy-receipt"] {
        assert_eq!(
            receipt_case(
                mode,
                vec![branch_protection(&[name]), api(mismatched.clone())],
                HEAD,
                "130",
            ),
            unavailable
        );
    }
    for (field, value) in [
        ("/headRefOid", json!(OTHER)),
        ("/headRefName", json!("integration/other")),
        ("/headRepository/nameWithOwner", json!("other/host")),
    ] {
        let mut changed = snapshot();
        *changed["data"]["repository"]["pullRequest"]
            .pointer_mut(field)
            .unwrap() = value;
        assert_eq!(
            receipt_case(
                "--protected-receipt",
                vec![
                    branch_protection(&[name]),
                    api(empty_latest()),
                    api(changed)
                ],
                HEAD,
                "130",
            ),
            unavailable,
            "changed {field}"
        );
    }

    let (first, mut next) = context_pages();
    next["data"]["repository"]["pullRequest"]["headRef"]["target"]["oid"] = json!(OTHER);
    assert_eq!(
        receipt_case(
            "--protected-receipt",
            vec![branch_protection(&[name]), api(first), api(next)],
            HEAD,
            "130",
        ),
        unavailable
    );
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn empty_latest_requires_complete_pagination_metadata() {
    let name = "chrono / collection";
    for (field, value) in [
        ("totalCount", None),
        ("totalCount", Some(Value::Null)),
        ("endCursor", None),
        ("endCursor", Some(json!("cursor"))),
    ] {
        let mut malformed = empty_latest();
        let latest =
            &mut malformed.pointer_mut(CONTEXT_NODES).unwrap()[0]["checkSuite"]["checkRuns"];
        let page = if field == "endCursor" {
            &mut latest["pageInfo"]
        } else {
            latest
        };
        let page = page.as_object_mut().unwrap();
        if let Some(value) = value {
            page.insert(field.into(), value);
        } else {
            page.remove(field);
        }
        for after_pending in [false, true] {
            let mut steps = vec![branch_protection(&[name])];
            if after_pending {
                steps.push(api(empty_latest()));
            }
            steps.push(api(malformed.clone()));
            let host = Host::for_wait(steps);
            assert_eq!(
                host.receipt(
                    &[
                        "pr-watch",
                        "--protected-receipt",
                        "--pr",
                        "42",
                        "--head-sha",
                        HEAD,
                    ],
                    b"",
                ),
                (
                    69,
                    format!(
                        "PR_WATCH_RESULT pr=42 outcome=query-unavailable step=snapshot attempts=1 head_sha={HEAD}\n"
                    )
                ),
                "{field}, after pending: {after_pending}"
            );
            assert_eq!(host.calls().len(), if after_pending { 3 } else { 2 });
        }
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn empty_latest_on_a_merged_pr_is_not_a_pending_observation() {
    let mut merged = empty_latest();
    let pr = &mut merged["data"]["repository"]["pullRequest"];
    pr["state"] = json!("MERGED");
    pr["mergeCommit"] = json!({"oid":OTHER});
    assert_eq!(
        receipt_case(
            "--protected-receipt",
            vec![branch_protection(&["chrono / collection"]), api(merged)],
            HEAD,
            "10"
        ),
        (
            69,
            format!(
                "PR_WATCH_RESULT pr=42 outcome=query-unavailable step=snapshot attempts=1 head_sha={HEAD}\n"
            )
        )
    );
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn empty_latest_preserves_only_independent_failures_under_the_selected_policy() {
    let name = "chrono / collection";
    let optional = "optional / job";
    let timeout =
        format!("PR_WATCH_RESULT pr=42 outcome=timeout pending=0 missing=1 head_sha={HEAD}\n");
    let run = |mode, mut reply: Value, red: Option<&str>| {
        for _ in 0..2 {
            let (code, line) = receipt_case(
                mode,
                vec![branch_protection(&[name]), api(reply.clone())],
                HEAD,
                "10",
            );
            if let Some(state) = red {
                assert_eq!(code, 1, "{line}");
                assert_eq!(
                    line,
                    format!(
                        "PR_WATCH_RESULT pr=42 outcome=red check={name} state={state} head_sha={HEAD}\n"
                    )
                );
            } else {
                assert_eq!(code, 124, "{line}");
                assert_eq!(line, timeout);
            }
            reply
                .pointer_mut(CONTEXT_NODES)
                .unwrap()
                .as_array_mut()
                .unwrap()
                .reverse();
        }
    };
    let mut reply = empty_latest();
    let contexts = &mut reply["data"]["repository"]["object"]["statusCheckRollup"]["contexts"];
    contexts["totalCount"] = json!(2);
    contexts["nodes"].as_array_mut().unwrap().push(json!({
        "__typename":"StatusContext","context":name,"state":"FAILURE","commit":{"oid":HEAD}
    }));
    run("--protected-receipt", reply.clone(), None);
    reply.pointer_mut(CONTEXT_NODES).unwrap()[0]["name"] = json!(optional);
    run("--protected-receipt", reply.clone(), Some("FAILURE"));

    for conclusion in ["SKIPPED", "NEUTRAL", "CANCELLED"] {
        reply.pointer_mut(CONTEXT_NODES).unwrap()[1] = json!({
            "__typename":"CheckRun","name":name,"databaseId":101,
            "status":"COMPLETED","conclusion":conclusion,
            "checkSuite":{"databaseId":201,"app":{"databaseId":123},"workflowRun":null,"commit":{"oid":HEAD},"checkRuns":{
                "nodes":[{"databaseId":101}],"totalCount":1,
                "pageInfo":{"hasNextPage":false,"endCursor":"last"}
            }}
        });
        run("--protected-receipt", reply.clone(), Some(conclusion));
        run(
            "--legacy-receipt",
            reply.clone(),
            (conclusion == "CANCELLED").then_some(conclusion),
        );
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn empty_optional_suite_preserves_required_red_and_can_trigger_readback() {
    let name = "chrono / collection";
    let mut mixed = empty_latest();
    let nodes = mixed
        .pointer_mut(CONTEXT_NODES)
        .unwrap()
        .as_array_mut()
        .unwrap();
    nodes[0]["name"] = json!("optional / job");
    nodes.push(json!({
        "__typename":"StatusContext", "context":name, "state":"FAILURE", "commit":{"oid":HEAD}
    }));
    let mut passing = mixed.clone();
    passing.pointer_mut(CONTEXT_NODES).unwrap()[1]["state"] = json!("SUCCESS");
    assert_eq!(
        receipt_case(
            "--protected-receipt",
            vec![branch_protection(&[name]), api(mixed)],
            HEAD,
            "10"
        ),
        (
            1,
            format!(
                "PR_WATCH_RESULT pr=42 outcome=red check={name} state=FAILURE head_sha={HEAD}\n"
            )
        )
    );
    assert_eq!(
        receipt_case(
            "--protected-receipt",
            vec![
                branch_protection(&[name]),
                api(passing),
                api(snapshot()),
                branch_protection(&[name])
            ],
            HEAD,
            "130",
        ),
        (
            0,
            format!("PR_WATCH_RESULT pr=42 outcome=green head_sha={HEAD}\n")
        )
    );
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn protection_rejects_the_first_bad_field_before_reading_the_pr() {
    let wrong_branch = "branch protection not established";
    let bad_name = "invalid protected check name";
    for (branch, protected, contexts, checks, why) in [
        ("other", true, Value::Null, Value::Null, wrong_branch),
        (
            "dev",
            true,
            json!([]),
            json!([{"context":"a","app_id":0},{"context":""}]),
            bad_name,
        ),
        (
            "dev",
            true,
            json!([]),
            json!([{"context":"a","app_id":null},{"context":"b","app_id":123},
                {"context":"a","app_id":123},{"context":"x","app_id":0}]),
            "conflicting required App IDs",
        ),
        (
            "dev",
            true,
            json!([]),
            json!([{"context":"a","app_id":123},{"context":"a","app_id":"123"}]),
            "invalid required App ID",
        ),
        ("dev", false, json!([]), json!([]), wrong_branch),
        (
            "dev",
            true,
            Value::Null,
            Value::Null,
            "missing protection contexts",
        ),
        (
            "dev",
            true,
            json!([""]),
            Value::Null,
            "missing protected checks",
        ),
        ("dev", true, json!([1]), json!([]), bad_name),
        ("dev", true, json!(["safe"]), json!([{}]), bad_name),
        ("dev", true, json!(["\u{3000}"]), json!([]), bad_name),
        (
            "dev",
            true,
            json!([]),
            json!([{"context":"a\nb"}]),
            bad_name,
        ),
        (
            "dev",
            true,
            json!([]),
            json!([]),
            "empty protected check set",
        ),
    ] {
        let reply = json!({"name":branch, "protected":protected, "protection":{
            "required_status_checks":{"contexts":contexts,"checks":checks}
        }});
        let mut read = branch_protection(&[]);
        read["stdout"] = json!(reply.to_string());
        let host = Host::new(vec![read]);
        let output = host.wait_output(
            &[
                "pr-watch",
                "--protected-receipt",
                "--pr",
                "42",
                "--head-sha",
                HEAD,
            ],
            b"",
        );
        assert_eq!(output.status.code(), Some(69));
        assert_eq!(
            String::from_utf8(output.stdout).unwrap(),
            format!(
                "PR_WATCH_RESULT pr=42 outcome=query-unavailable step=required-set attempts=1 head_sha={HEAD}\n"
            )
        );
        assert!(String::from_utf8(output.stderr).unwrap().contains(why));
        assert_eq!(
            host.calls(),
            [json!({"args":["api","repos/example/host/branches/dev"],"stdin":""})]
        );
        assert!(host.waits().is_empty());
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn protected_branch_escapes_path_bytes_and_rechecks_normalized_names() {
    let branch = "dev/A.b-c_9+%中";
    let path = "repos/example/host/branches/dev%2FA.b-c_9%2B%25%E4%B8%AD";
    let name = "chrono / collection";
    let read = |contexts: Value, checks: Value| {
        let reply = json!({"name":branch,"protected":true,"protection":{
            "required_status_checks":{"contexts":contexts,"checks":checks}
        }});
        json!({"prefix":["api",path],"stdin":"","stdout":reply.to_string()})
    };
    let mut pr = snapshot();
    pr["data"]["repository"]["pullRequest"]["baseRefName"] = json!(branch);
    let first = read(json!([]), json!([{"context":name},{"context":name}]));
    let last = read(json!([name]), json!([]));
    let host = Host::new(vec![first, api(pr), last]);
    assert_eq!(
        host.receipt(
            &[
                "pr-watch",
                "--protected-receipt",
                "--base",
                branch,
                "--pr",
                "42",
                "--head-sha",
                HEAD
            ],
            b""
        ),
        (
            0,
            format!("PR_WATCH_RESULT pr=42 outcome=green head_sha={HEAD}\n")
        )
    );
    let calls = host.calls();
    assert_eq!(calls.len(), 3);
    assert_eq!(calls[0]["args"], json!(["api", path]));
    assert_eq!(calls[2], calls[0]);
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn protected_timeout_distinguishes_missing_from_running_in_the_union() {
    let mut policy = branch_protection(&[]);
    let reply = json!({"name":"dev","protected":true,"protection":{"required_status_checks":{
        "contexts":["first","first"],"checks":[{"context":"chrono / collection"},{"context":"last"}]
    }}});
    policy["stdout"] = json!(reply.to_string());
    let (exit, line) = receipt_case(
        "--protected-receipt",
        vec![policy, api(pending())],
        HEAD,
        "10",
    );
    assert_eq!(
        (exit, line),
        (
            124,
            format!("PR_WATCH_RESULT pr=42 outcome=timeout pending=1 missing=2 head_sha={HEAD}\n")
        )
    );
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn legacy_red_skips_a_nonfailing_prefix_but_reports_the_original_failed_row() {
    let name = "chrono / collection";
    for raw in ["NEUTRAL", "SKIPPED"] {
        let mut reply = snapshot();
        let rows = reply
            .pointer_mut(CONTEXT_NODES)
            .unwrap()
            .as_array_mut()
            .unwrap();
        rows[0]["conclusion"] = json!(raw);
        rows.push(json!({
            "__typename":"StatusContext","context":"deploy","state":"ERROR","commit":{"oid":HEAD}
        }));
        let pair = receipt_case(
            "--legacy-receipt",
            vec![branch_protection(&["deploy", name]), api(reply)],
            HEAD,
            "10",
        );
        assert_eq!(
            pair,
            (
                1,
                format!(
                    "PR_WATCH_RESULT pr=42 outcome=red check=deploy state=ERROR head_sha={HEAD}\n"
                )
            )
        );
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn protected_red_uses_the_first_failed_requirement_not_the_first_reply() {
    let name = "chrono / collection";
    let mut reply = snapshot();
    let rows = reply
        .pointer_mut(CONTEXT_NODES)
        .unwrap()
        .as_array_mut()
        .unwrap();
    rows[0]["conclusion"] = json!("CANCELLED");
    rows.push(json!({
        "__typename":"StatusContext","context":"build","state":"FAILURE","commit":{"oid":HEAD}
    }));
    let pair = receipt_case(
        "--protected-receipt",
        vec![branch_protection(&[name, "build"]), api(reply)],
        HEAD,
        "10",
    );
    assert_eq!(
        pair,
        (
            1,
            format!(
                "PR_WATCH_RESULT pr=42 outcome=red check=build state=FAILURE head_sha={HEAD}\n"
            )
        )
    );
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn confirmed_green_preserves_the_pinned_merge_error_without_replay() {
    let name = "chrono / collection";
    let host = Host::new(vec![
        resolve(),
        list(json!([{"number":42}])),
        api(snapshot()),
        branch_protection(&[name]),
        api(snapshot()),
        branch_protection(&[name]),
        json!({"prefix":["pr","merge"],"stdin":"","exit":23,"stderr":"private detail"}),
    ]);
    let mut args = open_args();
    args.extend(["--watch-receipt", "--auto-merge"]);
    let output = host.wait_output(&args, b"");
    assert_eq!(output.status.code(), Some(69));
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        format!(
            "42\nPR_WATCH_RESULT pr=42 outcome=query-unavailable step=auto-merge attempts=1 head_sha={HEAD}\n"
        )
    );
    let calls = host.calls();
    assert_eq!(calls.len(), 7);
    assert_eq!(calls[3], calls[5]);
    assert_eq!(calls.iter().filter(|c| is_auto_merge_call(c)).count(), 1);
    assert_eq!(calls[6]["stdin"], "");
    assert_eq!(
        calls[6]["args"],
        json!([
            "pr",
            "merge",
            "42",
            "--repo",
            "example/host",
            "--auto",
            "--merge",
            "--match-head-commit",
            HEAD
        ])
    );
    let error = String::from_utf8(output.stderr).unwrap();
    let reason = error
        .strip_prefix("watch unavailable: ")
        .or_else(|| error.strip_prefix("无法等待检查："))
        .unwrap_or(&error);
    assert_eq!(reason, "GitHub command exited 23; see original receipt\n");
    assert!(!error.contains("private detail"));
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn failed_confirmation_or_merge_never_publishes_green() {
    let name = "chrono / collection";
    let mut args = open_args();
    args.extend(["--watch-receipt", "--auto-merge"]);
    for step in ["required-set", "auto-merge"] {
        let mut steps = vec![
            resolve(),
            list(json!([{"number":42}])),
            api(snapshot()),
            branch_protection(&[name]),
            api(snapshot()),
        ];
        if step == "required-set" {
            let mut denied = branch_protection(&[name]);
            denied["exit"] = json!(1);
            denied["stderr"] = json!("read denied");
            steps.push(denied);
        } else {
            steps.push(branch_protection(&[name]));
            steps.push(
                json!({"prefix":["pr","merge"],"stdin":"","stdout":"enabled",
                "stderr":"denied","exit":1}),
            );
        }
        let host = Host::new(steps);
        assert_eq!(
            host.receipt(&args, b""),
            (
                69,
                format!(
                    "42\nPR_WATCH_RESULT pr=42 outcome=query-unavailable step={step} attempts=1 head_sha={HEAD}\n"
                )
            )
        );
        let calls = host.calls();
        assert_eq!(calls.len(), if step == "required-set" { 6 } else { 7 });
        assert_eq!(calls[3], calls[5]);
        assert_eq!(
            calls.iter().filter(|c| is_auto_merge_call(c)).count(),
            usize::from(step == "auto-merge")
        );
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn protected_receipt_uses_live_protection_and_reports_transport_separately() {
    let name = "chrono / collection";
    let protection = || branch_protection(&[name]);
    let terminal = |steps: Vec<Value>, expected: &str, code: i32, detail: &str| {
        let (got, line) = receipt_case("--protected-receipt", steps, expected, "10");
        assert_eq!(
            (got, line),
            (
                code,
                format!("PR_WATCH_RESULT pr=42 outcome={detail} head_sha={expected}\n")
            )
        );
    };
    terminal(
        vec![protection(), api(snapshot()), protection()],
        HEAD,
        0,
        "green",
    );
    terminal(
        vec![protection(), api(snapshot()), branch_protection(&["other"])],
        HEAD,
        69,
        "query-unavailable step=required-set attempts=1",
    );
    terminal(
        vec![branch_protection(&[])],
        HEAD,
        69,
        "query-unavailable step=required-set attempts=1",
    );
    terminal(
        vec![protection(), api(snapshot())],
        OTHER,
        4,
        &format!("stale observed_head={HEAD}"),
    );
    for state in ["FAILURE", "NEUTRAL", "SKIPPED"] {
        let mut failed = snapshot();
        failed["data"]["repository"]["object"]["statusCheckRollup"]["contexts"]["nodes"][0]["conclusion"] =
            json!(state);
        terminal(
            vec![protection(), api(failed)],
            HEAD,
            1,
            &format!("red check={name} state={state}"),
        );
    }
    let mut closed = snapshot();
    closed["data"]["repository"]["pullRequest"]["state"] = json!("CLOSED");
    terminal(vec![protection(), api(closed)], HEAD, 4, "closed");
    let mut conflict = snapshot();
    conflict["data"]["repository"]["pullRequest"]["mergeable"] = json!("CONFLICTING");
    terminal(
        vec![protection(), api(conflict)],
        HEAD,
        1,
        "red check=mergeability state=CONFLICTING",
    );
    terminal(
        vec![protection(), api(pending())],
        HEAD,
        124,
        "timeout pending=1 missing=0",
    );
    terminal(
        vec![branch_protection(&["missing"]), api(snapshot())],
        HEAD,
        124,
        "timeout pending=0 missing=1",
    );
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn legacy_receipt_accepts_neutral_and_skipped_and_confirms_the_required_set() {
    let name = "chrono / collection";
    for state in ["NEUTRAL", "SKIPPED"] {
        let mut response = snapshot();
        response["data"]["repository"]["object"]["statusCheckRollup"]["contexts"]["nodes"][0]["conclusion"] =
            json!(state);
        for (last, code, outcome) in [(name, 0, "green"), ("changed", 69, "query-unavailable")] {
            let steps = vec![
                branch_protection(&[name]),
                api(response.clone()),
                branch_protection(&[last]),
            ];
            let (exit, receipt) = receipt_case("--legacy-receipt", steps, HEAD, "10");
            assert_eq!(exit, code);
            assert!(receipt.contains(&format!("outcome={outcome}")));
        }
        let other = "independent";
        let missing = vec![branch_protection(&[other, name]), api(response.clone())];
        let (exit, receipt) = receipt_case("--legacy-receipt", missing, HEAD, "10");
        assert_eq!(exit, 124);
        assert!(receipt.contains("outcome=timeout pending=0 missing=1"));
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn legacy_wait_rechecks_a_mismatched_head_under_the_original_deadline() {
    let name = "chrono / collection";
    let mut old = snapshot();
    let pr = &mut old["data"]["repository"]["pullRequest"];
    pr["headRefOid"] = json!(OTHER);
    pr["headRef"]["target"]["oid"] = json!(OTHER);
    let fake_push = json!({"repository":{"full_name":"example/host"},
        "ref":"refs/heads/integration/change","before":OTHER,"after":HEAD});
    let args = [
        "pr-watch",
        "--legacy-receipt",
        "--pr",
        "42",
        "--head-sha",
        HEAD,
    ];
    for (initial, second) in [(old.clone(), pending()), (pending(), old.clone())] {
        let host = Host::for_wait(vec![
            branch_protection(&[name]),
            api(initial),
            api(second),
            api(snapshot()),
            branch_protection(&[name]),
        ]);
        assert_eq!(
            host.receipt(&args, format!("{fake_push}\n").as_bytes()),
            (
                0,
                format!("PR_WATCH_RESULT pr=42 outcome=green head_sha={HEAD}\n")
            )
        );
        assert_eq!(host.calls().len(), 5);
        assert_eq!(host.waits(), [(2, INTERVAL), (3, INTERVAL)]);
    }
    let host = Host::new(vec![branch_protection(&[name]), api(pending()), api(old)]);
    let mut bounded = args.to_vec();
    bounded.extend(["--timeout-seconds", "70"]);
    assert_eq!(
        host.receipt(&bounded, b""),
        (
            124,
            format!(
                "PR_WATCH_RESULT pr=42 outcome=timeout observed_head={OTHER} head_sha={HEAD}\n"
            )
        )
    );
    assert_eq!(host.calls().len(), 3);
    assert_deadline(&host, &[2], 3);
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn status_passes_only_for_the_bound_head_and_required_success() {
    let h = Host::new(vec![api(snapshot())]);
    let (code, r) = h.status();
    assert_eq!(code, 0);
    assert_eq!(r["outcome"], "passed");
    assert_eq!(r["expected_head"], HEAD);
    assert_eq!(r["observed_head"], HEAD);
    assert_eq!(r["checks"][0]["state"], "SUCCESS");
    assert_eq!(h.calls().len(), 1);
    assert_eq!(r["receipts"][0]["exit_code"], 0);
    assert!(r["receipts"][0].get("environment").is_none());
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn status_can_bind_an_integration_base_with_the_registered_checks() {
    let target = "integration/topic";
    let args = [
        "pr-status",
        "--pr",
        "42",
        "--head-sha",
        HEAD,
        "--base",
        target,
    ];
    let mut response = snapshot();
    response["data"]["repository"]["pullRequest"]["baseRefName"] = json!(target);
    let watch = Host::new(vec![api(response.clone())]);
    let mut watch_args = args;
    watch_args[0] = "pr-watch";
    let (code, result) = watch.run(&watch_args);
    assert_eq!(code, 0, "{result}");
    assert_eq!(result["base"], target);
    assert_eq!(watch.calls().len(), 1);
    let mut stale = response.clone();
    let pull = &mut stale["data"]["repository"]["pullRequest"];
    pull["headRefOid"] = json!(OTHER);
    pull["headRef"]["target"]["oid"] = json!(OTHER);
    let mut failed = response.clone();
    failed["data"]["repository"]["object"]["statusCheckRollup"]["contexts"]["nodes"][0]["conclusion"] =
        json!("FAILURE");
    let mut missing = response.clone();
    missing["data"]["repository"]["object"]["statusCheckRollup"] = Value::Null;
    let host = Host::new(vec![
        api(response.clone()),
        api(response),
        api(snapshot()),
        api(stale),
        api(failed),
        api(missing),
    ]);
    let (code, result) = host.run(&args);
    assert_eq!((code, result["outcome"].as_str()), (0, Some("passed")));
    assert_eq!(result["base"], target);
    assert_eq!(result["checks"][0]["name"], "chrono / collection");
    assert_eq!(host.status().0, 2);
    assert_eq!(host.run(&args).0, 2);
    for (code, outcome) in [(4, "stale"), (1, "failed"), (3, "pending")] {
        let (actual_code, result) = host.run(&args);
        assert_eq!(
            (actual_code, result["outcome"].as_str()),
            (code, Some(outcome))
        );
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn a_third_required_failure_cannot_be_omitted_from_the_outcome() {
    let mut reply = snapshot();
    let rows = reply
        .pointer_mut(CONTEXT_NODES)
        .unwrap()
        .as_array_mut()
        .unwrap();
    for (name, state) in [("audit", "ERROR"), ("release", "SUCCESS")] {
        rows.push(json!({
            "__typename":"StatusContext","context":name,"state":state,"commit":{"oid":HEAD}
        }));
    }
    let host = Host::new(vec![api(reply)]);
    let mut config: Value = serde_json::from_slice(
        &fs::read(host.root.path().join(".chrono-harness/pr.json")).unwrap(),
    )
    .unwrap();
    config["required_checks"] = json!(["release", "chrono / collection", "audit"]);
    host.write_config(config);
    let (exit, result) = host.status();
    assert_eq!(host.calls().len(), 1);
    assert_eq!((exit, result["outcome"].as_str()), (1, Some("failed")));
    assert_eq!(
        result["checks"],
        json!([
            {"name":"release","state":"SUCCESS"},
            {"name":"chrono / collection","state":"SUCCESS"},
            {"name":"audit","state":"ERROR"}
        ])
    );
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn a_missing_check_cannot_hide_a_later_failure_from_the_receipt() {
    let mut reply = snapshot();
    reply.pointer_mut(CONTEXT_NODES).unwrap()[0]["conclusion"] = json!("FAILURE");
    let name = "chrono / collection";
    let (code, line) = receipt_case(
        "--protected-receipt",
        vec![branch_protection(&["absent", name]), api(reply)],
        HEAD,
        "10",
    );
    assert_eq!(code, 1, "{line}");
    assert_eq!(
        line,
        format!("PR_WATCH_RESULT pr=42 outcome=red check={name} state=FAILURE head_sha={HEAD}\n")
    );
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn failure_skipped_and_missing_checks_cannot_pass() {
    for state in [
        "FAILURE",
        "CANCELLED",
        "TIMED_OUT",
        "ACTION_REQUIRED",
        "STARTUP_FAILURE",
        "STALE",
        "NEUTRAL",
        "SKIPPED",
    ] {
        let mut s = snapshot();
        s["data"]["repository"]["object"]["statusCheckRollup"]["contexts"]["nodes"][0]["conclusion"] =
            json!(state);
        let (code, r) = Host::new(vec![api(s)]).status();
        assert_eq!(code, 1, "{state}: {r}");
        assert_eq!(r["outcome"], "failed");
    }
    let mut s = snapshot();
    s["data"]["repository"]["object"]["statusCheckRollup"] = Value::Null;
    let (code, r) = Host::new(vec![api(s)]).status();
    assert_eq!(code, 3);
    assert_eq!(r["checks"][0]["state"], "MISSING");
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn stale_and_closed_are_distinct_from_check_failure() {
    let mut s = snapshot();
    s["data"]["repository"]["pullRequest"]["headRefOid"] = json!(OTHER);
    s["data"]["repository"]["pullRequest"]["headRef"]["target"]["oid"] = json!(OTHER);
    let (code, r) = Host::new(vec![api(s)]).status();
    assert_eq!(code, 4);
    assert_eq!(r["outcome"], "stale");
    let mut s = snapshot();
    s["data"]["repository"]["pullRequest"]["state"] = json!("CLOSED");
    let (code, r) = Host::new(vec![api(s)]).status();
    assert_eq!(code, 1);
    assert_eq!(r["outcome"], "closed");
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn rejects_incomplete_or_ambiguous_remote_facts() {
    for pointer in [
        "/data/repository/nameWithOwner",
        "/data/repository/pullRequest/number",
        "/data/repository/object/oid",
        "/data/repository/pullRequest/baseRefName",
        "/data/repository/pullRequest/headRepository/nameWithOwner",
    ] {
        let mut s = snapshot();
        *s.pointer_mut(pointer).unwrap() = json!("wrong");
        let (code, _) = Host::new(vec![api(s)]).status();
        assert_eq!(code, 2, "{pointer}");
    }
    for pointer in [
        "/data/repository/object/statusCheckRollup/contexts/pageInfo/hasNextPage",
        "/data/repository/object/statusCheckRollup/contexts/nodes/0/checkSuite/checkRuns/pageInfo/hasNextPage",
    ] {
        let mut s = snapshot();
        *s.pointer_mut(pointer).unwrap() = json!(true);
        assert_eq!(Host::new(vec![api(s)]).status().0, 2);
    }
    let mut s = snapshot();
    let nodes = s["data"]["repository"]["object"]["statusCheckRollup"]["contexts"]["nodes"]
        .as_array_mut()
        .unwrap();
    nodes.push(nodes[0].clone());
    assert_eq!(Host::new(vec![api(s)]).status().0, 2);
    let mut s = snapshot();
    s["errors"] = json!([{"message":"partial result"}]);
    assert_eq!(Host::new(vec![api(s)]).status().0, 2);
}

#[cfg(not(verus_keep_ghost))]
fn check_snapshot_decoding(command: &str) {
    let check = |raw: Value, reason: Option<&str>| {
        let mut steps = match command {
            "pr-open" => vec![resolve(), list(json!([{"number":42}]))],
            _ => Vec::new(),
        };
        steps.push(api(raw));
        let count = steps.len();
        let host = Host::new(steps);
        let (code, result) = match command {
            "pr-open" => host.run(&open_args()),
            "pr-watch" => host.watch(&WATCH, b""),
            _ => host.status(),
        };
        if let Some(error) = reason {
            assert_eq!(
                (code, result["outcome"].as_str()),
                (2, Some("unknown")),
                "{result}"
            );
            assert_eq!(result["error"], error, "{result}");
            assert_eq!(result["checks"], json!([]));
        } else {
            let success = if command == "pr-open" {
                "existing"
            } else {
                "passed"
            };
            assert_eq!(
                (code, result["outcome"].as_str()),
                (0, Some(success)),
                "{result}"
            );
            assert_eq!(result["observed_head"], HEAD);
        }
        let calls = host.calls();
        assert_eq!(
            (calls.len(), result["receipts"].as_array().unwrap().len()),
            (count, count)
        );
        assert!(calls.iter().all(|c| c["stdin"] == ""));
        assert!(calls[count - 1]["args"].as_array().unwrap().ends_with(&[
            json!("-F"),
            json!("number=42"),
            json!("-f"),
            json!(format!("head={HEAD}")),
        ]));
        if command == "pr-watch" {
            assert!(host.waits().is_empty());
        }
    };

    let rejected = "GitHub returned errors or a different repository";
    for errors in [Value::Null, json!([]), json!(false)] {
        let mut raw = snapshot();
        raw["errors"] = errors.clone();
        check(raw, errors.is_boolean().then_some(rejected));
    }
    let mut raw = snapshot();
    let repo = &mut raw["data"]["repository"];
    repo["nameWithOwner"] = json!("example/other");
    check(raw.clone(), Some(rejected));
    raw["data"]["repository"]["nameWithOwner"] = json!(false);
    check(
        raw.clone(),
        Some("invalid remote field /data/repository/nameWithOwner"),
    );
    raw["errors"] = json!([{}]);
    check(raw, Some(rejected));

    // The requested number gates the base read. An invalid recorded head
    // cannot borrow the validity of either the recorded base or the live tip.
    let mismatch = "PR number, base or head repository mismatch";
    let mut different = snapshot();
    let pr = &mut different["data"]["repository"]["pullRequest"];
    pr["number"] = json!(43);
    pr["baseRefName"] = Value::Null;
    check(different, Some(mismatch));
    let mut bad_head = snapshot();
    bad_head["data"]["repository"]["pullRequest"]["headRefOid"] = json!("bad");
    check(bad_head, Some("invalid PR head SHA"));

    // Add failures from last to first, keeping every later failure in place.
    // Both recorded base fields must be present before their joint validation.
    let mut mixed = snapshot();
    for (path, value, reason) in [
        ("/url", Value::Null, "invalid remote field /url"),
        (
            "/baseRef/target/oid",
            json!("bad"),
            "invalid live branch SHA",
        ),
        ("/state", json!("open"), "unknown PR state"),
        ("/state", Value::Null, "invalid remote field /state"),
        ("/headRefOid", json!("bad"), "invalid PR head SHA"),
        ("/headRefOid", json!(0), "invalid remote field /headRefOid"),
        (
            "/mergeable",
            json!("Y"),
            "invalid PR base SHA or mergeability",
        ),
        (
            "/baseRefOid",
            json!("bad"),
            "invalid PR base SHA or mergeability",
        ),
        ("/mergeable", Value::Null, "invalid remote field /mergeable"),
        (
            "/baseRefOid",
            Value::Null,
            "invalid remote field /baseRefOid",
        ),
        (
            "/headRepository/nameWithOwner",
            json!("owner/"),
            "invalid PR head repository",
        ),
        (
            "/headRepository/nameWithOwner",
            Value::Null,
            "invalid remote field /headRepository/nameWithOwner",
        ),
        ("/baseRefName", json!("main"), mismatch),
        (
            "/baseRefName",
            Value::Null,
            "invalid remote field /baseRefName",
        ),
        ("/number", json!("42"), mismatch),
    ] {
        *mixed["data"]["repository"]["pullRequest"]
            .pointer_mut(path)
            .unwrap() = value;
        check(mixed.clone(), Some(reason));
    }

    // Each earlier error must win even when later fields are also malformed.
    let mut raw = snapshot();
    for (key, value, reason) in [
        ("isDraft", json!("false"), "invalid draft state"),
        (
            "headRefName",
            Value::Null,
            "invalid remote field /headRefName",
        ),
        (
            "autoMergeRequest",
            json!({"enabledAt":"  "}),
            "invalid auto-merge request state",
        ),
        (
            "mergeCommit",
            json!({"oid":HEAD}),
            "unmerged PR has a merge commit",
        ),
        (
            "url",
            json!("https://github.com/example/host/pull/43"),
            "PR URL mismatch (only github.com is supported)",
        ),
        ("url", Value::Null, "invalid remote field /url"),
    ] {
        raw["data"]["repository"]["pullRequest"][key] = value;
        check(raw.clone(), Some(reason));
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn status_checks_the_envelope_and_snapshot_error_order() {
    check_snapshot_decoding("pr-status");
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn watch_rejects_invalid_snapshots_before_waiting() {
    check_snapshot_decoding("pr-watch");
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn open_rejects_invalid_snapshots_on_reuse() {
    check_snapshot_decoding("pr-open");
}

#[cfg(not(verus_keep_ghost))]
fn context_pages() -> (Value, Value) {
    let path = "/data/repository/object/statusCheckRollup/contexts";
    let mut first = snapshot();
    first.pointer_mut(path).unwrap()["totalCount"] = json!(2);
    first.pointer_mut(path).unwrap()["pageInfo"] = json!({"hasNextPage":true,"endCursor":"c1"});
    let mut last = first.clone();
    *last.pointer_mut(path).unwrap() = json!({
        "totalCount":2, "pageInfo":{"hasNextPage":false}, "nodes":[{
            "__typename":"StatusContext", "context":"optional", "state":"SUCCESS",
            "commit":{"oid":HEAD}
        }]
    });
    (first, last)
}

#[cfg(not(verus_keep_ghost))]
fn context_continuation(command: &str) {
    let (first, last) = context_pages();
    let check = |page: Value, auto: bool, reason: Option<&str>| {
        let mut steps = if command == "pr-open" {
            vec![resolve(), list(json!([{"number":42}]))]
        } else {
            Vec::new()
        };
        steps.extend([api(first.clone()), api(page)]);
        let count = steps.len();
        let host = Host::new(steps);
        let (code, result) = match command {
            "pr-open" => {
                let mut args = open_args();
                if auto {
                    args.push("--auto-merge");
                }
                host.run(&args)
            }
            "pr-watch" => host.watch(&WATCH, b""),
            _ => host.status(),
        };
        if let Some(error) = reason {
            assert_eq!(
                (code, result["outcome"].as_str()),
                (2, Some("unknown")),
                "{result}"
            );
            assert_eq!(result["error"], error, "{result}");
            assert_eq!(result["checks"], json!([]));
        } else {
            let outcome = if command == "pr-open" {
                "existing"
            } else {
                "passed"
            };
            assert_eq!(
                (code, result["outcome"].as_str()),
                (0, Some(outcome)),
                "{result}"
            );
            assert_eq!(
                result["checks"],
                json!([{"name":"chrono / collection","state":"SUCCESS"}])
            );
        }
        let calls = host.calls();
        assert_eq!(
            (calls.len(), result["receipts"].as_array().unwrap().len()),
            (count, count)
        );
        assert!(calls.iter().all(|c| c["stdin"] == ""));
        assert!(calls[count - 1]["args"].as_array().unwrap().ends_with(&[
            json!("-F"),
            json!("number=42"),
            json!("-f"),
            json!(format!("head={HEAD}")),
            json!("-f"),
            json!("cursor=c1")
        ]));
        if command == "pr-watch" {
            assert!(host.waits().is_empty());
        }
    };

    let mut malformed = last.clone();
    malformed["data"]["repository"]["object"]["statusCheckRollup"] = json!(false);
    check(malformed, false, Some("check page count changed"));

    let mismatch = "check continuation identity mismatch";
    let mut typed = last.clone();
    typed["data"]["repository"]["pullRequest"]["number"] = json!("42");
    check(typed, false, Some(mismatch));

    // Only the rollup on the checked commit can supply the continuation.
    let mut sibling = last.clone();
    let obj = &mut sibling["data"]["repository"]["object"];
    obj["contexts"] = obj["statusCheckRollup"]["contexts"].clone();
    obj["statusCheckRollup"]["contexts"]["nodes"] = Value::Null;
    check(sibling, false, Some("invalid check page nodes"));
    let mut valid = last.clone();
    valid["data"]["repository"]["object"]["contexts"] = json!({"totalCount":0});
    check(valid, false, None);

    // Ordinary reads do not require a second live PR. Auto-merge does,
    // and source drift must precede a simultaneous eligibility change.
    let mut changed = last.clone();
    changed["data"]["repository"]["pullRequest"]["headRefName"] = json!("integration/other");
    check(changed.clone(), false, None);
    if command == "pr-open" {
        let branch = "check continuation PR branch mismatch";
        changed["data"]["repository"]["pullRequest"]["isDraft"] = json!(true);
        check(changed, true, Some(branch));
        for (field, value) in [
            ("/state", json!("CLOSED")),
            ("/headRepository/nameWithOwner", json!("elsewhere/fork")),
            ("/headRef/target/oid", json!(OTHER)),
        ] {
            let mut page = last.clone();
            *page["data"]["repository"]["pullRequest"]
                .pointer_mut(field)
                .unwrap() = value;
            check(page, true, Some(branch));
        }
        let mut broken = last.clone();
        let pr = &mut broken["data"]["repository"]["pullRequest"];
        pr["number"] = json!(41);
        pr["isDraft"] = Value::Null;
        check(broken.clone(), true, Some(mismatch));
        broken["data"]["repository"]["pullRequest"]["number"] = json!(42);
        check(broken, true, Some("invalid draft state"));

        // The continuation identity is intact. Only auto-merge requires
        // another live PR decode, before comparing its draft eligibility.
        let mut page = last.clone();
        let pr = &mut page["data"]["repository"]["pullRequest"];
        pr["baseRefOid"] = json!("bad");
        pr["mergeable"] = Value::Null;
        pr["isDraft"] = json!(true);
        check(page.clone(), false, None);
        check(page, true, Some("invalid remote field /mergeable"));
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn status_uses_the_checked_context_page() {
    context_continuation("pr-status");
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn watch_uses_the_checked_context_page_without_waiting() {
    context_continuation("pr-watch");
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn open_uses_the_checked_context_page_and_rechecks_eligibility() {
    context_continuation("pr-open");
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn terminal_heads_precede_closed_conflict_and_check_reads() {
    for (state, head, code, outcome) in [
        ("CLOSED", OTHER, 4, "stale"),
        ("CLOSED", HEAD, 1, "closed"),
        ("OPEN", OTHER, 4, "stale"),
        ("OPEN", HEAD, 1, "conflict"),
    ] {
        for broken in [false, true] {
            let (mut raw, last) = context_pages();
            let repo = &mut raw["data"]["repository"];
            let pr = &mut repo["pullRequest"];
            pr["state"] = json!(state);
            pr["headRefOid"] = json!(head);
            pr["headRef"]["target"]["oid"] = json!(head);
            pr["mergeable"] = json!("CONFLICTING");
            if broken {
                repo["object"] = Value::Null;
            }
            let host = Host::new(vec![api(raw), api(last)]);
            let (exit, result) = host.status();
            assert_eq!(
                (exit, result["outcome"].as_str()),
                (code, Some(outcome)),
                "{result}"
            );
            assert_eq!(result["pr"], 42);
            assert_eq!(result["pr_state"], state);
            assert_eq!(result["expected_head"], HEAD);
            assert_eq!(result["observed_head"], head);
            assert_eq!(result["mergeable"], "CONFLICTING");
            assert_eq!(result["checks"], json!([]));
            assert_eq!(
                (
                    host.calls().len(),
                    result["receipts"].as_array().unwrap().len()
                ),
                (1, 1)
            );
        }
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn commit_errors_win_over_missing_rollup_even_with_allowed_conflict() {
    for (oid, error) in [
        (Value::Null, "invalid remote field /oid"),
        (json!(OTHER), "check commit does not match expected head"),
    ] {
        for allow in [false, true] {
            let mut raw = snapshot();
            let repo = &mut raw["data"]["repository"];
            repo["object"] = json!({"oid":oid});
            if allow {
                repo["pullRequest"]["mergeable"] = json!("CONFLICTING");
            }
            let host = Host::new(vec![api(raw)]);
            let (code, result) = if allow {
                host.run(&[
                    "pr-status",
                    "--pr",
                    "42",
                    "--head-sha",
                    HEAD,
                    "--allow-conflict",
                ])
            } else {
                host.status()
            };
            assert_eq!(
                (code, result["outcome"].as_str()),
                (2, Some("unknown")),
                "{result}"
            );
            assert_eq!(result["error"], error);
            assert_eq!(result["checks"], json!([]));
            assert_eq!(
                (
                    host.calls().len(),
                    result["receipts"].as_array().unwrap().len()
                ),
                (1, 1)
            );
        }
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn absent_malformed_and_null_rollups_have_distinct_results() {
    for (object, code, outcome, error) in [
        (
            json!({"oid":HEAD}),
            2,
            "unknown",
            Some("missing check rollup field"),
        ),
        (
            json!({"oid":HEAD,"statusCheckRollup":false}),
            2,
            "unknown",
            Some("invalid check page nodes"),
        ),
        (
            json!({"oid":HEAD,"statusCheckRollup":null}),
            3,
            "pending",
            None,
        ),
    ] {
        let mut raw = snapshot();
        raw["data"]["repository"]["object"] = object;
        let host = Host::new(vec![api(raw)]);
        let (exit, result) = host.status();
        assert_eq!(
            (exit, result["outcome"].as_str()),
            (code, Some(outcome)),
            "{result}"
        );
        assert_eq!(result["error"].as_str(), error);
        if error.is_some() {
            assert_eq!(result["checks"], json!([]));
        } else {
            assert_eq!(
                result["checks"],
                json!([{"name":"chrono / collection","state":"MISSING"}])
            );
        }
        let calls = host.calls();
        assert_eq!(
            (calls.len(), result["receipts"].as_array().unwrap().len()),
            (1, 1)
        );
        assert_eq!(calls[0]["stdin"], "");
        assert!(
            calls[0]["args"]
                .as_array()
                .unwrap()
                .ends_with(&[json!("-f"), json!(format!("head={HEAD}"))])
        );
    }
}

#[cfg(not(verus_keep_ghost))]
fn suite_continuation(command: &str) {
    let mut first = snapshot();
    let rows = first
        .pointer_mut(CONTEXT_NODES)
        .unwrap()
        .as_array_mut()
        .unwrap();
    let suite = &mut rows[0]["checkSuite"];
    suite["id"] = json!("suite-200");
    suite["checkRuns"] = json!({"totalCount":2,"nodes":[{"databaseId":100}],
        "pageInfo":{"hasNextPage":true,"endCursor":"s1"}});
    let mut other = rows[0].clone();
    other["databaseId"] = json!(101);
    other["name"] = json!("optional");
    rows.push(other);
    let tail = json!({"data":{"repository":{"nameWithOwner":"example/host"},
        "node":{"id":"suite-200","databaseId":200,"app":{"databaseId":123},"workflowRun":null,
            "commit":{"oid":HEAD,"repository":{"nameWithOwner":"example/host"}},
            "checkRuns":{"totalCount":2,"pageInfo":{"hasNextPage":false},"nodes":[{"databaseId":101}]}}}});
    let check = |page: Value, reason: Option<&str>| {
        let mut steps = if command == "pr-open" {
            vec![resolve(), list(json!([{"number":42}]))]
        } else {
            Vec::new()
        };
        steps.extend([api(first.clone()), api(page)]);
        let count = steps.len();
        let host = Host::new(steps);
        let (exit, result) = match command {
            "pr-open" => host.run(&open_args()),
            "pr-watch" => host.watch(&WATCH, b""),
            _ => host.status(),
        };
        if let Some(reason) = reason {
            assert_eq!(
                (exit, result["outcome"].as_str()),
                (2, Some("unknown")),
                "{result}"
            );
            assert_eq!(result["error"], reason, "{result}");
            assert_eq!(result["checks"], json!([]));
        } else {
            let outcome = if command == "pr-open" {
                "existing"
            } else {
                "passed"
            };
            assert_eq!(
                (exit, result["outcome"].as_str()),
                (0, Some(outcome)),
                "{result}"
            );
            assert_eq!(
                result["checks"],
                json!([{"name":"chrono / collection","state":"SUCCESS"}])
            );
        }
        let calls = host.calls();
        assert_eq!(
            (calls.len(), result["receipts"].as_array().unwrap().len()),
            (count, count)
        );
        assert!(calls.iter().all(|call| call["stdin"] == ""));
        assert!(calls[count - 1]["args"].as_array().unwrap().ends_with(&[
            json!("-f"),
            json!("suite=suite-200"),
            json!("-f"),
            json!("cursor=s1")
        ]));
        if command == "pr-watch" {
            assert!(host.waits().is_empty());
        }
    };

    // A matching outer repository cannot authenticate the commit of the node.
    let mismatch = "check suite continuation identity mismatch";
    let mut wrong = tail.clone();
    wrong["data"]["node"]["commit"]["repository"]["nameWithOwner"] = json!("other/host");
    check(wrong, Some(mismatch));
    let mut typed = tail.clone();
    typed["data"]["node"]["databaseId"] = json!("200");
    check(typed, Some(mismatch));

    // Only the validated node can supply members, even with a plausible sibling.
    let mut sibling = tail.clone();
    sibling["data"]["checkRuns"] = tail["data"]["node"]["checkRuns"].clone();
    sibling["data"]["node"]["checkRuns"]["nodes"][0]["databaseId"] = json!(999);
    check(
        sibling.clone(),
        Some("latest check missing from complete rollup"),
    );
    sibling["data"]["checkRuns"]["nodes"] = Value::Null;
    sibling["data"]["node"]["checkRuns"] = tail["data"]["node"]["checkRuns"].clone();
    check(sibling, None);

    // Preserve the first error when later fields are also invalid.
    if command == "pr-status" {
        let mut broken = tail;
        for (pointer, value, reason) in [
            ("/checkRuns", Value::Null, "check page count changed"),
            (
                "/commit/repository/nameWithOwner",
                json!(1),
                "invalid remote field /commit/repository/nameWithOwner",
            ),
            ("/commit/oid", json!(OTHER), mismatch),
            (
                "/commit/oid",
                Value::Null,
                "invalid remote field /commit/oid",
            ),
            ("/id", json!("other-suite"), mismatch),
            ("/id", Value::Null, "invalid remote field /id"),
            (
                "/workflowRun",
                json!({"event":"push"}),
                "check suite origin changed",
            ),
        ] {
            *broken["data"]["node"].pointer_mut(pointer).unwrap() = value;
            check(broken.clone(), Some(reason));
        }
        broken["data"]["node"]["workflowRun"] = Value::Null;
        broken["data"]["node"]["app"]["databaseId"] = json!("123");
        check(broken, Some("check suite origin changed"));
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn status_binds_suite_continuations_and_first_error() {
    suite_continuation("pr-status");
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn watch_binds_suite_continuations_before_waiting() {
    suite_continuation("pr-watch");
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn open_binds_suite_continuations_on_reuse() {
    suite_continuation("pr-open");
}

#[cfg(not(verus_keep_ghost))]
fn check_page_metadata(command: &str) {
    let path = "/data/repository/object/statusCheckRollup/contexts";
    let check = |first: Value, tail: Option<Value>, expected: Option<&str>| {
        let mut steps = if command == "pr-open" {
            vec![resolve(), list(json!([{"number":42}]))]
        } else {
            Vec::new()
        };
        let start = steps.len();
        steps.push(api(first));
        if let Some(last) = tail {
            steps.push(api(last));
        }
        let count = steps.len();
        let host = Host::new(steps);
        let (exit, result) = match command {
            "pr-open" => host.run(&open_args()),
            "pr-watch" => host.watch(&WATCH, b""),
            _ => host.status(),
        };
        if let Some(reason) = expected {
            assert_eq!(
                (exit, result["outcome"].as_str()),
                (2, Some("unknown")),
                "{result}"
            );
            assert_eq!(result["error"], reason, "{result}");
            assert_eq!(result["checks"], json!([]));
        } else {
            let outcome = if command == "pr-open" {
                "existing"
            } else {
                "passed"
            };
            assert_eq!(
                (exit, result["outcome"].as_str()),
                (0, Some(outcome)),
                "{result}"
            );
            assert_eq!(result["checks"][0]["state"], "SUCCESS");
        }
        let calls = host.calls();
        assert_eq!(calls.len(), count, "{result}");
        assert_eq!(result["receipts"].as_array().unwrap().len(), count);
        assert!(calls.iter().all(|call| call["stdin"] == ""));
        if count > start + 1 {
            assert!(calls[start + 1]["args"].as_array().unwrap().ends_with(&[
                json!("-f"),
                json!(format!("head={HEAD}")),
                json!("-f"),
                json!("cursor=c1")
            ]));
        }
        if command == "pr-watch" {
            assert!(host.waits().is_empty());
        }
    };

    // A string spelling false cannot make a page complete. Rows win
    // on the outer connection, but the suite needs a valid flag first.
    let incomplete = "missing or truncated check page; complete facts required";
    let missing = "missing check page information";
    for (key, flag_error, both_error) in [
        (
            "/data/repository/object/statusCheckRollup/contexts/nodes/0/checkSuite/checkRuns",
            incomplete,
            incomplete,
        ),
        (path, missing, "invalid check page nodes"),
    ] {
        let mut raw = snapshot();
        raw.pointer_mut(key).unwrap()["pageInfo"]["hasNextPage"] = json!("false");
        check(raw.clone(), None, Some(flag_error));
        raw.pointer_mut(key).unwrap()["nodes"] = Value::Null;
        check(raw, None, Some(both_error));
    }
    let (first, mut last) = context_pages();
    check(first.clone(), Some(last.clone()), None);
    last.pointer_mut(path).unwrap()["pageInfo"]["hasNextPage"] = json!("false");
    check(first.clone(), Some(last.clone()), Some(missing));
    last.pointer_mut(path).unwrap()["totalCount"] = json!(2.0);
    check(first, Some(last), Some("check page count changed"));
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn status_rejects_text_page_flags() {
    check_page_metadata("pr-status");
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn watch_rejects_text_page_flags_without_waiting() {
    check_page_metadata("pr-watch");
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn open_rejects_text_page_flags_on_reuse() {
    check_page_metadata("pr-open");
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn a_single_check_page_validates_present_counts_after_nodes_and_page_info() {
    let path = "/data/repository/object/statusCheckRollup/contexts";
    for count in [Value::Null, json!("1"), json!(2), json!(1)] {
        let mut value = snapshot();
        value.pointer_mut(path).unwrap()["totalCount"] = count.clone();
        let host = Host::new(vec![api(value)]);
        let (code, result) = host.status();
        if count == 1 {
            assert_eq!((code, result["outcome"].as_str()), (0, Some("passed")));
        } else {
            assert_eq!((code, result["outcome"].as_str()), (2, Some("unknown")));
            assert_eq!(result["error"], "incomplete check page");
            assert_eq!(result["checks"], json!([]));
        }
        assert_eq!(
            (
                host.calls().len(),
                result["receipts"].as_array().unwrap().len()
            ),
            (1, 1)
        );
    }
    for (nodes, reason) in [
        (Value::Null, "invalid check page nodes"),
        (json!([]), "missing check page information"),
    ] {
        let mut value = snapshot();
        *value.pointer_mut(path).unwrap() = json!({"nodes":nodes,"totalCount":false});
        let host = Host::new(vec![api(value)]);
        let (code, result) = host.status();
        assert_eq!((code, result["error"].as_str()), (2, Some(reason)));
        assert_eq!(host.calls().len(), 1);
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn a_nonadjacent_cursor_repeat_stops_before_another_read() {
    let path = "/data/repository/object/statusCheckRollup/contexts";
    let (mut first, mut last) = context_pages();
    for page in [&mut first, &mut last] {
        page.pointer_mut(path).unwrap()["totalCount"] = json!(4);
    }
    let page = |cursor: &str| {
        let mut value = last.clone();
        value.pointer_mut(path).unwrap()["pageInfo"] =
            json!({"hasNextPage":true,"endCursor":cursor});
        api(value)
    };
    for (key, reason) in [
        ("c1", Some("check page cursor did not advance")),
        ("", Some("check page cursor did not advance")),
        ("C1", None),
    ] {
        let host = Host::new(vec![
            api(first.clone()),
            page("游标"),
            page(key),
            api(last.clone()),
        ]);
        let (code, result) = host.status();
        let calls = host.calls();
        if let Some(reason) = reason {
            assert_eq!(
                (code, result["outcome"].as_str(), calls.len()),
                (2, Some("unknown"), 3)
            );
            assert_eq!(result["error"], reason);
            assert_eq!(result["checks"], json!([]));
        } else {
            assert_eq!(
                (code, result["outcome"].as_str(), calls.len()),
                (0, Some("passed"), 4)
            );
        }
        assert_eq!(result["receipts"].as_array().unwrap().len(), calls.len());
        for (call, cursor) in calls[1..].iter().zip(["c1", "游标", "C1"]) {
            assert!(
                call["args"]
                    .as_array()
                    .unwrap()
                    .ends_with(&[json!("-f"), json!(format!("cursor={cursor}"))])
            );
            assert_eq!(call["stdin"], "");
        }
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn a_short_tail_or_invalid_continuation_cannot_deliver_a_green_prefix() {
    let path = "/data/repository/object/statusCheckRollup/contexts";
    let (mut first, mut last) = context_pages();
    first.pointer_mut(path).unwrap()["totalCount"] = json!(3);
    last.pointer_mut(path).unwrap()["totalCount"] = json!(3);
    let valid = last.pointer(path).unwrap()["nodes"].clone();
    for (count, nodes, more, reason) in [
        (
            3,
            valid.clone(),
            json!(false),
            "incomplete check connection",
        ),
        (
            3,
            json!([valid[0], valid[0], valid[0]]),
            json!(false),
            "incomplete check connection",
        ),
        (
            3,
            json!([valid[0], valid[0]]),
            json!(true),
            "inconsistent check page count",
        ),
        (2, Value::Null, Value::Null, "check page count changed"),
        (3, Value::Null, Value::Null, "invalid check page nodes"),
        (3, json!([]), Value::Null, "empty check continuation"),
        (
            3,
            valid.clone(),
            Value::Null,
            "missing check page information",
        ),
    ] {
        let mut broken = last.clone();
        *broken.pointer_mut(path).unwrap() =
            json!({"totalCount":count,"nodes":nodes,"pageInfo":{"hasNextPage":more}});
        let host = Host::new(vec![api(first.clone()), api(broken)]);
        let (code, result) = host.status();
        assert_eq!(
            (code, result["outcome"].as_str()),
            (2, Some("unknown")),
            "{result}"
        );
        assert_eq!(result["error"], reason);
        assert_eq!(result["checks"], json!([]));
        assert_eq!(
            (
                host.calls().len(),
                result["receipts"].as_array().unwrap().len()
            ),
            (2, 2)
        );
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn three_context_and_suite_pages_deliver_the_last_required_failure() {
    let path = "/data/repository/object/statusCheckRollup/contexts";
    let context = |index: u64| {
        let mut value = snapshot();
        let connection = value.pointer_mut(path).unwrap();
        connection["totalCount"] = json!(3);
        connection["pageInfo"] = json!({"hasNextPage":index<2,"endCursor":format!("c{}",index+1)});
        let row = &mut connection["nodes"][0];
        row["databaseId"] = json!(100 + index);
        if index < 2 {
            row["name"] = json!(format!("optional-{index}"));
        } else {
            row["conclusion"] = json!("FAILURE");
        }
        row["checkSuite"]["id"] = json!("suite-200");
        row["checkSuite"]["checkRuns"] = json!({"totalCount":3,"nodes":[{"databaseId":100}],
            "pageInfo":{"hasNextPage":true,"endCursor":"s1"}});
        api(value)
    };
    let suite = |index: u64| {
        json!({"data":{"repository":{"nameWithOwner":"example/host"},
        "node":{"id":"suite-200","databaseId":200,"app":{"databaseId":123},"workflowRun":null,
            "commit":{"oid":HEAD,"repository":{"nameWithOwner":"example/host"}},
            "checkRuns":{"totalCount":3,"pageInfo":{"hasNextPage":index<2,"endCursor":format!("s{}",index+1)},
                "nodes":[{"databaseId":100+index}]}}}})
    };
    for broken in [false, true] {
        let mut tail = suite(2);
        if broken {
            let page = &mut tail["data"]["node"]["checkRuns"];
            page["totalCount"] = json!(4);
            page["nodes"] = Value::Null;
        }
        let host = Host::new(vec![
            context(0),
            context(1),
            context(2),
            api(suite(1)),
            api(tail),
        ]);
        let (code, result) = host.status();
        if broken {
            assert_eq!(
                (code, result["error"].as_str()),
                (2, Some("check page count changed"))
            );
            assert_eq!(result["checks"], json!([]));
        } else {
            assert_eq!(code, 1, "{result}");
            assert_eq!(
                result["checks"],
                json!([{"name":"chrono / collection","state":"FAILURE"}])
            );
        }
        let calls = host.calls();
        assert_eq!(
            (calls.len(), result["receipts"].as_array().unwrap().len()),
            (5, 5)
        );
        for (call, cursor) in calls[1..].iter().zip(["c1", "c2", "s1", "s2"]) {
            let args = call["args"].as_array().unwrap();
            let key = if cursor.starts_with('c') {
                format!("head={HEAD}")
            } else {
                "suite=suite-200".to_string()
            };
            assert!(args.ends_with(&[
                json!("-f"),
                json!(key),
                json!("-f"),
                json!(format!("cursor={cursor}"))
            ]));
            assert_eq!(call["stdin"], "");
        }
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn both_associations_must_identify_one_pr_before_trusting_a_push() {
    let raw = required_push_checks(&[(200, "chrono / collection", "SUCCESS")]);
    let host = Host::new(vec![api(raw.clone())]);
    assert_eq!((host.status().0, host.calls().len()), (0, 1));
    for path in [
        "/workflow/databaseId",
        "/databaseId",
        "/runAttempt",
        "/event",
    ] {
        let mut malformed = raw.clone();
        let run =
            &mut malformed.pointer_mut(CONTEXT_NODES).unwrap()[0]["checkSuite"]["workflowRun"];
        *run.pointer_mut(path).unwrap() = if path == "/event" {
            json!("")
        } else {
            json!(0)
        };
        malformed["data"]["repository"]["object"]["associatedPullRequests"]["totalCount"] =
            json!(2);
        let host = Host::new(vec![api(malformed)]);
        let (exit, result) = host.status();
        assert_eq!((exit, host.calls().len()), (2, 1), "{path}");
        assert_eq!(result["error"], "inconsistent Actions identity");
        assert_eq!(result["receipts"].as_array().unwrap().len(), 1);
    }
    for path in [
        "/data/repository/object/associatedPullRequests",
        "/data/repository/pullRequest/headRef/associatedPullRequests",
    ] {
        let one = raw.pointer(path).unwrap();
        let mut other = one["nodes"][0].clone();
        other["number"] = json!(43);
        for (field, value) in [
            ("/nodes/0/baseRefName", json!("other")),
            ("/nodes/0/headRefOid", json!(OTHER)),
            ("/nodes/0/number", json!(43)),
            ("/nodes/0/repository/nameWithOwner", json!("example/other")),
            ("/pageInfo/hasNextPage", json!(true)),
            ("/totalCount", json!(2)),
            ("/nodes", json!([one["nodes"][0], one["nodes"][0]])),
            ("/nodes", json!([one["nodes"][0], other])),
        ] {
            let mut changed = raw.clone();
            *changed
                .pointer_mut(path)
                .unwrap()
                .pointer_mut(field)
                .unwrap() = value;
            let host = Host::new(vec![api(changed)]);
            let (exit, result) = host.status();
            assert_eq!(
                (exit, result["outcome"].as_str()),
                (2, Some("unknown")),
                "{path}{field}"
            );
            assert_eq!(result["error"], "ambiguous Actions event");
            assert_eq!(
                (
                    host.calls().len(),
                    result["receipts"].as_array().unwrap().len()
                ),
                (1, 1)
            );
        }
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn a_fork_push_allows_only_an_explicitly_empty_commit_connection() {
    let name = "chrono / collection";
    let mut raw = required_push_checks(&[(200, name, "SUCCESS")]);
    raw["data"]["repository"]["pullRequest"]["headRepository"]["nameWithOwner"] =
        json!("contributor/host");
    let branch = "/data/repository/pullRequest/headRef/associatedPullRequests";
    let commit = "/data/repository/object/associatedPullRequests";
    let empty = json!({"totalCount":0,"pageInfo":{"hasNextPage":false},"nodes":[]});
    let check = |page: Value, error: Option<&str>| {
        let host = Host::new(vec![api(page)]);
        let (code, result) = host.status();
        if let Some(reason) = error {
            assert_eq!(
                (code, result["outcome"].as_str()),
                (2, Some("unknown")),
                "{result}"
            );
            assert_eq!(result["error"], reason, "{result}");
            assert_eq!(result["checks"], json!([]));
        } else {
            assert_eq!(
                (code, result["outcome"].as_str()),
                (0, Some("passed")),
                "{result}"
            );
            assert_eq!(
                result["checks"],
                json!([{"name": name, "state": "SUCCESS"}])
            );
        }
        let calls = host.calls();
        assert_eq!(
            (calls.len(), result["receipts"].as_array().unwrap().len()),
            (1, 1)
        );
        assert_eq!(calls[0]["stdin"], "");
        assert!(calls[0]["args"].as_array().unwrap().ends_with(&[
            json!("-F"),
            json!("number=42"),
            json!("-f"),
            json!(format!("head={HEAD}")),
        ]));
    };

    let ambiguous = Some("ambiguous Actions event");
    let mut text_number = raw.clone();
    text_number.pointer_mut(commit).unwrap()["nodes"][0]["number"] = json!("42");
    check(text_number, ambiguous);
    let mut reversed = raw.clone();
    *reversed.pointer_mut(branch).unwrap() = empty.clone();
    check(reversed, ambiguous);
    *raw.pointer_mut(commit).unwrap() = empty;
    check(raw.clone(), None);
    for (path, value) in [
        ("/nodes", Value::Null),
        ("/totalCount", json!("0")),
        ("/pageInfo/hasNextPage", json!("false")),
    ] {
        let mut changed = raw.clone();
        *changed
            .pointer_mut(commit)
            .unwrap()
            .pointer_mut(path)
            .unwrap() = value;
        check(changed, ambiguous);
    }
    // Changing the page flag's type must not turn an unreadable page into
    // a complete one. An invalid run is rejected before that ambiguity.
    let mut unreadable = raw.clone();
    unreadable.pointer_mut(branch).unwrap()["pageInfo"]["hasNextPage"] = json!("false");
    check(unreadable.clone(), ambiguous);
    unreadable.pointer_mut(CONTEXT_NODES).unwrap()[0]["checkSuite"]["workflowRun"]["runAttempt"] =
        json!(0);
    check(unreadable, Some("inconsistent Actions identity"));
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn context_page_drift_precedes_malformed_identity_and_stops_before_more_reads() {
    let (mut first, mut second) = context_pages();
    for value in [&mut first, &mut second] {
        let pr = &mut value["data"]["repository"]["pullRequest"];
        pr["createdAt"] = json!("2026-01-01T00:00:00Z");
        pr["potentialMergeCommit"] = json!({"oid":HEAD});
    }
    for drift in [
        "/object/associatedPullRequests/nodes/0/baseRefName",
        "/pullRequest/headRef/associatedPullRequests/nodes/0/headRefOid",
        "/pullRequest/potentialMergeCommit/oid",
        "/pullRequest/createdAt",
    ] {
        for missing in [false, true] {
            let mut next = second.clone();
            let repo = &mut next["data"]["repository"];
            *repo.pointer_mut(drift).unwrap() = json!(OTHER);
            if missing {
                repo["object"]["oid"] = Value::Null;
                repo["pullRequest"]["headRefOid"] = Value::Null;
            }
            let host = Host::new(vec![api(first.clone()), api(next)]);
            let (code, result) = host.status();
            assert_eq!(
                (code, result["outcome"].as_str()),
                (2, Some("unknown")),
                "{drift}"
            );
            assert_eq!(result["error"], "check continuation identity mismatch");
            assert_eq!(
                (
                    host.calls().len(),
                    result["receipts"].as_array().unwrap().len()
                ),
                (2, 2)
            );
        }
    }
    let mut denied = second.clone();
    denied["errors"] = json!([{"message":"page unavailable"}]);
    denied["data"]["repository"]["pullRequest"]["potentialMergeCommit"] = Value::Null;
    let host = Host::new(vec![
        api(first.clone()),
        api(denied.clone()),
        api(second.clone()),
    ]);
    let (code, result) = host.status();
    assert_eq!((code, result["outcome"].as_str()), (2, Some("unknown")));
    assert_eq!(
        result["error"],
        "GitHub returned errors or a different repository"
    );
    assert_eq!(
        (
            host.calls().len(),
            result["receipts"].as_array().unwrap().len()
        ),
        (2, 2)
    );
    assert_eq!(
        serde_json::from_value::<Vec<u8>>(result["receipts"][1]["stdout_bytes"].clone()).unwrap(),
        denied.to_string().as_bytes()
    );

    let mut middle = second.clone();
    let contexts = &mut middle["data"]["repository"]["object"]["statusCheckRollup"]["contexts"];
    contexts["pageInfo"] = json!({"hasNextPage":true,"endCursor":"c2"});
    contexts["totalCount"] = json!(3);
    for value in [&mut first, &mut second] {
        value["data"]["repository"]["object"]["statusCheckRollup"]["contexts"]["totalCount"] =
            json!(3);
    }
    for drift in [false, true] {
        let mut page = middle.clone();
        if drift {
            page["data"]["repository"]["pullRequest"]["potentialMergeCommit"] = Value::Null;
        }
        let host = Host::new(vec![api(first.clone()), api(page), api(second.clone())]);
        let (code, result) = host.status();
        if drift {
            assert_eq!(result["error"], "check continuation identity mismatch");
        }
        let calls = host.calls();
        assert_eq!(
            (code, calls.len()),
            if drift { (2, 2) } else { (0, 3) },
            "{result}"
        );
        assert_eq!(result["receipts"].as_array().unwrap().len(), calls.len());
        for (i, call) in calls.iter().enumerate().skip(1) {
            let args = call["args"].as_array().unwrap();
            assert_eq!(&args[..8], &calls[0]["args"].as_array().unwrap()[..8]);
            assert_eq!(
                &args[8..],
                json!([
                    "-F",
                    "number=42",
                    "-f",
                    format!("head={HEAD}"),
                    "-f",
                    format!("cursor=c{i}")
                ])
                .as_array()
                .unwrap()
            );
            assert_eq!(call["stdin"], "");
        }
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn status_binds_the_requested_base_on_every_context_page() {
    let (first, mut last) = context_pages();
    for (base, exit, outcome) in [("dev", 0, "passed"), ("other", 2, "unknown")] {
        last["data"]["repository"]["pullRequest"]["baseRefName"] = json!(base);
        let host = Host::new(vec![api(first.clone()), api(last.clone())]);
        let (code, result) = host.run(&[
            "pr-status",
            "--pr",
            "42",
            "--head-sha",
            HEAD,
            "--base",
            "dev",
        ]);
        let calls = host.calls();
        assert_eq!(calls.len(), 2);
        let args = calls[1]["args"].as_array().unwrap();
        for (kind, field) in [("-F", "number=42"), ("-f", "cursor=c1")] {
            assert!(args.windows(2).any(|w| w == [json!(kind), json!(field)]));
        }
        assert_eq!(result["receipts"].as_array().unwrap().len(), 2);
        assert_eq!(
            (code, result["outcome"].as_str()),
            (exit, Some(outcome)),
            "{result}"
        );
        if exit != 0 {
            assert_eq!(result["error"], "check continuation identity mismatch");
        }
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn context_pages_share_the_byte_limit_across_requests_and_streams() {
    let (first, last) = context_pages();
    let limit = 4096;
    let remaining = limit - first.to_string().len();
    let padding = remaining - last.to_string().len();
    // Exactly full after both reads, one byte over, or no budget for the second call.
    for (early, late, calls, exit) in [
        (0, padding, 2, 0),
        (0, padding + 1, 2, 2),
        (remaining, 0, 1, 2),
    ] {
        let mut steps = vec![api(first.clone()), api(last.clone())];
        steps[0]["stderr"] = json!("x".repeat(early));
        steps[1]["stderr"] = json!("x".repeat(late));
        let host = Host::new(steps);
        let mut config: Value = serde_json::from_slice(
            &fs::read(host.root.path().join(".chrono-harness/pr.json")).unwrap(),
        )
        .unwrap();
        config["output_limit_bytes"] = json!(limit);
        host.write_config(config);
        let (code, result) = host.status();
        assert_eq!(host.calls().len(), calls);
        assert_eq!(code, exit, "{result}");
        if exit != 0 {
            assert_eq!(result["outcome"], "unknown");
            assert_eq!(
                result["error"],
                "check pages exceed the configured output limit"
            );
        }
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn paginated_required_failure_and_suite_members_are_read_from_the_fixed_commit() {
    let mut first = snapshot();
    let path = "/data/repository/object/statusCheckRollup/contexts";
    let mut first_run = first.pointer(path).unwrap()["nodes"][0].clone();
    first_run["name"] = json!("other");
    first_run["checkSuite"]["id"] = json!("suite-200");
    first_run["checkSuite"]["checkRuns"] = json!({"totalCount":2, "pageInfo":{"hasNextPage":true,"endCursor":"s1"},"nodes":[{"databaseId":100}]});
    *first.pointer_mut(path).unwrap() = json!({"totalCount":2, "pageInfo":{"hasNextPage":true,"endCursor":"c1"},"nodes":[first_run]});
    let mut last_run = first_run.clone();
    last_run["databaseId"] = json!(101);
    last_run["name"] = json!("chrono / collection");
    last_run["conclusion"] = json!("FAILURE");
    let mut last = first.clone();
    *last.pointer_mut(path).unwrap() =
        json!({"totalCount":2,"pageInfo":{"hasNextPage":false},"nodes":[last_run]});
    let suite = json!({"data":{"repository":{"nameWithOwner":"example/host"},"node":{"id":"suite-200","databaseId":200,
        "app":{"databaseId":123},"workflowRun":null,
        "commit":{"oid":HEAD,"repository":{"nameWithOwner":"example/host"}},
        "checkRuns":{"totalCount":2,"pageInfo":{"hasNextPage":false},"nodes":[{"databaseId":101}]}}}});
    for (key, value) in [
        ("app", json!({"databaseId":456})),
        ("workflowRun", json!({"databaseId":700})),
    ] {
        for malformed in [false, true] {
            let mut altered = suite.clone();
            altered["data"]["node"][key] = value.clone();
            if malformed {
                altered["data"]["node"]["id"] = Value::Null;
            }
            let host = Host::new(vec![api(first.clone()), api(last.clone()), api(altered)]);
            let (exit, result) = host.status();
            assert_eq!(
                (exit, result["outcome"].as_str()),
                (2, Some("unknown")),
                "{key}"
            );
            assert_eq!(result["error"], "check suite origin changed");
            assert_eq!(
                (
                    host.calls().len(),
                    result["receipts"].as_array().unwrap().len()
                ),
                (3, 3)
            );
        }
    }

    // Only the complete observation's opaque ID differs within each pair.
    let mut observed = Vec::new();
    for complete_first in [false, true] {
        for id in ["suite-200", "other-suite"] {
            let mut a = first.clone();
            let mut b = last.clone();
            b.pointer_mut(path).unwrap()["nodes"][0]["conclusion"] = json!("SUCCESS");
            let complete = if complete_first { &mut a } else { &mut b };
            let info = &mut complete.pointer_mut(path).unwrap()["nodes"][0]["checkSuite"];
            info["id"] = json!(id);
            info["checkRuns"] = json!({
                "totalCount":2, "pageInfo":{"hasNextPage":false,"endCursor":null},
                "nodes":[{"databaseId":100},{"databaseId":101}]
            });
            let host = Host::new(vec![api(a), api(b), api(suite.clone())]);
            let (code, result) = host.status();
            let calls = host.calls();
            assert_eq!(result["receipts"].as_array().unwrap().len(), calls.len());
            assert!(calls.iter().all(|call| call["stdin"] == ""));
            if let Some(call) = calls.get(2) {
                let args = call["args"].as_array().unwrap();
                for field in ["suite=suite-200", "cursor=s1"] {
                    assert!(args.windows(2).any(|w| w == [json!("-f"), json!(field)]));
                }
            }
            if id == "other-suite" {
                assert_eq!(result["error"], "check suite identity mismatch");
            }
            observed.push((code, result["outcome"].clone(), calls.len()));
        }
    }
    assert_eq!(
        observed,
        [
            (0, json!("passed"), 3),
            (2, json!("unknown"), 3),
            (0, json!("passed"), 3),
            (2, json!("unknown"), 2),
        ]
    );

    // Keep the cursor and opaque suite ID stable while changing the first page.
    for (field, bad) in [
        ("/nodes/0/databaseId", json!(101)),
        ("/totalCount", json!(3)),
    ] {
        let mut changed = last.clone();
        let run = &mut changed.pointer_mut(path).unwrap()["nodes"][0];
        run["conclusion"] = json!("SUCCESS");
        *run["checkSuite"]["checkRuns"].pointer_mut(field).unwrap() = bad;
        for (key, expected) in [
            (json!("suite-200"), "inconsistent first check suite page"),
            (json!("suite-201"), "check suite identity mismatch"),
            (Value::Null, "invalid remote field /id"),
        ] {
            let mut next = changed.clone();
            next.pointer_mut(path).unwrap()["nodes"][0]["checkSuite"]["id"] = key;
            let host = Host::new(vec![api(first.clone()), api(next), api(suite.clone())]);
            let (code, result) = host.status();
            assert_eq!(
                (code, result["outcome"].as_str()),
                (2, Some("unknown")),
                "{field}"
            );
            assert_eq!(result["error"], expected);
            assert_eq!(
                (
                    host.calls().len(),
                    result["receipts"].as_array().unwrap().len()
                ),
                (3, 3)
            );
        }
    }

    // A second paged view may reuse the continuation only for the same first page.
    let mut changed = last.clone();
    changed.pointer_mut(path).unwrap()["nodes"][0]["checkSuite"]["checkRuns"]["pageInfo"]["endCursor"] =
        json!("other-cursor");
    let host = Host::new(vec![api(first.clone()), api(changed), api(suite.clone())]);
    let (code, result) = host.status();
    assert_eq!(code, 2);
    assert_eq!(result["error"], "inconsistent first check suite page");
    assert_eq!(host.calls().len(), 3);

    let host = Host::new(vec![
        api(first.clone()),
        api(last.clone()),
        api(suite.clone()),
    ]);
    let (code, result) = host.status();
    assert_eq!(code, 1, "{result}");
    assert_eq!(result["checks"][0]["state"], "FAILURE");
    assert_eq!(host.calls().len(), 3);
    for (pointer, bad) in [
        ("/data/node/commit/oid", json!("b".repeat(40))),
        ("/data/node/id", json!("other-suite")),
        ("/data/node/databaseId", json!(201)),
        ("/data/node/checkRuns/totalCount", json!(3)),
        ("/data/node/checkRuns/nodes", json!([])),
    ] {
        let mut broken = suite.clone();
        *broken.pointer_mut(pointer).unwrap() = bad;
        assert_eq!(
            Host::new(vec![api(first.clone()), api(last.clone()), api(broken)])
                .status()
                .0,
            2,
            "{pointer}"
        );
    }
    let mut repeated = first.clone();
    repeated.pointer_mut(path).unwrap()["totalCount"] = json!(3);
    assert_eq!(
        Host::new(vec![api(repeated.clone()), api(repeated)])
            .status()
            .0,
        2
    );
    assert_eq!(Host::new(vec![api(first), api(last)]).status().0, 2);
}

#[cfg(not(verus_keep_ghost))]
mod pr_event {
    use super::*;

    const NAME: &str = "chrono / collection";
    const MERGE: &str = "dddddddddddddddddddddddddddddddddddddddd";

    pub(super) fn observation(shared: bool) -> Value {
        let mut value = snapshot();
        let repo = &mut value["data"]["repository"];
        let connection = json!({"totalCount":if shared {2} else {1},
            "pageInfo":{"hasNextPage":shared},
            "nodes":[{"number":42,"headRefOid":HEAD,"baseRefName":"dev","repository":{"nameWithOwner":"example/host"}}]});
        repo["pullRequest"]["headRef"]["associatedPullRequests"] = connection.clone();
        repo["object"]["associatedPullRequests"] = connection;
        repo["pullRequest"]["potentialMergeCommit"] = json!({"oid":MERGE});
        repo["pullRequest"]["createdAt"] = json!("2026-01-02T00:00:00Z");
        let suite = &mut value.pointer_mut(CONTEXT_NODES).unwrap()[0]["checkSuite"];
        suite["app"] = json!({"databaseId":15368});
        suite["workflowRun"] = json!({"workflow":{"databaseId":7},"event":"pull_request",
            "databaseId":500,"runAttempt":1});
        value
    }

    fn run(pr: u64, id: u64) -> Value {
        let sha = if pr == 42 { MERGE } else { OTHER };
        json!({"id":id,"run_number":id,"run_attempt":1,"status":"completed","conclusion":"success",
            "created_at":"2026-01-02T00:00:01Z",
            "workflow_id":7,"check_suite_id":id-300,"event":"pull_request","head_sha":HEAD,
            "repository":{"full_name":"example/host"},"head_repository":{"full_name":"example/host"},
            "head_branch":"integration/change","pull_requests":[
                {"number":42,"base":{"ref":"dev"},"head":{"sha":HEAD,"ref":"integration/change"}},
                {"number":43,"base":{"ref":"integration"},"head":{"sha":HEAD,"ref":"integration/change"}}],
            "referenced_workflows":[{"ref":format!("refs/pull/{pr}/merge"),"sha":sha,
                "path":format!("example/host/.github/workflows/test.yml@{sha}")}]})
    }

    fn runs(rows: Vec<Value>) -> Value {
        let path = format!(
            "repos/example/host/actions/runs?head_sha={HEAD}&event=pull_request&per_page=100&page=1"
        );
        json!({"prefix":["api",path],"stdin":"",
            "stdout":json!({"total_count":rows.len(),"workflow_runs":rows}).to_string()})
    }

    fn policy(id: u64) -> Value {
        let mut branch = branch_protection(&[NAME]);
        let mut body: Value = serde_json::from_str(branch["stdout"].as_str().unwrap()).unwrap();
        body["protection"]["required_status_checks"]["checks"][0]["app_id"] = json!(id);
        branch["stdout"] = json!(body.to_string());
        branch
    }

    fn jobs(attempt: u64, id: u64) -> Value {
        let path = "repos/example/host/actions/runs/500/attempts/2/jobs?per_page=100&page=1";
        json!({"prefix":["api",path],"stdin":"","stdout":json!({"total_count":1,
            "jobs":[{"id":id,"run_id":500,"run_attempt":attempt,"head_sha":HEAD,
                "name":NAME,"status":"completed","conclusion":"success"}]}).to_string()})
    }

    fn protection_rows(checks: Value) -> Value {
        let mut read = branch_protection(&[]);
        read["stdout"] = json!(
            json!({"name":"dev","protected":true,"protection":{
                "required_status_checks":{"contexts":[],"checks":checks}
            }})
            .to_string()
        );
        read
    }

    #[test]
    fn the_second_required_name_uses_its_own_app_for_both_context_types() {
        for (app, legacy, green) in [
            (123, true, false),
            (-1, true, true),
            (123, false, true),
            (456, false, false),
        ] {
            let protection = protection_rows(json!([
                {"context":NAME,"app_id":app},{"context":"audit","app_id":-1}
            ]));
            let mut value = snapshot();
            let rows = value
                .pointer_mut(CONTEXT_NODES)
                .unwrap()
                .as_array_mut()
                .unwrap();
            if legacy {
                rows[0] = json!({"__typename":"StatusContext","context":NAME,"state":"SUCCESS","commit":{"oid":HEAD}});
            }
            rows.push(json!({"__typename":"StatusContext","context":"audit","state":"SUCCESS","commit":{"oid":HEAD}}));
            let host = Host::new(vec![protection.clone(), api(value), protection]);
            let (exit, line) = host.receipt(
                &[
                    &WATCH[..],
                    &["--protected-receipt", "--timeout-seconds", "10"],
                ]
                .concat(),
                b"",
            );
            let calls = host.calls();
            if green {
                assert_eq!(
                    (exit, line),
                    (
                        0,
                        format!("PR_WATCH_RESULT pr=42 outcome=green head_sha={HEAD}\n")
                    )
                );
                assert_eq!(calls.len(), 3);
                assert_eq!(calls[0], calls[2]);
                assert!(host.waits().is_empty());
            } else {
                assert_eq!(
                    (exit, line),
                    (
                        124,
                        format!(
                            "PR_WATCH_RESULT pr=42 outcome=timeout pending=0 missing=1 head_sha={HEAD}\n"
                        )
                    )
                );
                assert_eq!(calls.len(), 2);
                assert_deadline(&host, &[], 2);
            }
            assert_eq!(
                calls[0]["args"],
                json!(["api", "repos/example/host/branches/dev"])
            );
            assert_eq!(calls[1]["args"][1], "graphql");
            assert!(
                calls[1]["args"]
                    .as_array()
                    .unwrap()
                    .contains(&json!(format!("head={HEAD}")))
            );
        }
    }

    #[test]
    fn protection_conflicts_stop_before_snapshot() {
        let conflict = protection_rows(json!([
            {"context":NAME,"app_id":15368},{"context":NAME,"app_id":123}
        ]));
        // A last-write-wins implementation would accept this green App 123 snapshot.
        let host = Host::new(vec![conflict.clone(), api(snapshot()), conflict]);
        let output = host.wait_output(&[&WATCH[..], &["--protected-receipt"]].concat(), b"");
        assert_eq!(output.status.code(), Some(69));
        assert_eq!(
            String::from_utf8(output.stdout).unwrap(),
            format!(
                "PR_WATCH_RESULT pr=42 outcome=query-unavailable step=required-set attempts=1 head_sha={HEAD}\n"
            )
        );
        assert!(
            String::from_utf8(output.stderr)
                .unwrap()
                .contains("conflicting required App IDs")
        );
        assert_eq!(
            host.calls(),
            [json!({"args":["api","repos/example/host/branches/dev"],"stdin":""})]
        );
        assert!(host.waits().is_empty());
    }

    #[test]
    fn unrestricted_app_rows_agree_with_a_context_only_confirmation() {
        let first = protection_rows(json!([
            {"context":NAME,"app_id":-1},{"context":NAME,"app_id":null},{"context":NAME}
        ]));
        let mut last = branch_protection(&[NAME]);
        let mut body: Value = serde_json::from_str(last["stdout"].as_str().unwrap()).unwrap();
        body["protection"]["required_status_checks"]["checks"] = json!([]);
        last["stdout"] = json!(body.to_string());
        let host = Host::new(vec![first, api(snapshot()), last]);
        assert_eq!(
            host.receipt(&[&WATCH[..], &["--protected-receipt"]].concat(), b""),
            (
                0,
                format!("PR_WATCH_RESULT pr=42 outcome=green head_sha={HEAD}\n")
            )
        );
        assert_eq!(host.calls().len(), 3);
        assert!(host.waits().is_empty());
    }

    #[test]
    fn protection_conflicts_stop_before_queue() {
        let conflict = protection_rows(json!([
            {"context":NAME,"app_id":15368},{"context":NAME,"app_id":123}
        ]));
        let mut observed = pending();
        observed["data"]["repository"]["pullRequest"]["id"] = json!("PR_example");
        let host = Host::new(vec![
            resolve(),
            list(json!([{"number":42}])),
            api(observed),
            conflict,
            auto_merge_queue_reply(),
        ]);
        let mut args = open_args();
        args.push("--auto-merge");
        let (code, result) = host.run(&args);
        assert_eq!(code, 2, "{result}");
        assert_eq!(result["outcome"], "unknown");
        assert_eq!(result["error"], "conflicting required App IDs");
        let calls = host.calls();
        assert_eq!(calls.len(), 4);
        assert!(!calls.iter().any(is_auto_merge_call));
    }

    #[test]
    fn repeated_app_is_idempotent_and_confirmation_uses_the_fresh_policy() {
        let first = protection_rows(json!([
            {"context":NAME,"app_id":15368},{"context":NAME,"app_id":15368}
        ]));
        let conflict = protection_rows(json!([
            {"context":NAME,"app_id":15368},{"context":NAME,"app_id":123}
        ]));
        for (last, code) in [(policy(15368), 0), (conflict, 69)] {
            let host = Host::new(vec![
                first.clone(),
                api(observation(true)),
                runs(vec![run(42, 500)]),
                last,
            ]);
            let output = host.wait_output(&[&WATCH[..], &["--protected-receipt"]].concat(), b"");
            assert_eq!(output.status.code(), Some(code), "{output:?}");
            let line = String::from_utf8(output.stdout).unwrap();
            if code == 0 {
                assert_eq!(
                    line,
                    format!("PR_WATCH_RESULT pr=42 outcome=green head_sha={HEAD}\n")
                );
                assert!(output.stderr.is_empty());
            } else {
                assert_eq!(
                    line,
                    format!(
                        "PR_WATCH_RESULT pr=42 outcome=query-unavailable step=required-set attempts=1 head_sha={HEAD}\n"
                    )
                );
                assert!(
                    String::from_utf8(output.stderr)
                        .unwrap()
                        .contains("conflicting required App IDs")
                );
            }
            let calls = host.calls();
            assert_eq!(calls.len(), 4);
            assert_eq!(calls[3], calls[0]);
            assert!(host.waits().is_empty());
        }
    }

    #[test]
    fn shared_head_alone_never_authorizes_a_green_receipt() {
        let host = Host::new(vec![policy(15368), api(observation(true)), policy(15368)]);
        let (exit, line) = host.receipt(&[&WATCH[..], &["--protected-receipt"]].concat(), b"");
        assert_eq!(exit, 69, "{line}");
        assert!(line.contains("step=snapshot"));
    }

    #[test]
    fn foreign_success_cannot_finish_a_protected_wait() {
        let mut running = run(42, 501);
        running["status"] = json!("in_progress");
        running["conclusion"] = Value::Null;
        let host = Host::new(vec![
            policy(15368),
            api(observation(true)),
            runs(vec![run(43, 500), running]),
        ]);
        let (code, line) = host.receipt(&[&WATCH[..], &["--protected-receipt"]].concat(), b"");
        assert_eq!(
            (code, line),
            (
                124,
                format!(
                    "PR_WATCH_RESULT pr=42 outcome=timeout pending=0 missing=1 head_sha={HEAD}\n"
                )
            )
        );
        assert_eq!(host.calls().len(), 3);
        assert_eq!(host.waits().len(), 1);
    }

    #[test]
    fn shared_checks_select_the_target_before_folding_names() {
        for (conclusion, exit) in [("SUCCESS", 0), ("FAILURE", 1), ("CANCELLED", 1)] {
            let mut raw = observation(true);
            let nodes = raw
                .pointer_mut(CONTEXT_NODES)
                .unwrap()
                .as_array_mut()
                .unwrap();
            let mut other = nodes[0].clone();
            other["databaseId"] = json!(101);
            other["conclusion"] = json!(if exit == 0 { "FAILURE" } else { "SUCCESS" });
            other["checkSuite"]["databaseId"] = json!(201);
            other["checkSuite"]["workflowRun"]["databaseId"] = json!(501);
            other["checkSuite"]["checkRuns"]["nodes"] = json!([{"databaseId":101}]);
            nodes[0]["conclusion"] = json!(conclusion);
            nodes.insert(0, other);
            let host = Host::new(vec![api(raw), runs(vec![run(43, 501), run(42, 500)])]);
            let (code, result) = host.status();
            assert_eq!(
                (code, &result["checks"][0]["state"]),
                (exit, &json!(conclusion))
            );
            let calls = host.calls();
            assert_eq!(calls.len(), 2);
            let query = calls[0]["args"][3].as_str().unwrap();
            for field in [
                "associatedPullRequests",
                "potentialMergeCommit",
                "runAttempt",
                "app",
            ] {
                assert!(query.contains(field), "{field}");
            }
            assert_eq!(calls[1]["stdin"], "");
        }
    }

    #[test]
    fn shared_attempts_and_policy_are_rechecked_before_green() {
        let mut latest = observation(true);
        let nodes = latest
            .pointer_mut(CONTEXT_NODES)
            .unwrap()
            .as_array_mut()
            .unwrap();
        nodes[0]["checkSuite"]["workflowRun"]["runAttempt"] = json!(2);
        let mut old = nodes[0].clone();
        old["databaseId"] = json!(99);
        old["conclusion"] = json!("FAILURE");
        nodes.push(old);
        let mut current = run(42, 500);
        current["run_attempt"] = json!(2);
        for (id, code) in [(15368, 0), (123, 69)] {
            let (exit, line) = receipt_case(
                "--protected-receipt",
                vec![
                    policy(15368),
                    api(latest.clone()),
                    runs(vec![current.clone()]),
                    jobs(2, 100),
                    policy(id),
                ],
                HEAD,
                "10",
            );
            assert_eq!(exit, code, "{line}");
        }
        let host = Host::new(vec![api(latest), runs(vec![run(42, 500)])]);
        assert_eq!(host.status().0, 2);
    }

    fn attempt_status(rows: &[Value]) -> (i32, Value) {
        let mut raw = observation(false);
        raw.pointer_mut(CONTEXT_NODES).unwrap()[0]["checkSuite"]["workflowRun"]["runAttempt"] =
            json!(2);
        let mut current = run(42, 500);
        current["run_attempt"] = json!(2);
        let mut page = jobs(2, 100);
        page["stdout"] = json!(json!({"total_count":rows.len(),"jobs":rows}).to_string());
        let host = Host::new(vec![api(raw), runs(vec![current]), page]);
        let (code, result) = host.status();
        let calls = host.calls();
        assert_eq!(calls.len(), 3);
        assert_eq!(
            calls[2]["args"],
            json!([
                "api",
                "repos/example/host/actions/runs/500/attempts/2/jobs?per_page=100&page=1"
            ])
        );
        assert_eq!(calls[2]["stdin"], "");
        assert_eq!(result["receipts"].as_array().unwrap().len(), 3);
        assert_eq!(result["receipts"][2]["exit_code"], 0);
        (code, result)
    }

    #[test]
    fn a_successful_namesake_cannot_fill_a_missing_rerun_job_id() {
        let row = |id| {
            json!({"id":id,"name":NAME,"run_id":500,"run_attempt":2,
            "head_sha":HEAD,"status":"completed","conclusion":"success"})
        };
        let (code, result) = attempt_status(&[row(101)]);
        assert_eq!((code, result["outcome"].as_str()), (3, Some("pending")));
        assert_eq!(result["checks"], json!([{"name":NAME,"state":"MISSING"}]));

        let mut decoy = row(99);
        decoy["conclusion"] = Value::Null;
        let (code, result) = attempt_status(&[row(101), decoy, row(100)]);
        assert_eq!((code, result["outcome"].as_str()), (0, Some("passed")));
        assert_eq!(result["checks"], json!([{"name":NAME,"state":"SUCCESS"}]));
    }

    #[test]
    fn a_bad_attempt_even_after_the_target_precedes_its_conclusion() {
        let target = json!({"id":100,"name":NAME,"run_id":500,"run_attempt":2,
            "head_sha":HEAD,"status":"completed","conclusion":"success"});
        let mut other = target.clone();
        other["id"] = json!(101);
        other["name"] = json!("unrelated");
        let mut broken = target.clone();
        broken["conclusion"] = Value::Null;
        let (code, result) = attempt_status(&[broken.clone(), other.clone()]);
        assert_eq!((code, result["outcome"].as_str()), (2, Some("unknown")));
        assert_eq!(result["error"], "invalid remote field /conclusion");

        for (field, bad) in [
            ("run_attempt", json!(1)),
            ("head_sha", json!(OTHER)),
            ("run_id", json!(501)),
        ] {
            let mut wrong = other.clone();
            wrong[field] = bad;
            for selected in [&target, &broken] {
                let (code, result) = attempt_status(&[selected.clone(), wrong.clone()]);
                assert_eq!(
                    (code, result["outcome"].as_str()),
                    (2, Some("unknown")),
                    "{field}"
                );
                assert_eq!(result["error"], "Actions job attempt mismatch");
                assert_eq!(result["checks"], json!([]));
            }
        }
    }

    #[test]
    fn completed_rerun_needs_the_current_attempts_required_job() {
        let mut raw = observation(false);
        raw.pointer_mut(CONTEXT_NODES).unwrap()[0]["checkSuite"]["workflowRun"]["runAttempt"] =
            json!(2);
        let mut current = run(42, 500);
        current["run_attempt"] = json!(2);
        for (attempt, id, expected) in [(1, 100, 2), (2, 99, 3), (2, 100, 0)] {
            let host = Host::new(vec![
                api(raw.clone()),
                runs(vec![current.clone()]),
                jobs(attempt, id),
            ]);
            assert_eq!(host.status().0, expected);
            assert_eq!(host.calls().len(), 3);
        }
    }

    #[test]
    fn a_later_workflow_gap_cannot_borrow_the_first_workflows_success() {
        let (mut raw, old, mut green) = same_name_rerun(false);
        raw.pointer_mut(CONTEXT_NODES).unwrap()[1]["checkSuite"]["workflowRun"]["workflow"]["databaseId"] =
            json!(6);
        green["workflow_id"] = json!(6);
        // Workflow 6 is visible. Workflow 7 has an older job but no job on run 502.
        assert_missing_without_auto_merge(vec![api(raw), runs(vec![old, green, run(42, 502)])]);
    }

    #[test]
    fn rerun_checks_name_and_completion_before_reading_the_conclusion() {
        let mut raw = observation(false);
        raw.pointer_mut(CONTEXT_NODES).unwrap()[0]["checkSuite"]["workflowRun"]["runAttempt"] =
            json!(2);
        let mut current = run(42, 500);
        current["run_attempt"] = json!(2);
        let mismatch = "Actions job conclusion mismatch";
        for (name, status, conclusion, error) in [
            (
                "chrono / Collection",
                "completed",
                json!("success"),
                mismatch,
            ),
            (NAME, "in_progress", json!("success"), mismatch),
            ("another", "completed", Value::Null, mismatch),
            (NAME, "COMPLETED", Value::Null, mismatch),
            (
                NAME,
                "completed",
                Value::Null,
                "invalid remote field /conclusion",
            ),
            (NAME, "completed", json!("failure"), mismatch),
            (NAME, "completed", json!("ſuccess"), mismatch),
            (NAME, "completed", json!("success "), mismatch),
            (NAME, "completed", json!("SucCesS"), ""),
        ] {
            let mut reply = jobs(2, 100);
            let mut body: Value = serde_json::from_str(reply["stdout"].as_str().unwrap()).unwrap();
            let job = &mut body["jobs"][0];
            job["name"] = json!(name);
            job["status"] = json!(status);
            job["conclusion"] = conclusion;
            reply["stdout"] = json!(body.to_string());
            let host = Host::new(vec![api(raw.clone()), runs(vec![current.clone()]), reply]);
            let (code, result) = host.status();
            assert_eq!(host.calls().len(), 3);
            if error.is_empty() {
                assert_eq!((code, result["outcome"].as_str()), (0, Some("passed")));
            } else {
                assert_eq!(
                    (code, result["outcome"].as_str()),
                    (2, Some("unknown")),
                    "{name} {status}"
                );
                assert_eq!(result["error"], error);
            }
        }
    }

    #[test]
    fn the_latest_job_in_a_workflow_cannot_fill_a_different_required_name() {
        let (mut raw, old, green) = same_name_rerun(false);
        let nodes = raw
            .pointer_mut(CONTEXT_NODES)
            .unwrap()
            .as_array_mut()
            .unwrap();
        let mut latest = nodes[0].clone();
        latest["databaseId"] = json!(102);
        latest["name"] = json!("second");
        latest["checkSuite"]["databaseId"] = json!(202);
        latest["checkSuite"]["workflowRun"]["databaseId"] = json!(502);
        latest["checkSuite"]["workflowRun"]["runAttempt"] = json!(1);
        latest["checkSuite"]["checkRuns"]["nodes"] = json!([{"databaseId":102}]);
        nodes.push(latest);
        let host = Host::new(vec![api(raw), runs(vec![old, green, run(42, 502)])]);
        let mut config: Value = serde_json::from_slice(
            &fs::read(host.root.path().join(".chrono-harness/pr.json")).unwrap(),
        )
        .unwrap();
        config["required_checks"] = json!(["second", NAME]);
        host.write_config(config);
        let (exit, result) = host.status();
        assert_eq!((exit, host.calls().len()), (3, 2), "{result}");
        assert_eq!(
            result["checks"][0],
            json!({"name":"second", "state":"SUCCESS"})
        );
        assert_eq!(result["checks"][1], json!({"name":NAME, "state":"MISSING"}));
    }

    fn same_name_rerun(completed: bool) -> (Value, Value, Value) {
        let mut raw = observation(false);
        raw["data"]["repository"]["pullRequest"]["id"] = json!("PR_42");
        let nodes = raw
            .pointer_mut(CONTEXT_NODES)
            .unwrap()
            .as_array_mut()
            .unwrap();
        let mut other = nodes[0].clone();
        other["databaseId"] = json!(101);
        other["checkSuite"]["databaseId"] = json!(201);
        other["checkSuite"]["workflowRun"]["databaseId"] = json!(501);
        other["checkSuite"]["workflowRun"]["workflow"]["databaseId"] = json!(8);
        other["checkSuite"]["checkRuns"]["nodes"] = json!([{"databaseId":101}]);
        nodes[0]["checkSuite"]["workflowRun"]["runAttempt"] = json!(2);
        nodes.push(other);
        let mut current = run(42, 500);
        current["run_attempt"] = json!(2);
        if !completed {
            current["status"] = json!("in_progress");
            current["conclusion"] = Value::Null;
        }
        let mut green = run(42, 501);
        green["workflow_id"] = json!(8);
        (raw, current, green)
    }

    #[test]
    fn required_errors_follow_context_order_and_stop_before_later_jobs() {
        for (run_first, completed, job_attempt, error, reads) in [
            (true, true, 1, "Actions suite or attempt mismatch", 2),
            (false, true, 1, "Actions job attempt mismatch", 3),
            // Neither an unfinished run nor a missing job ends the scan.
            (false, false, 1, "Actions suite or attempt mismatch", 2),
            (false, true, 2, "Actions suite or attempt mismatch", 3),
        ] {
            let (mut raw, current, mut other) = same_name_rerun(completed);
            other["check_suite_id"] = json!(202);
            if run_first {
                raw.pointer_mut(CONTEXT_NODES)
                    .unwrap()
                    .as_array_mut()
                    .unwrap()
                    .reverse();
            }
            let host = Host::new(vec![
                api(raw),
                runs(vec![current, other]),
                jobs(job_attempt, 101),
            ]);
            let (code, result) = host.status();
            assert_eq!((code, result["outcome"].as_str()), (2, Some("unknown")));
            assert_eq!(result["error"], error);
            assert_eq!(result["checks"], json!([]));
            let calls = host.calls();
            assert_eq!(calls.len(), reads);
            assert_eq!(result["receipts"].as_array().unwrap().len(), reads);
            if reads == 3 {
                assert_eq!(
                    calls[2]["args"],
                    json!([
                        "api",
                        "repos/example/host/actions/runs/500/attempts/2/jobs?per_page=100&page=1"
                    ])
                );
                assert_eq!(calls[2]["stdin"], "");
                assert_eq!(result["receipts"][2]["exit_code"], 0);
            }
        }
    }

    #[test]
    fn ambiguous_commit_checks_stop_before_a_later_rerun() {
        let mut raw = required_push_checks(&[
            (201, NAME, "FAILURE"),
            (202, NAME, "SUCCESS"),
            (200, NAME, "SUCCESS"),
        ]);
        let last = &mut raw.pointer_mut(CONTEXT_NODES).unwrap()[2]["checkSuite"]["workflowRun"];
        last["event"] = json!("pull_request");
        last["runAttempt"] = json!(2);
        let mut current = run(42, 500);
        current["run_attempt"] = json!(2);
        let host = Host::new(vec![api(raw), runs(vec![current]), jobs(1, 102)]);
        let (code, result) = host.status();
        assert_eq!((code, result["outcome"].as_str()), (2, Some("unknown")));
        assert_eq!(result["error"], "empty or ambiguous check name");
        assert_eq!(result["checks"], json!([]));
        assert_eq!(host.calls().len(), 2);
        assert_eq!(result["receipts"].as_array().unwrap().len(), 2);
    }

    fn unresolved_name_defers_both_open_paths(completed: bool) {
        let (mut raw, current, green) = same_name_rerun(completed);
        if completed {
            raw.pointer_mut(CONTEXT_NODES)
                .unwrap()
                .as_array_mut()
                .unwrap()
                .reverse();
        }
        let mut snapshot = vec![api(raw), runs(vec![current, green])];
        if completed {
            snapshot.push(jobs(2, 99));
        }
        assert_missing_without_auto_merge(snapshot);
    }

    fn assert_missing_without_auto_merge(snapshot: Vec<Value>) {
        let host = Host::new(snapshot.clone());
        let (exit, result) = host.status();
        assert_eq!(
            (exit, result["checks"][0]["state"].as_str()),
            (3, Some("MISSING"))
        );
        assert_eq!(host.calls().len(), snapshot.len());

        let mut args = open_args();
        args.push("--auto-merge");
        let mut steps = vec![resolve(), list(json!([{"number":42}]))];
        steps.extend(snapshot.clone());
        let host = Host::new(steps.clone());
        let (code, result) = host.run(&args);
        assert!(host.calls().iter().all(|call| !is_auto_merge_call(call)));
        assert_eq!((code, result["outcome"].as_str()), (3, Some("pending")));
        assert_eq!(host.calls().len(), steps.len());

        args.push("--watch-receipt");
        steps.push(policy(15368));
        steps.extend(snapshot);
        let count = steps.len();
        let host = Host::new(steps);
        let (code, line) = host.receipt(&args, b"");
        assert!(host.calls().iter().all(|call| !is_auto_merge_call(call)));
        assert_eq!((code, host.calls().len()), (124, count), "{line}");
        assert!(line.contains("missing=1"));
    }

    #[test]
    fn a_running_rerun_blocks_another_workflows_same_name_success() {
        unresolved_name_defers_both_open_paths(false);
    }

    #[test]
    fn a_missing_attempt_job_blocks_another_workflows_same_name_success() {
        unresolved_name_defers_both_open_paths(true);
    }

    #[test]
    fn a_new_run_without_its_required_job_cannot_borrow_another_workflows_success() {
        for (rerun, completed) in [(true, false), (false, false), (false, true)] {
            let (mut raw, mut old, green) = same_name_rerun(false);
            if !rerun {
                old = run(42, 500);
                raw.pointer_mut(CONTEXT_NODES).unwrap()[0]["checkSuite"]["workflowRun"]["runAttempt"] =
                    json!(1);
            }
            let mut latest = run(42, 502);
            if !completed {
                latest["status"] = json!("in_progress");
                latest["conclusion"] = Value::Null;
            } else {
                raw.pointer_mut(CONTEXT_NODES)
                    .unwrap()
                    .as_array_mut()
                    .unwrap()
                    .reverse();
            }
            assert_missing_without_auto_merge(vec![api(raw), runs(vec![old, green, latest])]);
        }
    }

    #[test]
    fn a_new_run_must_supply_the_same_required_name_before_folding_workflows() {
        for (name, expected) in [("optional", 3), (NAME, 2)] {
            let (mut raw, old, green) = same_name_rerun(true);
            let nodes = raw
                .pointer_mut(CONTEXT_NODES)
                .unwrap()
                .as_array_mut()
                .unwrap();
            let mut latest = nodes[0].clone();
            latest["databaseId"] = json!(102);
            latest["name"] = json!(name);
            latest["checkSuite"]["databaseId"] = json!(202);
            latest["checkSuite"]["workflowRun"]["databaseId"] = json!(502);
            latest["checkSuite"]["workflowRun"]["runAttempt"] = json!(1);
            latest["checkSuite"]["checkRuns"]["nodes"] = json!([{"databaseId":102}]);
            nodes.insert(0, latest);
            let host = Host::new(vec![api(raw), runs(vec![old, green, run(42, 502)])]);
            assert_eq!(host.status().0, expected, "{name}");
            assert_eq!(host.calls().len(), 2);
        }
    }

    #[test]
    fn an_old_required_job_from_another_pr_creates_no_local_requirement() {
        let (raw, mut old, green) = same_name_rerun(false);
        old["referenced_workflows"] = run(43, 500)["referenced_workflows"].clone();
        let host = Host::new(vec![api(raw), runs(vec![old, green, run(42, 502)])]);
        assert_eq!(host.status().0, 0);
        assert_eq!(host.calls().len(), 2);
    }

    #[test]
    fn foreign_or_superseded_reruns_leave_the_current_success_intact() {
        for (foreign, latest_first) in [(true, false), (false, false), (false, true)] {
            let (mut raw, mut old, mut green) = same_name_rerun(false);
            if foreign {
                old["referenced_workflows"] = run(43, 500)["referenced_workflows"].clone();
            } else {
                green["workflow_id"] = json!(7);
                // The required job has completed, even if another job is still running.
                green["status"] = json!("in_progress");
                green["conclusion"] = Value::Null;
                raw.pointer_mut(CONTEXT_NODES).unwrap()[1]["checkSuite"]["workflowRun"]["workflow"]
                    ["databaseId"] = json!(7);
            }
            if latest_first {
                raw.pointer_mut(CONTEXT_NODES)
                    .unwrap()
                    .as_array_mut()
                    .unwrap()
                    .reverse();
            }
            let host = Host::new(vec![api(raw), runs(vec![old, green])]);
            assert_eq!(host.status().0, 0);
            assert_eq!(host.calls().len(), 2);
        }
    }

    #[test]
    fn rerun_jobs_share_one_paged_attempt_read_across_required_checks() {
        let mut raw = observation(true);
        let nodes = raw
            .pointer_mut(CONTEXT_NODES)
            .unwrap()
            .as_array_mut()
            .unwrap();
        let suite = &mut nodes[0]["checkSuite"];
        suite["workflowRun"]["runAttempt"] = json!(2);
        suite["checkRuns"]["nodes"] = json!([{"databaseId":100},{"databaseId":101}]);
        let mut second = nodes[0].clone();
        second["databaseId"] = json!(101);
        second["name"] = json!("second");
        nodes.push(second);
        let mut current = run(42, 500);
        current["run_attempt"] = json!(2);
        let mut first = jobs(2, 100);
        let rows: Vec<_> = (1..=100)
            .map(|id| {
                json!({"id":id,"name":NAME,"run_id":500,
            "run_attempt":2,"head_sha":HEAD,"status":"completed","conclusion":"success"})
            })
            .collect();
        first["stdout"] = json!(json!({"total_count":101,"jobs":rows}).to_string());
        let mut last = jobs(2, 101);
        last["prefix"][1] =
            json!("repos/example/host/actions/runs/500/attempts/2/jobs?per_page=100&page=2");
        let mut body: Value = serde_json::from_str(last["stdout"].as_str().unwrap()).unwrap();
        body["total_count"] = json!(101);
        body["jobs"][0]["name"] = json!("second");
        for (conclusion, expected) in [("failure", 69), ("success", 0)] {
            body["jobs"][0]["conclusion"] = json!(conclusion);
            last["stdout"] = json!(body.to_string());
            let protection = branch_protection(&[NAME, "second"]);
            let host = Host::new(vec![
                protection.clone(),
                api(raw.clone()),
                runs(vec![current.clone()]),
                first.clone(),
                last.clone(),
                protection,
            ]);
            let (exit, line) = host.receipt(&[&WATCH[..], &["--protected-receipt"]].concat(), b"");
            assert_eq!(exit, expected, "{line}");
            assert_eq!(host.calls().len(), if expected == 0 { 6 } else { 5 });
        }
    }

    #[test]
    fn missing_or_inconsistent_run_identity_is_unavailable() {
        let mut mixed = run(42, 500)["referenced_workflows"].clone();
        mixed
            .as_array_mut()
            .unwrap()
            .push(run(43, 500)["referenced_workflows"][0].clone());
        for (pointer, bad) in [
            ("/referenced_workflows", json!([])),
            ("/referenced_workflows", mixed),
            ("/referenced_workflows/0/sha", json!(OTHER)),
            ("/referenced_workflows/0/ref", json!("refs/pull/42/head")),
            (
                "/referenced_workflows/0/path",
                json!(format!("other/repo/.github/workflows/test.yml@{MERGE}")),
            ),
            ("/event", json!("push")),
            ("/status", json!("invalid")),
            ("/workflow_id", json!(8)),
            ("/check_suite_id", json!(201)),
            ("/repository/full_name", json!("other/host")),
            ("/head_sha", json!(OTHER)),
            ("/head_repository/full_name", json!("example/fork")),
            ("/head_branch", json!("other")),
            ("/id", json!(501)),
            ("/run_attempt", json!(2)),
        ] {
            let mut invalid = run(42, 500);
            *invalid.pointer_mut(pointer).unwrap() = bad;
            let host = Host::new(vec![api(observation(true)), runs(vec![invalid])]);
            let (exit, result) = host.status();
            assert_eq!(
                (exit, result["outcome"].as_str()),
                (2, Some("unknown")),
                "{pointer}"
            );
        }
    }

    #[test]
    fn shared_pending_cannot_queue_a_merge_on_a_foreign_success() {
        let mut args = open_args();
        args.extend(["--watch-receipt", "--auto-merge"]);
        let mut value = observation(true);
        value["data"]["repository"]["pullRequest"]["id"] = json!("PR_42");
        let snapshot = api(value);
        let foreign = runs(vec![run(43, 500)]);
        let host = Host::new(vec![
            resolve(),
            list(json!([{"number":42}])),
            snapshot.clone(),
            foreign.clone(),
            policy(15368),
            snapshot,
            foreign,
        ]);
        let (exit, line) = host.receipt(&args, b"");
        assert_eq!(exit, 124, "{line}");
        assert_eq!(host.calls().len(), 7);
    }

    #[test]
    fn empty_latest_on_a_shared_head_still_defers_the_protected_request() {
        let mut value = observation(true);
        value["data"]["repository"]["pullRequest"]["id"] = json!("PR_example");
        value.pointer_mut(CONTEXT_NODES).unwrap()[0]["checkSuite"]["checkRuns"] =
            empty_latest().pointer(CONTEXT_NODES).unwrap()[0]["checkSuite"]["checkRuns"].clone();
        let snapshot = api(value);
        let target = runs(vec![run(42, 500)]);
        let host = Host::new(vec![
            resolve(),
            list(json!([{"number":42}])),
            snapshot.clone(),
            target.clone(),
            policy(15368),
            snapshot,
            target,
            // A premature request would succeed. The timeout alone cannot detect it.
            auto_merge_queue_reply(),
        ]);
        let mut args = open_args();
        args.extend(["--watch-receipt", "--auto-merge"]);
        let (exit, line) = host.receipt(&args, b"");
        assert_eq!(exit, 124, "{line}");
        assert!(
            line.contains("outcome=timeout pending=0 missing=1"),
            "{line}"
        );
        let calls = host.calls();
        assert!(!calls.iter().any(is_auto_merge_call), "{calls:?}");
        assert_eq!(calls.len(), 7);
        assert_deadline(&host, &[], 7);
    }

    #[test]
    fn missing_shared_job_defers_plain_open_before_queueing() {
        for no_rollup in [true, false] {
            let mut value = observation(true);
            value["data"]["repository"]["pullRequest"]["id"] = json!("PR_example");
            if no_rollup {
                value["data"]["repository"]["object"]["statusCheckRollup"] = Value::Null;
            } else {
                value.pointer_mut(CONTEXT_NODES).unwrap()[0]["name"] = json!("optional");
            }
            let host = Host::new(vec![
                resolve(),
                list(json!([{"number":42}])),
                api(value),
                policy(15368),
                auto_merge_queue_reply(),
            ]);
            let mut args = open_args();
            args.push("--auto-merge");
            let (code, result) = host.run(&args);
            let calls = host.calls();
            assert!(calls.iter().all(|call| !is_auto_merge_call(call)));
            assert_eq!((code, calls.len()), (3, 3));
            assert_eq!(result["checks"][0]["state"], "MISSING");
            assert_eq!(result["outcome"], "pending");
        }
    }

    #[test]
    fn missing_shared_job_defers_watched_open_until_confirmed_green() {
        let mut missing = observation(true);
        missing["data"]["repository"]["pullRequest"]["id"] = json!("PR_example");
        missing.pointer_mut(CONTEXT_NODES).unwrap()[0]["name"] = json!("optional");
        let host = Host::for_wait(vec![
            resolve(),
            list(json!([{"number":42}])),
            api(missing.clone()),
            policy(15368),
            api(missing.clone()),
            api(missing),
            api(observation(true)),
            runs(vec![run(42, 500)]),
            policy(15368),
            json!({"prefix":["pr","merge"],"stdout":"auto-merge enabled"}),
        ]);
        let mut args = open_args();
        args.extend(["--auto-merge", "--watch-receipt"]);
        let (code, line) = host.receipt(&args, b"");
        let calls = host.calls();
        assert!(calls.iter().take(9).all(|call| !is_auto_merge_call(call)));
        assert_eq!((code, calls.len()), (0, 10), "{line}");
        assert_eq!(host.waits(), [(5, INTERVAL), (6, INTERVAL)]);
        assert!(is_auto_merge_call(&calls[9]));
        assert!(line.contains("outcome=green"));
    }

    #[test]
    fn a_later_optional_suite_cannot_borrow_or_lose_a_member() {
        for (last, revision, expected) in [
            (
                Some(100),
                MERGE,
                "latest check missing from complete rollup",
            ),
            (
                Some(102),
                MERGE,
                "latest check missing from complete rollup",
            ),
            (
                Some(102),
                "bad",
                "latest check missing from complete rollup",
            ),
            (None, "bad", "missing current merge revision"),
            (None, MERGE, ""),
        ] {
            let mut raw = observation(true);
            raw["data"]["repository"]["pullRequest"]["potentialMergeCommit"]["oid"] =
                json!(revision);
            let nodes = raw
                .pointer_mut(CONTEXT_NODES)
                .unwrap()
                .as_array_mut()
                .unwrap();
            let mut other = nodes[0].clone();
            other["databaseId"] = json!(101);
            other["name"] = json!("other");
            let suite = &mut other["checkSuite"];
            suite["databaseId"] = json!(201);
            suite["workflowRun"]["databaseId"] = json!(501);
            suite["checkRuns"]["nodes"] = json!([{"databaseId":101}]);
            if let Some(id) = last {
                suite["checkRuns"]["nodes"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!({"databaseId":id}));
            }
            nodes.push(other);
            let host = Host::new(vec![api(raw), runs(vec![run(42, 500)])]);
            let (exit, result) = host.status();
            if expected.is_empty() {
                assert_eq!((exit, host.calls().len()), (0, 2));
                assert_eq!(result["checks"], json!([{"name":NAME,"state":"SUCCESS"}]));
            } else {
                assert_eq!((exit, result["outcome"].as_str()), (2, Some("unknown")));
                assert_eq!(result["error"], expected);
                assert_eq!(
                    (
                        host.calls().len(),
                        result["receipts"].as_array().unwrap().len()
                    ),
                    (1, 1)
                );
            }
        }
    }

    #[test]
    fn initial_and_delayed_listings_reject_stale_revisions_before_reading() {
        let args = [&WATCH[..], &["--run", "857"]].concat();
        for delayed in [true, false] {
            for (head, merge) in [
                (HEAD, Value::Null),
                (HEAD, json!("bad")),
                (OTHER, json!(MERGE)),
            ] {
                let mut raw = observation(true);
                let repo = &mut raw["data"]["repository"];
                if delayed {
                    repo["object"]["statusCheckRollup"] = Value::Null;
                }
                repo["pullRequest"]["headRefOid"] = json!(head);
                repo["pullRequest"]["potentialMergeCommit"]["oid"] = merge;
                let host = Host::new(vec![api(raw), runs(vec![json!({"id":0})])]);
                let (exit, result) = host.watch(&args, b"");
                assert_eq!((exit, result["outcome"].as_str()), (2, Some("unknown")));
                assert_eq!(
                    result["error"], "missing current merge revision",
                    "{delayed}/{head}"
                );
                assert_eq!(
                    (
                        host.calls().len(),
                        result["receipts"].as_array().unwrap().len()
                    ),
                    (1, 1)
                );
                assert!(host.waits().is_empty());
            }
        }
    }

    #[test]
    fn revision_guard_is_lazy_and_a_valid_revision_preserves_the_listing_error() {
        let mut raw = observation(true);
        raw["data"]["repository"]["object"]["statusCheckRollup"] = Value::Null;
        let mut unused = raw.clone();
        unused["data"]["repository"]["pullRequest"]["potentialMergeCommit"] = Value::Null;
        let host = Host::new(vec![api(unused)]);
        let (exit, result) = host.status();
        assert_eq!((exit, result["outcome"].as_str()), (3, Some("pending")));
        assert_eq!(result["checks"], json!([{"name":NAME,"state":"MISSING"}]));
        assert_eq!(
            (
                host.calls().len(),
                result["receipts"].as_array().unwrap().len()
            ),
            (1, 1)
        );
        let args = [&WATCH[..], &["--run", "857"]].concat();
        for value in [observation(true), raw] {
            let host = Host::new(vec![api(value), runs(vec![json!({"id":0})])]);
            let (exit, result) = host.watch(&args, b"");
            assert_eq!((exit, result["outcome"].as_str()), (2, Some("unknown")));
            assert_eq!(result["error"], "invalid Actions ID");
            assert_eq!(
                (
                    host.calls().len(),
                    result["receipts"].as_array().unwrap().len()
                ),
                (2, 2)
            );
            assert!(host.waits().is_empty());
        }
    }

    #[test]
    fn shared_pending_without_a_listing_looks_up_the_exact_run_before_scanning() {
        let args = [&WATCH[..], &["--run", "857"]].concat();
        let mut raw = observation(true);
        raw["data"]["repository"]["object"]["statusCheckRollup"] = Value::Null;
        let mut earlier = run(42, 500);
        earlier["status"] = json!("invalid");
        for (selected, expected) in [
            (
                json!({"id":858,"workflow_id":7}),
                "missing selected Actions workflow",
            ),
            (json!({"id":857}), "missing selected Actions workflow"),
            (json!({"id":857,"workflow_id":0}), "invalid Actions run ID"),
            (
                json!({"id":857,"workflow_id":7}),
                "unknown or inconsistent workflow status",
            ),
        ] {
            let host = Host::new(vec![
                api(raw.clone()),
                runs(vec![selected, earlier.clone()]),
            ]);
            let (exit, result) = host.watch(&args, b"");
            assert_eq!((exit, result["outcome"].as_str()), (2, Some("unknown")));
            assert_eq!(result["error"], expected);
            let calls = host.calls();
            assert_eq!(calls.len(), 2);
            assert_eq!(
                calls[1]["args"][1],
                format!(
                    "repos/example/host/actions/runs?head_sha={HEAD}&event=pull_request&per_page=100&page=1"
                )
            );
            assert!(host.waits().is_empty());
        }
    }

    #[test]
    fn terminal_required_result_ignores_unrelated_selected_workflow() {
        let args = [&WATCH[..], &["--run", "857"]].concat();
        for (conclusion, exit) in [("SUCCESS", 0), ("FAILURE", 1), ("CANCELLED", 1)] {
            let mut raw = observation(true);
            raw.pointer_mut(CONTEXT_NODES).unwrap()[0]["conclusion"] = json!(conclusion);
            let mut extra = run(42, 857);
            extra["workflow_id"] = json!(8);
            extra["referenced_workflows"] = json!([]);
            let host = Host::new(vec![api(raw), runs(vec![extra, run(42, 500)])]);
            let (code, result) = host.watch(&args, b"");
            assert_eq!(code, exit, "{}", result["error"]);
            assert_eq!(result["checks"][0]["state"], conclusion);
            assert_eq!(host.calls().len(), 2);
        }
    }

    #[test]
    fn unique_source_needs_every_link_field_unless_merge_evidence_wins() {
        let mut sole = run(42, 500);
        sole["pull_requests"].as_array_mut().unwrap().truncate(1);
        sole["created_at"] = json!("2026-01-02T00:00:00Z");
        for (path, value) in [
            ("/base/ref", json!("other")),
            ("/head/ref", json!("integration/other")),
            ("/head/sha", json!(OTHER)),
            ("/number", json!(43)),
        ] {
            let mut row = sole.clone();
            *row["pull_requests"][0].pointer_mut(path).unwrap() = value;
            if path == "/base/ref" {
                let host = Host::new(vec![api(observation(false)), runs(vec![row.clone()])]);
                assert_eq!((host.status().0, host.calls().len()), (0, 2));
            }
            row["referenced_workflows"] = json!([]);
            let host = Host::new(vec![api(observation(false)), runs(vec![row])]);
            let (exit, result) = host.status();
            assert_eq!((exit, host.calls().len()), (2, 2), "{path}");
            assert_eq!(result["outcome"], "unknown");
            assert_eq!(result["error"], "missing Actions merge evidence");
        }
        // Only an actual list permits fallback to the otherwise valid PR link.
        sole["referenced_workflows"] = Value::Null;
        let host = Host::new(vec![api(observation(false)), runs(vec![sole.clone()])]);
        let (exit, result) = host.status();
        assert_eq!((exit, host.calls().len()), (2, 2));
        assert_eq!(result["outcome"], "unknown");
        assert_eq!(result["error"], "missing Actions merge evidence");
        sole["referenced_workflows"] = json!([]);
        let host = Host::new(vec![api(observation(false)), runs(vec![sole])]);
        assert_eq!((host.status().0, host.calls().len()), (0, 2));
    }

    #[test]
    fn an_unshared_job_gap_still_binds_the_selected_run_from_the_first_listing() {
        let args = [&WATCH[..], &["--run", "857"]].concat();
        let (raw, old, green) = same_name_rerun(false);
        // Run 502 supersedes 500 without supplying its job. Workflow 8 is green.
        let listing = vec![old, green, run(42, 502)];
        let mut view = push_run();
        view["workflowDatabaseId"] = json!(7);
        view["event"] = json!("pull_request");
        view["headBranch"] = json!("integration/change");
        view["headSha"] = json!(HEAD);
        view["status"] = json!("completed");
        view["conclusion"] = json!("success");
        for (attempt, reads, error) in [
            (None, 2, Some("missing selected Actions workflow")),
            (
                Some(2),
                3,
                Some("selected Actions workflow or attempt changed"),
            ),
            (Some(1), 5, None),
        ] {
            let mut rows = listing.clone();
            if let Some(n) = attempt {
                let mut selected = run(42, 857);
                selected["run_attempt"] = json!(n);
                rows.push(selected);
            }
            let host = Host::new(vec![
                api(raw.clone()),
                runs(rows),
                run_view(&view),
                api(observation(false)),
                runs(vec![run(42, 500)]),
            ]);
            let (exit, result) = host.watch(&args, b"");
            let calls = host.calls();
            assert_eq!(calls.len(), reads, "{result}");
            assert_eq!(result["receipts"].as_array().unwrap().len(), reads);
            assert!(host.waits().is_empty());
            if attempt.is_some() {
                assert_eq!(
                    calls[2]["args"],
                    json!([
                        "run",
                        "view",
                        "857",
                        "--repo",
                        "example/host",
                        "--json",
                        "databaseId,workflowDatabaseId,attempt,url,event,headBranch,headSha,status,conclusion,jobs"
                    ])
                );
                assert_eq!(calls[2]["stdin"], "");
            }
            if let Some(reason) = error {
                assert_eq!((exit, result["outcome"].as_str()), (2, Some("unknown")));
                assert_eq!(result["error"], reason);
                if attempt.is_none() {
                    assert_eq!(result["checks"], json!([]));
                } else {
                    assert_eq!(result["checks"], json!([{"name":NAME,"state":"MISSING"}]));
                }
            } else {
                assert_eq!((exit, result["outcome"].as_str()), (0, Some("passed")));
                assert_eq!(result["checks"], json!([{"name":NAME,"state":"SUCCESS"}]));
            }
        }
    }

    #[test]
    fn required_rerun_errors_stop_before_resolving_the_wake_up_run() {
        let args = [&WATCH[..], &["--run", "857"]].concat();
        // Repair one fault at a time. Even the final green row needs no wake-up.
        for (bad_check, short_page, attempt, reads, error) in [
            (true, true, 1, 1, Some("invalid completed check conclusion")),
            (false, true, 1, 2, Some("incomplete Actions runs")),
            (false, false, 1, 3, Some("Actions job attempt mismatch")),
            (false, false, 2, 3, None),
        ] {
            let mut raw = observation(true);
            let check = &mut raw.pointer_mut(CONTEXT_NODES).unwrap()[0];
            check["checkSuite"]["workflowRun"]["runAttempt"] = json!(2);
            if bad_check {
                check["conclusion"] = json!("UNKNOWN");
            }
            let mut current = run(42, 500);
            current["run_attempt"] = json!(2);
            let mut listing = runs(vec![current]);
            if short_page {
                let mut page: Value =
                    serde_json::from_str(listing["stdout"].as_str().unwrap()).unwrap();
                page["total_count"] = json!(2);
                listing["stdout"] = json!(page.to_string());
            }
            let host = Host::new(vec![api(raw), listing, jobs(attempt, 100)]);
            let (exit, result) = host.watch(&args, b"");
            let calls = host.calls();
            assert_eq!(calls.len(), reads, "{result}");
            assert_eq!(result["receipts"].as_array().unwrap().len(), reads);
            assert!(host.waits().is_empty());
            if let Some(reason) = error {
                assert_eq!((exit, result["outcome"].as_str()), (2, Some("unknown")));
                assert_eq!(result["error"], reason);
                assert_eq!(result["checks"], json!([]));
            } else {
                assert_eq!((exit, result["outcome"].as_str()), (0, Some("passed")));
                assert_eq!(result["checks"], json!([{"name":NAME,"state":"SUCCESS"}]));
            }
        }
    }

    #[test]
    fn a_bad_continuation_stops_before_the_selected_run() {
        let args = [&WATCH[..], &["--run", "857"]].concat();
        let (first, mut last) = context_pages();
        last["data"]["repository"]["object"]["oid"] = json!(OTHER);
        let host = Host::new(vec![api(first), api(last), runs(vec![])]);
        let (exit, result) = host.watch(&args, b"");
        let calls = host.calls();
        assert_eq!((exit, result["outcome"].as_str()), (2, Some("unknown")));
        assert_eq!(result["error"], "check continuation identity mismatch");
        assert_eq!(result["checks"], json!([]));
        assert_eq!(result["receipts"].as_array().unwrap().len(), 2);
        assert_eq!(calls.len(), 2);
        assert!(
            calls[1]["args"]
                .as_array()
                .unwrap()
                .ends_with(&[json!("-f"), json!("cursor=c1")])
        );
        assert!(host.waits().is_empty());
    }

    fn check_action_fields(delayed: bool) {
        let mut raw = observation(true);
        let mut selected = run(42, 500);
        if delayed {
            raw["data"]["repository"]["object"]["statusCheckRollup"] = Value::Null;
            selected = run(42, 857);
            selected["workflow_id"] = json!(8);
        }
        let mut other = run(43, 499);
        other["workflow_id"] = json!(9);
        other["run_attempt"] = json!(3);
        let args = [&WATCH[..], &["--run", "857"]].concat();
        let reject = |row: Value, expected: &str| {
            let host = Host::new(vec![
                api(raw.clone()),
                runs(vec![row.clone(), other.clone()]),
            ]);
            let (exit, result) = if delayed {
                host.watch(&args, b"")
            } else {
                host.status()
            };
            assert_eq!(result["error"], expected, "{row} -> {result}");
            assert_eq!((exit, result["outcome"].as_str()), (2, Some("unknown")));
            assert_eq!(result["checks"], json!([]));
            assert_eq!(result["receipts"].as_array().unwrap().len(), 2);
            let calls = host.calls();
            assert_eq!(calls.len(), 2);
            assert_eq!(calls[1]["stdin"], "");
            if delayed {
                assert!(host.waits().is_empty());
            }
        };

        // Repair one field at a time. JSON null is explicit, absence is not.
        let mut row = selected.clone();
        row.as_object_mut().unwrap().remove("status");
        row.as_object_mut().unwrap().remove("run_number");
        row["conclusion"] = json!(false);
        reject(row.clone(), "invalid remote field /conclusion");
        row["conclusion"] = Value::Null;
        reject(row.clone(), "invalid remote field /status");
        row["status"] = json!("completed");
        reject(row.clone(), "unknown completed workflow conclusion");
        row["status"] = json!("in_progress");
        reject(row, "invalid Actions run ID");

        // A valid neighbouring row and the run ID cannot supply missing identity.
        for key in ["run_number", "check_suite_id", "run_attempt"] {
            let mut row = selected.clone();
            row.as_object_mut().unwrap().remove(key);
            reject(row.clone(), "invalid Actions run ID");
            for value in [json!(0), json!("1"), json!(1.5)] {
                row[key] = value;
                reject(row.clone(), "invalid Actions run ID");
            }
        }
    }

    #[test]
    fn required_listing_keeps_action_field_errors() {
        check_action_fields(false);
    }

    #[test]
    fn deferred_listing_keeps_action_field_errors() {
        check_action_fields(true);
    }

    #[test]
    fn selected_run_fallback_uses_the_same_head_sharing_decision() {
        let args = [&WATCH[..], &["--run", "857"]].concat();
        let mut selected = run(42, 857);
        selected["workflow_id"] = json!(8);
        selected["referenced_workflows"] = json!([]);
        selected["pull_requests"]
            .as_array_mut()
            .unwrap()
            .truncate(1);
        let mut view = push_run();
        view["workflowDatabaseId"] = json!(8);
        view["event"] = json!("pull_request");
        view["headBranch"] = json!("integration/change");
        view["headSha"] = json!(HEAD);
        view["status"] = json!("completed");
        view["conclusion"] = json!("success");
        view["attempt"] = json!(1);

        // Workflow 7 cannot satisfy the PR. Only workflow 8 has a single matching link.
        for (shared, delayed) in [(true, false), (true, true), (false, false)] {
            let mut raw = observation(false);
            if shared {
                raw["data"]["repository"]["object"]["associatedPullRequests"]["totalCount"] =
                    json!(2);
            }
            if delayed {
                raw["data"]["repository"]["object"]["statusCheckRollup"] = Value::Null;
            }
            let host = Host::new(vec![
                api(raw),
                runs(vec![selected.clone(), run(43, 500)]),
                run_view(&view),
                api(observation(false)),
                runs(vec![run(42, 500)]),
            ]);
            let (exit, result) = host.watch(&args, b"");
            let calls = host.calls();
            if shared {
                assert_eq!(
                    (exit, result["outcome"].as_str()),
                    (2, Some("unknown")),
                    "{result}"
                );
                assert_eq!(
                    result["error"], "missing Actions merge evidence",
                    "{result}"
                );
                assert_eq!(result["checks"], json!([]));
                assert_eq!(calls.len(), 2);
            } else {
                assert_eq!(
                    (exit, result["outcome"].as_str()),
                    (0, Some("passed")),
                    "{result}"
                );
                assert_eq!(result["checks"], json!([{"name":NAME,"state":"SUCCESS"}]));
                assert_eq!(calls.len(), 5);
                assert_eq!(calls[2]["args"][2], "857");
                assert_eq!(calls[2]["stdin"], "");
            }
            assert_eq!(result["receipts"].as_array().unwrap().len(), calls.len());
            assert!(host.waits().is_empty());
        }
    }

    #[test]
    fn selected_run_scan_failure_survives_both_listing_paths() {
        let args = [&WATCH[..], &["--run", "857"]].concat();
        for delayed in [false, true] {
            let mut raw = observation(true);
            if delayed {
                raw["data"]["repository"]["object"]["statusCheckRollup"] = Value::Null;
            }
            let mut selected = run(42, 857);
            selected["workflow_id"] = json!(8);
            selected["referenced_workflows"] = json!([]);
            let host = Host::new(vec![
                api(raw),
                runs(vec![selected, run(43, 500)]),
                run_view(&push_run()),
            ]);
            let (exit, result) = host.watch(&args, b"");
            assert_eq!((exit, result["outcome"].as_str()), (2, Some("unknown")));
            assert_eq!(
                result["error"], "missing Actions merge evidence",
                "{delayed}"
            );
            assert_eq!(result["checks"], json!([]));
            assert_eq!(result["receipts"].as_array().unwrap().len(), 2);
            assert_eq!(host.calls().len(), 2);
            assert!(host.waits().is_empty());
        }
    }

    #[test]
    fn a_foreign_workflow_cannot_replace_the_first_run_or_mask_the_pin_error() {
        let args = [&WATCH[..], &["--run", "857"]].concat();
        let mut selected = run(42, 857);
        selected["workflow_id"] = json!(8);
        selected["run_attempt"] = json!(3);
        selected["status"] = json!("in_progress");
        selected["conclusion"] = Value::Null;
        let mut first = push_run();
        first["workflowDatabaseId"] = json!(8);
        first["event"] = json!("pull_request");
        first["headBranch"] = json!("integration/change");
        first["headSha"] = json!(HEAD);
        first["attempt"] = json!(3);
        let mut last = first.clone();
        last["url"] = json!("https://github.com/example/host/actions/runs/857/attempts/3");
        last["status"] = json!("completed");
        last["conclusion"] = json!("success");
        last["workflowDatabaseId"] = json!(9);
        last["event"] = json!("push");
        let host = Host::new(vec![
            api(observation(true)),
            runs(vec![selected, run(43, 500)]),
            run_view(&first),
            json!({"prefix":["run","watch"]}),
            run_view(&last),
        ]);
        let (exit, report) = host.watch(&args, b"");
        assert_eq!(exit, 2, "{report}");
        assert_eq!(
            report["error"],
            "selected Actions workflow or attempt changed"
        );
        assert_eq!(report["run"], first);
        assert_eq!(report["observed_head"], HEAD);
        assert_eq!(report["outcome"], "unknown");
        assert_eq!(host.calls().len(), 5);
        assert!(host.waits().is_empty());
    }

    #[test]
    fn a_third_attempt_must_match_before_wait_and_at_readback() {
        let args = [&WATCH[..], &["--run", "857"]].concat();
        let mut selected = run(42, 857);
        selected["workflow_id"] = json!(8);
        selected["run_attempt"] = json!(3);
        selected["status"] = json!("in_progress");
        selected["conclusion"] = Value::Null;
        for (initial, workflow, exit, count) in [(2, 8, 2, 3), (3, 9, 2, 5), (3, 8, 0, 7)] {
            let mut view = push_run();
            view["workflowDatabaseId"] = json!(8);
            view["event"] = json!("pull_request");
            view["headBranch"] = json!("integration/change");
            view["headSha"] = json!(HEAD);
            view["attempt"] = json!(initial);
            let mut last = view.clone();
            last["workflowDatabaseId"] = json!(workflow);
            last["status"] = json!("completed");
            last["conclusion"] = json!("success");
            last["url"] = json!("https://github.com/example/host/actions/runs/857/attempts/3");
            let host = Host::new(vec![
                api(observation(true)),
                runs(vec![selected.clone(), run(43, 500)]),
                run_view(&view),
                json!({"prefix":["run","watch"]}),
                run_view(&last),
                api(observation(true)),
                runs(vec![run(42, 500)]),
            ]);
            let (code, result) = host.watch(&args, b"");
            let calls = host.calls();
            assert_eq!((code, calls.len()), (exit, count), "{result}");
            assert_eq!(result["receipts"].as_array().unwrap().len(), count);
            assert_eq!(calls[2]["args"][2], "857");
            if initial == 3 {
                assert_eq!(
                    calls[3]["args"],
                    json!([
                        "run",
                        "watch",
                        "857",
                        "--repo",
                        "example/host",
                        "--interval",
                        "60",
                        "--compact"
                    ])
                );
                assert_eq!(calls[3]["stdin"], "");
                assert!(
                    calls[4]["args"]
                        .as_array()
                        .unwrap()
                        .ends_with(&[json!("--attempt"), json!("3")])
                );
            }
            if exit == 0 {
                assert_eq!(result["outcome"], "passed");
                assert_eq!(result["run"], last);
            } else {
                assert_eq!(result["outcome"], "unknown");
                assert_eq!(
                    result["error"],
                    "selected Actions workflow or attempt changed"
                );
            }
            assert!(host.waits().is_empty());
        }
    }

    #[test]
    fn selected_rerun_pins_its_own_workflow_and_listed_attempt_before_waiting() {
        let args = [&WATCH[..], &["--run", "857"]].concat();
        let mut extra = run(42, 857);
        extra["workflow_id"] = json!(8);
        extra["run_number"] = json!(53);
        extra["run_attempt"] = json!(2);
        for (listed, workflow, attempt) in [
            (true, 8, 1),
            (true, 7, 2),
            (true, 8, 2),
            (false, 8, 1),
            (false, 8, 2),
        ] {
            let mut raw = observation(true);
            let other = if listed {
                run(43, 500)
            } else {
                raw["data"]["repository"]["object"]["statusCheckRollup"] = Value::Null;
                json!({"id":500,"workflow_id":7})
            };
            let mut view = push_run();
            view["workflowDatabaseId"] = json!(workflow);
            view["event"] = json!("pull_request");
            view["headBranch"] = json!("integration/change");
            view["headSha"] = json!(HEAD);
            view["status"] = json!("completed");
            view["conclusion"] = json!("success");
            view["attempt"] = json!(attempt);
            let host = Host::new(vec![
                api(raw),
                runs(vec![extra.clone(), other]),
                run_view(&view),
                api(observation(true)),
                runs(vec![run(42, 500)]),
            ]);
            let (exit, result) = host.watch(&args, b"");
            let calls = host.calls();
            assert_eq!(calls[2]["args"][2], "857");
            assert!(host.waits().is_empty());
            if (workflow, attempt) == (8, 2) {
                assert_eq!((exit, calls.len()), (0, 5));
            } else {
                assert_eq!((exit, calls.len()), (2, 3), "{workflow}/{attempt}");
                assert_eq!(result["outcome"], "unknown");
                assert_eq!(
                    result["error"],
                    "selected Actions workflow or attempt changed"
                );
            }
        }
    }

    #[test]
    fn pending_required_result_checks_selected_workflow_in_the_same_listing() {
        let args = [&WATCH[..], &["--run", "857"]].concat();
        for valid in [false, true] {
            let mut extra = run(42, 857);
            extra["workflow_id"] = json!(8);
            if !valid {
                extra["referenced_workflows"] = json!([]);
            }
            let mut view = push_run();
            view["workflowDatabaseId"] = json!(8);
            view["event"] = json!("pull_request");
            view["headBranch"] = json!("integration/change");
            view["headSha"] = json!(HEAD);
            view["status"] = json!("completed");
            view["conclusion"] = json!("success");
            view["attempt"] = json!(1);
            let host = Host::new(vec![
                api(observation(true)),
                runs(vec![extra, run(43, 500)]),
                run_view(&view),
                api(observation(true)),
                runs(vec![run(42, 500)]),
            ]);
            let (code, _) = host.watch(&args, b"");
            assert_eq!(
                (code, host.calls().len()),
                if valid { (0, 5) } else { (2, 2) }
            );
        }
    }

    #[test]
    fn shared_run_wait_rejects_the_wrong_event_before_waiting() {
        let mut raw = observation(true);
        raw.pointer_mut(CONTEXT_NODES).unwrap()[0]["status"] = json!("IN_PROGRESS");
        raw.pointer_mut(CONTEXT_NODES).unwrap()[0]["conclusion"] = Value::Null;
        let args = [&WATCH[..], &["--run", "857"]].concat();
        for (pr, attempt, calls) in [(43, 1, 2), (42, 2, 3), (42, 1, 5)] {
            let mut view = push_run();
            view["workflowDatabaseId"] = json!(7);
            view["event"] = json!("pull_request");
            view["headBranch"] = json!("integration/change");
            view["headSha"] = json!(HEAD);
            view["status"] = json!("completed");
            view["conclusion"] = json!("success");
            view["attempt"] = json!(attempt);
            let listing = runs(vec![run(43, 500), run(pr, 857)]);
            let host = Host::new(vec![
                api(raw.clone()),
                listing.clone(),
                run_view(&view),
                api(raw.clone()),
                listing,
            ]);
            let (exit, _) = host.watch(&args, b"");
            assert_eq!(host.calls().len(), calls);
            assert_eq!(exit, if calls == 5 { 3 } else { 2 });
        }
    }

    #[test]
    fn a_newer_target_without_a_required_job_suppresses_the_old_success() {
        let mut current = run(42, 501);
        current["status"] = json!("in_progress");
        current["conclusion"] = Value::Null;
        let host = Host::new(vec![
            api(observation(true)),
            runs(vec![current, run(42, 500)]),
        ]);
        let (code, result) = host.status();
        assert_eq!(
            (code, result["checks"][0]["state"].as_str()),
            (3, Some("MISSING"))
        );
    }

    #[test]
    fn latest_target_uses_workflow_sequence_even_when_run_ids_order_it_backwards() {
        // Only run 500 has a job. An older success cannot fill a newer run's gap.
        for (id, number, expected) in [(499, 501, (3, "MISSING")), (501, 499, (0, "SUCCESS"))] {
            let mut other = run(42, id);
            other["run_number"] = json!(number);
            let host = Host::new(vec![
                api(observation(true)),
                runs(vec![other, run(42, 500)]),
            ]);
            let (code, result) = host.status();
            assert_eq!(
                (code, result["checks"][0]["state"].as_str()),
                (expected.0, Some(expected.1))
            );
            assert_eq!(host.calls().len(), 2);
        }
    }

    #[test]
    fn repeated_run_numbers_are_ambiguous_only_within_one_workflow() {
        for pr in [42, 43] {
            let mut duplicate = run(pr, 501);
            duplicate["run_number"] = json!(500);
            let host = Host::new(vec![
                api(observation(true)),
                runs(vec![run(42, 500), duplicate]),
            ]);
            let (code, result) = host.status();
            assert_eq!(code, 2);
            assert_eq!(result["error"], "duplicate Actions run number");
            assert_eq!(host.calls().len(), 2);
        }

        let (raw, current, mut green) = same_name_rerun(false);
        green["run_number"] = current["run_number"].clone();
        let host = Host::new(vec![api(raw), runs(vec![current, green])]);
        let (code, result) = host.status();
        assert_eq!(code, 3);
        assert_eq!(result["checks"][0]["state"], "MISSING");
        assert_eq!(host.calls().len(), 2);
    }

    #[test]
    fn first_actions_error_follows_run_id_order_including_unselected_workflows() {
        // The list order is deliberately the reverse of the run ID order.
        // A valid but unrelated workflow needs no PR, status or suite fields.
        let skipped = json!({"id":498,"workflow_id":8});
        for (workflow, expected) in [
            (0, "invalid Actions run ID"),
            (7, "invalid remote field /conclusion"),
            (8, "unknown or inconsistent workflow status"),
        ] {
            let mut earlier = run(42, 499);
            earlier["workflow_id"] = json!(workflow);
            earlier.as_object_mut().unwrap().remove("conclusion");
            earlier.as_object_mut().unwrap().remove("status");
            let mut later = run(42, 500);
            later["status"] = json!("invalid");
            let host = Host::new(vec![
                api(observation(true)),
                runs(vec![later, earlier, skipped.clone()]),
            ]);
            let (code, result) = host.status();
            assert_eq!((code, result["outcome"].as_str()), (2, Some("unknown")));
            assert_eq!(result["error"], expected, "workflow {workflow}");
            assert_eq!(host.calls().len(), 2);
        }
    }

    #[test]
    fn a_later_missing_workflow_cannot_hide_or_displace_the_first_error() {
        for invalid in [false, true] {
            let mut first = run(42, 500);
            if invalid {
                first["status"] = json!("invalid");
            }
            let host = Host::new(vec![
                api(observation(true)),
                runs(vec![json!({"id":501}), first]),
            ]);
            let (code, result) = host.status();
            assert_eq!((code, result["outcome"].as_str()), (2, Some("unknown")));
            let expected = if invalid {
                "unknown or inconsistent workflow status"
            } else {
                "invalid Actions run ID"
            };
            assert_eq!(result["error"], expected);
            assert_eq!(host.calls().len(), 2);
        }
    }

    #[test]
    fn an_unrelated_event_fails_before_its_missing_conclusion() {
        let mut row = run(42, 500);
        row["event"] = json!("push");
        row.as_object_mut().unwrap().remove("conclusion");
        let host = Host::new(vec![api(observation(true)), runs(vec![row])]);
        let (code, result) = host.status();
        assert_eq!((code, result["outcome"].as_str()), (2, Some("unknown")));
        assert_eq!(result["error"], "Actions run identity mismatch");
        assert_eq!(host.calls().len(), 2);
    }

    #[test]
    fn selected_run_must_be_latest_in_its_own_workflow() {
        let args = [&WATCH[..], &["--run", "857"]].concat();
        let mut selected = run(42, 857);
        selected["workflow_id"] = json!(8);
        let mut newer = run(42, 858);
        newer["workflow_id"] = json!(8);
        let host = Host::new(vec![
            api(observation(true)),
            runs(vec![newer, run(43, 500), selected]),
        ]);
        let (code, result) = host.watch(&args, b"");
        assert_eq!((code, result["outcome"].as_str()), (2, Some("unknown")));
        assert_eq!(
            result["error"],
            "selected Actions run does not belong to the current PR"
        );
        assert_eq!(host.calls().len(), 2);
    }

    #[test]
    fn foreign_number_survives_an_intervening_workflow_but_cannot_set_the_maximum() {
        let (mut raw, _, _) = same_name_rerun(false);
        raw.pointer_mut(CONTEXT_NODES).unwrap()[0]["checkSuite"]["workflowRun"]["runAttempt"] =
            json!(1);
        // Both workflows are selected. Only run 500 belongs to this PR.
        let mut other = run(43, 501);
        other["workflow_id"] = json!(8);
        other["run_number"] = json!(900);
        for duplicate in [false, true] {
            let mut foreign = run(43, 499);
            foreign["run_number"] = json!(900);
            let mut rows = vec![foreign, run(42, 500), other.clone()];
            if duplicate {
                let mut repeated = run(42, 502);
                repeated["run_number"] = json!(900);
                repeated.as_object_mut().unwrap().remove("run_attempt");
                rows.push(repeated);
            }
            let host = Host::new(vec![api(raw.clone()), runs(rows)]);
            let (code, result) = host.status();
            if duplicate {
                assert_eq!(code, 2);
                assert_eq!(result["error"], "duplicate Actions run number");
            } else {
                assert_eq!(code, 0, "{result}");
                assert_eq!(result["checks"][0]["state"], "SUCCESS");
            }
            assert_eq!(host.calls().len(), 2);
        }
    }

    #[test]
    fn status_precedes_duplicate_run_number_and_duplicate_precedes_missing_suite() {
        for (status, number, expected) in [
            ("invalid", 500, "unknown or inconsistent workflow status"),
            ("completed", 500, "duplicate Actions run number"),
            ("completed", 501, "invalid Actions run ID"),
        ] {
            let mut next = run(42, 501);
            next["status"] = json!(status);
            next["run_number"] = json!(number);
            next.as_object_mut().unwrap().remove("check_suite_id");
            let host = Host::new(vec![api(observation(true)), runs(vec![run(42, 500), next])]);
            let (exit, result) = host.status();
            assert_eq!((exit, result["outcome"].as_str()), (2, Some("unknown")));
            assert_eq!(result["error"], expected, "{status} #{number}");
            assert_eq!(host.calls().len(), 2);
        }
    }

    #[test]
    fn the_latest_pr_run_wins_even_when_associations_are_unique() {
        let mut value = observation(false);
        let nodes = value
            .pointer_mut(CONTEXT_NODES)
            .unwrap()
            .as_array_mut()
            .unwrap();
        let mut second = nodes[0].clone();
        second["databaseId"] = json!(101);
        second["conclusion"] = json!("FAILURE");
        second["checkSuite"]["databaseId"] = json!(201);
        second["checkSuite"]["workflowRun"]["databaseId"] = json!(501);
        second["checkSuite"]["checkRuns"]["nodes"] = json!([{"databaseId":101}]);
        nodes.push(second);
        let mut newer = run(42, 501);
        newer["conclusion"] = json!("failure");
        let host = Host::new(vec![api(value), runs(vec![newer, run(42, 500)])]);
        let (exit, result) = host.status();
        assert_eq!(
            (exit, result["checks"][0]["state"].as_str()),
            (1, Some("FAILURE"))
        );
    }

    #[test]
    fn a_rerun_in_progress_cannot_publish_an_earlier_success() {
        let mut value = observation(true);
        value.pointer_mut(CONTEXT_NODES).unwrap()[0]["checkSuite"]["workflowRun"]["runAttempt"] =
            json!(2);
        let mut current = run(42, 500);
        current["run_attempt"] = json!(2);
        current["status"] = json!("in_progress");
        current["conclusion"] = Value::Null;
        let host = Host::new(vec![api(value), runs(vec![current])]);
        assert_eq!(host.status().0, 3);
    }

    #[test]
    fn shared_identity_must_survive_all_pages_and_the_original_byte_limit() {
        let mut first = observation(true);
        let mut last = first.clone();
        let path = "/data/repository/object/statusCheckRollup/contexts";
        first.pointer_mut(path).unwrap()["totalCount"] = json!(2);
        first.pointer_mut(path).unwrap()["pageInfo"] = json!({"hasNextPage":true,"endCursor":"c1"});
        first.pointer_mut(path).unwrap()["nodes"] = json!([{"__typename":"StatusContext",
            "context":"optional","state":"SUCCESS","commit":{"oid":HEAD}}]);
        last.pointer_mut(path).unwrap()["totalCount"] = json!(2);
        let valid = runs(vec![run(42, 500)]);
        let mut changed = last.clone();
        changed["data"]["repository"]["pullRequest"]["potentialMergeCommit"]["oid"] = json!(OTHER);
        let host = Host::new(vec![api(first.clone()), api(changed), valid.clone()]);
        assert_eq!(host.status().0, 2);
        assert_eq!(host.calls().len(), 2);
        let limit = 8192;
        let size = first.to_string().len()
            + last.to_string().len()
            + valid["stdout"].as_str().unwrap().len();
        for (extra, exit) in [(0, 0), (1, 2)] {
            let mut reply = valid.clone();
            reply["stderr"] = json!("x".repeat(limit - size + extra));
            let host = Host::new(vec![api(first.clone()), api(last.clone()), reply]);
            let mut config: Value = serde_json::from_slice(
                &fs::read(host.root.path().join(".chrono-harness/pr.json")).unwrap(),
            )
            .unwrap();
            config["output_limit_bytes"] = json!(limit);
            host.write_config(config);
            assert_eq!(host.status().0, exit);
            assert_eq!(host.calls().len(), 3);
        }
    }

    #[test]
    fn denied_or_truncated_actions_read_never_retries() {
        let mut denied = runs(vec![]);
        denied["exit"] = json!(1);
        denied["stderr"] = json!("HTTP 403: Forbidden");
        let host = Host::new(vec![api(observation(true)), denied]);
        let (exit, result) = host.status();
        assert_eq!(exit, 2);
        assert!(
            result["error"]
                .as_str()
                .unwrap()
                .contains("read Actions runs")
        );
        assert_eq!(host.calls().len(), 2);
        let mut truncated = runs(vec![]);
        truncated["stdout"] =
            json!(json!({"total_count":2,"workflow_runs":[run(42,500)]}).to_string());
        let host = Host::new(vec![api(observation(true)), truncated]);
        assert_eq!(host.status().0, 2);
        assert_eq!(host.calls().len(), 2);
    }

    #[test]
    fn actions_id_errors_precede_workflow_selection_in_response_order() {
        let other = |id| json!({"id":id,"workflow_id":88});
        for (rows, expected) in [
            (vec![run(42, 500), other(0)], "invalid Actions ID"),
            (vec![other(1), other(1), other(0)], "duplicate Actions ID"),
            (vec![other(1), json!({}), other(1)], "invalid Actions ID"),
        ] {
            let host = Host::new(vec![api(observation(true)), runs(rows)]);
            let (code, result) = host.status();
            assert_eq!((code, result["outcome"].as_str()), (2, Some("unknown")));
            assert_eq!(result["error"], expected);
            assert_eq!(host.calls().len(), 2);
        }
    }

    #[test]
    fn actions_pages_keep_the_first_total_and_stop_at_the_first_error() {
        let page = |number: u64, total: u64, rows: Vec<Value>| {
            let mut reply = runs(vec![]);
            reply["prefix"][1] = json!(format!(
                "repos/example/host/actions/runs?head_sha={HEAD}&event=pull_request&per_page=100&page={number}"
            ));
            reply["stdout"] = json!(json!({"total_count":total,"workflow_runs":rows}).to_string());
            reply
        };
        let rows = |start: u64| {
            (start..start + 100)
                .map(|id| json!({"id":id,"workflow_id":88}))
                .collect()
        };
        let first = page(1, 201, rows(1));
        let second = page(2, 201, rows(101));
        let last = page(3, 201, vec![run(42, 500)]);
        let host = Host::new(vec![api(observation(true)), first.clone(), second, last]);
        let (code, result) = host.status();
        assert_eq!((code, result["outcome"].as_str()), (0, Some("passed")));
        assert_eq!(host.calls().len(), 4);

        // Both totals would independently allow a second page of 100 rows.
        let mut missing = page(2, 0, vec![]);
        missing["stdout"] = json!("{}");
        for (reply, expected) in [
            (page(2, 202, rows(101)), "incomplete Actions runs"),
            (page(2, 201, vec![json!({})]), "incomplete Actions runs"),
            (page(2, 201, rows(100)), "duplicate Actions ID"),
            (missing, "missing Actions list"),
        ] {
            let host = Host::new(vec![api(observation(true)), first.clone(), reply]);
            let (code, result) = host.status();
            assert_eq!((code, result["outcome"].as_str()), (2, Some("unknown")));
            assert_eq!(result["error"], expected);
            assert_eq!(host.calls().len(), 3);
        }
    }

    #[test]
    fn non_object_run_page_keeps_the_original_and_reports_a_missing_list() {
        let mut page = runs(vec![]);
        page["stdout"] = json!("[]");
        let host = Host::new(vec![api(observation(true)), page]);
        let (code, result) = host.status();
        assert_eq!((code, result["outcome"].as_str()), (2, Some("unknown")));
        assert_eq!(result["error"], "missing Actions list");
        assert_eq!(host.calls().len(), 2);
        assert_eq!(
            result["receipts"][1]["stdout_bytes"],
            json!(b"[]".as_slice())
        );
    }

    #[test]
    fn non_object_attempt_page_stops_before_consuming_jobs() {
        let mut raw = observation(false);
        raw.pointer_mut(CONTEXT_NODES).unwrap()[0]["checkSuite"]["workflowRun"]["runAttempt"] =
            json!(2);
        let mut current = run(42, 500);
        current["run_attempt"] = json!(2);
        let mut page = jobs(2, 100);
        page["stdout"] = json!("false");
        let host = Host::new(vec![api(raw), runs(vec![current]), page]);
        let (code, result) = host.status();
        assert_eq!((code, result["outcome"].as_str()), (2, Some("unknown")));
        assert_eq!(result["error"], "missing Actions list");
        assert_eq!(host.calls().len(), 3);
        assert_eq!(
            result["receipts"][2]["stdout_bytes"],
            json!(b"false".as_slice())
        );
    }

    #[test]
    fn failed_attempt_page_keeps_the_original_receipt_and_stops() {
        let mut raw = observation(false);
        raw.pointer_mut(CONTEXT_NODES).unwrap()[0]["checkSuite"]["workflowRun"]["runAttempt"] =
            json!(2);
        let mut current = run(42, 500);
        current["run_attempt"] = json!(2);
        let mut first = jobs(2, 100);
        let rows: Vec<_> = (1..=100).map(|id| json!({"id":id})).collect();
        first["stdout"] = json!(json!({"total_count":101,"jobs":rows}).to_string());
        let mut denied = jobs(2, 101);
        denied["prefix"][1] =
            json!("repos/example/host/actions/runs/500/attempts/2/jobs?per_page=100&page=2");
        denied["exit"] = json!(1);
        denied["stderr"] = json!("HTTP 403: Forbidden");
        let host = Host::new(vec![api(raw), runs(vec![current]), first, denied]);
        let (code, result) = host.status();
        assert_eq!((code, result["outcome"].as_str()), (2, Some("unknown")));
        assert!(
            result["error"]
                .as_str()
                .unwrap()
                .contains("read Actions attempt jobs")
        );
        assert_eq!(host.calls().len(), 4);
        let receipt = &result["receipts"][3];
        assert_eq!(receipt["exit_code"], 1);
        assert_eq!(
            receipt["stderr_bytes"],
            json!(b"HTTP 403: Forbidden".as_slice())
        );
    }

    #[test]
    fn shared_actions_pages_are_complete_and_deduplicated() {
        let mut first = runs(vec![]);
        let rows: Vec<_> = (1..=100)
            .map(|id| json!({"id":id,"workflow_id":88}))
            .collect();
        first["stdout"] = json!(json!({"total_count":101,"workflow_runs":rows}).to_string());
        for (total, id, exit) in [(101, 500, 0), (100, 500, 2), (101, 100, 2)] {
            let mut item = run(42, 500);
            item["id"] = json!(id);
            let mut last = runs(vec![]);
            last["prefix"][1] = json!(format!(
                "repos/example/host/actions/runs?head_sha={HEAD}&event=pull_request&per_page=100&page=2"
            ));
            last["stdout"] = json!(json!({"total_count":total,"workflow_runs":[item]}).to_string());
            let host = Host::new(vec![api(observation(true)), first.clone(), last]);
            assert_eq!(host.status().0, exit);
            assert_eq!(host.calls().len(), 3);
        }
    }

    #[test]
    fn shared_mergeability_and_missing_app_are_not_overridden_by_success() {
        let mut unknown = observation(true);
        unknown["data"]["repository"]["pullRequest"]["mergeable"] = json!("UNKNOWN");
        let host = Host::new(vec![policy(15368), api(unknown), runs(vec![run(42, 500)])]);
        assert_eq!(
            host.receipt(&[&WATCH[..], &["--protected-receipt"]].concat(), b"")
                .0,
            69
        );
        for (key, bad) in [("app", Value::Null), ("workflowRun", Value::Null)] {
            let mut value = observation(true);
            value.pointer_mut(CONTEXT_NODES).unwrap()[0]["checkSuite"][key] = bad;
            assert_eq!(Host::new(vec![api(value)]).status().0, 2);
        }
    }

    #[test]
    fn incomplete_associations_and_identity_drift_cannot_supply_success() {
        for key in ["event", "databaseId", "runAttempt", "workflow"] {
            let mut value = observation(false);
            value.pointer_mut(CONTEXT_NODES).unwrap()[0]["checkSuite"]["workflowRun"][key] =
                Value::Null;
            assert_eq!(Host::new(vec![api(value)]).status().0, 2, "{key}");
        }
        let mut value = observation(false);
        value["data"]["repository"]["pullRequest"]["headRef"]["associatedPullRequests"]["pageInfo"]
            ["hasNextPage"] = json!(true);
        let mut sole = run(42, 500);
        sole["referenced_workflows"] = json!([]);
        sole["pull_requests"].as_array_mut().unwrap().truncate(1);
        let host = Host::new(vec![api(value), runs(vec![sole])]);
        assert_eq!(host.status().0, 2);
    }

    #[test]
    fn same_number_in_another_repository_does_not_establish_uniqueness() {
        let mut value = observation(false);
        value["data"]["repository"]["pullRequest"]["headRef"]["associatedPullRequests"]["nodes"]
            [0]["repository"]["nameWithOwner"] = json!("other/host");
        let mut sole = run(42, 500);
        sole["referenced_workflows"] = json!([]);
        sole["pull_requests"].as_array_mut().unwrap().truncate(1);
        let host = Host::new(vec![api(value), runs(vec![sole])]);
        assert_eq!(host.status().0, 2);
    }

    #[test]
    fn a_single_association_cannot_relabel_a_closed_pr_run() {
        for with_ref in [true, false] {
            let mut old = run(43, 500);
            old["head_branch"] = json!("other/branch");
            old["pull_requests"].as_array_mut().unwrap().truncate(1);
            if !with_ref {
                old["referenced_workflows"] = json!([]);
            }
            let host = Host::new(vec![api(observation(false)), runs(vec![old])]);
            let (code, result) = host.status();
            assert_eq!(
                (code, result["checks"][0]["state"].as_str()),
                (3, Some("MISSING"))
            );
            assert_eq!(host.calls().len(), 2);
        }
    }

    #[test]
    fn single_pr_still_requires_actual_source_and_current_attempt() {
        let mut sole = run(42, 500);
        sole["referenced_workflows"] = json!([]);
        sole["pull_requests"].as_array_mut().unwrap().truncate(1);
        for (key, value) in [
            ("head_repository", Value::Null),
            ("created_at", json!("2026-01-01T23:59:59Z")),
            ("run_attempt", json!(2)),
            ("check_suite_id", json!(201)),
            ("head_sha", json!(OTHER)),
            ("event", json!("push")),
        ] {
            let mut row = sole.clone();
            row[key] = value;
            let host = Host::new(vec![api(observation(false)), runs(vec![row])]);
            assert_eq!(host.status().0, 2, "{key}");
        }
        let host = Host::new(vec![api(observation(false)), runs(vec![sole])]);
        assert_eq!(host.status().0, 0);
        assert_eq!(host.calls().len(), 2);
    }

    fn dependency(version: &str) -> Value {
        json!({"path":format!("other/repo/.github/workflows/build.yml@{version}"),"sha":OTHER})
    }

    #[test]
    fn external_reusable_workflows_preserve_a_unique_sources_result() {
        let mut tag = dependency("v2");
        tag["ref"] = json!("refs/tags/v2");
        let mut branch = dependency("main");
        branch["ref"] = json!("refs/heads/main");
        for reference in [tag, dependency(OTHER), branch] {
            let mut sole = run(42, 500);
            sole["pull_requests"].as_array_mut().unwrap().truncate(1);
            sole["referenced_workflows"] = json!([reference]);
            for (state, code) in [("SUCCESS", 0), ("FAILURE", 1)] {
                let mut raw = observation(false);
                raw.pointer_mut(CONTEXT_NODES).unwrap()[0]["conclusion"] = json!(state);
                sole["conclusion"] = json!(state.to_ascii_lowercase());
                let host = Host::new(vec![api(raw), runs(vec![sole.clone()])]);
                let (exit, result) = host.status();
                assert_eq!(
                    (exit, result["checks"][0]["state"].as_str()),
                    (code, Some(state)),
                    "{reference}"
                );
                assert_eq!(host.calls().len(), 2);
            }
            let host = Host::new(vec![api(observation(true)), runs(vec![sole])]);
            assert_eq!(host.status().0, 2);
        }
    }

    #[test]
    fn run_source_skips_only_the_foreign_branch_and_preserves_fallback_errors() {
        let check = |raw: Value, row: Value, error: Option<&str>| {
            let host = Host::new(vec![api(raw), runs(vec![row])]);
            let (exit, result) = host.status();
            assert_eq!(host.calls().len(), 2, "{result}");
            assert_eq!(result["receipts"].as_array().unwrap().len(), 2);
            if let Some(reason) = error {
                assert_eq!((exit, result["outcome"].as_str()), (2, Some("unknown")));
                assert_eq!(result["error"], reason);
                assert_eq!(result["checks"], json!([]));
            } else {
                assert_eq!((exit, result["outcome"].as_str()), (0, Some("passed")));
                assert_eq!(result["checks"], json!([{"name":NAME,"state":"SUCCESS"}]));
            }
        };
        let raw = observation(false);
        let mut missing = run(42, 500);
        missing.as_object_mut().unwrap().remove("head_branch");
        missing.as_object_mut().unwrap().remove("event");
        check(
            raw.clone(),
            missing.clone(),
            Some("invalid remote field /head_branch"),
        );
        missing["head_repository"]["full_name"] = json!("example/fork");
        check(
            raw.clone(),
            missing.clone(),
            Some("invalid remote field /event"),
        );
        missing["head_repository"] = Value::Null;
        check(
            raw.clone(),
            missing,
            Some("invalid remote field /head_repository/full_name"),
        );

        let mut no_time = raw.clone();
        no_time["data"]["repository"]["pullRequest"]
            .as_object_mut()
            .unwrap()
            .remove("createdAt");
        let mut row = run(42, 500);
        row.as_object_mut().unwrap().remove("created_at");
        let links = row
            .as_object_mut()
            .unwrap()
            .remove("pull_requests")
            .unwrap();
        // A matching local merge reference needs none of the fallback fields.
        check(no_time.clone(), row.clone(), None);
        row["referenced_workflows"] = json!([]);
        check(
            no_time.clone(),
            row.clone(),
            Some("missing Actions associations"),
        );
        row["pull_requests"] = links;
        // An ambiguous link must not suppress a required field error.
        check(
            no_time,
            row.clone(),
            Some("invalid remote field /createdAt"),
        );
        check(
            raw.clone(),
            row.clone(),
            Some("invalid remote field /created_at"),
        );
        row["pull_requests"].as_array_mut().unwrap().truncate(1);
        for (created, expected) in [
            (
                "2026-01-01T23:59:59Z",
                Some("missing Actions merge evidence"),
            ),
            ("2026-01-02T00:00:00Z", None),
            ("2026-01-02T00:00:01Z", None),
            (
                "2026-01-02T00:00:01.1Z",
                Some("missing Actions merge evidence"),
            ),
            (
                "2026-01-02T00:00:01X",
                Some("missing Actions merge evidence"),
            ),
        ] {
            row["created_at"] = json!(created);
            check(raw.clone(), row.clone(), expected);
        }
    }

    fn check_context_identity(watch: bool) {
        let check = |raw: Value, expected: Option<&str>| {
            let host = Host::new(vec![api(raw)]);
            let (exit, result) = if watch {
                host.watch(&WATCH, b"")
            } else {
                host.status()
            };
            if let Some(reason) = expected {
                assert_eq!(result["error"], reason, "{result}");
                assert_eq!((exit, result["outcome"].as_str()), (2, Some("unknown")));
                assert_eq!(result["checks"], json!([]));
            } else {
                assert_eq!(
                    (exit, result["outcome"].as_str()),
                    (0, Some("passed")),
                    "{result}"
                );
                assert_eq!(result["checks"][0]["state"], "SUCCESS");
            }
            assert_eq!(result["receipts"].as_array().unwrap().len(), 1);
            assert_eq!(host.calls().len(), 1);
            if watch {
                assert!(host.waits().is_empty());
            }
        };

        // A non-Actions check has no run. A malformed run is still present.
        let inconsistent = Some("inconsistent Actions identity");
        let mut other = snapshot();
        check(other.clone(), None);
        other.pointer_mut(CONTEXT_NODES).unwrap()[0]["checkSuite"]["workflowRun"] = json!(false);
        check(other, inconsistent);

        // A suite ID cannot certify the App, even when both could be positive.
        let mut missing = snapshot();
        missing.pointer_mut(CONTEXT_NODES).unwrap()[0]["checkSuite"]["app"] = Value::Null;
        check(missing, Some("missing required check App"));

        // Preserve the JSON type of the attempt, even for a valid decimal.
        let mut actions = required_push_checks(&[(200, NAME, "SUCCESS")]);
        check(actions.clone(), None);
        actions.pointer_mut(CONTEXT_NODES).unwrap()[0]["checkSuite"]["workflowRun"]["runAttempt"] =
            json!("1");
        check(actions, inconsistent);
    }

    #[test]
    fn status_keeps_context_ids_and_nulls_on_their_own_node() {
        check_context_identity(false);
    }

    #[test]
    fn watch_keeps_context_ids_and_nulls_on_their_own_node() {
        check_context_identity(true);
    }

    fn check_workflow_reference(delayed: bool) {
        let mut raw = observation(delayed);
        let mut selected = run(42, if delayed { 857 } else { 500 });
        selected["pull_requests"]
            .as_array_mut()
            .unwrap()
            .truncate(1);
        if delayed {
            raw["data"]["repository"]["object"]["statusCheckRollup"] = Value::Null;
            selected["workflow_id"] = json!(8);
        }
        let args = [&WATCH[..], &["--run", "857"]].concat();
        let check = |references: Value, expected: Option<&str>| {
            let mut row = selected.clone();
            row["referenced_workflows"] = references.clone();
            let mut replies = vec![api(raw.clone()), runs(vec![row])];
            if delayed {
                let mut view = push_run();
                view["workflowDatabaseId"] = json!(8);
                view["event"] = json!("pull_request");
                view["headBranch"] = json!("integration/change");
                view["headSha"] = json!(HEAD);
                view["status"] = json!("completed");
                view["conclusion"] = json!("success");
                view["attempt"] = json!(1);
                replies.extend([
                    run_view(&view),
                    api(observation(true)),
                    runs(vec![run(42, 500)]),
                ]);
            }
            let host = Host::new(replies);
            let (exit, result) = if delayed {
                host.watch(&args, b"")
            } else {
                host.status()
            };
            let calls = host.calls();
            if let Some(reason) = expected {
                assert_eq!(result["error"], reason, "{references} -> {result}");
                assert_eq!((exit, result["outcome"].as_str()), (2, Some("unknown")));
                assert_eq!(result["checks"], json!([]));
                assert_eq!(calls.len(), 2);
            } else {
                assert_eq!(
                    (exit, result["outcome"].as_str()),
                    (0, Some("passed")),
                    "{result}"
                );
                assert_eq!(result["checks"], json!([{"name":NAME,"state":"SUCCESS"}]));
                assert_eq!(calls.len(), if delayed { 5 } else { 2 });
                if delayed {
                    assert_eq!(calls[2]["args"][2], "857");
                }
            }
            assert_eq!(result["receipts"].as_array().unwrap().len(), calls.len());
            assert_eq!(calls[1]["stdin"], "");
            if delayed {
                assert!(host.waits().is_empty());
            }
        };

        // Repair only the first bad field. A valid link cannot rescue broken metadata.
        let invalid = Some("invalid Actions workflow reference");
        let mut dep = json!({"ref":7});
        check(json!([dep]), Some("invalid remote field /sha"));
        dep["sha"] = json!(OTHER);
        check(json!([dep]), Some("invalid remote field /path"));
        dep["path"] = dependency(OTHER)["path"].clone();
        check(json!([dep]), invalid);
        dep["ref"] = Value::Null;
        check(json!([dep]), invalid);

        // A prior local match does not allow a malformed later dependency.
        let mut local = selected["referenced_workflows"][0].clone();
        let mut external = dependency(OTHER);
        for file in ["dir/test.yml", "test.YML", "test.yml.bak"] {
            external["path"] = json!(format!("other/repo/.github/workflows/{file}@{OTHER}"));
            check(json!([local, external]), invalid);
        }
        for name in ["a..b", "a\u{2003}b"] {
            let mut bad = dependency(name);
            bad["ref"] = json!(format!("refs/heads/{name}"));
            check(json!([local, bad]), invalid);
        }
        for suffix in ["42/head", "0/merge", "2147483648/merge"] {
            local["ref"] = json!(format!("refs/pull/{suffix}"));
            check(json!([local]), Some("invalid Actions merge reference"));
        }
        local["ref"] = json!("refs/pull/042/merge");
        check(json!([local]), Some("ambiguous Actions merge reference"));

        local["ref"] = json!("refs/pull/42/merge");
        local["path"] = json!(format!("example/host/.github/workflows/验证.yaml@{MERGE}"));
        let mut named = dependency("refs/heads/topic/验证");
        named["ref"] = json!("refs/heads/topic/验证");
        check(json!([dependency(OTHER), local, named]), None);
    }

    #[test]
    fn required_listing_decodes_workflow_references_in_order() {
        check_workflow_reference(false);
    }

    #[test]
    fn deferred_listing_decodes_workflow_references_in_order() {
        check_workflow_reference(true);
    }

    #[test]
    fn merge_references_keep_the_first_error_across_dependencies_and_a_valid_link() {
        let mut row = run(42, 500);
        row["pull_requests"].as_array_mut().unwrap().truncate(1);
        let current = row["referenced_workflows"][0].clone();
        let mut stale = current.clone();
        stale["sha"] = json!(OTHER);
        stale["path"] = json!(format!("example/host/.github/workflows/test.yml@{OTHER}"));
        let external = dependency(OTHER);
        let malformed = json!({"path": "bad"});
        let conflict = "ambiguous Actions merge reference";
        let missing = "invalid remote field /sha";
        for (references, error) in [
            (json!([current, external, stale]), Some(conflict)),
            (json!([current, external, stale, malformed]), Some(conflict)),
            (json!([current, external, malformed, stale]), Some(missing)),
            (json!([stale]), Some("Actions merge revision mismatch")),
            (json!([current, external, current]), None),
            (json!([external]), None),
        ] {
            row["referenced_workflows"] = references;
            let host = Host::new(vec![api(observation(false)), runs(vec![row.clone()])]);
            let (exit, result) = host.status();
            assert_eq!(host.calls().len(), 2, "{result}");
            assert_eq!(result["receipts"].as_array().unwrap().len(), 2);
            if let Some(reason) = error {
                assert_eq!(
                    (exit, result["outcome"].as_str()),
                    (2, Some("unknown")),
                    "{row}"
                );
                assert_eq!(result["error"], reason, "{row}");
                assert_eq!(result["checks"], json!([]));
            } else {
                assert_eq!(
                    (exit, result["outcome"].as_str()),
                    (0, Some("passed")),
                    "{row}"
                );
                assert_eq!(result["checks"], json!([{"name":NAME,"state":"SUCCESS"}]));
            }
        }
    }

    #[test]
    fn a_dependency_cannot_erase_explicit_merge_evidence() {
        for (number, code) in [(42, 0), (43, 3)] {
            let mut row = run(number, 500);
            row["referenced_workflows"]
                .as_array_mut()
                .unwrap()
                .push(dependency(OTHER));
            let host = Host::new(vec![api(observation(true)), runs(vec![row])]);
            assert_eq!(host.status().0, code);
        }
    }

    #[test]
    fn invalid_or_conflicting_references_cannot_fall_back_to_a_single_link() {
        let mut sole = run(42, 500);
        sole["pull_requests"].as_array_mut().unwrap().truncate(1);
        let local = sole["referenced_workflows"][0].clone();
        for (key, invalid) in [
            ("sha", json!("bad")),
            ("path", json!("bad")),
            ("ref", json!(7)),
            ("ref", json!("refs/pull/42/head")),
            ("ref", json!("refs/pull/42/merge")),
            ("ref", json!("refs/tags/")),
            ("path", dependency(MERGE)["path"].clone()),
        ] {
            let mut bad = dependency(OTHER);
            bad[key] = invalid;
            sole["referenced_workflows"] = json!([bad]);
            let host = Host::new(vec![api(observation(false)), runs(vec![sole.clone()])]);
            assert_eq!(host.status().0, 2, "{key}");
        }
        sole["referenced_workflows"] = json!([
            dependency(OTHER),
            local,
            run(43, 500)["referenced_workflows"][0]
        ]);
        let host = Host::new(vec![api(observation(false)), runs(vec![sole])]);
        assert_eq!(host.status().0, 2);
    }

    #[test]
    fn absent_potential_merge_is_not_confirmation_of_a_unique_merged_run() {
        let mut raw = observation(false);
        let pr = &mut raw["data"]["repository"]["pullRequest"];
        pr["state"] = json!("MERGED");
        pr["mergeable"] = json!("UNKNOWN");
        pr["mergeCommit"] = json!({"oid":MERGE});
        pr.as_object_mut()
            .unwrap()
            .remove("potentialMergeCommit")
            .unwrap();
        let mut row = run(42, 500);
        row["referenced_workflows"] = json!([]);
        row["pull_requests"] = json!([]);
        let first = api(raw.clone());
        let second = runs(vec![row.clone()]);
        let host = Host::new(vec![first.clone(), second.clone()]);
        let (code, result) = host.status();
        assert_eq!(
            (code, result["outcome"].as_str()),
            (2, Some("unknown")),
            "{result}"
        );
        assert_eq!(result["error"], "missing Actions merge evidence");
        assert_eq!(result["pr_state"], "MERGED");
        assert_eq!(result["merge_commit"], MERGE);
        assert_eq!(result["checks"], json!([]));
        assert_eq!(host.calls().len(), 2);
        assert_eq!(result["receipts"].as_array().unwrap().len(), 2);
        for (receipt, step) in result["receipts"]
            .as_array()
            .unwrap()
            .iter()
            .zip([first, second])
        {
            assert_eq!(
                receipt["stdout_bytes"],
                json!(step["stdout"].as_str().unwrap().as_bytes())
            );
        }

        // Missing evidence for the empty, same-repository case must not veto
        // a unique explicit link or a separately identified fork.
        let mut linked = row.clone();
        linked["pull_requests"] = json!([run(42, 500)["pull_requests"][0]]);
        let mut fork = raw.clone();
        fork["data"]["repository"]["pullRequest"]["headRepository"]["nameWithOwner"] =
            json!("contributor/host");
        fork["data"]["repository"]["object"]["associatedPullRequests"] =
            json!({"totalCount":0,"pageInfo":{"hasNextPage":false},"nodes":[]});
        let mut external = row.clone();
        external["head_repository"]["full_name"] = json!("contributor/host");
        let mut confirmed = raw.clone();
        confirmed["data"]["repository"]["pullRequest"]["potentialMergeCommit"] = Value::Null;
        for (page, run) in [(raw, linked), (fork, external), (confirmed, row)] {
            let host = Host::new(vec![api(page), runs(vec![run])]);
            let (code, result) = host.status();
            assert_eq!(
                (code, result["outcome"].as_str()),
                (0, Some("passed")),
                "{result}"
            );
            assert_eq!(result["merge_commit"], MERGE);
            assert_eq!(result["checks"], json!([{"name":NAME,"state":"SUCCESS"}]));
            assert_eq!(host.calls().len(), 2);
        }
    }

    #[test]
    fn empty_same_repository_links_need_a_confirmed_unique_merge() {
        let mut merged = observation(false);
        let pr = &mut merged["data"]["repository"]["pullRequest"];
        pr["state"] = json!("MERGED");
        pr["mergeable"] = json!("UNKNOWN");
        pr["mergeCommit"] = json!({"oid":MERGE});
        pr["potentialMergeCommit"] = Value::Null;
        let mut row = run(42, 500);
        row["referenced_workflows"] = json!([]);
        row["pull_requests"] = json!([]);
        let host = Host::new(vec![api(merged.clone()), runs(vec![row.clone()])]);
        let (code, result) = host.status();
        assert_eq!(
            (code, result["checks"][0]["state"].as_str()),
            (0, Some("SUCCESS"))
        );
        assert_eq!(host.calls().len(), 2);
        let (code, line) = receipt_case(
            "--protected-receipt",
            vec![
                policy(15368),
                api(merged.clone()),
                runs(vec![row.clone()]),
                policy(15368),
            ],
            HEAD,
            "10",
        );
        assert_eq!(code, 0, "{line}");
        let mut shared = merged.clone();
        shared["data"]["repository"]["object"]["associatedPullRequests"]["totalCount"] = json!(2);
        let mut open = observation(false);
        open["data"]["repository"]["pullRequest"]["potentialMergeCommit"] = Value::Null;
        let mut unconfirmed = merged.clone();
        unconfirmed["data"]["repository"]["pullRequest"]["mergeCommit"] = Value::Null;
        let mut conflicting = merged.clone();
        conflicting["data"]["repository"]["pullRequest"]["potentialMergeCommit"] =
            json!({"oid":OTHER});
        for raw in [open, shared, unconfirmed, conflicting] {
            let host = Host::new(vec![api(raw), runs(vec![row.clone()])]);
            assert_eq!(host.status().0, 2);
        }
        let mut wrong = row.clone();
        wrong["pull_requests"] = json!([run(42, 500)["pull_requests"][1]]);
        let host = Host::new(vec![api(merged.clone()), runs(vec![wrong])]);
        assert_eq!(host.status().0, 2);
        row["created_at"] = json!("2026-01-01T23:59:59Z");
        let host = Host::new(vec![api(merged), runs(vec![row])]);
        assert_eq!(host.status().0, 2);
    }

    #[test]
    fn fork_without_reusable_workflows_and_non_actions_checks_still_pass() {
        let mut fork = observation(false);
        fork["data"]["repository"]["pullRequest"]["headRepository"]["nameWithOwner"] =
            json!("contributor/host");
        fork["data"]["repository"]["object"]["associatedPullRequests"] =
            json!({"totalCount":0,"pageInfo":{"hasNextPage":false},"nodes":[]});
        let mut other = observation(true);
        let suite = &mut other.pointer_mut(CONTEXT_NODES).unwrap()[0]["checkSuite"];
        suite["app"]["databaseId"] = json!(123);
        suite["workflowRun"] = Value::Null;
        let mut sole = run(42, 500);
        sole["head_repository"]["full_name"] = json!("contributor/host");
        sole["pull_requests"] = json!([]);
        sole["referenced_workflows"] = json!([]);
        let host = Host::new(vec![api(fork), runs(vec![sole])]);
        assert_eq!(host.status().0, 0);
        assert_eq!(host.calls().len(), 2);
        let host = Host::new(vec![api(other.clone())]);
        assert_eq!(host.status().0, 0);
        assert_eq!(host.calls().len(), 1);
        let (code, _) = receipt_case(
            "--protected-receipt",
            vec![policy(15368), api(other)],
            HEAD,
            "10",
        );
        assert_eq!(code, 124);
    }
}

#[cfg(not(verus_keep_ghost))]
fn required_push_checks(rows: &[(u64, &str, &str)]) -> Value {
    let mut reply = pr_event::observation(false);
    let checks = reply.pointer_mut(CONTEXT_NODES).unwrap();
    let template = checks[0].clone();
    let mut nodes = Vec::new();
    for (id, &(suite, name, state)) in rows.iter().enumerate() {
        let mut row = template.clone();
        row["databaseId"] = json!(100 + id);
        row["name"] = json!(name);
        row["conclusion"] = json!(state);
        let source = &mut row["checkSuite"];
        source["databaseId"] = json!(suite);
        source["workflowRun"]["event"] = json!("push");
        source["workflowRun"]["databaseId"] = json!(300 + suite);
        let ids: Vec<_> = rows
            .iter()
            .enumerate()
            .filter(|(_, r)| r.0 == suite)
            .map(|(index, _)| json!({"databaseId":100 + index}))
            .collect();
        source["checkRuns"]["nodes"] = json!(ids);
        nodes.push(row);
    }
    *checks = json!(nodes);
    reply
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn repeated_suites_are_remembered_across_other_successes() {
    let name = "chrono / collection";
    for (third, changed_origin, expected_error) in [
        (202, false, None),
        (200, false, Some("empty or ambiguous check name")),
        (200, true, Some("inconsistent check suite origin")),
    ] {
        let mut reply = required_push_checks(&[
            (200, name, "SUCCESS"),
            (201, name, "SUCCESS"),
            (third, name, "SUCCESS"),
        ]);
        if changed_origin {
            reply.pointer_mut(CONTEXT_NODES).unwrap()[2]["checkSuite"]["workflowRun"]["databaseId"] =
                json!(700);
        }
        let host = Host::new(vec![api(reply)]);
        let (code, result) = host.status();
        assert_eq!(host.calls().len(), 1);
        if let Some(error) = expected_error {
            assert_eq!(
                (code, result["outcome"].as_str()),
                (2, Some("unknown")),
                "{result}"
            );
            assert_eq!(result["error"], error);
            assert_eq!(result["checks"], json!([]));
        } else {
            assert_eq!(
                (code, result["outcome"].as_str()),
                (0, Some("passed")),
                "{result}"
            );
            assert_eq!(result["checks"], json!([{"name":name, "state":"SUCCESS"}]));
        }
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn a_later_success_cannot_replace_a_failure_of_the_same_name() {
    let name = "chrono / collection";
    let reply = required_push_checks(&[(200, name, "FAILURE"), (201, name, "SUCCESS")]);
    let host = Host::new(vec![api(reply)]);
    let (code, result) = host.status();
    assert_eq!(host.calls().len(), 1);
    assert_eq!(
        (code, result["outcome"].as_str()),
        (2, Some("unknown")),
        "{result}"
    );
    assert_eq!(result["error"], "empty or ambiguous check name");
    assert_eq!(result["checks"], json!([]));
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn a_suite_can_supply_another_required_name() {
    let name = "chrono / collection";
    let reply = required_push_checks(&[
        (200, name, "SUCCESS"),
        (201, "audit", "SUCCESS"),
        (200, "audit", "SUCCESS"),
    ]);
    let host = Host::new(vec![api(reply)]);
    let mut config = config_value(&host);
    config["required_checks"] = json!(["audit", name]);
    host.write_config(config);
    let (code, result) = host.status();
    assert_eq!(host.calls().len(), 1);
    assert_eq!(
        (code, result["outcome"].as_str()),
        (0, Some("passed")),
        "{result}"
    );
    assert_eq!(
        result["checks"],
        json!([
            {"name":"audit", "state":"SUCCESS"}, {"name":name, "state":"SUCCESS"}
        ])
    );
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn repeated_success_requires_distinct_suites_of_the_same_workflow() {
    for (workflow, second_suite, conclusion, expected_exit) in [
        (Some(7), 201, "SUCCESS", 0),
        (Some(8), 201, "SUCCESS", 2),
        (None, 201, "SUCCESS", 2),
        (Some(7), 201, "FAILURE", 2),
        (Some(7), 200, "SUCCESS", 2),
    ] {
        let mut value = pr_event::observation(false);
        let checks = value
            .pointer_mut("/data/repository/object/statusCheckRollup/contexts/nodes")
            .unwrap()
            .as_array_mut()
            .unwrap();
        // Push checks are scoped to the commit and have no PR run ordering.
        checks[0]["checkSuite"]["workflowRun"]["event"] = json!("push");
        let mut second = checks[0].clone();
        second["databaseId"] = json!(101);
        second["conclusion"] = json!(conclusion);
        second["checkSuite"]["databaseId"] = json!(second_suite);
        second["checkSuite"]["workflowRun"]["workflow"]["databaseId"] = json!(workflow);
        second["checkSuite"]["workflowRun"]["databaseId"] = json!(501);
        second["checkSuite"]["checkRuns"]["nodes"] = json!([{"databaseId":101}]);
        if second_suite == 200 {
            let ids = json!([{"databaseId":100},{"databaseId":101}]);
            checks[0]["checkSuite"]["checkRuns"]["nodes"] = ids.clone();
            second["checkSuite"]["checkRuns"]["nodes"] = ids;
        }
        checks.push(second);
        assert_eq!(Host::new(vec![api(value)]).status().0, expected_exit);
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn a_legacy_success_requires_its_own_commit_before_state_and_context() {
    let name = "chrono / collection";
    for (oid, state, reason) in [
        (json!(OTHER), json!("SUCCESS"), "status commit mismatch"),
        (json!(OTHER), json!("INVALID"), "status commit mismatch"),
        (Value::Null, Value::Null, "invalid remote field /commit/oid"),
        (json!(HEAD), Value::Null, "invalid remote field /state"),
        (json!(HEAD), json!("INVALID"), "unknown commit status"),
    ] {
        let mut value = snapshot();
        *value.pointer_mut(CONTEXT_NODES).unwrap() = json!([{
            "__typename":"StatusContext","context":name,"state":state,"commit":{"oid":oid}
        }]);
        let host = Host::new(vec![api(value)]);
        let (exit, result) = host.status();
        assert_eq!(
            (exit, result["outcome"].as_str()),
            (2, Some("unknown")),
            "{result}"
        );
        assert_eq!(result["error"], reason);
        assert_eq!(result["checks"], json!([]));
        assert_eq!(
            (
                host.calls().len(),
                result["receipts"].as_array().unwrap().len()
            ),
            (1, 1)
        );
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn context_errors_precede_optional_filtering_and_later_suite_reads() {
    for (kind, context, state, reason) in [
        (
            json!("StatusContext"),
            json!("optional"),
            json!("UNKNOWN"),
            "unknown commit status",
        ),
        (
            json!("StatusContext"),
            Value::Null,
            json!("INVALID"),
            "unknown commit status",
        ),
        (
            json!("StatusContext"),
            Value::Null,
            json!("SUCCESS"),
            "invalid remote field /context",
        ),
        (
            json!("StatusContext"),
            json!(""),
            json!("PENDING"),
            "empty or ambiguous check name",
        ),
        (
            json!("Other"),
            json!("optional"),
            json!("SUCCESS"),
            "unknown check context type",
        ),
        (
            Value::Null,
            json!("optional"),
            json!("SUCCESS"),
            "invalid remote field /__typename",
        ),
    ] {
        let mut value = snapshot();
        let rows = value
            .pointer_mut(CONTEXT_NODES)
            .unwrap()
            .as_array_mut()
            .unwrap();
        let suite = &mut rows[0]["checkSuite"];
        suite["id"] = json!("next-suite");
        suite["checkRuns"]["totalCount"] = json!(2);
        suite["checkRuns"]["pageInfo"] = json!({"hasNextPage":true,"endCursor":"next"});
        rows.insert(
            0,
            json!({"__typename":kind,"context":context,"state":state,"commit":{"oid":HEAD}}),
        );
        let host = Host::new(vec![
            api(value),
            api(json!({"errors":[{"message":"later"}]})),
        ]);
        let (exit, result) = host.status();
        assert_eq!((exit, result["outcome"].as_str()), (2, Some("unknown")));
        assert_eq!(result["error"], reason);
        assert_eq!(result["checks"], json!([]));
        let calls = host.calls();
        assert_eq!(
            (calls.len(), result["receipts"].as_array().unwrap().len()),
            (1, 1)
        );
        assert!(
            calls[0]["args"]
                .as_array()
                .unwrap()
                .contains(&json!(format!("head={HEAD}")))
        );
        assert_eq!(calls[0]["stdin"], "");
    }
    let (first, mut last) = context_pages();
    last.pointer_mut(CONTEXT_NODES).unwrap()[0]["state"] = json!("INVALID");
    let host = Host::new(vec![api(first), api(last)]);
    let (exit, result) = host.status();
    assert_eq!((exit, result["outcome"].as_str()), (2, Some("unknown")));
    assert_eq!(result["error"], "unknown commit status");
    assert_eq!(result["receipts"].as_array().unwrap().len(), 2);
    let calls = host.calls();
    assert_eq!(calls.len(), 2);
    assert!(
        calls[1]["args"]
            .as_array()
            .unwrap()
            .ends_with(&[json!("-f"), json!("cursor=c1")])
    );
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn latest_rerun_and_legacy_status_are_supported() {
    let mut s = snapshot();
    let nodes = s["data"]["repository"]["object"]["statusCheckRollup"]["contexts"]["nodes"]
        .as_array_mut()
        .unwrap();
    let mut old = nodes[0].clone();
    old["databaseId"] = json!(99);
    old["conclusion"] = json!("FAILURE");
    nodes.push(old);
    assert_eq!(Host::new(vec![api(s)]).status().0, 0);
    let mut s = snapshot();
    s["data"]["repository"]["object"]["statusCheckRollup"]["contexts"]["nodes"] = json!([
        {"__typename":"StatusContext","context":"chrono / collection","state":"SUCCESS","commit":{"oid":HEAD}}
    ]);
    assert_eq!(Host::new(vec![api(s)]).status().0, 0);
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn unknown_states_wrong_commits_and_incomplete_latest_sets_are_errors() {
    for (pointer, value) in [
        (
            "/data/repository/object/statusCheckRollup/contexts/nodes/0/conclusion",
            json!("FUTURE_STATE"),
        ),
        (
            "/data/repository/object/statusCheckRollup/contexts/nodes/0/conclusion",
            json!("PENDING"),
        ),
        (
            "/data/repository/object/statusCheckRollup/contexts/nodes/0/checkSuite/commit/oid",
            json!(OTHER),
        ),
        (
            "/data/repository/object/statusCheckRollup/contexts/nodes/0/checkSuite/checkRuns/nodes",
            json!([{"databaseId":100},{"databaseId":101}]),
        ),
        (
            "/data/repository/object/statusCheckRollup/contexts/nodes/0/status",
            json!("UNKNOWN"),
        ),
    ] {
        let mut s = snapshot();
        *s.pointer_mut(pointer).unwrap() = value;
        assert_eq!(Host::new(vec![api(s)]).status().0, 2, "{pointer}");
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn latest_check_must_belong_to_the_suite_that_lists_it() {
    let mut value = snapshot();
    let checks = value
        .pointer_mut("/data/repository/object/statusCheckRollup/contexts/nodes")
        .unwrap()
        .as_array_mut()
        .unwrap();
    let mut second = checks[0].clone();
    second["name"] = json!("other check");
    second["databaseId"] = json!(101);
    second["checkSuite"]["databaseId"] = json!(201);
    second["checkSuite"]["checkRuns"]["nodes"] = json!([{"databaseId":101}]);
    checks[0]["checkSuite"]["checkRuns"]["nodes"] = json!([{"databaseId":100},{"databaseId":101}]);
    checks.push(second);
    let (code, result) = Host::new(vec![api(value)]).status();
    assert_eq!(code, 2, "{result}");
    assert_eq!(result["error"], "latest check missing from complete rollup");
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn missing_conclusion_stops_before_the_suite_read_but_explicit_null_can_continue() {
    let path = "/data/repository/object/statusCheckRollup/contexts/nodes/0";
    let mut pending_page = pending();
    let check = pending_page.pointer_mut(path).unwrap();
    check["checkSuite"]["id"] = json!("node-200");
    check["checkSuite"]["checkRuns"] = json!({
        "totalCount":2, "pageInfo":{"hasNextPage":true,"endCursor":"s1"},
        "nodes":[{"databaseId":100}]
    });
    for (field, bad, message) in [
        ("/conclusion", None, "pending check has a conclusion"),
        ("/status", Some(json!("OTHER")), "unknown check status"),
        (
            "/checkSuite/commit/oid",
            Some(json!(OTHER)),
            "check suite commit mismatch",
        ),
        (
            "/checkSuite/databaseId",
            Some(json!(0)),
            "invalid check suite ID",
        ),
    ] {
        let mut value = pending_page.clone();
        let row = value.pointer_mut(path).unwrap();
        if let Some(bad) = bad {
            *row.pointer_mut(field).unwrap() = bad;
        } else {
            row.as_object_mut().unwrap().remove("conclusion");
        }
        let host = Host::new(vec![
            api(value),
            api(json!({"errors":[{"message":"blocked"}]})),
        ]);
        let (code, result) = host.status();
        assert_eq!(
            (code, result["outcome"].as_str()),
            (2, Some("unknown")),
            "{field} {result}"
        );
        assert_eq!(result["error"], message, "{field}");
        assert_eq!(
            (
                host.calls().len(),
                result["receipts"].as_array().unwrap().len()
            ),
            (1, 1)
        );
    }
    let host = Host::new(vec![
        api(pending_page),
        api(json!({"errors":[{"message":"blocked"}]})),
    ]);
    let (code, result) = host.status();
    assert_eq!(code, 2);
    assert_eq!(
        result["error"],
        "GitHub returned errors or a different repository"
    );
    assert_eq!(result["receipts"].as_array().unwrap().len(), 2);
    let calls = host.calls();
    assert_eq!(calls.len(), 2);
    assert!(calls[1]["args"].as_array().unwrap().ends_with(&[
        json!("-f"),
        json!("suite=node-200"),
        json!("-f"),
        json!("cursor=s1")
    ]));
    assert_eq!(calls[1]["stdin"], "");
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn a_declared_invalid_total_is_not_an_absent_count() {
    for count in [
        None,
        Some(json!(1)),
        Some(Value::Null),
        Some(json!("1")),
        Some(json!(0)),
    ] {
        let mut value = snapshot();
        let page = &mut value.pointer_mut(CONTEXT_NODES).unwrap()[0]["checkSuite"]["checkRuns"];
        if let Some(ref n) = count {
            page["totalCount"] = n.clone();
        }
        let host = Host::new(vec![api(value)]);
        let (code, result) = host.status();
        if count.is_none() || count == Some(json!(1)) {
            assert_eq!((code, result["outcome"].as_str()), (0, Some("passed")));
        } else {
            assert_eq!(
                (code, result["outcome"].as_str()),
                (2, Some("unknown")),
                "{count:?}"
            );
            assert_eq!(result["error"], "incomplete suite check page");
        }
        assert_eq!(
            (
                host.calls().len(),
                result["receipts"].as_array().unwrap().len()
            ),
            (1, 1)
        );
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn latest_member_errors_follow_the_input_order_after_completeness() {
    for (members, expected) in [
        (json!([{"databaseId":100},{}]), "invalid latest check ID"),
        (
            json!([{"databaseId":100},{"databaseId":100},{}]),
            "duplicate latest check ID",
        ),
        (
            json!([{"databaseId":100},{},{"databaseId":100}]),
            "invalid latest check ID",
        ),
        (
            json!([{"databaseId":100},{"databaseId":0}]),
            "invalid latest check ID",
        ),
        (Value::Null, "invalid latest checks"),
    ] {
        let mut value = snapshot();
        let latest = &mut value.pointer_mut(CONTEXT_NODES).unwrap()[0]["checkSuite"]["checkRuns"];
        latest["nodes"] = members;
        latest["totalCount"] = json!(99);
        for (case, reason) in [
            (
                "count",
                if latest["nodes"].is_null() {
                    "invalid latest checks"
                } else {
                    "incomplete suite check page"
                },
            ),
            ("rows", expected),
            (
                "info",
                "missing or truncated check page; complete facts required",
            ),
        ] {
            let mut page = value.clone();
            let input = &mut page.pointer_mut(CONTEXT_NODES).unwrap()[0]["checkSuite"]["checkRuns"];
            if case == "rows" {
                input.as_object_mut().unwrap().remove("totalCount");
            }
            if case == "info" {
                input["pageInfo"]["hasNextPage"] = Value::Null;
            }
            let host = Host::new(vec![api(page)]);
            let (code, result) = host.status();
            assert_eq!(
                (code, result["outcome"].as_str()),
                (2, Some("unknown")),
                "{case} {result}"
            );
            assert_eq!(result["error"], reason, "{case}");
            assert_eq!(
                (
                    host.calls().len(),
                    result["receipts"].as_array().unwrap().len()
                ),
                (1, 1)
            );
        }
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn duplicate_and_pending_check_errors_keep_their_order() {
    let path = "/data/repository/object/statusCheckRollup/contexts/nodes";
    let mut value = snapshot();
    let checks = value.pointer_mut(path).unwrap().as_array_mut().unwrap();
    let mut duplicate = checks[0].clone();
    duplicate["status"] = json!("QUEUED");
    checks.push(duplicate);
    let (code, result) = Host::new(vec![api(value)]).status();
    assert_eq!(code, 2, "{result}");
    assert_eq!(result["error"], "duplicate check ID", "{result}");

    for (status, latest, expected) in [
        ("QUEUED", json!([]), "pending check has a conclusion"),
        ("COMPLETED", json!([]), "empty latest check set"),
        (
            "COMPLETED",
            json!([{"databaseId":100},{"databaseId":100}]),
            "duplicate latest check ID",
        ),
    ] {
        let mut value = snapshot();
        let check = &mut value.pointer_mut(path).unwrap()[0];
        check["status"] = json!(status);
        check["checkSuite"]["checkRuns"]["nodes"] = latest;
        let (code, result) = Host::new(vec![api(value)]).status();
        assert_eq!(code, 2, "{result}");
        assert_eq!(result["error"], expected, "{result}");
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn draft_creation_is_explicit_and_readback_failure_preserves_the_pr_number() {
    let mut draft = snapshot();
    draft["data"]["repository"]["pullRequest"]["isDraft"] = json!(true);
    let h = Host::new(vec![
        resolve(),
        list(json!([])),
        json!({"prefix":["pr","create"],"stdout":"https://github.com/example/host/pull/42\n"}),
        api(draft),
    ]);
    let mut args = open_args();
    args.push("--draft");
    assert_eq!(h.run(&args).0, 0);
    assert!(
        h.calls()[2]["args"]
            .as_array()
            .unwrap()
            .contains(&json!("--draft"))
    );
    let h = Host::new(vec![
        resolve(),
        list(json!([])),
        json!({"prefix":["pr","create"],"stdout":"https://github.com/example/host/pull/42\n"}),
        json!({"prefix":["api","graphql"],"stderr":"HTTP 502","exit":1}),
    ]);
    let (code, result) = h.run(&open_args());
    assert_eq!(code, 2);
    assert_eq!(result["pr"], 42);
    assert_eq!(result["outcome"], "unknown");
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn quiet_descendant_finishes_before_query_result() {
    let mut step = api(snapshot());
    step["quiet_descendant_ms"] = json!(300);
    #[cfg(target_os = "linux")]
    {
        step["reap_delay_ms"] = json!(250);
    }
    let host = Host::new(vec![step]);
    let (code, result) = host.status();
    assert_eq!(code, 0, "{result}");
    let marker = fs::read(host.root.path().join("child-finished"));
    assert_eq!(marker.unwrap(), b"done");
    assert_eq!(host.calls().len(), 1);
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn quiet_descendant_exceeding_the_deadline_keeps_the_launchers_actual_exit() {
    let mut step = api(snapshot());
    step["quiet_descendant_ms"] = json!(10_000);
    let host = Host::new(vec![step]);
    let path = host.root.path().join(".chrono-harness/pr.json");
    let mut config: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    config["api_timeout_seconds"] = json!(1);
    fs::write(path, serde_json::to_vec(&config).unwrap()).unwrap();
    let (code, result) = host.status();
    assert_eq!(code, 2, "{result}");
    let receipt = &result["receipts"][0];
    assert_eq!(receipt["timed_out"], true);
    assert_eq!(receipt["exit_code"], 0);
    assert_eq!(
        receipt["stdout_bytes"],
        json!(snapshot().to_string().as_bytes())
    );
    assert_eq!(host.calls().len(), 1);
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn signal_keeps_the_original_streams_and_has_no_exit_code() {
    let host = Host::new(vec![json!({
        "prefix": ["api", "graphql"], "stdout": "partial", "stderr": "closed", "signal": "TERM"
    })]);
    let (code, result) = host.status();
    assert_eq!(code, 2);
    assert_eq!(result["outcome"], "unknown");
    assert_eq!(host.calls().len(), 1);
    let receipt = &result["receipts"][0];
    assert_eq!(receipt["exit_signal"], libc::SIGTERM);
    assert_eq!(receipt["exit_code"], Value::Null);
    assert_eq!(receipt["stdout_bytes"], json!(b"partial"));
    assert_eq!(receipt["stderr_bytes"], json!(b"closed"));
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn failed_readback_keeps_original_evidence_and_stops_without_retry() {
    let host = Host::for_wait(vec![
        api(pending()),
        json!({"prefix":["api","graphql"],"exit":4,"stderr":"unavailable"}),
    ]);
    let (code, result) = host.watch(&WATCH, b"");
    assert_eq!(code, 2, "{result}");
    assert_eq!(result["outcome"], "unknown");
    assert_eq!(result["observed_head"], HEAD);
    assert!(result.get("watch_deadline_reached").is_none());
    let receipts = result["receipts"].as_array().unwrap();
    assert_eq!(receipts.len(), 2);
    assert_eq!(receipts[0]["exit_code"], 0);
    assert_eq!(receipts[1]["exit_code"], 4);
    assert_eq!(receipts[1]["stderr_bytes"], json!(b"unavailable"));
    assert_eq!(host.calls().len(), 2);
    assert_eq!(host.waits(), [(1, INTERVAL)]);
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn watch_ignores_closed_oversized_repeated_and_truncated_input() {
    let event = completed_event();
    let mut retry = event.clone();
    retry["workflow_run"]["run_attempt"] = json!(2);
    let mut unrelated = event.clone();
    unrelated["workflow_run"]["head_sha"] = json!(OTHER);
    let mut huge = event.clone();
    huge["padding"] = json!("x".repeat(4096));
    let forged = format!("{event}\n{event}\n{retry}\n{unrelated}\n{huge}\n{{");
    for input in ["", &forged] {
        let host = Host::for_wait(vec![api(pending()), api(snapshot())]);
        let mut config: Value = serde_json::from_slice(
            &fs::read(host.root.path().join(".chrono-harness/pr.json")).unwrap(),
        )
        .unwrap();
        config["output_limit_bytes"] = json!(4096);
        host.write_config(config);
        let (code, result) = host.watch(&WATCH, input.as_bytes());
        assert_eq!(code, 0, "{result}");
        assert_eq!(result["outcome"], "passed");
        assert_eq!(result["watch_readbacks"], 1);
        assert_eq!(host.waits(), [(1, INTERVAL)]);
        let calls = host.calls();
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[0], calls[1]);
        assert_eq!(calls[0]["stdin"], "");
        for variable in [
            "owner=example",
            "name=host",
            "number=42",
            &format!("head={HEAD}"),
        ] {
            assert!(
                calls[0]["args"]
                    .as_array()
                    .unwrap()
                    .contains(&json!(variable))
            );
        }
        assert!(!calls.iter().any(is_auto_merge_call));
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn terminal_watch_keeps_waiting_through_progress_and_bounds_receipts() {
    let mut queued = pending();
    queued.pointer_mut(CONTEXT_NODES).unwrap()[0]["status"] = json!("QUEUED");
    for terminal in [false, true] {
        let mut steps = vec![api(queued.clone()), api(pending())];
        let mut args = WATCH.to_vec();
        if terminal {
            steps.push(api(snapshot()));
            args.push("--until-terminal");
        }
        let host = Host::for_wait(steps);
        let (code, result) = host.watch(&args, b"");
        let receipts = result["receipts"].as_array().unwrap();
        assert_eq!(receipts.len(), 2);
        assert_eq!(
            receipts[0]["stdout_bytes"],
            json!(queued.to_string().as_bytes())
        );
        if terminal {
            assert_eq!((code, result["outcome"].as_str()), (0, Some("passed")));
            assert_eq!(result["watch_readbacks"], 2);
            assert_eq!(
                receipts[1]["stdout_bytes"],
                json!(snapshot().to_string().as_bytes())
            );
            assert_eq!(host.waits(), [(1, INTERVAL), (2, INTERVAL)]);
            assert_eq!(host.calls().len(), 3);
        } else {
            assert_eq!((code, result["outcome"].as_str()), (3, Some("pending")));
            assert_eq!(
                receipts[1]["stdout_bytes"],
                json!(pending().to_string().as_bytes())
            );
            assert_eq!(host.waits(), [(1, INTERVAL)]);
            assert_eq!(host.calls().len(), 2);
        }
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn conflict_wins_over_checks_and_unknown_mergeability_is_exposed() {
    let mut conflicting = pending();
    conflicting["data"]["repository"]["pullRequest"]["mergeable"] = json!("CONFLICTING");
    let host = Host::new(vec![api(conflicting)]);
    let (code, result) = host.run(&["pr-watch", "--pr", "42", "--head-sha", HEAD]);
    assert_eq!((code, result["outcome"].as_str()), (1, Some("conflict")));
    assert_eq!(host.calls().len(), 1);
    let mut unknown = snapshot();
    unknown["data"]["repository"]["pullRequest"]["mergeable"] = json!("UNKNOWN");
    let (code, result) = Host::new(vec![api(unknown)]).status();
    assert_eq!((code, result["mergeable"].as_str()), (2, Some("UNKNOWN")));
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn conflict_during_open_stops_before_auto_merge_unless_explicitly_allowed() {
    let mut reply = snapshot();
    reply["data"]["repository"]["pullRequest"]["mergeable"] = json!("CONFLICTING");
    for allow in [false, true] {
        let mut args = open_args();
        args.push("--auto-merge");
        let mut steps = vec![resolve(), list(json!([{"number":42}])), api(reply.clone())];
        if allow {
            args.push("--allow-conflict");
            steps.push(json!({"prefix":["pr","merge"],"stdout":""}));
        }
        let count = steps.len();
        let host = Host::new(steps);
        let (code, result) = host.run(&args);
        let expected = if allow {
            (0, "existing")
        } else {
            (1, "conflict")
        };
        assert_eq!(
            (code, result["outcome"].as_str().unwrap()),
            expected,
            "{result}"
        );
        assert_eq!(result["pr"], 42);
        assert_eq!(result["mergeable"], "CONFLICTING");
        assert_eq!(host.calls().len(), count);
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn open_receipt_publishes_new_number_and_confirmed_conflict_before_waiting() {
    let mut reply = pending();
    reply["data"]["repository"]["pullRequest"]["mergeable"] = json!("CONFLICTING");
    let host = Host::new(vec![
        resolve(),
        list(json!([])),
        json!({"prefix":["pr","create"],"stdout":"https://github.com/example/host/pull/42\n"}),
        api(reply),
    ]);
    let output = Command::new(env!("CARGO_BIN_EXE_chrono-pr"))
        .args(open_args())
        .args(["--watch-receipt", "--auto-merge", "--host-root"])
        .arg(host.root.path())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        format!(
            "42\nPR_WATCH_RESULT pr=42 outcome=red check=mergeability state=CONFLICTING head_sha={HEAD}\n"
        )
    );
    assert!(output.stderr.is_empty());
    assert_eq!(host.calls().len(), 4);
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn allow_conflict_evaluates_required_checks_on_initial_and_later_observations() {
    for (conclusion, expected) in [("SUCCESS", (0, "passed")), ("FAILURE", (1, "failed"))] {
        let mut reply = snapshot();
        reply["data"]["repository"]["pullRequest"]["mergeable"] = json!("CONFLICTING");
        reply["data"]["repository"]["object"]["statusCheckRollup"]["contexts"]["nodes"][0]["conclusion"] =
            json!(conclusion);
        for command in ["pr-status", "pr-watch"] {
            let mut steps = Vec::new();
            if command == "pr-watch" {
                let mut first = pending();
                first["data"]["repository"]["pullRequest"]["mergeable"] = json!("CONFLICTING");
                steps.push(api(first));
            }
            steps.push(api(reply.clone()));
            let host = Host::for_wait(steps);
            let (code, result) = host.watch(
                &[
                    command,
                    "--pr",
                    "42",
                    "--head-sha",
                    HEAD,
                    "--allow-conflict",
                ],
                b"",
            );
            assert_eq!(
                host.calls().len(),
                if command == "pr-watch" { 2 } else { 1 }
            );
            assert_eq!(
                (code, result["outcome"].as_str().unwrap()),
                expected,
                "{result}"
            );
            assert_eq!(result["mergeable"], "CONFLICTING");
            assert_eq!(result["checks"][0]["state"], conclusion);
        }
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn open_pr_uses_the_live_head_before_reporting_conflict() {
    let watch = |base, head| {
        let mut reply = pending();
        let pr = &mut reply["data"]["repository"]["pullRequest"];
        pr["mergeable"] = json!("CONFLICTING");
        pr["baseRef"]["target"]["oid"] = json!(base);
        pr["headRef"]["target"]["oid"] = json!(head);
        Host::new(vec![api(reply)]).run(&["pr-watch", "--pr", "42", "--head-sha", HEAD])
    };
    let base = "cccccccccccccccccccccccccccccccccccccccc";
    for (head, exit, outcome) in [(OTHER, 4, "stale"), (HEAD, 1, "conflict")] {
        let (code, result) = watch(Some(base), Some(head));
        assert_eq!(
            (code, result["outcome"].as_str()),
            (exit, Some(outcome)),
            "{result}"
        );
        assert_eq!(result["observed_head"], head);
    }
    for (base, head, error) in [
        (None, None, "invalid remote field /baseRef/target/oid"),
        (
            Some("invalid"),
            None,
            "invalid remote field /headRef/target/oid",
        ),
        (Some(base), None, "invalid remote field /headRef/target/oid"),
        (Some(base), Some("invalid"), "invalid live branch SHA"),
    ] {
        let (code, result) = watch(base, head);
        assert_eq!(
            (code, result["outcome"].as_str()),
            (2, Some("unknown")),
            "{result}"
        );
        assert_eq!(result["error"], error);
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn watch_reports_a_changed_base_unless_the_new_snapshot_conflicts() {
    let next = "dddddddddddddddddddddddddddddddddddddddd";
    for (mergeable, outcome, exit) in [
        ("CONFLICTING", "conflict", 1),
        ("UNKNOWN", "changed", 3),
        ("MERGEABLE", "changed", 3),
    ] {
        let mut fresh = pending();
        fresh["data"]["repository"]["pullRequest"]["mergeable"] = json!(mergeable);
        fresh["data"]["repository"]["pullRequest"]["baseRef"]["target"]["oid"] = json!(next);
        let host = Host::for_wait(vec![api(pending()), api(fresh)]);
        let (code, result) = host.watch(&WATCH, b"");
        assert_eq!((code, result["outcome"].as_str()), (exit, Some(outcome)));
        assert_eq!(host.calls().len(), 2);
        assert_eq!(result["observed_base"], next);
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn a_fork_head_change_on_readback_is_stale_even_if_it_conflicts() {
    let mut initial = pending();
    initial["data"]["repository"]["pullRequest"]["headRepository"]["nameWithOwner"] =
        json!("fork/host");
    let mut advanced = initial.clone();
    let pr = &mut advanced["data"]["repository"]["pullRequest"];
    pr["headRefOid"] = json!(OTHER);
    pr["headRef"]["target"]["oid"] = json!(OTHER);
    pr["mergeable"] = json!("CONFLICTING");
    let host = Host::for_wait(vec![api(initial), api(advanced)]);
    let (code, result) = host.watch(&WATCH, b"");
    assert_eq!((code, result["outcome"].as_str()), (4, Some("stale")));
    assert_eq!(result["observed_head"], OTHER);
    assert_eq!(result["head_repository"], "fork/host");
    assert_eq!(host.calls().len(), 2);
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn a_forged_synchronize_cannot_advance_the_head_or_shorten_the_deadline() {
    let fake = json!({"action":"synchronize","repository":{"full_name":"example/host"},
        "before":HEAD,"after":OTHER,"pull_request":{"number":42,
        "base":{"ref":"dev","repo":{"full_name":"example/host"}},
        "head":{"ref":"integration/change","sha":OTHER,"repo":{"full_name":"example/host"}}}});
    let host = Host::new(vec![api(pending())]);
    let mut args = WATCH.to_vec();
    args.extend(["--timeout-seconds", "10"]);
    let (code, result) = host.watch(&args, format!("{fake}\n").as_bytes());
    assert_eq!(code, 2, "{result}");
    assert_eq!(result["outcome"], "unknown");
    assert_eq!(result["watch_deadline_reached"], true);
    assert_eq!(result["observed_head"], HEAD);
    assert_eq!(host.calls().len(), 1);
    assert_deadline(&host, &[], 1);
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn api_failure_retains_original_output_without_retry() {
    let h = Host::new(vec![
        json!({"prefix":["api","graphql"],"stdout":"partial\n","stderr":"HTTP 403\n","exit":1}),
    ]);
    let (code, r) = h.status();
    assert_eq!(code, 2);
    assert_eq!(r["outcome"], "unknown");
    assert_eq!(h.calls().len(), 1);
    assert_eq!(
        serde_json::from_value::<Vec<u8>>(r["receipts"][0]["stderr_bytes"].clone()).unwrap(),
        b"HTTP 403\n"
    );
    let h = Host::new(vec![json!({"prefix":["api","graphql"],"stdout":"{broken"})]);
    assert_eq!(h.status().0, 2);
}

#[cfg(not(verus_keep_ghost))]
fn resolve() -> Value {
    api(
        json!({"data":{"repository":{"nameWithOwner":"example/host","ref":{"target":{"oid":HEAD}}}}}),
    )
}
#[cfg(not(verus_keep_ghost))]
fn list(items: Value) -> Value {
    json!({"prefix":["pr","list"],"stdout":items.to_string()})
}
#[cfg(not(verus_keep_ghost))]
fn open_args() -> Vec<&'static str> {
    vec![
        "pr-open",
        "--head",
        "integration/change",
        "--head-sha",
        HEAD,
        "--title",
        "literal $(no) `no` 中文",
        "--body-file",
        "body.md",
    ]
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn empty_latest_is_pending_only_in_protected_watch_paths() {
    let name = "chrono / collection";
    let create =
        json!({"prefix":["pr","create"],"stdout":"https://github.com/example/host/pull/42\n"});
    let open_steps = || {
        vec![
            resolve(),
            list(json!([])),
            create.clone(),
            api(empty_latest()),
        ]
    };
    let mut args = open_args();
    args.push("--watch-receipt");
    let mut steps = open_steps();
    steps.extend([
        branch_protection(&[name]),
        api(empty_latest()),
        api(snapshot()),
        branch_protection(&[name]),
    ]);
    let host = Host::for_wait(steps);
    assert_eq!(
        host.receipt(&args, b""),
        (
            0,
            format!("42\nPR_WATCH_RESULT pr=42 outcome=green head_sha={HEAD}\n")
        )
    );
    assert_eq!(host.calls().len(), 8);
    assert_eq!(
        host.calls()
            .iter()
            .filter(|call| call["args"][1] == "create")
            .count(),
        1
    );

    let host = Host::new(open_steps());
    let (code, result) = host.run(&open_args());
    assert_eq!(code, 2, "{result}");
    assert_eq!(result["pr"], 42);
    assert_eq!(result["error"], "empty latest check set");
    assert_eq!(host.calls().len(), 4);

    let mut steps = open_steps();
    let mut draft = empty_latest();
    draft["data"]["repository"]["pullRequest"]["isDraft"] = json!(true);
    steps[3] = api(draft);
    let host = Host::new(steps);
    let (code, result) = host.run(&args);
    assert_eq!(code, 2, "{result}");
    assert_eq!(result["error"], "empty latest check set");
    assert_eq!(host.calls().len(), 4);

    for command in ["pr-status", "pr-watch"] {
        let host = Host::new(vec![api(empty_latest())]);
        let (code, result) = host.run(&[command, "--pr", "42", "--head-sha", HEAD]);
        assert_eq!(code, 2, "{result}");
        assert_eq!(result["error"], "empty latest check set");
        assert_eq!(host.calls().len(), 1);
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn deferred_open_auto_merge_requires_matching_branch_and_final_protection() {
    let name = "chrono / collection";
    let mut args = open_args();
    args.extend(["--watch-receipt", "--auto-merge"]);
    for (branch, final_check, code, detail) in [
        ("integration/change", Some(name), 0, "green"),
        (
            "integration/other",
            None,
            69,
            "query-unavailable step=snapshot attempts=1",
        ),
        (
            "integration/change",
            Some("other"),
            69,
            "query-unavailable step=required-set attempts=1",
        ),
    ] {
        let mut watched = snapshot();
        watched["data"]["repository"]["pullRequest"]["headRefName"] = json!(branch);
        let mut steps = vec![
            resolve(),
            list(json!([{"number":42}])),
            api(empty_latest()),
            branch_protection(&[name]),
            api(empty_latest()),
            api(watched),
        ];
        if let Some(check) = final_check {
            steps.push(branch_protection(&[check]));
        }
        if code == 0 {
            steps.push(json!({"prefix":["pr","merge"],"stdout":"auto-merge enabled"}));
        }
        let expected_calls = steps.len();
        let host = Host::for_wait(steps);
        assert_eq!(
            host.receipt(&args, b""),
            (
                code,
                format!("42\nPR_WATCH_RESULT pr=42 outcome={detail} head_sha={HEAD}\n")
            )
        );
        let calls = host.calls();
        assert_eq!(calls.len(), expected_calls, "{calls:?}");
        for call in &calls[..6] {
            assert!(!is_auto_merge_call(call), "{call}");
        }
        if final_check.is_some() {
            assert_eq!(
                calls[6]["args"],
                json!(["api", "repos/example/host/branches/dev"])
            );
        }
        if code == 0 {
            assert_eq!(
                calls[7]["args"],
                json!([
                    "pr",
                    "merge",
                    "42",
                    "--repo",
                    "example/host",
                    "--auto",
                    "--merge",
                    "--match-head-commit",
                    HEAD
                ])
            );
        }
    }
}

#[cfg(not(verus_keep_ghost))]
fn is_auto_merge_call(call: &Value) -> bool {
    let args = call["args"].as_array().unwrap();
    args[0] == "pr" && args[1] == "merge"
        || args
            .iter()
            .any(|arg| arg.as_str().is_some_and(|s| s.contains("mutation(")))
}

#[cfg(not(verus_keep_ghost))]
fn auto_merge_queue_reply() -> Value {
    api(json!({"data":{"enablePullRequestAutoMerge":{"pullRequest":{
        "id":"PR_example","headRefOid":HEAD,"autoMergeRequest":{"enabledAt":"2026-12-12T00:00:00Z"}
    }}}}))
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn a_missing_actual_merge_precedes_a_malformed_queue_on_open() {
    let mut args = open_args();
    args.push("--auto-merge");
    let mut page = pending();
    let pr = &mut page["data"]["repository"]["pullRequest"];
    pr["id"] = json!("PR_example");
    pr["autoMergeRequest"] = json!({"enabledAt":"  "});
    assert_eq!(
        pr.as_object_mut().unwrap().remove("mergeCommit"),
        Some(Value::Null)
    );
    for (raw, error) in [
        (page.clone(), "unmerged PR has a merge commit"),
        (
            {
                page["data"]["repository"]["pullRequest"]["mergeCommit"] = Value::Null;
                page
            },
            "invalid auto-merge request state",
        ),
    ] {
        let reply = api(raw);
        let host = Host::new(vec![resolve(), list(json!([{"number":42}])), reply.clone()]);
        let (code, result) = host.run(&args);
        assert_eq!(
            (code, result["outcome"].as_str()),
            (2, Some("unknown")),
            "{result}"
        );
        assert_eq!(result["error"], error, "{result}");
        assert_eq!(result["pr"], 42);
        assert_ne!(result["auto_merge_requested"], true);
        assert_eq!(result["receipts"].as_array().unwrap().len(), 3);
        assert_eq!(
            result["receipts"][2]["stdout_bytes"],
            json!(reply["stdout"].as_str().unwrap().as_bytes())
        );
        let calls = host.calls();
        assert_eq!(calls.len(), 3);
        assert!(!calls.iter().any(is_auto_merge_call));
    }
}

#[cfg(not(verus_keep_ghost))]
fn partial_queue_reply() -> Value {
    let reply = auto_merge_queue_reply();
    let mut body: Value = serde_json::from_str(reply["stdout"].as_str().unwrap()).unwrap();
    body["errors"] = json!([{"message":"partial result"}]);
    api(body)
}

#[cfg(not(verus_keep_ghost))]
fn assert_one_pinned_queue(calls: &[Value], index: usize) {
    assert_eq!(
        calls.iter().filter(|call| is_auto_merge_call(call)).count(),
        1
    );
    let argv = calls[index]["args"].as_array().unwrap();
    assert_eq!(argv[..3], [json!("api"), json!("graphql"), json!("-f")]);
    assert!(
        argv[3]
            .as_str()
            .unwrap()
            .contains("enablePullRequestAutoMerge")
    );
    assert!(argv[3].as_str().unwrap().contains("expectedHeadOid:$head"));
    assert_eq!(argv[5], "pr=PR_example");
    assert_eq!(argv[7], format!("head={HEAD}"));
    assert_eq!(calls[index]["stdin"], "");
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn a_partial_queue_reply_cannot_confirm_the_request() {
    let mut value = pending();
    value["data"]["repository"]["pullRequest"]["id"] = json!("PR_example");
    let reply = partial_queue_reply();
    let host = Host::new(vec![
        resolve(),
        list(json!([{"number":42}])),
        api(value),
        branch_protection(&["chrono / collection"]),
        reply.clone(),
    ]);
    let mut args = open_args();
    args.push("--auto-merge");
    let (code, result) = host.run(&args);
    let calls = host.calls();
    assert_eq!(calls.len(), 5);
    assert_one_pinned_queue(&calls, 4);
    assert_eq!(result["receipts"].as_array().unwrap().len(), 5);
    let receipt = &result["receipts"][4];
    assert_eq!(receipt["exit_code"], 0);
    assert_eq!(receipt["stderr_bytes"], json!([]));
    assert_eq!(
        receipt["stdout_bytes"],
        json!(reply["stdout"].as_str().unwrap().as_bytes())
    );
    assert_eq!(
        (code, result["outcome"].as_str()),
        (2, Some("unknown")),
        "{result}"
    );
    assert_eq!(result["pr"], 42);
    assert_eq!(
        result["error"],
        "GitHub returned GraphQL errors for auto-merge queue"
    );
    assert_ne!(result["auto_merge_requested"], true);
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn queue_errors_precede_identity_and_identity_precedes_missing_time() {
    let mut value = pending();
    value["data"]["repository"]["pullRequest"]["id"] = json!("PR_example");
    let mut args = open_args();
    args.push("--auto-merge");
    let mut raw: Value =
        serde_json::from_str(partial_queue_reply()["stdout"].as_str().unwrap()).unwrap();
    let pr = &mut raw["data"]["enablePullRequestAutoMerge"]["pullRequest"];
    pr["headRefOid"] = json!(OTHER);
    pr["autoMergeRequest"] = json!({});
    let partial = raw.clone();
    raw["errors"] = json!([]);
    let wrong = raw.clone();
    raw["data"]["enablePullRequestAutoMerge"]["pullRequest"]["headRefOid"] = json!(HEAD);
    for (body, reason) in [
        (
            partial,
            "GitHub returned GraphQL errors for auto-merge queue",
        ),
        (
            wrong,
            "auto-merge queue receipt does not match requested PR and head",
        ),
        (raw, "invalid remote field /autoMergeRequest/enabledAt"),
    ] {
        let host = Host::new(vec![
            resolve(),
            list(json!([{"number":42}])),
            api(value.clone()),
            branch_protection(&["chrono / collection"]),
            api(body),
        ]);
        let (code, result) = host.run(&args);
        assert_eq!(
            (code, result["outcome"].as_str()),
            (2, Some("unknown")),
            "{result}"
        );
        assert_eq!(result["error"], reason, "{result}");
        assert_ne!(result["auto_merge_requested"], true);
        let calls = host.calls();
        assert_eq!(calls.len(), 5);
        assert_one_pinned_queue(&calls, 4);
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn a_partial_queue_reply_stops_the_watch_before_later_green() {
    let mut value = pending();
    value["data"]["repository"]["pullRequest"]["id"] = json!("PR_example");
    let mut green = snapshot();
    green["data"]["repository"]["pullRequest"]["id"] = json!("PR_example");
    let policy = branch_protection(&["chrono / collection"]);
    // A complete later success distinguishes a rejected write receipt from a
    // watch that wrongly accepts it, then fails on an exhausted mock.
    let host = Host::for_wait(vec![
        resolve(),
        list(json!([{"number":42}])),
        api(value.clone()),
        policy.clone(),
        api(value.clone()),
        partial_queue_reply(),
        api(value),
        api(green),
        policy,
    ]);
    let mut args = open_args();
    args.extend(["--watch-receipt", "--auto-merge"]);
    let output = host.wait_output(&args, format!("{}\n", completed_event()).as_bytes());
    let calls = host.calls();
    assert_one_pinned_queue(&calls, 5);
    assert_eq!(
        output.status.code(),
        Some(69),
        "stdout={} stderr={} waits={:?} calls={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
        host.waits(),
        calls.len()
    );
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        format!(
            "42\nPR_WATCH_RESULT pr=42 outcome=query-unavailable step=snapshot attempts=1 head_sha={HEAD}\n"
        )
    );
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        "watch unavailable: GitHub returned GraphQL errors for auto-merge queue\n"
    );
    assert_eq!(calls.len(), 6);
    assert!(host.waits().is_empty());
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn watched_queue_preserves_the_first_wrong_head_receipt() {
    let mut value = pending();
    value["data"]["repository"]["pullRequest"]["id"] = json!("PR_example");
    let mut reply = auto_merge_queue_reply();
    let mut body: Value = serde_json::from_str(reply["stdout"].as_str().unwrap()).unwrap();
    body["data"]["enablePullRequestAutoMerge"]["pullRequest"]["headRefOid"] = json!(OTHER);
    reply["stdout"] = json!(body.to_string());
    let host = Host::for_wait(vec![
        resolve(),
        list(json!([{"number":42}])),
        api(value.clone()),
        branch_protection(&["chrono / collection"]),
        api(value),
        reply,
        auto_merge_queue_reply(),
    ]);
    let mut args = open_args();
    args.extend(["--watch-receipt", "--auto-merge"]);
    let output = host.wait_output(&args, b"");
    assert_eq!(output.status.code(), Some(69));
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        format!(
            "42\nPR_WATCH_RESULT pr=42 outcome=query-unavailable step=snapshot attempts=1 head_sha={HEAD}\n"
        )
    );
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        "watch unavailable: auto-merge queue receipt does not match requested PR and head\n"
    );
    let calls = host.calls();
    assert_eq!(calls.len(), 6);
    assert!(!calls[..5].iter().any(is_auto_merge_call));
    assert!(is_auto_merge_call(&calls[5]));
    assert_eq!(calls[5]["args"][5], "pr=PR_example");
    assert_eq!(calls[5]["args"][7], format!("head={HEAD}"));
    assert_eq!(calls[5]["stdin"], "");
    assert!(host.waits().is_empty());
}

#[cfg(not(verus_keep_ghost))]
fn assert_auto_merge_queues_after_incomplete_open(after_readback: bool) {
    let mut incomplete = empty_latest();
    incomplete["data"]["repository"]["pullRequest"]["id"] = json!("PR_example");
    let mut ready = pending();
    ready["data"]["repository"]["pullRequest"]["id"] = json!("PR_example");
    let mut steps = vec![
        resolve(),
        list(json!([{"number":42}])),
        api(incomplete.clone()),
        branch_protection(&["chrono / collection"]),
    ];
    if after_readback {
        steps.push(api(incomplete));
    }
    steps.push(api(ready));
    let queue_index = steps.len();
    steps.push(auto_merge_queue_reply());
    let host = Host::new(steps);
    let mut args = open_args();
    args.extend([
        "--watch-receipt",
        "--auto-merge",
        "--timeout-seconds",
        if after_readback { "70" } else { "10" },
    ]);
    assert_eq!(
        host.receipt(&args, b""),
        (
            124,
            format!(
                "42\nPR_WATCH_RESULT pr=42 outcome=timeout pending=1 missing=0 head_sha={HEAD}\n"
            )
        )
    );
    assert_deadline(
        &host,
        if after_readback { &[5] } else { &[] },
        queue_index + 1,
    );
    let calls = host.calls();
    let requests: Vec<_> = calls
        .iter()
        .enumerate()
        .filter(|(_, call)| is_auto_merge_call(call))
        .collect();
    assert_eq!(requests.len(), 1, "expected one pending queue request");
    assert_eq!(requests[0].0, queue_index, "{calls:?}");
    let argv = requests[0].1["args"].as_array().unwrap();
    assert_eq!(argv[..3], [json!("api"), json!("graphql"), json!("-f")]);
    let query = argv[3].as_str().unwrap();
    assert!(query.contains("enablePullRequestAutoMerge"));
    assert!(query.contains("expectedHeadOid:$head"));
    assert_eq!(argv[5], "pr=PR_example");
    assert_eq!(argv[7], format!("head={HEAD}"));
    assert_eq!(calls.len(), queue_index + 1, "{calls:?}");
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn incomplete_open_auto_merge_queues_on_first_protected_read() {
    assert_auto_merge_queues_after_incomplete_open(false);
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn incomplete_open_auto_merge_queues_on_timed_readback() {
    assert_auto_merge_queues_after_incomplete_open(true);
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn auto_merge_snapshot_requires_explicit_disabled_or_valid_enabled_request() {
    let mut args = open_args();
    args.extend(["--watch-receipt", "--auto-merge"]);
    for request in [
        None,
        Some(json!(false)),
        Some(json!([])),
        Some(json!({})),
        Some(json!({"enabledAt":null})),
        Some(json!({"enabledAt":123})),
        Some(json!({"enabledAt":""})),
        Some(json!({"enabledAt":" "})),
    ] {
        let mut observed = pending();
        let pr = observed["data"]["repository"]["pullRequest"]
            .as_object_mut()
            .unwrap();
        pr.insert("id".into(), json!("PR_example"));
        if let Some(value) = &request {
            pr.insert("autoMergeRequest".into(), value.clone());
        } else {
            pr.remove("autoMergeRequest");
        }
        let host = Host::new(vec![
            resolve(),
            list(json!([{"number":42}])),
            api(empty_latest()),
            branch_protection(&["chrono / collection"]),
            api(observed),
            auto_merge_queue_reply(),
        ]);
        let receipt = host.receipt(&args, b"");
        let calls = host.calls();
        assert_eq!(
            calls.iter().filter(|call| is_auto_merge_call(call)).count(),
            0,
            "autoMergeRequest={request:?}"
        );
        assert_eq!(calls.len(), 5, "autoMergeRequest={request:?}");
        assert_eq!(
            receipt,
            (
                69,
                format!(
                    "42\nPR_WATCH_RESULT pr=42 outcome=query-unavailable step=snapshot attempts=1 head_sha={HEAD}\n"
                )
            ),
            "autoMergeRequest={request:?}"
        );
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn auto_merge_snapshot_rejects_eligibility_changes_across_pages() {
    let mut args = open_args();
    args.extend(["--watch-receipt", "--auto-merge"]);
    for (field, value) in [
        ("isDraft", json!(true)),
        ("mergeable", json!("CONFLICTING")),
        (
            "autoMergeRequest",
            json!({"enabledAt":"2026-12-12T00:00:00Z"}),
        ),
    ] {
        let path = "/data/repository/object/statusCheckRollup/contexts";
        let mut first = pending();
        first["data"]["repository"]["pullRequest"]["id"] = json!("PR_example");
        let contexts = first.pointer_mut(path).unwrap();
        contexts["totalCount"] = json!(2);
        contexts["pageInfo"] = json!({"hasNextPage":true,"endCursor":"c1"});

        let mut next = first.clone();
        next["data"]["repository"]["pullRequest"][field] = value;
        *next.pointer_mut(path).unwrap() = json!({
            "totalCount":2, "pageInfo":{"hasNextPage":false}, "nodes":[{
                "__typename":"StatusContext", "context":"optional", "state":"SUCCESS",
                "commit":{"oid":HEAD}
            }]
        });
        let host = Host::new(vec![
            resolve(),
            list(json!([{"number":42}])),
            api(empty_latest()),
            branch_protection(&["chrono / collection"]),
            api(first.clone()),
            api(next.clone()),
            auto_merge_queue_reply(),
        ]);
        let receipt = host.receipt(&args, b"");
        let calls = host.calls();
        assert_eq!(
            calls.iter().filter(|call| is_auto_merge_call(call)).count(),
            0,
            "changed {field}"
        );
        assert_eq!(calls.len(), 6, "changed {field}");
        assert_eq!(
            calls[5]["args"].as_array().unwrap().last().unwrap(),
            "cursor=c1"
        );
        assert_eq!(
            receipt,
            (
                69,
                format!(
                    "42\nPR_WATCH_RESULT pr=42 outcome=query-unavailable step=snapshot attempts=1 head_sha={HEAD}\n"
                )
            ),
            "changed {field}"
        );

        // The legacy immediate-merge path must also bind continuation facts.
        let check = &mut first.pointer_mut(CONTEXT_NODES).unwrap()[0];
        check["status"] = json!("COMPLETED");
        check["conclusion"] = json!("SUCCESS");
        let host = Host::new(vec![
            resolve(),
            list(json!([{"number":42}])),
            api(first),
            api(next),
            json!({"prefix":["pr","merge"],"stdout":"auto-merge enabled"}),
        ]);
        let mut legacy_args = open_args();
        legacy_args.push("--auto-merge");
        let (code, result) = host.run(&legacy_args);
        let calls = host.calls();
        assert_eq!(calls.len(), 4, "changed {field}: {calls:?}");
        assert!(!calls.iter().any(is_auto_merge_call), "changed {field}");
        assert_eq!(code, 2, "changed {field}: {result}");
        assert_eq!(
            result["error"],
            "check continuation PR merge eligibility changed"
        );
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn watched_pending_auto_merge_queues_once_before_timeout_or_green() {
    let required = "live / required";
    let mut pending = pending();
    pending["data"]["repository"]["pullRequest"]["id"] = json!("PR_example");
    let nodes = pending
        .pointer_mut(CONTEXT_NODES)
        .unwrap()
        .as_array_mut()
        .unwrap();
    nodes[0]["name"] = json!(required);
    nodes.push(json!({
        "__typename":"StatusContext", "context":"chrono / collection",
        "state":"FAILURE", "commit":{"oid":HEAD}
    }));

    for state in [None, Some("OPEN"), Some("MERGED")] {
        let mut steps = vec![
            resolve(),
            list(json!([{"number":42}])),
            api(pending.clone()),
            branch_protection(&[required]),
            api(pending.clone()),
            auto_merge_queue_reply(),
        ];
        let mut args = open_args();
        args.extend(["--watch-receipt", "--auto-merge"]);
        let (code, detail) = if let Some(state) = state {
            steps.push(api(pending.clone()));
            let mut settled = pending.clone();
            let pr = &mut settled["data"]["repository"]["pullRequest"];
            pr["state"] = json!(state);
            if state == "MERGED" {
                pr["mergeCommit"] = json!({"oid":OTHER});
            }
            let check = &mut settled.pointer_mut(CONTEXT_NODES).unwrap()[0];
            check["status"] = json!("COMPLETED");
            check["conclusion"] = json!("SUCCESS");
            steps.extend([api(settled), branch_protection(&[required])]);
            (0, "green")
        } else {
            args.extend(["--timeout-seconds", "1"]);
            (124, "timeout pending=1 missing=0")
        };
        let expected_calls = steps.len();
        let host = Host::for_wait(steps);
        assert_eq!(
            host.receipt(&args, format!("{}\n", completed_event()).as_bytes()),
            (
                code,
                format!("42\nPR_WATCH_RESULT pr=42 outcome={detail} head_sha={HEAD}\n")
            )
        );
        if state.is_some() {
            assert_eq!(host.waits(), [(6, INTERVAL), (7, INTERVAL)]);
        }
        let calls = host.calls();
        let requests: Vec<_> = calls
            .iter()
            .enumerate()
            .filter(|(_, call)| is_auto_merge_call(call))
            .collect();
        assert_eq!(
            requests.len(),
            1,
            "expected one pending queue request for {state:?}"
        );
        assert_eq!(requests[0].0, 5, "{calls:?}");
        let argv = requests[0].1["args"].as_array().unwrap();
        assert_eq!(
            calls[3]["args"],
            json!(["api", "repos/example/host/branches/dev"])
        );
        let snapshot_argv = calls[4]["args"].as_array().unwrap();
        for arg in [
            json!("owner=example"),
            json!("name=host"),
            json!("number=42"),
            json!(format!("head={HEAD}")),
        ] {
            assert!(snapshot_argv.contains(&arg), "{snapshot_argv:?}");
        }
        assert_eq!(argv[..3], [json!("api"), json!("graphql"), json!("-f")]);
        let query = argv[3].as_str().unwrap();
        assert!(query.contains("enablePullRequestAutoMerge"));
        assert!(query.contains("expectedHeadOid:$head"));
        assert_eq!(argv[5], "pr=PR_example");
        assert_eq!(argv[7], format!("head={HEAD}"));
        assert_eq!(calls.len(), expected_calls, "{calls:?}");
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn deferred_open_auto_merge_skips_already_enabled_or_conflicting_pending_readback() {
    let mut args = open_args();
    args.extend(["--watch-receipt", "--auto-merge", "--timeout-seconds", "70"]);
    for (field, value) in [
        (
            "autoMergeRequest",
            json!({"enabledAt":"2026-12-12T00:00:00Z"}),
        ),
        ("mergeable", json!("CONFLICTING")),
    ] {
        let mut observed = pending();
        let pr = &mut observed["data"]["repository"]["pullRequest"];
        pr["id"] = json!("PR_example");
        pr[field] = value;
        let mut args = args.clone();
        if field == "mergeable" {
            args.push("--allow-conflict");
        }
        let host = Host::new(vec![
            resolve(),
            list(json!([{"number":42}])),
            api(empty_latest()),
            branch_protection(&["chrono / collection"]),
            api(empty_latest()),
            api(observed),
        ]);
        assert_eq!(
            host.receipt(&args, b""),
            (
                124,
                format!(
                    "42\nPR_WATCH_RESULT pr=42 outcome=timeout pending=1 missing=0 head_sha={HEAD}\n"
                )
            ),
            "{field}"
        );
        let calls = host.calls();
        assert_eq!(calls.len(), 6, "{calls:?}");
        assert!(!calls.iter().any(is_auto_merge_call), "{calls:?}");
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn deferred_open_auto_merge_skips_red_and_timeout() {
    let name = "chrono / collection";
    let mut failed = snapshot();
    failed.pointer_mut(CONTEXT_NODES).unwrap()[0]["conclusion"] = json!("FAILURE");
    let mut args = open_args();
    args.extend(["--watch-receipt", "--auto-merge"]);
    for (opened, watched, continued, code, detail) in [
        (
            empty_latest(),
            empty_latest(),
            Some(failed),
            1,
            format!("red check={name} state=FAILURE"),
        ),
        (
            pending(),
            empty_latest(),
            None,
            124,
            "timeout pending=0 missing=1".to_owned(),
        ),
    ] {
        // A missing node ID must not be the reason the pending queue is skipped.
        let with_node_id = |mut observation: Value| {
            observation["data"]["repository"]["pullRequest"]["id"] = json!("PR_example");
            api(observation)
        };
        let mut steps = vec![
            resolve(),
            list(json!([{"number":42}])),
            with_node_id(opened),
            branch_protection(&[name]),
            with_node_id(watched),
        ];
        let mut args = args.clone();
        if let Some(snapshot) = continued {
            steps.push(api(snapshot));
        } else {
            args.extend(["--timeout-seconds", "1"]);
        }
        let expected_calls = steps.len();
        let host = Host::for_wait(steps);
        assert_eq!(
            host.receipt(&args, b""),
            (
                code,
                format!("42\nPR_WATCH_RESULT pr=42 outcome={detail} head_sha={HEAD}\n")
            )
        );
        let calls = host.calls();
        assert_eq!(calls.len(), expected_calls, "{calls:?}");
        assert!(!calls.iter().any(is_auto_merge_call), "{calls:?}");
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn open_auto_merge_receipt_ignores_failed_configured_extra_after_latest_settles() {
    let required = "live / required";
    let mut settled = snapshot();
    let nodes = settled
        .pointer_mut(CONTEXT_NODES)
        .unwrap()
        .as_array_mut()
        .unwrap();
    nodes[0]["name"] = json!("optional / job");
    nodes.extend([
        json!({"__typename":"StatusContext", "context":"chrono / collection", "state":"FAILURE", "commit":{"oid":HEAD}}),
        json!({"__typename":"StatusContext", "context":required, "state":"SUCCESS", "commit":{"oid":HEAD}}),
    ]);
    let mut incomplete = settled.clone();
    incomplete.pointer_mut(CONTEXT_NODES).unwrap()[0]["checkSuite"]["checkRuns"] =
        empty_latest().pointer(CONTEXT_NODES).unwrap()[0]["checkSuite"]["checkRuns"].clone();

    let host = Host::for_wait(vec![
        resolve(),
        list(json!([{"number":42}])),
        api(incomplete.clone()),
        branch_protection(&[required]),
        api(incomplete),
        api(settled),
        branch_protection(&[required]),
        json!({"prefix":["pr","merge"],"stdout":"auto-merge enabled"}),
    ]);
    let mut args = open_args();
    args.extend(["--watch-receipt", "--auto-merge"]);
    assert_eq!(
        host.receipt(&args, b""),
        (
            0,
            format!("42\nPR_WATCH_RESULT pr=42 outcome=green head_sha={HEAD}\n")
        )
    );
    let calls = host.calls();
    assert_eq!(calls.len(), 8, "{calls:?}");
    assert!(calls[..7].iter().all(|call| !is_auto_merge_call(call)));
    assert_eq!(
        calls[7]["args"],
        json!([
            "pr",
            "merge",
            "42",
            "--repo",
            "example/host",
            "--auto",
            "--merge",
            "--match-head-commit",
            HEAD
        ])
    );
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn open_auto_merge_receipt_reports_live_required_red_with_incomplete_latest() {
    let required = "live / required";
    let mut incomplete = empty_latest();
    let nodes = incomplete
        .pointer_mut(CONTEXT_NODES)
        .unwrap()
        .as_array_mut()
        .unwrap();
    nodes[0]["name"] = json!("optional / job");
    for name in ["chrono / collection", required] {
        nodes.push(json!({
            "__typename":"StatusContext", "context":name, "state":"FAILURE", "commit":{"oid":HEAD}
        }));
    }
    let host = Host::new(vec![
        resolve(),
        list(json!([{"number":42}])),
        api(incomplete.clone()),
        branch_protection(&[required]),
        api(incomplete),
    ]);
    let mut args = open_args();
    args.extend(["--watch-receipt", "--auto-merge"]);
    assert_eq!(
        host.receipt(&args, b""),
        (
            1,
            format!(
                "42\nPR_WATCH_RESULT pr=42 outcome=red check={required} state=FAILURE head_sha={HEAD}\n"
            )
        )
    );
    let calls = host.calls();
    assert_eq!(calls.len(), 5, "{calls:?}");
    assert!(!calls.iter().any(is_auto_merge_call), "{calls:?}");
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn open_auto_merge_with_complete_checks_requests_merge_once_after_protection() {
    let name = "chrono / collection";
    let host = Host::new(vec![
        resolve(),
        list(json!([{"number":42}])),
        api(snapshot()),
        branch_protection(&[name]),
        api(snapshot()),
        branch_protection(&[name]),
        json!({"prefix":["pr","merge"],"stdout":"auto-merge enabled"}),
    ]);
    let mut args = open_args();
    args.extend(["--watch-receipt", "--auto-merge"]);
    assert_eq!(
        host.receipt(&args, b""),
        (
            0,
            format!("42\nPR_WATCH_RESULT pr=42 outcome=green head_sha={HEAD}\n")
        )
    );
    let calls = host.calls();
    assert_eq!(calls.len(), 7, "{calls:?}");
    assert!(is_auto_merge_call(&calls[6]));
    assert_eq!(
        calls.iter().filter(|call| is_auto_merge_call(call)).count(),
        1
    );
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn pending_queue_never_borrows_the_id_of_a_suite() {
    let mut args = open_args();
    args.push("--auto-merge");
    for node in [Value::Null, json!(42), json!("PR_example")] {
        let mut raw = pending();
        raw["data"]["repository"]["pullRequest"]["id"] = node.clone();
        raw.pointer_mut(CONTEXT_NODES).unwrap()[0]["checkSuite"]["id"] = json!("CS_other");
        let mut steps = vec![
            resolve(),
            list(json!([{"number":42}])),
            api(raw),
            branch_protection(&["chrono / collection"]),
        ];
        if node.is_string() {
            steps.push(auto_merge_queue_reply());
        }
        let host = Host::new(steps);
        let (code, result) = host.run(&args);
        let calls = host.calls();
        assert_eq!(result["pr"], 42);
        assert_eq!(result["receipts"].as_array().unwrap().len(), calls.len());
        if node.is_string() {
            assert_eq!(code, 0, "{result}");
            assert_eq!(result["outcome"], "existing");
            assert_eq!(result["auto_merge_requested"], true);
            assert_eq!(calls.len(), 5);
            assert_one_pinned_queue(&calls, 4);
        } else {
            assert_eq!(code, 2, "{result}");
            assert_eq!(result["outcome"], "unknown");
            assert_eq!(calls.len(), 4, "{calls:?}");
            assert!(!calls.iter().any(is_auto_merge_call));
            assert_eq!(result["error"], "missing PR node ID for auto-merge");
            assert_ne!(result["auto_merge_requested"], true);
        }
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn qualified_reuse_keeps_the_match_across_later_foreign_rows() {
    let mut args = open_args();
    args[2] = "contributor:integration/change";
    let resolved = api(
        json!({"data":{"repository":{"nameWithOwner":"contributor/host","ref":{"target":{"oid":HEAD}}}}}),
    );
    let matching = json!({"number":42,"headRepositoryOwner":{"login":"contributor"},"headRefName":"integration/change"});
    let mut readback = snapshot();
    readback["data"]["repository"]["pullRequest"]["headRepository"]["nameWithOwner"] =
        json!("contributor/host");
    for (owner, branch) in [("other", "integration/change"), ("contributor", "other")] {
        let other = json!({"number":43,"headRepositoryOwner":{"login":owner},"headRefName":branch});
        let host = Host::new(vec![
            resolved.clone(),
            list(json!([matching, other])),
            api(readback.clone()),
        ]);
        let (code, result) = host.run(&args);
        assert_eq!(code, 0, "{result}");
        assert_eq!(result["outcome"], "existing");
        assert_eq!(result["pr"], 42);
        assert_eq!(result["head_repository"], "contributor/host");
        assert_eq!(result["receipts"].as_array().unwrap().len(), 3);
        let calls = host.calls();
        assert_eq!(calls.len(), 3);
        let argv = calls[2]["args"].as_array().unwrap();
        assert_eq!(argv[..2], [json!("api"), json!("graphql")]);
        assert!(argv.ends_with(&[
            json!("-F"),
            json!("number=42"),
            json!("-f"),
            json!(format!("head={HEAD}")),
        ]));
    }
    // The original number cannot hide a later row with a missing branch.
    let host = Host::new(vec![
        resolved,
        list(json!([matching,{"number":43,"headRepositoryOwner":{"login":"other"}}])),
    ]);
    let (code, result) = host.run(&args);
    assert_eq!(code, 2);
    assert_eq!(result["error"], "invalid remote field /headRefName");
    assert_eq!(host.calls().len(), 2);
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn qualified_head_selects_only_the_requested_fork_before_create_or_reuse() {
    let mut args = open_args();
    args[2] = "contributor:integration/change";
    let resolved = api(
        json!({"data":{"repository":{"nameWithOwner":"contributor/host","ref":{"target":{"oid":HEAD}}}}}),
    );
    let mut readback = snapshot();
    readback["data"]["repository"]["pullRequest"]["headRepository"]["nameWithOwner"] =
        json!("contributor/host");
    let unrelated = json!({"number":43,"headRepositoryOwner":{"login":"other"},"headRefName":"integration/change"});
    let matching = json!({"number":42,"headRepositoryOwner":{"login":"contributor"},"headRefName":"integration/change"});
    for reuse in [false, true] {
        let mut candidates = vec![
            unrelated.clone(),
            json!({"number":44,"headRepositoryOwner":{"login":"contributor"},"headRefName":"other"}),
        ];
        if reuse {
            candidates.push(matching.clone());
        }
        let mut replies = vec![resolved.clone(), list(json!(candidates))];
        if !reuse {
            replies.push(json!({"prefix":["pr","create"],"stdout":"https://github.com/example/host/pull/42\n"}));
        }
        replies.push(api(readback.clone()));
        let h = Host::new(replies);
        let (code, result) = h.run(&args);
        assert_eq!(code, 0, "{result}");
        assert_eq!(result["outcome"], if reuse { "existing" } else { "opened" });
        let calls = h.calls();
        assert!(
            calls[0]["args"]
                .as_array()
                .unwrap()
                .contains(&json!("owner=contributor"))
        );
        if !reuse {
            let create = calls[2]["args"].as_array().unwrap();
            assert!(create.contains(&json!("contributor:integration/change")));
            assert!(create.contains(&json!("--no-maintainer-edit")));
        }
    }
    // A later malformed row must still fail before reusing or reporting ambiguity.
    let host = Host::new(vec![
        resolved,
        list(json!([matching,matching,{"number":45}])),
    ]);
    let (code, result) = host.run(&args);
    assert_eq!(code, 2);
    assert_eq!(
        result["error"],
        "invalid remote field /headRepositoryOwner/login"
    );
    assert_eq!(host.calls().len(), 2);
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn open_auto_merge_preserves_failed_required_checks_without_a_merge_request() {
    let mut failed = snapshot();
    failed["data"]["repository"]["object"]["statusCheckRollup"]["contexts"]["nodes"][0]["conclusion"] =
        json!("FAILURE");
    let host = Host::new(vec![resolve(), list(json!([{"number":42}])), api(failed)]);
    let mut args = open_args();
    args.push("--auto-merge");
    let (code, result) = host.run(&args);
    assert_eq!(host.calls().len(), 3, "{result}");
    assert_eq!((code, result["outcome"].as_str()), (1, Some("failed")));
    assert_eq!(result["checks"][0]["state"], "FAILURE");
    assert!(result.get("auto_merge_requested").is_none());
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn queued_merge_requires_the_requested_pr_head_and_nonblank_enablement() {
    let mut args = open_args();
    args.push("--auto-merge");
    for (id, head, enabled) in [
        ("different", HEAD, "2026-12-12T00:00:00Z"),
        ("PR_example", OTHER, "2026-12-12T00:00:00Z"),
        ("PR_example", HEAD, ""),
        ("PR_example", HEAD, " \t"),
    ] {
        let mut observed = pending();
        observed["data"]["repository"]["pullRequest"]["id"] = json!("PR_example");
        let reply = json!({"data":{"enablePullRequestAutoMerge":{"pullRequest":{
            "id":id, "headRefOid":head, "autoMergeRequest":{"enabledAt":enabled}
        }}}});
        let host = Host::new(vec![
            resolve(),
            list(json!([{"number":42}])),
            api(observed),
            branch_protection(&["chrono / collection", "extra"]),
            api(reply),
        ]);
        let (code, result) = host.run(&args);
        let calls = host.calls();
        assert_eq!(calls.len(), 5);
        assert!(is_auto_merge_call(&calls[4]));
        assert_eq!(calls[4]["args"][5], "pr=PR_example");
        assert_eq!(calls[4]["args"][7], format!("head={HEAD}"));
        assert_eq!(calls[4]["stdin"], "");
        assert_eq!(code, 2, "enabledAt={enabled:?}, result={result}");
        assert_eq!(result["outcome"], "unknown");
        assert_ne!(result["auto_merge_requested"], true);
        assert_eq!(
            result["error"],
            "auto-merge queue receipt does not match requested PR and head"
        );
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn pending_queue_requires_full_coverage_before_validating_a_new_target() {
    let name = "chrono / collection";
    let mut args = open_args();
    args.push("--auto-merge");
    for (covered, enabled, code, outcome) in [
        (false, false, 3, "pending"),
        (true, true, 0, "existing"),
        (true, false, 2, "unknown"),
    ] {
        let mut observed = pending();
        if enabled {
            observed["data"]["repository"]["pullRequest"]["autoMergeRequest"] =
                json!({"enabledAt":"2026-12-12T00:00:00Z"});
        }
        let second = if covered { "extra" } else { "different" };
        let host = Host::new(vec![
            resolve(),
            list(json!([{"number":42}])),
            api(observed),
            branch_protection(&[name, second]),
        ]);
        host.write_config(json!({"schema":"chrono-pr-config/v3","repository":"example/host",
            "base":"dev","gh":env!("CARGO_BIN_EXE_chrono-pr-test-gh"),"required_checks":[name,"extra"],
            "api_timeout_seconds":5,"watch_timeout_seconds":10,"watch_interval_seconds":60,
            "output_limit_bytes":1048576}));
        let (exit, result) = host.run(&args);
        assert_eq!(exit, code, "{result}");
        assert_eq!(result["outcome"], outcome);
        if code == 2 {
            assert_eq!(result["error"], "missing PR node ID for auto-merge");
        }
        assert_ne!(result["auto_merge_requested"], true);
        let calls = host.calls();
        assert_eq!(calls.len(), 4);
        assert!(!calls.iter().any(is_auto_merge_call));
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn pending_auto_merge_queues_only_on_a_protected_head() {
    for covered in [false, true] {
        let mut observed = pending();
        observed["data"]["repository"]["pullRequest"]["id"] = json!("PR_example");
        let required = if covered {
            "chrono / collection"
        } else {
            "other"
        };
        let mut steps = vec![
            resolve(),
            list(json!([{"number":42}])),
            api(observed),
            branch_protection(&[required]),
        ];
        if covered {
            steps.push(auto_merge_queue_reply());
        }
        let host = Host::new(steps);
        let mut args = open_args();
        args.push("--auto-merge");
        let (code, result) = host.run(&args);
        assert_eq!(code, if covered { 0 } else { 3 }, "{result}");
        let calls = host.calls();
        assert_eq!(calls.len(), if covered { 5 } else { 4 });
        assert_eq!(
            result["auto_merge_requested"].as_bool().unwrap_or(false),
            covered
        );
        if covered {
            let argv = calls[4]["args"].as_array().unwrap();
            assert!(
                argv[3]
                    .as_str()
                    .unwrap()
                    .contains("enablePullRequestAutoMerge")
            );
            assert!(argv[3].as_str().unwrap().contains("expectedHeadOid:$head"));
            assert_eq!(argv[5], "pr=PR_example");
            assert_eq!(argv[7], format!("head={HEAD}"));
        } else {
            assert_eq!(result["outcome"], "pending");
        }
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn open_auto_merge_binds_head_and_skips_drafts_and_stale_heads() {
    for (requested_draft, actual_draft, live_head, pr_head, state, expected_code, enable) in [
        (false, false, HEAD, HEAD, "OPEN", 0, true),
        (true, true, HEAD, HEAD, "OPEN", 0, false),
        (false, true, HEAD, HEAD, "OPEN", 0, false),
        (false, false, OTHER, HEAD, "OPEN", 4, false),
        (false, false, HEAD, OTHER, "OPEN", 4, false),
        (false, false, HEAD, HEAD, "CLOSED", 1, false),
    ] {
        let mut observed = snapshot();
        let pr = &mut observed["data"]["repository"]["pullRequest"];
        pr["isDraft"] = json!(actual_draft);
        pr["headRefOid"] = json!(pr_head);
        pr["headRef"]["target"]["oid"] = json!(live_head);
        pr["state"] = json!(state);
        let mut steps = vec![resolve(), list(json!([{"number":42}])), api(observed)];
        if enable {
            steps.push(json!({"prefix":["pr","merge"], "stdout":"auto-merge enabled"}));
        }
        let host = Host::new(steps);
        let mut args = open_args();
        args.push("--auto-merge");
        if requested_draft {
            args.push("--draft");
        }
        let (code, result) = host.run(&args);
        assert_eq!(code, expected_code, "{result}");
        assert_eq!(
            result["auto_merge_requested"].as_bool().unwrap_or(false),
            enable
        );
        let calls = host.calls();
        assert_eq!(calls.len(), if enable { 4 } else { 3 });
        if enable {
            assert_eq!(
                calls[3]["args"],
                json!([
                    "pr",
                    "merge",
                    "42",
                    "--repo",
                    "example/host",
                    "--auto",
                    "--merge",
                    "--match-head-commit",
                    HEAD
                ])
            );
        }
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn opens_once_with_literal_text_and_verifies_the_created_pr() {
    let h = Host::new(vec![
        resolve(),
        list(json!([])),
        json!({"prefix":["pr","create"],"stdin":"literal `echo no` $(touch nope)\n中文\n","stdout":"https://github.com/example/host/pull/42\n"}),
        api(snapshot()),
    ]);
    let (code, r) = h.run(&open_args());
    assert_eq!(code, 0);
    assert_eq!(r["outcome"], "opened");
    assert_eq!(r["pr"], 42);
    let calls = h.calls();
    assert_eq!(calls.len(), 4);
    let args = calls[2]["args"].as_array().unwrap();
    assert!(!args.contains(&json!("--no-maintainer-edit")));
    assert!(
        args.windows(2)
            .any(|w| w == [json!("--title"), json!("literal $(no) `no` 中文")])
    );
    assert!(
        args.windows(2)
            .any(|w| w == [json!("--body-file"), json!("-")])
    );
    assert!(!h.root.path().join("nope").exists());
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn opens_from_one_message_and_binds_its_first_remote_observation() {
    let h = Host::new(vec![
        resolve(),
        list(json!([])),
        json!({"prefix":["pr","create"], "stdin":"\n正文\r\n\n", "stdout":"https://github.com/example/host/pull/42\n"}),
        api(snapshot()),
    ]);
    fs::write(
        h.root.path().join("message.md"),
        "literal `title`\r\n\n\n正文\r\n\n",
    )
    .unwrap();
    let args = [
        "pr-open",
        "--head",
        "integration/change",
        "--resolve-head",
        "--message-file",
        "message.md",
    ];
    let (code, result) = h.run(&args);
    assert_eq!(code, 0, "{result}");
    assert_eq!(result["expected_head"], HEAD);
    assert!(
        h.calls()[2]["args"]
            .as_array()
            .unwrap()
            .windows(2)
            .any(|w| w == [json!("--title"), json!("literal `title`")])
    );

    let invalid = Host::new(vec![]);
    fs::write(invalid.root.path().join("message.md"), "\nbody\n").unwrap();
    assert_eq!(invalid.run(&args).0, 2);
    for extra in [
        vec!["--head-sha", HEAD],
        vec!["--title", "mixed"],
        vec!["--body-file", "body.md"],
    ] {
        let mut mixed = args.to_vec();
        mixed.extend(extra);
        assert_eq!(invalid.run(&mixed).0, 2);
    }
    assert!(invalid.calls().is_empty());
}

#[cfg(not(verus_keep_ghost))]
const ORIGIN_CONTEXT: &str = ".chrono-harness/state/local/native context.json";

#[cfg(not(verus_keep_ghost))]
fn origin_line(branch: &str) -> String {
    format!(
        r#"<!-- chrono-ci-worktree-origin/v1 {{"branch_ref":"{branch}","branch_started_at":"2026-12-02T10:11:12Z","fork_point":"{OTHER}","source_head":"{HEAD}","run_kind":"integration","source_context_sha256":"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"}} -->"#
    )
}

#[cfg(not(verus_keep_ghost))]
fn register_pr_policy(host: &Host) {
    let root = host.root.path();
    let harness = root.join(".chrono-harness");
    let path = harness.join("pr.json");
    let mut policy: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    let fields = policy.as_object_mut().unwrap();
    fields.remove("repository");
    fields.remove("base");
    policy["additional_required_checks_by_repository"] = json!({"EXAMPLE/Host":["chrono / collection","Host check"],"example/other":["Other check"]});
    fs::write(harness.join("pr-policy.json"), policy.to_string()).unwrap();
    fs::write(
        harness.join("template-answers.yml"),
        concat!(
            r#"repository: "example/host""#,
            "\n",
            r#"dev_branch: "main""#,
            "\n"
        ),
    )
    .unwrap();
    fs::remove_file(path).unwrap();
    std::os::unix::fs::symlink(env!("CARGO_BIN_EXE_chrono-pr-test-gh"), root.join("git")).unwrap();
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn fresh_open_binds_registered_policy_before_normal_open() {
    let branch = "integration/change";
    let line = origin_line(branch);
    let host = Host::new(vec![
        json!({"prefix":["config","--get"],"stdout":"git@github.com:example/host.git\n","stdin":""}),
        json!({"prefix":["ls-remote","--symref"],"stdout":format!("ref: refs/heads/dev\tHEAD\n{OTHER}\tHEAD\n"),"stdin":""}),
        resolve(),
        list(json!([])),
        json!({"prefix":["worktree-origin","--context"],"stdin":"","stdout":format!("{line}\n")}),
        json!({"prefix":["pr","create"],"stdin":format!("{line}\n\nliteral `echo no` $(touch nope)\n中文\n"),"stdout":"https://github.com/example/host/pull/42\n"}),
        api(snapshot()),
    ]);
    let root = host.root.path();
    fs::create_dir_all(root.join(ORIGIN_CONTEXT).parent().unwrap()).unwrap();
    fs::write(root.join(ORIGIN_CONTEXT), "{}").unwrap();
    host.worktree_origin(env!("CARGO_BIN_EXE_chrono-pr-test-gh"), ORIGIN_CONTEXT);
    register_pr_policy(&host);
    let (code, result) = host.run(&open_args());
    assert_eq!(code, 0, "{result}");
    assert_eq!(result["outcome"], "opened");
    assert_eq!(result["expected_head"], HEAD);
    assert_eq!(result["pr"], 42);
    let config: Value =
        serde_json::from_slice(&fs::read(root.join(".chrono-harness/pr.json")).unwrap()).unwrap();
    assert_eq!(config["repository"], "example/host");
    assert_eq!(config["base"], "dev");
    assert_eq!(config["worktree_origin"]["context"], ORIGIN_CONTEXT);
    assert_eq!(
        config["required_checks"],
        json!(["chrono / collection", "Host check"])
    );
    let calls = host.calls();
    assert_eq!(calls.len(), 7);
    assert_eq!(
        calls[0]["args"],
        json!(["config", "--get", "remote.origin.url"])
    );
    assert_eq!(
        calls[1]["args"],
        json!(["ls-remote", "--symref", "origin", "HEAD"])
    );
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn fresh_open_uses_matching_event_and_stops_at_invalid_worktree_origin() {
    let host = Host::new(vec![
        json!({"prefix":["config","--get"],"stdout":"https://github.com/example/host.git\n","stdin":""}),
        resolve(),
        list(json!([])),
        json!({"prefix":["worktree-origin","--context"],"stdin":"","stderr":"invalid context","exit":2}),
    ]);
    let root = host.root.path();
    fs::create_dir_all(root.join(ORIGIN_CONTEXT).parent().unwrap()).unwrap();
    fs::write(root.join(ORIGIN_CONTEXT), "{}").unwrap();
    host.worktree_origin(env!("CARGO_BIN_EXE_chrono-pr-test-gh"), ORIGIN_CONTEXT);
    register_pr_policy(&host);
    fs::write(
        root.join("event.json"),
        r#"{"repository":{"full_name":"Example/Host","default_branch":"dev"}}"#,
    )
    .unwrap();

    let (code, result) = host.run(&open_args());
    assert_eq!(code, 2, "{result}");
    assert_eq!(result["base"], "dev");
    assert_eq!(
        result["error"],
        "worktree origin process exited 2; see original receipt"
    );
    assert_eq!(result["receipts"][2]["exit_code"], 2);
    assert_eq!(host.calls().len(), 4);
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn fresh_open_stops_when_origin_does_not_advertise_a_base() {
    let host = Host::new(vec![
        json!({"prefix":["config","--get"],"stdout":"https://github.com/example/host.git\n"}),
        json!({"prefix":["ls-remote","--symref"],"stdout":format!("{OTHER}\tHEAD\n")}),
    ]);
    register_pr_policy(&host);
    fs::write(
        host.root.path().join("event.json"),
        r#"{"repository":{"full_name":"example/other","default_branch":"dev"}}"#,
    )
    .unwrap();
    let (code, result) = host.run(&open_args());
    assert_eq!(code, 2);
    assert_eq!(
        result["error"],
        "origin does not advertise a valid default branch"
    );
    assert!(!host.root.path().join(".chrono-harness/pr.json").exists());
    assert_eq!(host.calls().len(), 2);
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn open_preserves_an_explicit_or_invalid_config() {
    let host = Host::new(vec![]);
    register_pr_policy(&host);
    let root = host.root.path();
    let default = root.join(".chrono-harness/pr.json");
    let mut args = open_args();
    args.extend(["--config", ".chrono-harness/pr.json"]);
    assert_eq!(host.run(&args).0, 2);
    assert!(!default.exists());
    assert!(host.calls().is_empty());

    fs::write(&default, b"{broken").unwrap();
    assert_eq!(host.run(&open_args()).0, 2);
    assert_eq!(fs::read(&default).unwrap(), b"{broken");
    fs::remove_file(&default).unwrap();

    std::os::unix::fs::symlink("absent", &default).unwrap();
    assert_eq!(host.run(&open_args()).0, 2);
    assert_eq!(fs::read_link(&default).unwrap().to_str(), Some("absent"));
    assert!(host.calls().is_empty());
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn opted_in_open_prepends_the_same_origin_to_both_message_modes() {
    let branch = "integration/change";
    let title = "literal title 中文";
    let line = origin_line(branch);
    let body = concat!(
        "\nReview this.\r\n\r\n",
        "<!-- chrono-agent:v4 event=aa56cea0-a549-4f54-bc63-76c3002a9fef parent=- task=d4cfb0be-c054-4e94-bfd8-51909df40ef2 -->\n",
        "**Agent** `codex/root` · **session** `00135bdd-b458-4bd3-aa80-2480e2526ff2` · **model** `unknown` · **action** `pr` · **state** `started` · **target** `self`\n",
        "<!-- /chrono-agent:v4 event=aa56cea0-a549-4f54-bc63-76c3002a9fef -->"
    );
    for message_file in [false, true] {
        let resolved = api(json!({
            "data":{"repository":{"nameWithOwner":"contributor/host","ref":{"target":{"oid":HEAD}}}}
        }));
        let mut readback = snapshot();
        readback["data"]["repository"]["pullRequest"]["headRepository"]["nameWithOwner"] =
            json!("contributor/host");
        let host = Host::new(vec![
            resolved,
            list(json!([])),
            json!({"prefix":["worktree-origin","--context"],"stdin":"","stdout":format!("{line}\n"),"credential":"native"}),
            json!({"prefix":["pr","create"],"stdin":format!("{line}\n\n{body}"),"stdout":"https://github.com/example/host/pull/42\n"}),
            api(readback),
        ]);
        let root = host.root.path();
        fs::create_dir_all(root.join(ORIGIN_CONTEXT).parent().unwrap()).unwrap();
        fs::write(root.join(ORIGIN_CONTEXT), "{}").unwrap();
        host.worktree_origin(env!("CARGO_BIN_EXE_chrono-pr-test-gh"), ORIGIN_CONTEXT);
        let mut args = vec!["pr-open", "--head", "contributor:integration/change"];
        if message_file {
            fs::write(root.join("message.md"), format!("{title}\r\n\n{body}")).unwrap();
            args.extend(["--resolve-head", "--message-file", "message.md"]);
        } else {
            fs::write(root.join("body.md"), body).unwrap();
            args.extend([
                "--head-sha",
                HEAD,
                "--title",
                title,
                "--body-file",
                "body.md",
            ]);
        }
        let (code, result) = host.run(&args);
        assert_eq!(code, 0, "{result}");
        assert_eq!(result["outcome"], "opened");
        let calls = host.calls();
        assert_eq!(calls.len(), 5);
        assert_eq!(
            calls[2]["args"],
            json!(["worktree-origin", "--context", ORIGIN_CONTEXT])
        );
        assert!(
            calls[3]["args"]
                .as_array()
                .unwrap()
                .windows(2)
                .any(|args| { args == [json!("--title"), json!(title)] })
        );
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn opted_in_reuse_does_not_require_the_origin_producer_or_context() {
    let host = Host::new(vec![
        resolve(),
        list(json!([{"number":42}])),
        api(snapshot()),
    ]);
    host.worktree_origin("./absent-producer", ORIGIN_CONTEXT);
    let (code, result) = host.run(&open_args());
    assert_eq!(code, 0, "{result}");
    assert_eq!(result["outcome"], "existing");
    assert_eq!(host.calls().len(), 3);
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn invalid_worktree_origin_stops_before_create_and_retains_process_output() {
    let other_branch = format!("{}\n", origin_line("integration/other"));
    let two_lines = format!("{0}\n{0}\n", origin_line("integration/change"));
    let cases = [
        (
            "",
            "read local worktree context: file not found\n",
            1,
            "exited 1",
        ),
        ("", "", 0, "invalid worktree origin header"),
        (
            "<!-- chrono-ci-worktree-origin/v1 {} -->\n",
            "",
            0,
            "invalid worktree origin header",
        ),
        (&two_lines, "", 0, "invalid worktree origin header"),
        (&other_branch, "", 0, "does not match"),
    ];
    for (out, err, exit, expected) in cases {
        let host = Host::new(vec![
            resolve(),
            list(json!([])),
            json!({"prefix":["worktree-origin","--context"],"stdout":out,"stderr":err,"exit":exit}),
            json!({"prefix":["pr","create"],"stdout":"unexpected create"}),
        ]);
        host.worktree_origin(env!("CARGO_BIN_EXE_chrono-pr-test-gh"), ORIGIN_CONTEXT);
        let (code, result) = host.run(&open_args());
        assert_eq!(code, 2, "{result}");
        assert_eq!(result["outcome"], "unknown");
        assert!(
            result["error"].as_str().unwrap().contains(expected),
            "{result}"
        );
        assert_eq!(host.calls().len(), 3);
        assert_eq!(
            host.calls()[2]["args"],
            json!(["worktree-origin", "--context", ORIGIN_CONTEXT])
        );
        let receipt = &result["receipts"][2];
        assert_eq!(receipt["exit_code"], exit);
        assert_eq!(receipt["stdout_bytes"], json!(out.as_bytes()));
        assert_eq!(receipt["stderr_bytes"], json!(err.as_bytes()));
        assert!(result["pr"].is_null());
        assert!(reminders(&host).is_empty());
    }

    let host = Host::new(vec![resolve(), list(json!([]))]);
    host.worktree_origin("./absent-producer", ORIGIN_CONTEXT);
    let (code, result) = host.run(&open_args());
    assert_eq!(code, 2, "{result}");
    assert!(
        result["error"]
            .as_str()
            .unwrap()
            .contains("absent-producer"),
        "{result}"
    );
    assert_eq!(host.calls().len(), 2);
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn app_credentials_are_command_scoped_and_helper_output_is_private() {
    let token = json!({"prefix":["token","--auto"], "stdout":"synthetic-helper-token\n", "stderr":"private-helper-diagnostics"});
    let mut create =
        json!({"prefix":["pr","create"], "stdout":"https://github.com/example/host/pull/42\n"});
    let mut branch = resolve();
    let mut listing = list(json!([]));
    let mut readback = api(snapshot());
    for repository_token in [false, true] {
        for success in [true, false] {
            let local = if !repository_token {
                "native"
            } else if success {
                "repository"
            } else {
                "fallback"
            };
            let reply = if success {
                token.clone()
            } else {
                json!({"prefix":["token","--auto"],"exit":1,"stdout":"discarded-helper-secret"})
            };
            branch["credential"] = json!(local);
            listing["credential"] = json!(local);
            readback["credential"] = json!(local);
            create["credential"] = json!(if success { "app" } else { local });
            let mut steps = Vec::new();
            for command in [&branch, &listing, &create, &readback] {
                if repository_token || command["prefix"] == json!(["pr", "create"]) {
                    steps.push(reply.clone());
                }
                steps.push(command.clone());
            }
            let h = Host::new(steps);
            let file = h.root.path().join(".chrono-harness/pr.json");
            let mut config: Value = serde_json::from_slice(&fs::read(file).unwrap()).unwrap();
            config["gh_app"] = config["gh"].clone();
            h.write_config(config);
            let mut cmd = Command::new(env!("CARGO_BIN_EXE_chrono-pr"));
            cmd.args(open_args())
                .arg("--host-root")
                .arg(h.root.path())
                .env("GH_TOKEN", "synthetic-inherited-token")
                .env_remove("GITHUB_TOKEN");
            if repository_token {
                cmd.env("GITHUB_TOKEN", "synthetic-repository-token");
            }
            let output = cmd.output().unwrap();
            let result: Value = serde_json::from_slice(&output.stdout).unwrap();
            assert!(output.status.success(), "{result}");
            assert!(output.stderr.is_empty());
            assert_eq!(result["receipts"].as_array().unwrap().len(), 4);
            let text = result.to_string();
            for marker in [
                "synthetic-helper-token",
                "private-helper-diagnostics",
                "discarded-helper-secret",
                "synthetic-inherited-token",
                "synthetic-repository-token",
            ] {
                assert!(!text.contains(marker));
            }
        }
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn publication_failure_stops_before_conflict_output_or_protected_wait() {
    for conflict in [false, true] {
        let mut opened = snapshot();
        if conflict {
            opened["data"]["repository"]["pullRequest"]["mergeable"] = json!("CONFLICTING");
        }
        let host = Host::for_wait(vec![resolve(), list(json!([{"number":42}])), api(opened)]);
        // Make the existing Rust sink fail when recording the write.
        fs::create_dir(host.root.path().join("published-after")).unwrap();
        let mut args = open_args();
        args.push("--watch-receipt");
        let output = host.wait_output(&args, b"");
        assert_eq!(output.status.code(), Some(2));
        assert!(output.stdout.is_empty());
        assert!(
            output
                .stderr
                .starts_with(b"cannot publish opened PR number: ")
        );
        assert!(host.waits().is_empty());
        assert_eq!(host.calls().len(), 3);
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn observed_draft_with_allowed_conflict_reports_failure_after_number() {
    let mut opened = snapshot();
    let pr = &mut opened["data"]["repository"]["pullRequest"];
    pr["isDraft"] = json!(true);
    pr["mergeable"] = json!("CONFLICTING");
    opened.pointer_mut(CONTEXT_NODES).unwrap()[0]["conclusion"] = json!("FAILURE");
    let host = Host::for_wait(vec![resolve(), list(json!([{"number":42}])), api(opened)]);
    let mut args = open_args();
    args.extend(["--watch-receipt", "--allow-conflict"]);
    assert_eq!(
        host.receipt(&args, b""),
        (
            1,
            format!(
                "42\nPR_WATCH_RESULT pr=42 outcome=red check=chrono / collection state=FAILURE head_sha={HEAD}\n"
            )
        )
    );
    assert_eq!(host.calls().len(), 3);
    assert!(host.waits().is_empty());
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn merge_text_does_not_override_a_nonzero_exit() {
    let host = Host::new(vec![
        resolve(),
        list(json!([{"number":42}])),
        api(snapshot()),
        json!({"prefix":["pr","merge"], "stdin":"", "stdout":"auto-merge enabled",
               "stderr":"disconnected", "exit":1}),
    ]);
    let mut args = open_args();
    args.push("--auto-merge");
    let (exit, result) = host.run(&args);
    assert_eq!(exit, 2, "{result}");
    assert_eq!(result["outcome"], "unknown");
    assert_ne!(result["auto_merge_requested"], true);
    assert_eq!(result["receipts"][3]["exit_code"], 1);
    assert_eq!(
        result["receipts"][3]["stdout_bytes"],
        json!(b"auto-merge enabled")
    );
    assert_eq!(
        result["receipts"][3]["stderr_bytes"],
        json!(b"disconnected")
    );
    assert_eq!(host.calls().len(), 4);
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn library_open_prefixes_the_number_before_the_terminal_receipt() {
    for red in [false, true] {
        let mut observed = snapshot();
        if red {
            observed.pointer_mut(CONTEXT_NODES).unwrap()[0]["conclusion"] = json!("FAILURE");
        }
        let mut steps = vec![
            resolve(),
            list(json!([{"number":42}])),
            api(snapshot()),
            branch_protection(&["chrono / collection"]),
            api(observed),
        ];
        if !red {
            steps.push(branch_protection(&["chrono / collection"]));
        }
        let host = Host::new(steps);
        let mut args: Vec<std::ffi::OsString> = open_args().into_iter().map(Into::into).collect();
        args.push("--watch-receipt".into());
        args.push("--host-root".into());
        args.push(host.root.path().into());
        let output = chrono_pr::run(&args);
        assert!(output.stderr.is_empty(), "{}", output.stderr);
        let outcome = if red {
            "red check=chrono / collection state=FAILURE"
        } else {
            "green"
        };
        assert_eq!(
            output.stdout,
            format!("42\nPR_WATCH_RESULT pr=42 outcome={outcome} head_sha={HEAD}\n")
        );
        assert_eq!(output.exit_code, if red { 1 } else { 0 });
        assert_eq!(host.calls().len(), if red { 5 } else { 6 });
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn opening_publishes_the_number_before_waiting_for_bound_checks() {
    let name = "chrono / collection";
    for draft in [false, true] {
        let mut opened = snapshot();
        opened["data"]["repository"]["pullRequest"]["isDraft"] = json!(draft);
        let mut steps = vec![resolve(), list(json!([{"number":42}])), api(opened)];
        if !draft {
            steps.extend([
                branch_protection(&[name]),
                api(pending()),
                api(snapshot()),
                branch_protection(&[name]),
            ]);
        }
        let host = Host::for_wait(steps);
        let mut args = open_args();
        args.extend([
            "--watch-receipt",
            "--base",
            "dev",
            "--repository",
            "example/host",
            "--interval-seconds",
            "90",
        ]);
        let (code, output) = host.receipt(&args, b"");
        assert_eq!(code, 0, "{output}");
        assert_eq!(
            fs::read_to_string(host.root.path().join("published-after")).unwrap(),
            "3"
        );
        if draft {
            assert_eq!(output, "42\n");
            assert!(host.waits().is_empty());
        } else {
            assert_eq!(
                output,
                format!("42\nPR_WATCH_RESULT pr=42 outcome=green head_sha={HEAD}\n")
            );
            assert_eq!(host.waits(), [(5, Duration::from_secs(90))]);
        }
        assert_eq!(host.calls().len(), if draft { 3 } else { 7 });
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn rerunning_open_reuses_existing_pr_without_mutation() {
    let h = Host::new(vec![
        resolve(),
        list(json!([{"number":42}])),
        api(snapshot()),
    ]);
    let (code, r) = h.run(&open_args());
    assert_eq!(code, 0);
    assert_eq!(r["outcome"], "existing");
    assert_eq!(h.calls().len(), 3);
    let mut wrong = resolve();
    wrong["stdout"]=json!(json!({"data":{"repository":{"nameWithOwner":"example/host","ref":{"target":{"oid":OTHER}}}}}).to_string());
    let h = Host::new(vec![wrong]);
    assert_eq!(h.run(&open_args()).0, 4);
    assert_eq!(h.calls().len(), 1);

    let mut invalid = resolve();
    let mut reply: Value = serde_json::from_str(invalid["stdout"].as_str().unwrap()).unwrap();
    reply["data"]["repository"]["ref"]["target"]["oid"] = json!("A".repeat(40));
    invalid["stdout"] = json!(reply.to_string());
    let h = Host::new(vec![invalid]);
    let (code, result) = h.run(&open_args());
    assert_eq!((code, result["outcome"].as_str()), (2, Some("unknown")));
    assert_eq!(result["error"], "invalid remote branch SHA");
    assert_eq!(h.calls().len(), 1);
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn ambiguous_creation_failures_and_changed_readback_keep_identity() {
    let h = Host::new(vec![
        resolve(),
        list(json!([])),
        json!({"prefix":["pr","create"],"stderr":"connection reset after POST","exit":1}),
    ]);
    let (code, r) = h.run(&open_args());
    assert_eq!(code, 2);
    assert_eq!(r["outcome"], "unknown");
    assert_eq!(r["expected_head"], HEAD);
    assert_eq!(h.calls().len(), 3);
    let mut s = snapshot();
    s["data"]["repository"]["pullRequest"]["headRefName"] = json!("wrong");
    let h = Host::new(vec![resolve(), list(json!([{"number":42}])), api(s)]);
    assert_eq!(h.run(&open_args()).0, 2);
    let h = Host::new(vec![resolve(), list(json!([{"number":42},{"number":43}]))]);
    assert_eq!(h.run(&open_args()).0, 2);
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn invalid_or_ambiguous_existing_candidates_stop_before_creation() {
    for (items, error) in [
        (
            json!([{"number":42},{"number":42}]),
            "ambiguous existing PRs; no creation attempted",
        ),
        (json!([{"number":0}]), "invalid existing PR number"),
        (
            json!([{"number":2147483648_u64}]),
            "invalid existing PR number",
        ),
        (json!([{"number":"42"}]), "invalid existing PR number"),
    ] {
        let h = Host::new(vec![resolve(), list(items)]);
        let (code, result) = h.run(&open_args());
        assert_eq!((code, result["error"].as_str()), (2, Some(error)));
        assert_eq!(h.calls().len(), 2);
        assert!(reminders(&h).is_empty());
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn create_receipt_binds_repository_and_a_decimal_graphql_number() {
    for url in [
        "https://github.com/example/fork/pull/42",
        "https://github.com/example/host/pull/0",
        "https://github.com/example/host/pull/2147483648",
        "https://github.com/example/host/pull/+42",
        "https://github.com/example/host/pull/４２",
        "https://github.com/example/host/pull/42?query",
        "https://github.com/example/host/pull/",
    ] {
        let h = Host::new(vec![
            resolve(),
            list(json!([])),
            json!({"prefix":["pr","create"],"stdout":url}),
        ]);
        let (code, result) = h.run(&open_args());
        assert_eq!(code, 2, "{url} {result}");
        assert_eq!(
            result["error"],
            "creation returned an invalid PR URL; query existing PR before retrying"
        );
        assert_eq!(h.calls().len(), 3);
        assert!(reminders(&h).is_empty());
    }
    let h = Host::new(vec![
        resolve(),
        list(json!([])),
        json!({"prefix":["pr","create"],"stdout":"\u{2003}https://github.com/example/host/pull/00042\r\n"}),
        api(snapshot()),
    ]);
    let (code, result) = h.run(&open_args());
    assert_eq!(code, 0, "{result}");
    assert_eq!(result["pr"], 42);
    assert_eq!(reminders(&h).len(), 1);
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn invalid_create_reply_follows_command_status_and_precedes_reminders() {
    let invalid = chrono_pr::verified_snapshot::decode_creation_receipt(&[255], "example/host");
    assert_eq!(invalid, Err("non-UTF-8 creation output"));
    let h = Host::new(vec![
        resolve(),
        list(json!([])),
        json!({"prefix":["pr","create"],"stdout":"https://github.com/example/host/pull/42","exit":1}),
    ]);
    let (code, result) = h.run(&open_args());
    assert_eq!(code, 2, "{result}");
    assert_eq!(
        result["error"],
        "GitHub command exited 1; see original receipt"
    );
    assert_eq!(h.calls().len(), 3);
    assert!(reminders(&h).is_empty());
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn open_readback_preserves_closed_and_rejects_missing_requested_draft() {
    let mut args = open_args();
    args.push("--draft");
    for (state, code, outcome, error) in [
        ("CLOSED", 1, "closed", None),
        (
            "OPEN",
            2,
            "unknown",
            Some("requested draft state not present; existing PR was preserved"),
        ),
        (
            "MERGED",
            2,
            "unknown",
            Some("PR merged during open; creation result is no longer open"),
        ),
    ] {
        let mut body = snapshot();
        let pr = &mut body["data"]["repository"]["pullRequest"];
        pr["state"] = json!(state);
        if state == "MERGED" {
            pr["mergeCommit"] = json!({"oid":OTHER});
        }
        let h = Host::new(vec![resolve(), list(json!([{"number":42}])), api(body)]);
        let (actual, result) = h.run(&args);
        assert_eq!(actual, code, "{result}");
        assert_eq!(result["outcome"], outcome);
        assert_eq!(result["error"].as_str(), error);
        assert_eq!(h.calls().len(), 3);
        assert!(reminders(&h).is_empty());
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn cli_rejects_the_first_bad_option_or_id_before_remote_work() {
    use std::{ffi::OsString, os::unix::ffi::OsStringExt};

    let host = Host::new(vec![]);
    let reject = |command: &str, rest: &[&str], extra: Option<OsString>, error: &str| {
        let mut args = vec![
            command.into(),
            "--host-root".into(),
            host.root.path().into(),
        ];
        args.extend(rest.iter().map(OsString::from));
        args.extend(extra);
        let output = chrono_pr::run(&args);
        assert_eq!(output.exit_code, 2, "{args:?}");
        let result: Value = serde_json::from_str(&output.stdout).unwrap();
        assert_eq!(result["error"], error, "{args:?}");
    };
    reject(
        "unknown",
        &["--bad"],
        Some(OsString::from_vec(vec![0xff])),
        "arguments must be UTF-8",
    );
    for (command, rest, error) in [
        ("unknown", &["--bad"][..], "unknown command; use --help"),
        (
            "pr-status",
            &["--repository"],
            "unknown option --repository",
        ),
        (
            "pr-status",
            &["--pr", "1", "--pr"],
            "missing value for --pr",
        ),
        (
            "pr-status",
            &["--pr", "1", "--pr", "2"],
            "invalid or repeated option --pr",
        ),
        (
            "pr-status",
            &["--pr", "0", "--head-sha", "bad"],
            "--head-sha must be 40 lowercase hex digits",
        ),
        ("pr-status", &["--head-sha", HEAD], "missing --pr"),
        (
            "pr-status",
            &["--pr", "2147483648", "--head-sha", HEAD],
            "invalid PR number",
        ),
        (
            "pr-watch",
            &["--legacy-receipt", "--protected-receipt", "--bad"],
            "select exactly one receipt mode",
        ),
        (
            "pr-watch",
            &["--protected-receipt", "--legacy-receipt"],
            "select exactly one receipt mode",
        ),
        (
            "pr-watch",
            &["--run", "0", "--until-terminal"],
            "invalid run ID",
        ),
        (
            "pr-merge-watch",
            &["--no-deadline", "--timeout-seconds", "1", "--pr", "0"],
            "choose either --no-deadline or --timeout-seconds",
        ),
        (
            "pr-merge-watch",
            &["--pr", "0", "--head-sha", "bad"],
            "invalid PR number",
        ),
        (
            "run-watch",
            &["--allow-conflict"],
            "unknown option --allow-conflict",
        ),
        (
            "run-watch",
            &["--run", "-1", "--head-sha", "bad"],
            "invalid run ID",
        ),
        (
            "pr-open",
            &["--head", "a\0b"],
            "invalid or repeated option --head",
        ),
        (
            "pr-open",
            &["--head", "--draft"],
            "invalid or repeated option --head",
        ),
        (
            "pr-open",
            &["--draft", "--draft", "--bad"],
            "duplicate --draft",
        ),
        (
            "pr-open",
            &["--resolve-head", "--head-sha", HEAD],
            "choose either --resolve-head or --head-sha",
        ),
        (
            "pr-open",
            &["--resolve-head", "--head", ".bad:bad..ref"],
            "invalid head owner",
        ),
        (
            "pr-open",
            &[
                "--resolve-head",
                "--head",
                "good:topic",
                "--title",
                "x",
                "--message-file",
                "y",
            ],
            "--message-file conflicts with --title and --body-file",
        ),
    ] {
        reject(command, rest, None, error);
    }
    for name in [
        "@",
        "-bad",
        "/x",
        "x/",
        "a//b",
        "a/.x",
        "a./b",
        "a..b",
        "a@{b",
        "x.lock",
        "x.lock/y",
        "a~b",
        "a^b",
        "owner:a:b",
        "a?",
        "a*",
        "a[",
        "a\\",
        "a\tb",
        "a\u{2003}b",
        "a\u{7f}b",
    ] {
        reject(
            "pr-open",
            &["--resolve-head", "--head", name],
            None,
            "invalid head branch",
        );
    }
    assert!(host.calls().is_empty());
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn valid_unicode_source_reaches_the_exact_remote_ref_before_listing() {
    let host = Host::new(vec![resolve(), list(json!([{"number":1},{"number":2}]))]);
    let mut args = open_args();
    args[2] = "变更/@/-x.locked";
    let (code, result) = host.run(&args);
    assert_eq!(code, 2);
    assert_eq!(
        result["error"],
        "ambiguous existing PRs; no creation attempted"
    );
    let calls = host.calls();
    assert_eq!(calls.len(), 2);
    assert!(
        calls[0]["args"]
            .as_array()
            .unwrap()
            .contains(&json!("ref=refs/heads/变更/@/-x.locked"))
    );
    assert!(
        calls[1]["args"]
            .as_array()
            .unwrap()
            .windows(2)
            .any(|w| w == [json!("--head"), json!(args[2])])
    );
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn invalid_arguments_and_config_do_no_remote_work() {
    for args in [
        vec![
            "pr-status",
            "--pr",
            "42",
            "--head-sha",
            HEAD,
            "--base",
            "bad..base",
        ],
        vec![
            "pr-watch",
            "--pr",
            "42",
            "--head-sha",
            HEAD,
            "--base",
            "bad..base",
        ],
        vec!["pr-status", "--pr", "0", "--head-sha", HEAD],
        vec!["pr-status", "--pr", "42", "--head-sha", "bad"],
        vec!["pr-status", "--pr", "42", "--head-sha", HEAD, "--unknown"],
        vec!["pr-status", "--pr", "42", "--pr", "43", "--head-sha", HEAD],
        vec!["pr-open", "--head", "--base", "--head-sha", HEAD],
        vec![
            "pr-watch",
            "--pr",
            "42",
            "--head-sha",
            HEAD,
            "--protected-receipt",
            "--subscribe",
        ],
        vec!["pr-open", "--watch-receipt", "--subscribe"],
        vec!["pr-watch", "--pr", "42", "--head-sha", HEAD, "--draft"],
    ] {
        let h = Host::new(vec![]);
        let (code, result) = h.run(&args);
        assert_eq!(code, 2, "{result}");
        assert!(
            h.calls().is_empty(),
            "arguments {args:?}, calls {:?}, result {result}",
            h.calls()
        );
    }
    for (key, value) in [
        ("repository", json!("/.github")),
        ("repository", json!("example/.")),
        ("repository", json!("example/..")),
        ("repository", json!("example/.github/extra")),
        ("required_checks", json!([])),
        ("api_timeout_seconds", json!(0)),
        ("watch_interval_seconds", json!(1)),
        ("unexpected", json!(true)),
    ] {
        let h = Host::new(vec![]);
        let mut c: Value = serde_json::from_slice(
            &fs::read(h.root.path().join(".chrono-harness/pr.json")).unwrap(),
        )
        .unwrap();
        c[key] = value;
        h.write_config(c);
        assert_eq!(h.status().0, 2, "{key}");
        assert!(h.calls().is_empty());
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn community_repository_reaches_the_configured_remote() {
    let host = Host::new(vec![api(snapshot())]);
    let mut config: Value = serde_json::from_slice(
        &fs::read(host.root.path().join(".chrono-harness/pr.json")).unwrap(),
    )
    .unwrap();
    config["repository"] = json!("example/.github");
    host.write_config(config);
    host.status();
    let calls = host.calls();
    assert_eq!(calls.len(), 1);
    let args = calls[0]["args"].as_array().unwrap();
    assert!(args.contains(&json!("name=.github")), "{args:?}");
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn timeout_and_output_limits_preserve_the_original_local_receipt() {
    for initial_timeout in [false, true] {
        let mut request = api(pending());
        if initial_timeout {
            request["sleep_ms"] = json!(1800);
        }
        let host = Host::new(vec![request]);
        let mut config: Value = serde_json::from_slice(
            &fs::read(host.root.path().join(".chrono-harness/pr.json")).unwrap(),
        )
        .unwrap();
        config["watch_timeout_seconds"] = json!(1);
        host.write_config(config);
        let (code, r) =
            host.run_with_input(&["pr-watch", "--pr", "42", "--head-sha", HEAD], b"{", true);
        assert_eq!(code, 2, "{r}");
        assert_eq!(r["outcome"], "unknown");
        assert_eq!(r["receipts"].as_array().unwrap().len(), 1, "{r}");
        let first = &r["receipts"][0];
        if initial_query_requires_unknown(initial_timeout, first["failure"] == "process timed out")
        {
            assert_eq!(r["observed_head"], Value::Null, "{r}");
            assert_eq!(first["failure"], "process timed out");
            assert!(r.get("watch_deadline_reached").is_none());
        } else {
            assert_eq!(r["observed_head"], HEAD);
            assert_eq!(first["exit_code"], 0);
            assert_eq!(r["error"], "watch deadline reached");
            assert_eq!(r["watch_deadline_reached"], true);
        }
    }
    let h = Host::new(vec![
        json!({"prefix":["api","graphql"],"stdout":"x".repeat(100000)}),
    ]);
    let mut c: Value =
        serde_json::from_slice(&fs::read(h.root.path().join(".chrono-harness/pr.json")).unwrap())
            .unwrap();
    c["output_limit_bytes"] = json!(4096);
    h.write_config(c);
    assert_eq!(h.status().0, 2);
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn merged_state_requires_and_retains_the_actual_merge_identity() {
    let mut merged = snapshot();
    merged["data"]["repository"]["pullRequest"]["state"] = json!("MERGED");
    merged["data"]["repository"]["pullRequest"]["mergeCommit"] = json!({"oid":OTHER});
    let h = Host::new(vec![api(merged.clone())]);
    let (code, result) = h.status();
    assert_eq!(code, 0, "{result}");
    assert_eq!(result["pr_state"], "MERGED");
    assert_eq!(result["merge_commit"], OTHER);
    for value in [Value::Null, json!({"oid":"invalid"})] {
        merged["data"]["repository"]["pullRequest"]["mergeCommit"] = value;
        assert_eq!(Host::new(vec![api(merged.clone())]).status().0, 2);
    }
}

#[cfg(not(verus_keep_ghost))]
fn reminders(h: &Host) -> Vec<Value> {
    let output = Command::new(env!("CARGO_BIN_EXE_chrono-pr"))
        .arg("pr-reminders")
        .arg("--host-root")
        .arg(h.root.path())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    serde_json::from_slice::<Value>(&output.stdout).unwrap()["pull_requests"]
        .as_array()
        .unwrap()
        .clone()
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn inline_reminders_only_show_three_other_local_prs_without_extra_calls() {
    let protection = || branch_protection(&["chrono / collection"]);
    let merged = json!({"number":42,"state":"closed","merged":true,
        "base":{"repo":{"full_name":"example/host"},"ref":"dev"},
        "head":{"sha":HEAD},"merge_commit_sha":OTHER});
    let h = Host::new(vec![
        resolve(),
        list(json!([])),
        json!({"prefix":["pr","create"],"stdout":"https://github.com/example/host/pull/42\n"}),
        api(snapshot()),
        api(snapshot()),
        protection(),
        api(snapshot()),
        protection(),
        json!({"prefix":["api","repos/example/host/pulls/42"],"stdout":merged.to_string()}),
        api(snapshot()),
    ]);
    let db = rusqlite::Connection::open(h.root.path().join(".chrono-harness/pr-reminders.sqlite3"))
        .unwrap();
    db.execute_batch(
        "PRAGMA auto_vacuum=FULL;
         CREATE TABLE reminder(repository TEXT NOT NULL, number INTEGER NOT NULL, head TEXT NOT NULL,
          expires INTEGER NOT NULL, PRIMARY KEY(repository,number)) WITHOUT ROWID;
         INSERT INTO reminder VALUES ('example/other',1,'other',unixepoch()+600),
            ('example/host',2,'expired',unixepoch()), ('example/host',41,'prior',unixepoch()+600);
         WITH RECURSIVE ids(n) AS (VALUES(43) UNION ALL SELECT n+1 FROM ids WHERE n<10042)
         INSERT INTO reminder SELECT 'example/host', n, hex(zeroblob(20)), unixepoch()+600 FROM ids;",
    ).unwrap();
    let run = |args: &[&str], hint: &[u8]| {
        let output = Command::new(env!("CARGO_BIN_EXE_chrono-pr"))
            .args(args)
            .arg("--host-root")
            .arg(h.root.path())
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        assert_eq!(output.stderr, hint);
        if args.contains(&"--protected-receipt") {
            assert_eq!(
                output.stdout,
                format!("PR_WATCH_RESULT pr=42 outcome=green head_sha={HEAD}\n").as_bytes()
            );
        } else {
            let result: Value = serde_json::from_slice(&output.stdout).unwrap();
            assert_eq!(result["pr"], 42);
            assert_eq!(result["command_exit_code"], 0);
            assert!(result.get("reminder_error").is_none());
        }
    };
    run(&open_args(), b"Local PR reminders: #41 #43 #44 ...\n");
    db.execute("DELETE FROM reminder WHERE number>44", [])
        .unwrap();
    run(
        &["pr-status", "--pr", "42", "--head-sha", HEAD],
        b"Local PR reminders: #41 #43 #44\n",
    );
    db.execute("DELETE FROM reminder WHERE number>42", [])
        .unwrap();
    run(
        &[
            "pr-watch",
            "--pr",
            "42",
            "--head-sha",
            HEAD,
            "--protected-receipt",
        ],
        b"Local PR reminders: #41\n",
    );
    run(
        &["pr-merge-watch", "--pr", "42"],
        b"Local PR reminders: #41\n",
    );
    assert_eq!(h.calls().len(), 9);
    let remaining = reminders(&h);
    assert_eq!(remaining.len(), 2);
    assert_eq!(remaining[0]["pr"], 41);
    assert_eq!(remaining[1]["repository"], "example/other");
    let output = Command::new(env!("CARGO_BIN_EXE_chrono-pr"))
        .args(["pr-status", "--pr", "42", "--head-sha", HEAD, "--host-root"])
        .arg(h.root.path())
        .stderr(fs::File::open(h.root.path().join("body.md")).unwrap())
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(
        serde_json::from_slice::<Value>(&output.stdout).unwrap()["command_exit_code"],
        0
    );
    assert_eq!(h.calls().len(), 10);
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn inline_reminders_isolate_broken_storage_and_leave_run_watch_alone() {
    let mut run = push_run();
    run["status"] = json!("completed");
    run["conclusion"] = json!("success");
    let h = Host::new(vec![api(snapshot()), run_view(&run)]);
    fs::write(
        h.root.path().join(".chrono-harness/pr-reminders.sqlite3"),
        b"broken",
    )
    .unwrap();
    let (code, result) = h.status();
    assert_eq!(code, 0);
    assert!(result["reminder_error"].is_string());
    let (code, result) = h.run(&["run-watch", "--run", "857"]);
    assert_eq!(code, 0);
    assert!(result.get("reminder_error").is_none(), "{result}");
    assert_eq!(h.calls().len(), 2);
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn tracks_its_created_pr_through_a_failed_readback_until_verified_terminal() {
    let mut closed = snapshot();
    closed["data"]["repository"]["pullRequest"]["state"] = json!("CLOSED");
    let h = Host::new(vec![
        resolve(),
        list(json!([])),
        json!({"prefix":["pr","create"],"stdout":"https://github.com/example/host/pull/42\n"}),
        json!({"prefix":["api","graphql"],"exit":1}),
        api(snapshot()),
        api(closed),
    ]);
    assert!(reminders(&h).is_empty());
    let (code, result) = h.run(&open_args());
    assert_eq!(code, 2, "{result}");
    assert!(result.get("reminder_error").is_none(), "{result}");
    let pending = reminders(&h);
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0]["pr"], 42);
    assert_eq!(pending[0]["head_at_creation"], HEAD);
    assert_eq!(h.status().0, 0);
    assert_eq!(reminders(&h), pending);
    assert_eq!(h.status().0, 1);
    assert!(reminders(&h).is_empty());
    assert_eq!(h.calls().len(), 6);
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn ordinary_queries_make_no_state_and_duplicate_remote_json_never_passes() {
    let good = api(snapshot());
    let raw = good["stdout"].as_str().unwrap();
    let cases = [
        (r#""number":42"#, r#""number":1,"number":42"#, "number"),
        (r#""number":42"#, r#""nu\u006dber":1,"number":42"#, "number"),
        (r#""data":"#, r#""data":null,"data":"#, "data"),
        (
            r#""conclusion":"SUCCESS""#,
            r#""conclusion":"FAILURE","concl\u0075sion":"SUCCESS""#,
            "conclusion",
        ),
    ];
    let mut replies = vec![good.clone()];
    for (key, repeated, _) in cases {
        assert!(raw.contains(key));
        let mut reply = good.clone();
        reply["stdout"] = json!(raw.replacen(key, repeated, 1));
        replies.push(reply);
    }
    let h = Host::new(replies);
    assert_eq!(h.status().0, 0);
    for (_, _, key) in cases {
        let (code, report) = h.status();
        assert_eq!(code, 2);
        assert_eq!(report["outcome"], "unknown");
        assert!(
            report
                .to_string()
                .contains(&format!("duplicate JSON member {key}")),
            "{report}"
        );
    }
    assert!(reminders(&h).is_empty());
    assert!(
        !h.root
            .path()
            .join(".chrono-harness/pr-reminders.sqlite3")
            .exists()
    );
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn reminder_conflicts_keep_the_first_row_and_close_only_the_observed_repository() {
    let mut closed = snapshot();
    closed["data"]["repository"]["pullRequest"]["state"] = json!("CLOSED");
    let host = Host::new(vec![
        resolve(),
        list(json!([])),
        json!({"prefix":["pr","create"],"stdout":"https://github.com/example/host/pull/42"}),
        api(snapshot()),
        api(closed),
    ]);
    let isolated = Host::new(vec![]);
    let path = host
        .root
        .path()
        .join(".chrono-harness/pr-reminders.sqlite3");
    assert!(reminders(&host).is_empty());
    assert!(!path.exists());

    // Simulate the original registration being retried for the same GitHub number.
    let db = rusqlite::Connection::open(&path).unwrap();
    db.execute_batch(
        "CREATE TABLE reminder(repository TEXT NOT NULL, number INTEGER NOT NULL, head TEXT NOT NULL,
         expires INTEGER NOT NULL, PRIMARY KEY(repository,number)) WITHOUT ROWID;",
    ).unwrap();
    let deadline: i64 = db
        .query_row("SELECT unixepoch()+600", [], |row| row.get(0))
        .unwrap();
    for repo in ["example/host", "example/other"] {
        db.execute(
            "INSERT INTO reminder VALUES (?1,42,?2,?3)",
            rusqlite::params![repo, OTHER, deadline],
        )
        .unwrap();
    }
    assert_eq!(host.run(&open_args()).0, 0);
    let rows = reminders(&host);
    assert_eq!(rows.len(), 2);
    for (row, repo) in rows.iter().zip(["example/host", "example/other"]) {
        assert_eq!(row["repository"], repo);
        assert_eq!(row["head_at_creation"], OTHER);
        assert_eq!(row["expires_at_unix"], deadline);
    }
    assert!(reminders(&isolated).is_empty());
    assert_eq!(host.status().0, 1);
    assert_eq!(reminders(&host), vec![rows[1].clone()]);
    assert!(reminders(&isolated).is_empty());
    assert!(
        !isolated
            .root
            .path()
            .join(".chrono-harness/pr-reminders.sqlite3")
            .exists()
    );
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn expired_reminders_are_removed_from_local_storage_without_a_remote_query() {
    let h = Host::new(vec![
        resolve(),
        list(json!([])),
        json!({"prefix":["pr","create"],"stdout":"https://github.com/example/host/pull/42\n"}),
        api(snapshot()),
    ]);
    let clock = rusqlite::Connection::open_in_memory().unwrap();
    let now = || {
        clock
            .query_row("SELECT unixepoch()", [], |r| r.get::<_, i64>(0))
            .unwrap()
    };
    let earliest = now();
    assert_eq!(h.run(&open_args()).0, 0);
    let latest = now();
    let db = rusqlite::Connection::open(h.root.path().join(".chrono-harness/pr-reminders.sqlite3"))
        .unwrap();
    let deadline: i64 = db
        .query_row("SELECT expires FROM reminder", [], |r| r.get(0))
        .unwrap();
    assert!((earliest..=latest).contains(&(deadline - 2_592_000)));
    db.execute("UPDATE reminder SET expires=unixepoch()", [])
        .unwrap();
    assert!(reminders(&h).is_empty());
    assert_eq!(
        db.query_row("SELECT COUNT(*) FROM reminder", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        0
    );
    assert_eq!(h.calls().len(), 4);
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn expired_reminders_release_pages_in_existing_database_and_keep_live_rows() {
    let h = Host::new(vec![]);
    let path = h.root.path().join(".chrono-harness/pr-reminders.sqlite3");
    let db = rusqlite::Connection::open(&path).unwrap();
    db.execute_batch(
        "PRAGMA auto_vacuum=NONE;
         CREATE TABLE reminder(
           repository TEXT NOT NULL, number INTEGER NOT NULL, head TEXT NOT NULL,
           expires INTEGER NOT NULL, PRIMARY KEY(repository,number)
         ) WITHOUT ROWID;
         WITH RECURSIVE ids(n) AS (VALUES(1) UNION ALL SELECT n+1 FROM ids WHERE n<3000)
         INSERT INTO reminder SELECT 'example/host', n, hex(zeroblob(20)), unixepoch()-1 FROM ids;
         INSERT INTO reminder VALUES ('example/host',4000,hex(zeroblob(20)),unixepoch()+3600);",
    )
    .unwrap();
    drop(db);
    let before = path.metadata().unwrap().len();
    let live = reminders(&h);
    assert_eq!(live.len(), 1);
    assert_eq!(live[0]["pr"], 4000);
    assert!(path.metadata().unwrap().len() < before / 2);
    let db = rusqlite::Connection::open(path).unwrap();
    let free: i64 = db
        .pragma_query_value(None, "freelist_count", |row| row.get(0))
        .unwrap();
    assert_eq!(free, 0);
}

#[cfg(not(verus_keep_ghost))]
fn push_run() -> Value {
    serde_json::from_str(include_str!("fixtures/push_run.json")).unwrap()
}

#[cfg(not(verus_keep_ghost))]
fn run_view(value: &Value) -> Value {
    json!({"prefix":["run","view"],"stdout":value.to_string()})
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn pending_readbacks_share_one_deadline_and_do_not_drop_the_last_check() {
    for terminal in [false, true] {
        let mut args = WATCH.to_vec();
        if terminal {
            args.push("--until-terminal");
        }
        let host = Host::for_wait(vec![api(pending()); 3]);
        let (exit, result) = host.watch(&args, b"{\"action\":");
        assert_eq!(exit, 2, "{result}");
        assert_eq!(result["outcome"], "unknown");
        assert_eq!(result["watch_deadline_reached"], true);
        assert_eq!(result["watch_readbacks"], 2);
        assert_eq!(result["observed_head"], HEAD);
        assert_eq!(result["checks"][0]["state"], "IN_PROGRESS");
        assert_eq!(result["receipts"].as_array().unwrap().len(), 2);
        assert_eq!(host.calls().len(), 3);
        assert_deadline(&host, &[1, 2], 3);
    }
}

#[cfg(not(verus_keep_ghost))]
fn unlisted_workflow_readback(pr: bool) {
    let mut first = push_run();
    first["headSha"] = json!(HEAD);
    first["workflowDatabaseId"] = json!(89);
    if pr {
        first["event"] = json!("pull_request");
        first["headBranch"] = json!("integration/change");
    }
    let watch = ["pr-watch", "--pr", "42", "--head-sha", HEAD, "--run", "857"];
    let standalone = ["run-watch", "--run", "857"];
    for (workflow, event) in [
        (89, None),
        (90, None),
        (90, Some(if pr { "push" } else { "workflow_run" })),
    ] {
        let mut last = first.clone();
        last["url"] = json!("https://github.com/example/host/actions/runs/857/attempts/1");
        last["workflowDatabaseId"] = json!(workflow);
        last["status"] = json!("completed");
        last["conclusion"] = json!("success");
        last["jobs"][0]["status"] = json!("completed");
        last["jobs"][0]["conclusion"] = json!("success");
        if let Some(event) = event {
            last["event"] = json!(event);
        }
        let mut steps = Vec::new();
        if pr {
            steps.push(api(pending()));
        }
        steps.extend([
            run_view(&first),
            json!({"prefix":["run","watch"]}),
            run_view(&last),
        ]);
        if pr {
            steps.push(api(snapshot()));
        }
        let host = Host::new(steps);
        let (exit, result) = if pr {
            host.watch(&watch, b"")
        } else {
            host.run(&standalone)
        };
        let calls = host.calls();
        let expected = if pr { 4 } else { 3 };
        assert_eq!(result["run_id"], 857);
        assert_eq!(result["expected_head"], HEAD);
        assert_eq!(result["observed_head"], HEAD);
        assert!(
            calls[expected - 1]["args"]
                .as_array()
                .unwrap()
                .ends_with(&[json!("--attempt"), json!("1")])
        );
        if workflow == 89 {
            assert_eq!(exit, 0, "{result}");
            assert_eq!(result["run"], last);
            assert_eq!(result["outcome"], "passed");
            assert_eq!(calls.len(), if pr { 5 } else { 3 });
        } else {
            assert_eq!((exit, calls.len()), (2, expected), "{result}");
            assert_eq!(
                result["error"],
                "selected Actions workflow or attempt changed"
            );
            assert_eq!(result["run"], first);
            assert_eq!(result["outcome"], "unknown");
        }
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn standalone_readback_cannot_switch_workflows_on_the_same_attempt() {
    unlisted_workflow_readback(false);
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn pr_readback_without_a_listed_pin_cannot_switch_workflows() {
    unlisted_workflow_readback(true);
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn pr_wait_uses_one_run_then_rechecks_the_original_pr() {
    let args = ["pr-watch", "--pr", "42", "--head-sha", HEAD, "--run", "857"];
    let mut run = push_run();
    run["headSha"] = json!(HEAD);
    run["headBranch"] = json!("integration/change");
    run["event"] = json!("pull_request");
    let mut done = run.clone();
    done["status"] = json!("completed");
    done["conclusion"] = json!("success");
    done["url"] = json!("https://github.com/example/host/actions/runs/857/attempts/1");
    let mut failed = snapshot();
    failed.pointer_mut(CONTEXT_NODES).unwrap()[0]["conclusion"] = json!("FAILURE");
    let mut moved = snapshot();
    moved["data"]["repository"]["pullRequest"]["headRefOid"] = json!(OTHER);
    moved["data"]["repository"]["pullRequest"]["headRef"]["target"]["oid"] = json!(OTHER);
    for (last, exit, outcome) in [
        (snapshot(), 0, "passed"),
        (pending(), 3, "pending"),
        (failed, 1, "failed"),
        (moved, 4, "stale"),
    ] {
        let host = Host::new(vec![
            api(pending()),
            run_view(&run),
            json!({"prefix":["run","watch"]}),
            run_view(&done),
            api(last),
        ]);
        let (code, result) = host.watch(&args, format!("{}\n", completed_event()).as_bytes());
        assert!(host.waits().is_empty());
        assert_eq!(code, exit, "{result}");
        assert_eq!(result["outcome"], outcome);
        assert_eq!(result["run"], done);
        assert_eq!(result["pr"], 42);
        assert_eq!(host.calls().len(), 5);
    }
    for (key, value) in [
        ("headSha", OTHER),
        ("event", "push"),
        ("headBranch", "other"),
    ] {
        let mut wrong = run.clone();
        wrong[key] = json!(value);
        let host = Host::new(vec![api(pending()), run_view(&wrong)]);
        let (code, result) = host.run(&args);
        assert_eq!(code, 2);
        assert_eq!(result["observed_head"], HEAD);
        assert_eq!(result["run"], wrong);
        assert_eq!(host.calls().len(), 2);

        let mut drift = done.clone();
        drift[key] = json!(value);
        let host = Host::new(vec![
            api(pending()),
            run_view(&run),
            json!({"prefix":["run","watch"]}),
            run_view(&drift),
        ]);
        let (code, result) = host.run(&args);
        assert_eq!(code, 2);
        assert_eq!(result["outcome"], "unknown");
        assert_eq!(result["observed_head"], HEAD);
        assert_eq!(result["run"], drift);
        assert_eq!(host.calls().len(), 4);
    }
    let host = Host::new(vec![
        api(pending()),
        run_view(&run),
        json!({"prefix":["run","watch"],"exit":1,"stderr":"disconnected"}),
    ]);
    let (code, lost) = host.run(&args);
    assert_eq!(code, 2);
    assert_eq!(lost["outcome"], "unknown");
    assert_eq!(lost["run"], run);
    assert_eq!(host.calls().len(), 3);

    let host = Host::for_wait(vec![
        api(pending()),
        run_view(&run),
        json!({"prefix":["run","watch"]}),
        run_view(&done),
        json!({"prefix":["api","graphql"],"exit":1,"stderr":"readback unavailable"}),
    ]);
    let (code, result) = host.watch(&args, b"");
    assert_eq!(code, 2);
    assert_eq!(result["run"], done);
    assert_eq!(result["outcome"], "unknown");
    assert_eq!(
        result["receipts"][4]["stderr_bytes"],
        json!(b"readback unavailable")
    );
    let calls = host.calls();
    assert_eq!(calls.len(), 5);
    assert_eq!(calls[4], calls[0]);
    assert!(host.waits().is_empty());

    done["url"] = run["url"].clone();
    done["conclusion"] = json!("failure");
    let host = Host::new(vec![api(pending()), run_view(&done), api(pending())]);
    let (code, checked) = host.run(&args);
    assert_eq!(code, 3);
    assert_eq!(checked["outcome"], "pending");
    assert_eq!(checked["run"], done);
    assert_eq!(host.calls().len(), 3);

    for flag in [
        "--until-terminal",
        "--protected-receipt",
        "--legacy-receipt",
    ] {
        let host = Host::new(vec![]);
        let mut invalid = args.to_vec();
        invalid.push(flag);
        assert_eq!(host.run(&invalid).0, 2);
        assert!(host.calls().is_empty());
    }
    let host = Host::new(vec![api(snapshot())]);
    assert_eq!(host.run(&args).0, 0);
    assert_eq!(host.calls().len(), 1);
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn run_arguments_reject_signs_zero_overflow_and_non_ascii_before_gh() {
    let host = Host::new(vec![]);
    for id in ["+857", "0", "18446744073709551616", "８５７"] {
        for args in [
            &["run-watch", "--run", id][..],
            &["pr-watch", "--pr", "42", "--head-sha", HEAD, "--run", id][..],
        ] {
            let (exit, result) = host.run(args);
            assert_eq!(exit, 2, "{result}");
            assert_eq!(result["error"], "invalid run ID");
        }
    }
    assert!(host.calls().is_empty());
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn readback_pins_the_observed_attempt_and_head_and_keeps_the_first_error() {
    let mut first = push_run();
    first["attempt"] = json!(7);
    let mut last = first.clone();
    last["url"] = json!("https://github.com/example/host/actions/runs/857/attempts/7");
    last["status"] = json!("completed");
    last["conclusion"] = json!("success");
    last["headSha"] = json!(OTHER);
    for changed_attempt in [false, true] {
        if changed_attempt {
            last["attempt"] = json!(8);
            last["jobs"][0]["databaseId"] = json!(0);
        }
        let host = Host::new(vec![
            run_view(&first),
            json!({"prefix":["run","watch"]}),
            run_view(&last),
        ]);
        let (exit, result) = host.run(&["run-watch", "--run", "0857"]);
        let calls = host.calls();
        assert_eq!(calls.len(), 3);
        let args = calls[2]["args"].as_array().unwrap();
        assert_eq!(args[2], "857");
        assert_eq!(&args[args.len() - 2..], &[json!("--attempt"), json!("7")]);
        assert_eq!(result["expected_head"], first["headSha"]);
        if changed_attempt {
            assert_eq!(exit, 2, "{result}");
            assert_eq!(
                result["error"],
                "GitHub returned a different or invalid workflow run"
            );
            assert_eq!(result["run"], first);
        } else {
            assert_eq!(exit, 4, "{result}");
            assert_eq!(result["outcome"], "stale");
            assert_eq!(result["observed_head"], OTHER);
            assert_eq!(result["run"], last);
        }
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn pending_run_waits_in_gh_and_reads_the_finished_attempt() {
    let run = push_run();
    for (conclusion, outcome, exit) in [("success", "passed", 0), ("failure", "failed", 1)] {
        let mut finished = run.clone();
        finished["url"] = json!("https://github.com/example/host/actions/runs/857/attempts/1");
        finished["status"] = json!("completed");
        finished["conclusion"] = json!(conclusion);
        finished["jobs"][0]["conclusion"] = json!(conclusion);
        finished["jobs"][0]["status"] = json!("completed");
        let host = Host::new(vec![
            run_view(&run),
            json!({"prefix":["run","watch"],"sleep_ms":1200,
                   "stdout":"progress".repeat(1000)}),
            run_view(&finished),
        ]);
        let mut config: Value = serde_json::from_slice(
            &fs::read(host.root.path().join(".chrono-harness/pr.json")).unwrap(),
        )
        .unwrap();
        config["output_limit_bytes"] = json!(4096);
        config["api_timeout_seconds"] = json!(1);
        host.write_config(config);
        let (actual, result) = host.run_with_input(&["run-watch", "--run", "857"], &[], true);
        assert_eq!(actual, exit, "{result}");
        assert_eq!(result["outcome"], outcome);
        assert_eq!(result["run"], finished);
        let calls = host.calls();
        assert_eq!(calls.len(), 3);
        assert_eq!(
            calls[1]["args"],
            json!([
                "run",
                "watch",
                "857",
                "--repo",
                "example/host",
                "--interval",
                "60",
                "--compact"
            ])
        );
        assert_eq!(result["receipts"][1]["stdout_discarded"], true);
        assert!(
            result["receipts"][2]["argv"]
                .as_array()
                .unwrap()
                .windows(2)
                .any(|pair| pair == [json!("--attempt"), json!("1")])
        );
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn run_watch_failure_preserves_the_run_and_diagnostic() {
    let run = push_run();
    let host = Host::new(vec![
        run_view(&run),
        json!({"prefix":["run","watch"],"stderr":"watch failed","exit":1}),
    ]);
    let (exit, result) = host.run(&["run-watch", "--run", "857"]);
    assert_eq!(exit, 2);
    assert_eq!(result["outcome"], "unknown");
    assert_eq!(result["run"], run);
    assert_eq!(
        result["receipts"][1]["stderr_bytes"],
        json!(b"watch failed")
    );
    assert_eq!(host.calls().len(), 2);

    let host = Host::new(vec![
        run_view(&run),
        json!({"prefix":["run","watch"]}),
        json!({"prefix":["run","view"],"stderr":"read failed","exit":1}),
    ]);
    let (exit, result) = host.run(&["run-watch", "--run", "857"]);
    assert_eq!(exit, 2);
    assert_eq!(result["outcome"], "unknown");
    assert_eq!(result["run"], run);
    assert_eq!(result["receipts"][2]["stderr_bytes"], json!(b"read failed"));
    assert_eq!(host.calls().len(), 3);
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn run_watch_requires_terminal_evidence_for_the_original_attempt() {
    let run = push_run();
    let mut pending = run.clone();
    pending["url"] = json!("https://github.com/example/host/actions/runs/857/attempts/1");
    let mut rerun = pending.clone();
    rerun["attempt"] = json!(2);
    rerun["status"] = json!("completed");
    rerun["conclusion"] = json!("success");
    let mut wrong_url = rerun.clone();
    wrong_url["attempt"] = json!(1);
    wrong_url["url"] = json!("https://github.com/example/host/actions/runs/857/attempts/2");
    for final_read in [&pending, &rerun, &wrong_url] {
        let host = Host::new(vec![
            run_view(&run),
            json!({"prefix":["run","watch"]}),
            run_view(final_read),
        ]);
        let (exit, result) = host.run(&["run-watch", "--run", "857"]);
        assert_eq!(exit, 2);
        assert_eq!(result["outcome"], "unknown");
        assert_eq!(result["run"]["attempt"], 1);
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn run_checks_terminal_outcomes_and_commit() {
    let initial = push_run();
    for (conclusion, exit) in [
        ("success", 0),
        ("failure", 1),
        ("cancelled", 1),
        ("timed_out", 1),
        ("unexpected", 2),
    ] {
        let mut ended = initial.clone();
        ended["status"] = json!("completed");
        ended["conclusion"] = json!(conclusion);
        let host = Host::new(vec![run_view(&ended)]);
        let (actual, result) = host.run(&["run-watch", "--run", "857"]);
        assert_eq!(actual, exit, "{result}");
        assert_eq!(result["receipts"].as_array().unwrap().len(), 1);
    }
    let stale = Host::new(vec![run_view(&initial)]).run(&[
        "run-watch",
        "--run",
        "857",
        "--head-sha",
        "2222222222222222222222222222222222222222",
    ]);
    assert_eq!(stale.0, 4);
    let mut inconsistent = initial.clone();
    inconsistent["conclusion"] = json!("success");
    let host = Host::new(vec![run_view(&inconsistent)]);
    let (exit, result) = host.run(&[
        "run-watch",
        "--run",
        "857",
        "--head-sha",
        "2222222222222222222222222222222222222222",
    ]);
    assert_eq!(exit, 2, "{result}");
    assert_eq!(result["outcome"], "unknown");
    for (key, wrong) in [
        ("event", json!("")),
        ("databaseId", json!(3)),
        (
            "url",
            json!("https://github.com/example/other/actions/runs/857"),
        ),
    ] {
        let mut invalid = initial.clone();
        invalid[key] = wrong;
        let host = Host::new(vec![run_view(&invalid)]);
        assert_eq!(host.run(&["run-watch", "--run", "857"]).0, 2);
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn run_receipt_keeps_each_job_and_its_steps_on_both_reads() {
    let mut first = push_run();
    first["attempt"] = json!(7);
    let mut last = first.clone();
    last["url"] = json!("https://github.com/example/host/actions/runs/857/attempts/7");
    last["status"] = json!("completed");
    last["conclusion"] = json!("failure");
    let build = json!({"databaseId":912,"name":"build","status":"completed","conclusion":"success",
        "steps":[{"number":1,"name":"compile","status":"completed","conclusion":"success"}]});
    let test = json!({"databaseId":41,"name":"test","status":"completed","conclusion":"failure",
        "steps":[{"number":2,"name":"assert","status":"completed","conclusion":"failure"}]});
    let mut pending_job = test.clone();
    pending_job["status"] = json!("queued");
    pending_job["conclusion"] = json!("");
    pending_job["steps"] = json!([]);
    first["jobs"] = json!([build, pending_job]);
    last["jobs"] = json!([build, test]);
    for interrupted in [false, true] {
        let mut steps = vec![
            run_view(&first),
            json!({"prefix":["run","watch"],"exit":if interrupted {1} else {0}}),
        ];
        if !interrupted {
            steps.push(run_view(&last));
        }
        let host = Host::new(steps);
        let (exit, report) = host.run(&["run-watch", "--run", "857"]);
        let mut expected = if interrupted {
            first.clone()
        } else {
            last.clone()
        };
        expected["jobs"] = if interrupted {
            json!([pending_job, build])
        } else {
            json!([test, build])
        };
        assert_eq!(report["run"], expected);
        assert_eq!(report["observed_head"], first["headSha"]);
        assert_eq!(report["expected_head"], first["headSha"]);
        let calls = host.calls();
        if interrupted {
            assert_eq!((exit, calls.len()), (2, 2));
            assert_eq!(report["outcome"], "unknown");
        } else {
            assert_eq!((exit, calls.len()), (1, 3));
            assert_eq!(report["outcome"], "failed");
            assert!(
                calls[2]["args"]
                    .as_array()
                    .unwrap()
                    .ends_with(&[json!("--attempt"), json!("7")])
            );
        }
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn push_run_readback_rejects_invalid_headers_before_jobs_and_orders_valid_jobs() {
    let args = ["run-watch", "--run", "857"];
    let mut run = push_run();
    run["status"] = json!("completed");
    run["conclusion"] = json!("success");
    let mut second = run["jobs"][0].clone();
    second["databaseId"] = json!(41);
    run["jobs"].as_array_mut().unwrap().push(second);
    for bad in [0, 912] {
        let mut wrong = run.clone();
        wrong["jobs"][1]["databaseId"] = json!(bad);
        let host = Host::new(vec![run_view(&wrong)]);
        let (exit, result) = host.run(&args);
        assert_eq!(exit, 2);
        assert_eq!(result["error"], "invalid workflow job identity");
        assert_eq!(host.calls().len(), 1);
        for (key, value) in [
            ("databaseId", json!(1)),
            ("workflowDatabaseId", json!(0)),
            ("attempt", json!(0)),
            ("url", json!("other")),
            ("event", json!("")),
            ("headBranch", json!("invalid..ref")),
            ("headSha", json!("invalid")),
        ] {
            let mut invalid = wrong.clone();
            invalid[key] = value;
            let host = Host::new(vec![run_view(&invalid)]);
            let (exit, result) = host.run(&args);
            assert_eq!(exit, 2);
            assert_eq!(
                result["error"],
                "GitHub returned a different or invalid workflow run"
            );
            assert_eq!(host.calls().len(), 1);
        }
    }
    let host = Host::new(vec![run_view(&run)]);
    let (exit, result) = host.run(&args);
    assert_eq!(exit, 0);
    assert_eq!(result["run"]["jobs"][0]["databaseId"], 41);
    assert_eq!(result["run"]["jobs"][1]["databaseId"], 912);
}

#[cfg(not(verus_keep_ghost))]
fn mock_get(url: &str) -> [&str; 12] {
    [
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
        url,
    ]
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn mock_gh_preserves_tape_order_streams_and_delivery_receipts() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    fs::write(cwd.join("tape.json"),
        r#"[{"path":"/r","params":{},"body":{"z":"树","a":2}},{"path":"/r","params":{},"fault":true},{"path":"/r","params":{},"invalid_json":true}]"#).unwrap();
    let args = mock_get("/r?_cq_observation=00000000000000000000000000000000");
    let private = "private diagnostics and response body\n";
    let expected_call = format!(
        "{{\"args\": [{}], \"stdin\": \"\"}}\n",
        args.iter()
            .map(|s| format!("\"{s}\""))
            .collect::<Vec<_>>()
            .join(", ")
    );
    for (i, (code, stdout, stderr)) in [
        (0, "{\"z\": \"\\u6811\", \"a\": 2}\n", ""),
        (1, private, private),
        (0, private, ""),
        (1, "", ""),
    ]
    .into_iter()
    .enumerate()
    {
        let output = Command::new(env!("CARGO_BIN_EXE_chrono-pr"))
            .current_dir(cwd)
            .args(["verify-contribution-queue", "--mock-gh", "exception.json"])
            .args(args)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(code));
        assert_eq!(output.stdout, stdout.as_bytes());
        assert_eq!(output.stderr, stderr.as_bytes());
        assert_eq!(
            fs::read_to_string(cwd.join("calls.jsonl")).unwrap(),
            expected_call.repeat(i + 1)
        );
        assert_eq!(cwd.join("exception.json").exists(), i == 3);
    }
    let error: Value =
        serde_json::from_slice(&fs::read(cwd.join("exception.json")).unwrap()).unwrap();
    assert_eq!(
        error,
        json!({"exception":"AssertionError","detail":["unexpected request",args],"tuple":true})
    );
    assert_eq!(
        fs::read_to_string(cwd.join("delivered.jsonl")).unwrap(),
        "{\"index\": 0, \"exit\": 0}\n{\"index\": 1, \"exit\": 1}\n{\"index\": 2, \"exit\": 0}\n"
    );
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn internal_gh_rejects_a_wrong_path_before_delivering_the_response() {
    let directory = tempfile::tempdir().unwrap();
    let cwd = directory.path();
    fs::write(cwd.join(".chrono-pr-offline-replay"), b"chrono-pr/v1").unwrap();
    fs::write(
        cwd.join("tape.json"),
        r#"[{"path":"/expected","params":{},"body":"should stay private"}]"#,
    )
    .unwrap();
    let gh = cwd.join("gh");
    std::os::unix::fs::symlink(env!("CARGO_BIN_EXE_chrono-pr"), &gh).unwrap();
    let args = mock_get("/wrong?_cq_observation=00000000000000000000000000000000");
    let output = Command::new(gh)
        .current_dir(cwd)
        .args(args)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    assert_eq!(
        serde_json::from_slice::<Value>(&output.stderr).unwrap(),
        json!({"exception":"AssertionError","detail":["/wrong","/expected"],"tuple":true})
    );
    let call: Value = serde_json::from_slice(&fs::read(cwd.join("calls.jsonl")).unwrap()).unwrap();
    assert_eq!(call, json!({"args": args, "stdin": ""}));
    assert!(!cwd.join("delivered.jsonl").exists());
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn merge_wait_requires_one_remote_even_when_the_first_matches() {
    let host = Host::new(vec![
        json!({"prefix":["api","repos/example/host/pulls/42"],"stdout":merged_pull().to_string()}),
        json!({"prefix":["remote","get-url"],"credential":"native",
            "local_env":true,"stdin":"","stdout":"git@github.com:Example/Host.git\nhttps://github.com/other/extra.git\n"}),
        json!({"prefix":["sync-default","--host-root"],
            "stdout":json!({"default_branch_sync":{"status":"updated","reason":"unexpected"}}).to_string()}),
    ]);
    register_sync(&host);
    let (code, result) = host.run(&["pr-merge-watch", "--pr", "42"]);
    assert_eq!(code, 0, "{result}");
    assert_eq!(result["outcome"], "passed");
    assert_eq!(result["pr_state"], "MERGED");
    assert_eq!(result["merge_commit"], OTHER);
    let calls = host.calls();
    assert_eq!(
        calls[1]["args"],
        json!(["remote", "get-url", "--all", "upstream"])
    );
    assert_eq!(calls.len(), 2, "{calls:?}");
    assert_eq!(result["receipts"].as_array().unwrap().len(), 1);
    assert_eq!(
        result["default_branch_sync"],
        json!({"status":"skipped","reason":"remote_repository_mismatch"})
    );
    assert!(!result.to_string().contains("extra.git"));
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn merge_wait_preserves_the_first_invalid_observation_before_staleness() {
    for (field, value, error) in [
        (
            "/number",
            json!(43),
            "unexpected repository or pull request number",
        ),
        (
            "/base/repo/full_name",
            Value::Null,
            "invalid remote field /base/repo/full_name",
        ),
        ("/head/sha", json!("bad"), "invalid observed head"),
        (
            "/state",
            json!("open"),
            "inconsistent pull request merge state",
        ),
        ("/merged", Value::Null, "missing merged flag"),
        (
            "/merge_commit_sha",
            json!("bad"),
            "invalid pull request merge commit",
        ),
    ] {
        let mut pr = merged_pull();
        pr["merge_commit_sha"] = json!("bad");
        if field == "/number" {
            pr["base"]["repo"]["full_name"] = Value::Null;
        }
        *pr.pointer_mut(field).unwrap() = value;
        let host = Host::new(vec![
            json!({"prefix":["api","repos/example/host/pulls/42"],"stdout":pr.to_string()}),
        ]);
        register_sync(&host);
        let (code, result) = host.run(&["pr-merge-watch", "--pr", "42", "--head-sha", OTHER]);
        assert_eq!(code, 2, "{field} {result}");
        assert_eq!(result["error"], error, "{field}");
        assert_eq!(result["outcome"], "unknown");
        assert!(result.get("default_branch_sync").is_none());
        assert_eq!(
            result["receipts"][0]["stdout_bytes"],
            json!(pr.to_string().as_bytes())
        );
        assert_eq!(host.calls().len(), 1);
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn merge_wait_reports_local_registration_errors_before_git() {
    for (schema, enabled, remote, reason) in [
        (
            "old",
            json!(false),
            "upstream",
            "unsupported worktree registration",
        ),
        (
            "chrono-worktree-config/v3",
            Value::Null,
            "-bad",
            "invalid sync_default_branch",
        ),
        (
            "chrono-worktree-config/v3",
            json!(true),
            "-bad",
            "invalid registered remote",
        ),
    ] {
        let host = merge_host(Value::Null, 0);
        fs::write(
            host.root.path().join(".chrono-harness/worktree.json"),
            json!({"schema":schema,"sync_default_branch":enabled,"remote":remote,"git":{"program":"git"}}).to_string(),
        ).unwrap();
        let (code, result) = host.run(&["pr-merge-watch", "--pr", "42"]);
        assert_eq!(code, 0, "{result}");
        assert_eq!(result["outcome"], "passed");
        assert_eq!(
            result["default_branch_sync"],
            json!({"status":"failed","reason":reason})
        );
        assert_eq!(host.calls().len(), 1);
    }
    for (status, reason, field) in [(" ", "", "status"), ("updated", "\t", "reason")] {
        let host = merge_host(
            json!({"default_branch_sync":{"status":status,"reason":reason}}),
            0,
        );
        let (code, result) = host.run(&["pr-merge-watch", "--pr", "42"]);
        assert_eq!(code, 0, "{result}");
        assert_eq!(result["outcome"], "passed");
        assert_eq!(
            result["default_branch_sync"],
            json!({"status":"failed","reason":format!("invalid default_branch_sync.{field}")})
        );
        assert_eq!(result["receipts"][1]["exit_code"], 0);
        assert_eq!(host.calls().len(), 3);
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn merge_wait_syncs_only_the_registered_local_default() {
    let sync = json!({"status":"updated","reason":"fast_forward","remote":"upstream",
        "branch":"trunk","target":OTHER,"after":OTHER});
    let host = merge_host(json!({"default_branch_sync":sync}), 0);
    let (code, result) = host.run(&["pr-merge-watch", "--pr", "42", "--head-sha", HEAD]);
    assert_eq!(code, 0, "{result}");
    assert_eq!(result["default_branch_sync"], sync, "{result}");
    let calls = host.calls();
    assert_eq!(calls.len(), 3);
    assert_eq!(
        calls[1]["args"],
        json!(["remote", "get-url", "--all", "upstream"])
    );
    assert_eq!(
        calls[2],
        json!({"args":["sync-default","--host-root",
        host.root.path().canonicalize().unwrap()],"stdin":""})
    );
}

#[cfg(not(verus_keep_ghost))]
fn merged_pull() -> Value {
    json!({"number":42,"state":"closed","merged":true,"merge_commit_sha":OTHER,
        "head":{"sha":HEAD},"base":{"repo":{"full_name":"example/host",
        "default_branch":"trunk"},"ref":"trunk"}})
}

#[cfg(not(verus_keep_ghost))]
fn register_sync(host: &Host) {
    let root = host.root.path();
    for name in ["git", "chrono-worktree"] {
        std::os::unix::fs::symlink(env!("CARGO_BIN_EXE_chrono-pr-test-gh"), root.join(name))
            .unwrap();
    }
    fs::write(
        root.join(".chrono-harness/worktree.json"),
        r#"{"schema":"chrono-worktree-config/v3","remote":"upstream","git":{"program":"git"}}"#,
    )
    .unwrap();
}

#[cfg(not(verus_keep_ghost))]
fn merge_host(reply: Value, exit: i32) -> Host {
    let host = Host::new(vec![
        json!({"prefix":["api","repos/example/host/pulls/42"],"stdout":merged_pull().to_string()}),
        json!({"prefix":["remote","get-url"],"credential":"native","local_env":true,"stdin":"",
            "stdout":"git@github.com:Example/Host.git\n"}),
        json!({"prefix":["sync-default","--host-root"],"credential":"native","local_env":true,"stdin":"",
            "stdout":reply.to_string(),"exit":exit,"stderr":"worktree diagnostic"}),
    ]);
    register_sync(&host);
    host
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn merge_wait_runs_the_configured_program_once_after_readback() {
    let mut open = merged_pull();
    open["state"] = json!("open");
    open["merged"] = json!(false);
    let sync = json!({"status":"skipped","reason":"dirty"});
    let host = Host::for_wait(vec![
        json!({"prefix":["api","repos/example/host/pulls/42"],"stdout":open.to_string()}),
        json!({"prefix":["api","repos/example/host/pulls/42"],"stdout":merged_pull().to_string()}),
        json!({"prefix":["remote","get-url"],"stdout":"https://github.com/example/host\n"}),
        json!({"prefix":["sync-default","--host-root"],"stdout":json!({"default_branch_sync":sync}).to_string()}),
    ]);
    register_sync(&host);
    let program = "./worktree $(literal)";
    std::os::unix::fs::symlink(
        env!("CARGO_BIN_EXE_chrono-pr-test-gh"),
        host.root.path().join(program),
    )
    .unwrap();
    let path = host.root.path().join(".chrono-harness/pr.json");
    let mut config: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    config["worktree_program"] = json!(program);
    host.write_config(config);
    let (code, result) = host.watch(&["pr-merge-watch", "--pr", "42"], b"");
    assert_eq!(host.waits(), [(1, INTERVAL)]);
    assert_eq!(code, 0, "{result}");
    assert_eq!(result["watch_readbacks"], 1);
    assert_eq!(result["default_branch_sync"], sync, "{result}");
    assert!(
        result["receipts"][2]["argv"][0]
            .as_str()
            .unwrap()
            .ends_with("worktree $(literal)")
    );
    assert_eq!(host.calls().len(), 4);
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn merge_wait_keeps_the_original_timeout_receipt_without_retrying_sync() {
    let host = Host::new(vec![
        json!({"prefix":["api","repos/example/host/pulls/42"],"stdout":merged_pull().to_string()}),
        json!({"prefix":["remote","get-url"],"stdout":"https://github.com/example/host\n"}),
        json!({"prefix":["sync-default","--host-root"],"sleep_ms":3000}),
    ]);
    register_sync(&host);
    let path = host.root.path().join(".chrono-harness/pr.json");
    let mut config: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    config["api_timeout_seconds"] = json!(1);
    host.write_config(config);
    let (code, result) = host.run(&["pr-merge-watch", "--pr", "42"]);
    assert_eq!(code, 0, "{result}");
    assert_eq!(result["outcome"], "passed");
    assert_eq!(
        result["default_branch_sync"]["status"], "failed",
        "{result}"
    );
    assert_eq!(result["receipts"][1]["timed_out"], true);
    assert_eq!(host.calls().len(), 3);
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn merge_wait_leaves_unrelated_hosts_and_unconfirmed_merges_alone() {
    for (field, value, expected) in [
        ("/base/ref", json!("dev"), 0),
        ("/base/repo/default_branch", Value::Null, 0),
        ("/head/sha", json!(OTHER), 4),
        ("/merged", json!(false), 1),
        ("/merge_commit_sha", Value::Null, 2),
        ("/base/repo/full_name", json!("other/host"), 0),
        ("ci", Value::Null, 0),
        ("unregistered", Value::Null, 0),
        ("disabled", Value::Null, 0),
    ] {
        let mut pr = merged_pull();
        if field.starts_with('/') {
            *pr.pointer_mut(field).unwrap() = value;
        }
        let repo = pr["base"]["repo"]["full_name"].as_str().unwrap();
        let host = Host::new(vec![
            json!({"prefix":["api",format!("repos/{repo}/pulls/42")],
            "stdout":pr.to_string()}),
        ]);
        if field != "unregistered" {
            register_sync(&host);
        }
        if field == "ci" {
            fs::write(host.root.path().join("event.json"), "{}").unwrap();
        }
        if field == "disabled" {
            fs::write(host.root.path().join(".chrono-harness/worktree.json"),
                r#"{"schema":"chrono-worktree-config/v3","remote":"upstream","git":{"program":"git"},"sync_default_branch":false}"#).unwrap();
        }
        let (code, result) = host.run(&[
            "pr-merge-watch",
            "--pr",
            "42",
            "--head-sha",
            HEAD,
            "--repository",
            repo,
        ]);
        assert_eq!(code, expected, "{field} {result}");
        assert!(
            result.get("default_branch_sync").is_none(),
            "{field} {result}"
        );
        assert_eq!(host.calls().len(), 1, "{field}");
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn merge_wait_rejects_a_different_local_remote_without_disclosing_its_url() {
    let host = Host::new(vec![
        json!({"prefix":["api","repos/example/host/pulls/42"],"stdout":merged_pull().to_string()}),
        json!({"prefix":["remote","get-url"],"stdout":"https://token@github.com/other/host.git\n"}),
    ]);
    register_sync(&host);
    let (code, result) = host.run(&["pr-merge-watch", "--pr", "42"]);
    assert_eq!(code, 0, "{result}");
    assert_eq!(
        result["default_branch_sync"]["status"], "skipped",
        "{result}"
    );
    assert_eq!(host.calls().len(), 2);
    assert_eq!(result["receipts"].as_array().unwrap().len(), 1);
    assert!(!result.to_string().contains("token"));
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn merge_wait_preserves_the_merge_when_sync_fails() {
    for (reply, exit) in [
        (
            json!({"default_branch_sync":{"status":"updated","reason":"ok"}}),
            2,
        ),
        (json!({"default_branch_sync":{"status":"updated"}}), 0),
        (
            json!({"default_branch_sync":{"status":null,"reason":"ok"}}),
            0,
        ),
    ] {
        let host = merge_host(reply, exit);
        let (code, result) = host.run(&["pr-merge-watch", "--pr", "42"]);
        assert_eq!(code, 0, "{result}");
        assert_eq!(result["outcome"], "passed");
        assert_eq!(result["pr_state"], "MERGED");
        assert_eq!(result["merge_commit"], OTHER);
        assert!(result["error"].is_null());
        assert_eq!(
            result["default_branch_sync"]["status"], "failed",
            "{result}"
        );
        assert!(result["default_branch_sync"]["reason"].is_string());
        let receipt = &result["receipts"][1];
        assert_eq!(receipt["exit_code"], exit);
        assert_eq!(receipt["stderr_bytes"], json!(b"worktree diagnostic"));
        assert_eq!(host.calls().len(), 3);
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn merge_wait_observes_the_merge_independently_of_checks() {
    const MERGE: &str = "cccccccccccccccccccccccccccccccccccccccc";
    let step = |state: &str, merged: bool, head: &str, merge_commit: Option<&str>| {
        let pr = json!({"number":42, "state":state, "merged":merged, "head":{"sha":head},
            "base":{"repo":{"full_name":"example/host"}, "ref":"integration/topic"},
            "merge_commit_sha":merge_commit});
        json!({"prefix":["api","repos/example/host/pulls/42"],"stdout":pr.to_string()})
    };
    let open = step("open", false, HEAD, Some(OTHER));
    let merged = step("closed", true, OTHER, Some(MERGE));
    let closed = json!({"action":"closed","repository":{"full_name":"example/host"},
        "pull_request":{"number":42,"merged":true,"head":{"sha":HEAD},"merge_commit_sha":HEAD}});
    let forged = format!("{closed}\n{closed}\n");
    let args = ["pr-merge-watch", "--pr", "42"];
    for input in ["", &forged] {
        let host = Host::for_wait(vec![open.clone(), open.clone(), merged.clone()]);
        let (code, result) = host.watch(&args, input.as_bytes());
        assert_eq!(code, 0, "{result}");
        assert_eq!(result["pr_state"], "MERGED");
        assert_eq!(result["observed_head"], OTHER);
        assert_eq!(result["merge_commit"], MERGE);
        assert_eq!(result["watch_readbacks"], 2);
        assert_eq!(result["receipts"].as_array().unwrap().len(), 2);
        assert_eq!(host.waits(), [(1, INTERVAL), (2, INTERVAL)]);
        let expected = json!({"args":["api","repos/example/host/pulls/42"],"stdin":""});
        assert_eq!(host.calls(), vec![expected; 3]);
    }

    for (response, exit) in [
        (merged, 0),
        (step("closed", false, HEAD, None), 1),
        (step("open", true, HEAD, None), 2),
        (step("closed", true, HEAD, None), 2),
    ] {
        let host = Host::new(vec![response]);
        let (code, result) = host.run(&args);
        assert_eq!(code, exit, "{result}");
        assert_eq!(host.calls().len(), 1);
    }

    for (field, value) in [
        ("/number", json!(43)),
        ("/base/repo/full_name", json!("example/other")),
    ] {
        let mut response = open.clone();
        let mut pr: Value = serde_json::from_str(response["stdout"].as_str().unwrap()).unwrap();
        *pr.pointer_mut(field).unwrap() = value;
        response["stdout"] = json!(pr.to_string());
        let host = Host::new(vec![response]);
        let (code, result) = host.run(&args);
        assert_eq!(code, 2, "{result}");
        assert_eq!(
            result["error"],
            "unexpected repository or pull request number"
        );
        assert_eq!(host.calls().len(), 1);
    }

    let host = Host::new(vec![open.clone(), open.clone()]);
    let (code, result) = host.watch(
        &["pr-merge-watch", "--pr", "42", "--timeout-seconds", "70"],
        forged.as_bytes(),
    );
    assert_eq!(code, 2, "{result}");
    assert_eq!(result["pr_state"], "OPEN");
    assert_eq!(result["observed_head"], HEAD);
    assert_eq!(result["outcome"], "unknown");
    assert!(result["merge_commit"].is_null());
    assert_eq!(result["watch_deadline_reached"], true);
    assert_eq!(result["error"], "watch deadline reached");
    assert_eq!(host.calls().len(), 2);
    assert_deadline(&host, &[1], 2);

    let indefinite = ["pr-merge-watch", "--pr", "42", "--no-deadline"];
    for (terminal, exit, outcome) in [
        (step("closed", true, OTHER, Some(MERGE)), 0, "passed"),
        (step("closed", false, OTHER, None), 1, "closed"),
        (
            json!({"prefix":["api","repos/example/host/pulls/42"],"exit":1,"stderr":"offline"}),
            2,
            "unknown",
        ),
    ] {
        let host = Host::new(vec![open.clone(), terminal]);
        let path = host.root.path().join(".chrono-harness/pr.json");
        let mut cfg: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
        cfg["watch_timeout_seconds"] = json!(1);
        cfg["watch_interval_seconds"] = json!(120);
        host.write_config(cfg);
        let (code, observed) = host.watch(&indefinite, b"");
        assert_eq!(code, exit, "{observed}");
        assert_eq!(observed["outcome"], outcome);
        assert_eq!(observed["watch_readbacks"], 1);
        assert_eq!(host.waits(), [(1, Duration::from_secs(120))]);
        assert_eq!(host.calls().len(), 2);
        if exit == 0 {
            assert_eq!(observed["merge_commit"], MERGE);
        } else {
            assert!(observed["merge_commit"].is_null());
        }
        if exit == 2 {
            assert_eq!(observed["receipts"][1]["stderr_bytes"], json!(b"offline"));
        }
    }

    let host = Host::new(Vec::new());
    let (code, invalid) = host.run(&[
        "pr-merge-watch",
        "--pr",
        "42",
        "--no-deadline",
        "--timeout-seconds",
        "2",
    ]);
    assert_eq!(code, 2, "{invalid}");
    assert!(host.calls().is_empty());

    let host = Host::new(vec![open, step("open", false, OTHER, None)]);
    let (code, result) = host.watch(
        &[
            "pr-merge-watch",
            "--pr",
            "42",
            "--head-sha",
            HEAD,
            "--no-deadline",
        ],
        b"",
    );
    assert_eq!(code, 4, "{result}");
    assert_eq!(result["observed_head"], OTHER);
    assert_eq!(result["watch_readbacks"], 1);
    assert_eq!(host.calls().len(), 2);
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn github_access_errors_preserve_the_failed_query_and_distinguish_rate_limits() {
    for (stderr, stdout, diagnosis) in [
        (
            "gh: Bad credentials (HTTP 401)",
            "partial",
            "authentication",
        ),
        ("HTTP 403: Forbidden", "", "permission"),
        (
            "gh: Resource not accessible by integration (HTTP 403)",
            "",
            "GitHub App",
        ),
        (
            "GraphQL: Resource not accessible by personal access token",
            "",
            "permission",
        ),
        ("gh: API rate limit exceeded (HTTP 403)", "", "rate limit"),
        (
            "HTTP 403",
            r#"{"message":"You have exceeded a secondary rate limit."}"#,
            "rate limit",
        ),
        ("HTTP 429: Too Many Requests", "", "rate limit"),
        ("connection reset while reading PR 403", "", ""),
        ("HTTP 4030", "", ""),
        ("HTTP 502: Bad Gateway", "", ""),
    ] {
        let host = Host::new(vec![json!({
            "prefix":["api","graphql"],"stdin":"","stderr":stderr,"stdout":stdout,"exit":1
        })]);
        let (code, result) = host.status();
        assert_eq!(code, 2, "{result}");
        assert_eq!(result["outcome"], "unknown");
        assert_eq!(host.calls().len(), 1);
        let receipt = &result["receipts"][0];
        assert_eq!(receipt["exit_code"], 1);
        assert_eq!(receipt["stdout_bytes"], json!(stdout.as_bytes()));
        assert_eq!(receipt["stderr_bytes"], json!(stderr.as_bytes()));
        let error = result["error"].as_str().unwrap();
        assert!(error.contains("GitHub command exited 1"), "{error}");
        if diagnosis.is_empty() {
            assert_eq!(error, "GitHub command exited 1; see original receipt");
        } else {
            assert!(error.contains(diagnosis), "{error}");
            assert!(
                error.contains("example/host")
                    && error.contains("gh api graphql (read PR and checks)"),
                "{error}"
            );
        }
        if diagnosis == "rate limit" {
            assert!(
                !error.contains("permission") && !error.contains("authentication"),
                "{error}"
            );
        }
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn github_guidance_uses_only_error_metadata_and_complete_http_markers() {
    let query = "gh api graphql (read PR and checks) for example/host.";
    for (exit, stderr, stdout, expected) in [
        (
            1,
            "",
            r#"{"status":"403"}"#,
            "HTTP 403. GitHub denied access.",
        ),
        (
            4,
            "",
            r#"{"status":"403"}"#,
            "HTTP 403. GitHub denied access.",
        ),
        (4, "unavailable", "", "GitHub authentication failed."),
        (
            1,
            "HTTP 403",
            r#"{"status":"401"}"#,
            "HTTP 401. GitHub authentication failed.",
        ),
        (
            1,
            "HTTP 401",
            r#"{"status":"429"}"#,
            "HTTP 429. GitHub rate limit reached.",
        ),
        (1, "xHTTP 403", "", ""),
        (1, "gh: forbidden\r\n", "", "GitHub denied access."),
        (1, "not forbidden\n", "", ""),
        (1, "unauthorized\r", "", ""),
        (
            1,
            "forbidden\nHTTP 403 (rate-limit)",
            "",
            "HTTP 403. GitHub rate limit reached.",
        ),
        (
            1,
            "HTTP 403",
            r#"{"message":"bad credentials"}"#,
            "HTTP 403. GitHub authentication failed.",
        ),
        (1, "HTTP 403x", "", ""),
        (
            1,
            "HTTP 4030; (HtTp 403)",
            "",
            "HTTP 403. GitHub denied access.",
        ),
        (
            1,
            "",
            r#"{"status":403,"data":{"message":"forbidden"}}"#,
            "",
        ),
        (
            0,
            "",
            r#"{"errors":[{},{"type":"RATE_LIMITED"}]}"#,
            "GitHub rate limit reached.",
        ),
        (
            0,
            "",
            r#"{"errors":[{"message":"Unauthorized"}]}"#,
            "GitHub authentication failed.",
        ),
    ] {
        let host = Host::new(vec![json!({
            "prefix":["api","graphql"],"stdin":"","stderr":stderr,"stdout":stdout,"exit":exit
        })]);
        let (code, result) = host.status();
        assert_eq!(code, 2, "{result}");
        assert_eq!(result["outcome"], "unknown");
        assert_eq!(host.calls().len(), 1);
        let receipts = result["receipts"].as_array().unwrap();
        assert_eq!(receipts.len(), 1);
        assert_eq!(receipts[0]["exit_code"], exit);
        assert_eq!(receipts[0]["stdout_bytes"], json!(stdout.as_bytes()));
        assert_eq!(receipts[0]["stderr_bytes"], json!(stderr.as_bytes()));
        let error = result["error"].as_str().unwrap();
        if expected.is_empty() {
            assert_eq!(error, "GitHub command exited 1; see original receipt");
        } else {
            let prefix = if exit == 0 {
                "GitHub returned GraphQL errors.".to_owned()
            } else {
                format!("GitHub command exited {exit}.")
            };
            assert!(
                error.starts_with(&format!("{prefix} {query} {expected}")),
                "{stderr} {stdout}: {error}"
            );
        }
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn denied_merge_reads_name_the_operation_even_for_branches_repositories() {
    for repository in ["example/host", "example/branches", "branches/host"] {
        let endpoint = format!("repos/{repository}/pulls/42");
        let host = Host::new(vec![json!({
            "prefix":["api",endpoint],"stdin":"","exit":1,
            "stderr":"HTTP 403","stdout":"partial"
        })]);
        let (code, result) =
            host.run(&["pr-merge-watch", "--pr", "42", "--repository", repository]);
        assert_eq!(code, 2, "{result}");
        assert_eq!(result["outcome"], "unknown");
        assert_eq!(host.calls(), [json!({"args":["api",endpoint],"stdin":""})]);
        let receipts = result["receipts"].as_array().unwrap();
        assert_eq!(receipts.len(), 1);
        assert_eq!(receipts[0]["exit_code"], 1);
        assert_eq!(receipts[0]["stderr_bytes"], json!(b"HTTP 403"));
        assert_eq!(receipts[0]["stdout_bytes"], json!(b"partial"));
        let error = result["error"].as_str().unwrap();
        assert!(
            error.contains(&format!(
                "gh api (read PR merge state) for {repository}. HTTP 403."
            )),
            "{error}"
        );
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn denied_writes_and_run_queries_name_the_last_attempt_without_replay() {
    let denied =
        |prefix: [&str; 2]| json!({"prefix":prefix,"stdin":"","stderr":"HTTP 403","exit":1});
    let existing = || list(json!([{"number":42}]));
    let mut observed = pending();
    observed["data"]["repository"]["pullRequest"]["id"] = json!("PR_example");
    let mut auto = open_args();
    auto.push("--auto-merge");
    let run = vec!["run-watch", "--run", "857"];
    for (args, steps, operation) in [
        (
            open_args(),
            vec![resolve(), denied(["pr", "list"])],
            "gh pr list",
        ),
        (
            auto.clone(),
            vec![
                resolve(),
                existing(),
                api(snapshot()),
                denied(["pr", "merge"]),
            ],
            "gh pr merge --auto",
        ),
        (
            auto,
            vec![
                resolve(),
                existing(),
                api(observed),
                branch_protection(&["chrono / collection"]),
                denied(["api", "graphql"]),
            ],
            "gh api graphql (enable auto-merge)",
        ),
        (
            run.clone(),
            vec![denied(["run", "view"])],
            "gh run view (read Actions jobs)",
        ),
        (
            run,
            vec![run_view(&push_run()), denied(["run", "watch"])],
            "gh run watch (read Actions progress)",
        ),
    ] {
        let count = steps.len();
        let host = Host::new(steps);
        let (code, result) = host.run(&args);
        assert_eq!(code, 2, "{operation}: {result}");
        assert_eq!(result["outcome"], "unknown", "{operation}: {result}");
        let calls = host.calls();
        assert_eq!(calls.len(), count, "{operation}: {calls:?}");
        if operation.contains("auto-merge") {
            assert!(is_auto_merge_call(&calls[count - 1]));
        }
        let receipt = result["receipts"].as_array().unwrap().last().unwrap();
        assert_eq!(receipt["exit_code"], 1);
        assert_eq!(receipt["stderr_bytes"], json!(b"HTTP 403"));
        let error = result["error"].as_str().unwrap();
        assert!(
            error.contains(&format!("{operation} for example/host. HTTP 403.")),
            "{error}"
        );
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn protected_denial_reaches_the_caller_without_changing_the_machine_receipt() {
    let host = Host::new(vec![json!({
        "prefix":["api","repos/example/host/branches/dev"],"stdin":"",
        "stderr":"gh: Resource not accessible by integration (HTTP 403)\nprivate detail",
        "exit":1
    })]);
    let output = chrono_pr::run(&[
        "pr-watch".into(),
        "--pr".into(),
        "42".into(),
        "--head-sha".into(),
        HEAD.into(),
        "--protected-receipt".into(),
        "--host-root".into(),
        host.root.path().as_os_str().into(),
    ]);
    assert_eq!(host.calls().len(), 1);
    assert_eq!(output.exit_code, 69);
    assert_eq!(
        output.stdout,
        format!(
            "PR_WATCH_RESULT pr=42 outcome=query-unavailable step=required-set attempts=1 head_sha={HEAD}\n"
        )
    );
    for detail in [
        "HTTP 403",
        "GitHub App",
        "example/host",
        "gh api (read branch protection) for example/host",
        "exited 1",
    ] {
        assert!(output.stderr.contains(detail), "{}", output.stderr);
    }
    assert!(!output.stderr.contains("private detail"));
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn rejected_app_creation_exposes_neither_credentials_nor_a_second_write() {
    let host = Host::new(vec![
        resolve(),
        list(json!([])),
        json!({"prefix":["token","--auto"],"stdout":"synthetic-helper-token\n"}),
        json!({"prefix":["pr","create"],"credential":"app","exit":1,
            "stderr":"GraphQL: Resource not accessible by integration (createPullRequest)\n",
            "echo_token":true}),
    ]);
    let path = host.root.path().join(".chrono-harness/pr.json");
    let mut config: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    config["gh_app"] = config["gh"].clone();
    host.write_config(config);
    let output = Command::new(env!("CARGO_BIN_EXE_chrono-pr"))
        .args(open_args())
        .arg("--host-root")
        .arg(host.root.path())
        .env_remove("GITHUB_TOKEN")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stderr.is_empty());
    let calls = host.calls();
    assert_eq!(calls.len(), 4);
    assert_eq!(
        calls[3]["stdin"],
        fs::read_to_string(host.root.path().join("body.md")).unwrap()
    );
    let result: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(result["outcome"], "unknown");
    let error = result["error"].as_str().unwrap();
    for detail in ["GitHub App", "example/host", "gh pr create"] {
        assert!(error.contains(detail), "{error}");
    }
    assert!(!result.to_string().contains("synthetic-helper-token"));
    let receipts = result["receipts"].as_array().unwrap();
    assert_eq!(receipts.len(), 3);
    assert_eq!(receipts[2]["exit_code"], 1);
    for stream in ["stdout_bytes", "stderr_bytes"] {
        let bytes = serde_json::from_value::<Vec<u8>>(receipts[2][stream].clone()).unwrap();
        let text = String::from_utf8(bytes).unwrap();
        assert!(!text.contains("synthetic-helper-token"));
        assert!(text.contains("[REDACTED]"));
        if stream == "stderr_bytes" {
            assert!(text.contains("Resource not accessible by integration"));
        }
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn graphql_denial_names_the_queried_fork_without_printing_remote_text() {
    let host = Host::new(vec![api(json!({
        "errors":[{"type":"FORBIDDEN","message":"private response detail"}],
        "data":{"repository":null}
    }))]);
    let mut args = open_args();
    args[2] = "contributor:integration/change";
    let (code, result) = host.run(&args);
    assert_eq!(code, 2);
    assert_eq!(host.calls().len(), 1);
    assert_eq!(result["receipts"][0]["exit_code"], 0);
    let error = result["error"].as_str().unwrap();
    assert!(
        error.contains("gh api graphql (read head branch) for contributor/host")
            && error.contains("permission"),
        "{error}"
    );
    assert!(!error.contains("private response detail"));
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn contribution_queue_distinguishes_a_denied_read_from_a_throttled_read() {
    for (message, expected) in [
        ("Resource not accessible by integration", "GitHub App"),
        ("secondary rate limit", "rate limit"),
    ] {
        let host = Host::new(vec![json!({
            "prefix":["api","--hostname"],"stdin":"","exit":1,
            "stdout":json!({"message":message}).to_string(),
            "stderr":"HTTP 403\nprivate response detail",
        })]);
        std::os::unix::fs::symlink(
            env!("CARGO_BIN_EXE_chrono-pr-test-gh"),
            host.root.path().join("gh"),
        )
        .unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_chrono-pr"))
            .current_dir(host.root.path())
            .env("PATH", host.root.path())
            .args(["contribution-queue", "--repo", "example/host"])
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(2));
        assert!(output.stderr.is_empty());
        let calls = host.calls();
        assert_eq!(calls.len(), 1);
        assert!(
            calls[0]["args"]
                .as_array()
                .unwrap()
                .last()
                .unwrap()
                .as_str()
                .unwrap()
                .starts_with("/user?")
        );
        let result: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(result["error"]["code"], "api_error");
        let error = result["error"]["message"].as_str().unwrap();
        assert!(
            error.contains("GET failed: /user") && error.contains(expected),
            "{error}"
        );
        assert!(!error.contains("private response detail"));
        if expected == "rate limit" {
            assert!(!error.contains("permission") && !error.contains("rights"));
        }
    }
}

#[cfg(not(verus_keep_ghost))]
fn replay_case(
    args: &[&str],
    request: Option<Value>,
    input: &str,
) -> (TempDir, std::process::Output) {
    let dir = TempDir::new().unwrap();
    if let Some(request) = request {
        fs::write(
            dir.path().join("tape.json"),
            serde_json::to_vec(&[request]).unwrap(),
        )
        .unwrap();
    }
    let mut child = Command::new(env!("CARGO_BIN_EXE_chrono-pr"))
        .current_dir(dir.path())
        .args(["verify-contribution-queue", "--mock-gh", "exception.json"])
        .args(args)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    let call: Value =
        serde_json::from_slice(&fs::read(dir.path().join("calls.jsonl")).unwrap()).unwrap();
    assert_eq!(call, json!({"args":args,"stdin":input}));
    (dir, output)
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn mock_query_requires_one_value_per_decoded_key() {
    let request = json!({"path":"/r","params":{"p":"a b"},"body":7});
    for (query, accepted) in [
        ("p=a+b", true),
        ("%70=a%20b", true),
        ("p=a+b&%70=other", false),
        ("p=a+b&p=a+b", false),
        ("p=no", false),
        ("q=a+b", false),
        ("p=a+b&q=", false),
        (
            "p=a+b&_cq_observation=00000000000000000000000000000000",
            false,
        ),
    ] {
        let url = format!("/r?_cq_observation=00000000000000000000000000000000&{query}");
        let args = mock_get(&url);
        let (dir, out) = replay_case(&args, Some(request.clone()), "");
        assert_eq!(
            out.status.code(),
            Some(if accepted { 0 } else { 1 }),
            "{query}"
        );
        assert!(out.stderr.is_empty());
        assert_eq!(dir.path().join("delivered.jsonl").exists(), accepted);
        if accepted {
            assert_eq!(out.stdout, b"7\n");
            assert!(!dir.path().join("exception.json").exists());
        } else {
            assert!(out.stdout.is_empty());
            let detail: Value =
                serde_json::from_slice(&fs::read(dir.path().join("exception.json")).unwrap())
                    .unwrap();
            assert_eq!(
                detail,
                json!({"exception":"AssertionError","detail":args,"tuple":false})
            );
        }
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn mock_request_stops_before_delivery_and_reports_the_first_fault() {
    let url = "/r?_cq_observation=00000000000000000000000000000000";
    let mut post = mock_get(url);
    post[4] = "POST";
    let request = json!({"path":"/r","params":{},"body":1});
    for (args, tape, expected) in [
        (
            post,
            Some(json!({})),
            json!({"exception":"AssertionError","detail":post,"tuple":false}),
        ),
        (
            mock_get(url),
            Some(json!({})),
            json!({"exception":"KeyError","key":"path"}),
        ),
        (
            mock_get("/r?bad&later"),
            Some(request.clone()),
            json!({"exception":"ValueError","field":"bad"}),
        ),
        (
            mock_get(url),
            Some(request),
            json!({"exception":"AssertionError","detail":"input","tuple":false}),
        ),
        (mock_get(url), None, Value::Null),
    ] {
        let (dir, out) = replay_case(&args, tape, "input");
        assert_eq!(out.status.code(), Some(1));
        assert!(out.stdout.is_empty() && out.stderr.is_empty());
        assert!(!dir.path().join("delivered.jsonl").exists());
        let detail: Value =
            serde_json::from_slice(&fs::read(dir.path().join("exception.json")).unwrap()).unwrap();
        if expected.is_null() {
            assert_eq!(
                detail,
                json!({"exception":"OSError","errno":2,"path":dir.path().canonicalize().unwrap().join("tape.json")})
            );
        } else {
            assert_eq!(detail, expected);
        }
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn mock_flags_preserve_fault_priority_and_body_fallback() {
    let args = mock_get("/r?_cq_observation=00000000000000000000000000000000");
    for (flag, expected) in [
        (Value::Null, false),
        (json!(false), false),
        (json!(0), false),
        (json!(-1), true),
        (json!(""), false),
        (json!("no"), true),
        (json!([]), false),
        (json!([false]), true),
        (json!({}), false),
        (json!({"x":false}), true),
    ] {
        let tape = json!({"path":"/r","params":{},"fault":flag,"invalid_json":expected,"body":7});
        let (dir, out) = replay_case(&args, Some(tape), "");
        let code = i32::from(expected);
        assert_eq!(out.status.code(), Some(code));
        let diagnostic = b"private diagnostics and response body\n".as_slice();
        assert_eq!(out.stdout, if expected { diagnostic } else { b"7\n" });
        assert_eq!(out.stderr, if expected { diagnostic } else { b"" });
        assert!(!dir.path().join("exception.json").exists());
        let log: Value =
            serde_json::from_slice(&fs::read(dir.path().join("delivered.jsonl")).unwrap()).unwrap();
        assert_eq!(log, json!({"index":0,"exit":code}));
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn fixture_requires_name_marker_and_self_link() {
    use std::os::unix::process::CommandExt;
    let binary = env!("CARGO_BIN_EXE_chrono-pr");
    for (name, marker, target) in [
        ("gh", "chrono-pr/v0", binary),
        (
            "gh",
            "chrono-pr/v1",
            env!("CARGO_BIN_EXE_chrono-pr-test-gh"),
        ),
        ("other", "chrono-pr/v1", binary),
    ] {
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join(".chrono-pr-offline-replay"), marker).unwrap();
        std::os::unix::fs::symlink(target, dir.path().join("gh")).unwrap();
        let out = Command::new(binary)
            .arg0(name)
            .current_dir(dir.path())
            .arg("--help")
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(0));
        assert!(out.stderr.is_empty());
        assert!(
            String::from_utf8(out.stdout)
                .unwrap()
                .contains("contribution-queue")
        );
        assert!(!dir.path().join("calls.jsonl").exists());
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn readback_checks_recorded_stdin_before_url_and_product_exit() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("history.json");
    let mut history: Value =
        serde_json::from_str(include_str!("contribution_queue_contract/historical.json")).unwrap();
    history["cases"][0]["focused"] = json!(7);
    history["cases"][0]["requests"] = json!([0]);
    fs::write(&path, serde_json::to_vec(&history).unwrap()).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_chrono-pr"))
        .args([
            "verify-contribution-queue",
            "--python-errors",
            "--historical",
        ])
        .arg(path)
        .arg(env!("CARGO_BIN_EXE_chrono-pr-test-gh"))
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert_eq!(
        serde_json::from_slice::<Value>(&out.stderr).unwrap(),
        json!({
            "case":"test_combined_latest_success_and_unrequired_legacy_status_are_eligible [0]",
            "exception":"AssertionError","detail":{"args":[],"stdin":"unexpected"},"tuple":false
        })
    );
}

#[cfg(not(verus_keep_ghost))]
fn failed_mock_output(broken_pipe: bool, api_fault: bool) {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("tape.json");
    fs::write(
        &path,
        serde_json::to_vec(&json!([{"path":"/r","params":{},"body":7,"fault":api_fault}])).unwrap(),
    )
    .unwrap();
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_chrono-pr"));
    cmd.current_dir(dir.path())
        .args(["verify-contribution-queue", "--mock-gh", "exception.json"])
        .args(mock_get(
            "/r?_cq_observation=00000000000000000000000000000000",
        ));
    if broken_pipe {
        let (reader, writer) = std::io::pipe().unwrap();
        drop(reader);
        cmd.stdout(writer);
    } else if api_fault {
        cmd.stderr(fs::File::open(&path).unwrap());
    } else {
        cmd.stdout(fs::File::open(&path).unwrap());
    }
    let out = cmd.output().unwrap();
    let delivered = fs::read_to_string(dir.path().join("delivered.jsonl")).ok();
    assert_eq!((out.status.code(), delivered), (Some(1), None));
    if api_fault {
        assert_eq!(out.stdout, b"private diagnostics and response body\n");
    } else {
        assert!(!out.stderr.is_empty());
    }
    assert!(dir.path().join("calls.jsonl").exists());
    assert!(!dir.path().join("exception.json").exists());
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn read_only_stdout_cannot_publish_a_mock_delivery() {
    failed_mock_output(false, false);
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn closed_reader_cannot_publish_a_mock_delivery() {
    failed_mock_output(true, false);
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn fault_requires_both_mock_streams_before_delivery() {
    failed_mock_output(false, true);
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn unreadable_call_log_must_not_restart_the_tape() {
    let dir = TempDir::new().unwrap();
    let log = dir.path().join("calls.jsonl");
    fs::write(&log, [0xff]).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_chrono-pr"))
        .current_dir(dir.path())
        .args(["verify-contribution-queue", "--mock-gh", "exception.json"])
        .args(mock_get(
            "/r?_cq_observation=00000000000000000000000000000000",
        ))
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty() && !out.stderr.is_empty());
    assert_eq!(fs::read(log).unwrap(), [0xff]);
    assert!(!dir.path().join("delivered.jsonl").exists());
    assert!(!dir.path().join("exception.json").exists());
}

#[cfg(not(verus_keep_ghost))]
// The product double selects its response by focused PR number. Stop at
// the next case's missing digest so one accepted case is observable.
fn first_scenario(
    focused: u8,
    requests: &[usize],
    help: bool,
    digest: &str,
) -> std::process::Output {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("history.json");
    let mut cases = vec![Value::Null; 50];
    cases[0] = json!({
        "name":"first", "requests":requests, "focused":focused, "exit":0,
        "help_output":help, "digest":digest
    });
    let history = json!({"cases":cases,"requests":[{"path":"/user","params":{}}]});
    fs::write(&file, serde_json::to_vec(&history).unwrap()).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_chrono-pr"))
        .args([
            "verify-contribution-queue",
            "--python-errors",
            "--historical",
        ])
        .arg(file)
        .arg(env!("CARGO_BIN_EXE_chrono-pr-test-gh"))
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    out
}

#[cfg(not(verus_keep_ghost))]
fn first_failure(focused: u8, requests: &[usize], help: bool) -> Value {
    let out = first_scenario(focused, requests, help, "wrong");
    assert!(out.stdout.is_empty(), "{out:?}");
    let error: Value = serde_json::from_slice(&out.stderr).unwrap_or_else(|_| panic!("{out:?}"));
    assert_eq!(error["case"], "first [0]");
    error
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn delivery_content_and_reused_nonce_precede_product_exit() {
    assert_eq!(
        first_failure(8, &[0], false),
        json!({
            "case":"first [0]", "exception":"AssertionError",
            "detail":[{"index":0,"exit":1}], "tuple":false
        })
    );
    assert_eq!(
        first_failure(9, &[0, 0], false),
        json!({
            "case":"first [0]", "exception":"AssertionError",
            "tuple":["reused observation nonce","00000000000000000000000000000000"]
        })
    );
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn unreadable_or_corrupt_logs_do_not_become_empty_logs() {
    for (focused, error) in [
        (10, "expected value at line 1 column 1"),
        (11, "Is a directory"),
        (12, "expected value at line 1 column 1"),
        (13, "stream did not contain valid UTF-8"),
    ] {
        let out = first_scenario(focused, &[], false, "wrong");
        assert!(out.stdout.is_empty());
        let diagnostic = std::str::from_utf8(&out.stderr).unwrap();
        assert!(
            diagnostic.starts_with("first [0]: ") && diagnostic.contains(error),
            "{diagnostic}"
        );
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn product_diagnostics_precede_help_or_json_parsing() {
    for (focused, detail) in [
        (22, "private diagnostics and response body"),
        (23, "warning"),
    ] {
        assert_eq!(
            first_failure(focused, &[], true),
            json!({
                "case":"first [0]", "exception":"AssertionError","tuple":false,"detail":detail
            })
        );
    }
    assert_eq!(
        first_failure(21, &[], false),
        json!({
            "case":"first [0]", "exception":"JSONDecodeError","document":"{"
        })
    );
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn help_must_name_both_options_in_full() {
    for (focused, text) in [(24, "--repo"), (25, "--pr")] {
        assert_eq!(
            first_failure(focused, &[], true),
            json!({
                "case":"first [0]", "exception":"AssertionError","detail":text,"tuple":false
            })
        );
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn only_the_expected_normalized_snapshot_can_pass() {
    assert_eq!(
        first_failure(20, &[], false),
        json!({
            "case":"first [0]", "exception":"AssertionError",
            "tuple":["wrong", {"observed_at":"<observation-time>"}]
        })
    );
    // Historical representation of null and {"observed_at": "<observation-time>"}.
    for (focused, help, digest) in [
        (
            16,
            true,
            "74234e98afe7498fb5daf1f36ac2d78acc339464f950703b8c019892f982b90b",
        ),
        (
            20,
            false,
            "86055ba11eb16f8e5934e02acf98be6228e1b62f0678f5cd59dab36d97438eb3",
        ),
    ] {
        let out = first_scenario(focused, &[], help, digest);
        assert_eq!(out.stdout, b"PASS first [0]\n");
        assert_eq!(out.stderr, b"missing historical receipt digest\n");
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn timestamps_need_a_positive_year_and_a_real_date_and_time() {
    for (focused, stamp) in [
        (17, "0000-01-01T00:00:00Z"),
        (18, "2023-02-29T00:00:00Z"),
        (19, "2024-02-29T24:00:00Z"),
    ] {
        let out = first_scenario(focused, &[], false, "wrong");
        assert!(out.stdout.is_empty());
        assert_eq!(
            out.stderr,
            format!("first [0]: invalid observation timestamp observed_at: \"{stamp}\"\n")
                .as_bytes()
        );
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn offline_mode_is_selected_before_opening_paths() {
    for args in [
        vec![],
        vec!["--python-errors", "file", "product"],
        vec!["--foreign", "--historical", "file", "product"],
        vec!["--python-errors", "--foreign", "file", "product"],
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_chrono-pr"))
            .arg("verify-contribution-queue")
            .args(args)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(1));
        assert!(out.stdout.is_empty());
        assert_eq!(out.stderr, b"expected one chrono-pr path\n");
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn replay_index_counts_crlf_once_and_recognizes_each_line_break() {
    let dir = TempDir::new().unwrap();
    let path = dir.path();
    let prefix = "a\r\nb\nc\rd\u{b}e\u{c}f\u{1c}g\u{1d}h\u{1e}i\u{85}j\u{2028}k\u{2029}last";
    fs::write(path.join("calls.jsonl"), prefix).unwrap();
    let mut steps = vec![Value::Null; 12];
    steps.push(json!({"path":"/r", "params":{}, "body":17}));
    fs::write(path.join("tape.json"), serde_json::to_vec(&steps).unwrap()).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_chrono-pr"))
        .current_dir(path)
        .args(["verify-contribution-queue", "--mock-gh", "exception.json"])
        .args(mock_get(
            "/r?_cq_observation=00000000000000000000000000000000",
        ))
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert_eq!(out.stdout, b"17\n");
    assert!(out.stderr.is_empty());
    let delivered: Value =
        serde_json::from_slice(&fs::read(path.join("delivered.jsonl")).unwrap()).unwrap();
    assert_eq!(delivered, json!({"index":12,"exit":0}));
}

#[cfg(not(verus_keep_ghost))]
fn reject_longer_name(focused: u8, text: &str) {
    let out = first_scenario(
        focused,
        &[],
        true,
        "74234e98afe7498fb5daf1f36ac2d78acc339464f950703b8c019892f982b90b",
    );
    assert!(out.stdout.is_empty(), "{out:?}");
    assert_eq!(
        serde_json::from_slice::<Value>(&out.stderr).unwrap(),
        json!({
            "case":"first [0]", "exception":"AssertionError","detail":text,"tuple":false
        })
    );
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn help_cannot_substitute_profile_for_pr() {
    reject_longer_name(14, "--repo --profile");
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn help_cannot_substitute_repository_for_repo() {
    reject_longer_name(15, "--repository --pr");
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn replay_uses_first_key_position_last_value_and_recorded_number_format() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("tape.json"),
        r#"[{"path":"/r","params":{},"body":{"z":0,"a":[true,null,"树",{"n":-0}],"z":[-0.0,21,0.5,1E-9,1e21]}}]"#,
    ).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_chrono-pr"))
        .current_dir(dir.path())
        .args(["verify-contribution-queue", "--mock-gh", "exception.json"])
        .args(mock_get(
            "/r?_cq_observation=00000000000000000000000000000000",
        ))
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert!(out.stderr.is_empty());
    assert_eq!(
        out.stdout,
        b"{\"z\": [-0.0, 21, 0.5, 1e-09, 1e+21], \"a\": [true, null, \"\\u6811\", {\"n\": 0}]}\n"
    );
}

#[cfg(not(verus_keep_ghost))]
fn number_sink_failure(pipe: bool, draft: bool) {
    let mut opened = snapshot();
    opened["data"]["repository"]["pullRequest"]["isDraft"] = json!(draft);
    let protection = || branch_protection(&["chrono / collection"]);
    let h = Host::new(vec![
        resolve(),
        list(json!([{"number":42}])),
        api(opened),
        protection(),
        api(snapshot()),
        protection(),
    ]);
    let root = h.root.path();
    let path = root.join("readonly");
    fs::write(&path, b"kept").unwrap();
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_chrono-pr"));
    cmd.current_dir(root)
        .env_clear()
        .env("PATH", root)
        .args(open_args())
        .arg("--watch-receipt")
        .arg("--host-root")
        .arg(root);
    if pipe {
        let (read, write) = std::io::pipe().unwrap();
        drop(read);
        cmd.stdout(write);
    } else {
        cmd.stdout(fs::File::open(&path).unwrap());
    }
    let out = cmd.output().unwrap();
    let calls = h.calls();
    assert_eq!(fs::read(path).unwrap(), b"kept");
    assert_eq!(calls.len(), 3, "{out:?}");
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    assert!(out.stdout.is_empty());
    assert!(
        out.stderr.starts_with(b"cannot publish opened PR number: "),
        "{out:?}"
    );
    let log = std::str::from_utf8(&out.stderr).unwrap();
    let lines: Vec<_> = log.lines().collect();
    assert_eq!(lines.len(), 2, "{out:?}");
    let event: Value = serde_json::from_str(lines[1]).unwrap();
    assert_eq!(event["event"], "pr.output_publication_failed");
    assert_eq!(event["stream"], "stdout");
    assert_eq!(event["operation_exit_code"], 2);
    assert_eq!(event["output_bytes"], b"42\n".len());
    assert_eq!(event["published_bytes"], 0);
    assert_eq!(
        event["native_code"],
        if pipe { libc::EPIPE } else { libc::EBADF }
    );
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn read_only_number_sink_stops_before_the_first_protection_query() {
    number_sink_failure(false, false);
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn read_only_number_sink_cannot_report_a_published_draft() {
    number_sink_failure(false, true);
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn closed_number_pipe_stops_before_the_first_protection_query() {
    number_sink_failure(true, false);
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn failed_json_publication_retains_the_nonzero_operation_status() {
    let root = TempDir::new().unwrap();
    let expected = chrono_pr::run(&["bad-command".into()]);
    assert_eq!(expected.exit_code, 2);
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    let out = Command::new(env!("CARGO_BIN_EXE_chrono-pr"))
        .current_dir(root.path())
        .arg("bad-command")
        .stdout(writer)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(out.stdout.is_empty());
    let event: Value = serde_json::from_slice(&out.stderr).unwrap();
    assert_eq!(event["event"], "pr.output_publication_failed");
    assert_eq!(event["stream"], "stdout");
    assert_eq!(event["operation_exit_code"], 2);
    assert_eq!(event["output_bytes"], expected.stdout.len());
    assert_eq!(event["published_bytes"], 0);
    assert_eq!(event["native_code"], libc::EPIPE);
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn incomplete_mock_request_does_not_enter_replay_or_ordinary_json() {
    let root = TempDir::new().unwrap();
    let invoke = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_chrono-pr"))
            .current_dir(root.path())
            .args(args)
            .output()
            .unwrap()
    };
    let missing = invoke(&["verify-contribution-queue", "--mock-gh"]);
    assert_eq!(missing.status.code(), Some(1));
    assert!(missing.stdout.is_empty());
    assert!(!missing.stderr.is_empty());
    assert!(!root.path().join("calls.jsonl").exists());
    let ordinary = invoke(&["--help", "--mock-gh", "unused"]);
    assert_eq!(ordinary.status.code(), Some(2));
    let body: Value = serde_json::from_slice(&ordinary.stdout).unwrap();
    assert_eq!(body["schema"], "chrono-pr-result/v3");
    assert_eq!(body["command_exit_code"], 2);
    assert!(!root.path().join("unused").exists());
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn parse_and_setup_failures_preserve_the_selected_protocol() {
    let h = Host::new(vec![]);
    h.write_config(json!({}));
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_chrono-pr"))
            .current_dir(h.root.path())
            .env_clear()
            .env("PATH", h.root.path())
            .args(args)
            .output()
            .unwrap()
    };
    let unavailable = run(&[
        "pr-watch",
        "--pr",
        "42",
        "--head-sha",
        HEAD,
        "--protected-receipt",
    ]);
    assert_eq!(unavailable.status.code(), Some(69), "{unavailable:?}");
    assert_eq!(unavailable.stdout, format!("PR_WATCH_RESULT pr=42 outcome=query-unavailable step=setup attempts=0 head_sha={HEAD}\n").as_bytes());
    assert!(unavailable.stderr.is_empty());
    for (command, schema) in [
        ("pr-status", "chrono-pr-result/v3"),
        ("run-watch", "chrono-run-result/v1"),
    ] {
        let out = run(&[command, "--bad"]);
        assert_eq!(out.status.code(), Some(2));
        let body: Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(body["schema"], schema);
        assert_eq!(body["command_exit_code"], 2);
        assert_eq!(body["outcome"], "unknown");
        assert!(body["error"].is_string());
        assert_eq!(body["receipts"], json!([]));
    }
    assert!(h.calls().is_empty());
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn reminder_list_distinguishes_absence_bad_arguments_and_broken_storage() {
    let h = Host::new(vec![]);
    let db = h.root.path().join(".chrono-harness/pr-reminders.sqlite3");
    let run = |args: &[&str], code| {
        let result = Command::new(env!("CARGO_BIN_EXE_chrono-pr"))
            .current_dir(h.root.path())
            .arg("pr-reminders")
            .args(args)
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(code));
        assert!(result.stderr.is_empty());
        let v: Value = serde_json::from_slice(&result.stdout).unwrap();
        assert_eq!(v["schema"], "chrono-pr-reminders/v1");
        v
    };
    assert_eq!(run(&[], 0)["pull_requests"], json!([]));
    assert!(!db.exists());
    for args in [
        vec!["--host-root"],
        vec!["--other", "."],
        vec!["--host-root", ".", "extra"],
    ] {
        let error = run(&args, 2);
        assert_eq!(
            error["error"],
            "usage: chrono-pr pr-reminders [--host-root ROOT]"
        );
        assert!(error.get("pull_requests").is_none());
    }
    fs::write(&db, b"not a database").unwrap();
    let broken = run(&["--host-root", "."], 2);
    assert!(broken["error"].is_string() && broken.get("pull_requests").is_none());
    assert_eq!(fs::read(db).unwrap(), b"not a database");
    assert!(h.calls().is_empty());
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn reminder_store_rejects_a_symlink_to_another_file() {
    let h = Host::new(vec![]);
    let file = h.root.path().join("untouched");
    fs::write(&file, b"kept").unwrap();
    std::os::unix::fs::symlink(
        &file,
        h.root.path().join(".chrono-harness/pr-reminders.sqlite3"),
    )
    .unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_chrono-pr"))
        .current_dir(h.root.path())
        .arg("pr-reminders")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    let body: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(
        body["error"],
        "reminder storage must belong to this checkout"
    );
    assert_eq!(fs::read(file).unwrap(), b"kept");
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn failed_reminder_update_preserves_creation_and_readback() {
    let h = Host::new(vec![
        resolve(),
        list(json!([])),
        json!({"prefix":["pr","create"],"stdout":"https://github.com/example/host/pull/42\n"}),
        api(snapshot()),
    ]);
    let path = h.root.path().join(".chrono-harness/pr-reminders.sqlite3");
    fs::write(&path, b"broken").unwrap();
    let (code, result) = h.run(&open_args());
    assert_eq!(code, 0, "{result}");
    assert_eq!(result["pr"], 42);
    assert_eq!(result["observed_head"], HEAD);
    assert!(result["reminder_error"].is_string());
    assert!(result["error"].is_null());
    assert_eq!(h.calls().len(), 4);
    assert_eq!(fs::read(path).unwrap(), b"broken");
}

#[cfg(not(verus_keep_ghost))]
fn config_value(host: &Host) -> Value {
    serde_json::from_slice(&fs::read(host.root.path().join(".chrono-harness/pr.json")).unwrap())
        .unwrap()
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn config_limit_rejects_one_extra_byte_even_after_a_complete_document() {
    let host = Host::new(vec![api(snapshot()), api(snapshot())]);
    let path = host.root.path().join(".chrono-harness/pr.json");
    let mut bytes = fs::read(&path).unwrap();
    bytes.resize(1_048_576, b' ');
    fs::write(&path, &bytes).unwrap();
    assert_eq!(host.status().0, 0);
    bytes.push(b' ');
    fs::write(&path, &bytes).unwrap();
    let (code, result) = host.status();
    assert_eq!(code, 2);
    assert!(
        result["error"]
            .as_str()
            .unwrap()
            .ends_with("pr.json exceeds byte limit")
    );
    assert_eq!(result["receipts"], json!([]));
    assert_eq!(host.calls().len(), 1);
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn config_path_rejects_escape_and_existing_symlinks_before_gh() {
    let host = Host::new(vec![api(snapshot())]);
    let root = host.root.path();
    std::os::unix::fs::symlink(".chrono-harness", root.join("alias")).unwrap();
    for (path, error) in [
        ("alias/pr.json", "must not contain symlinks"),
        (
            "./.chrono-harness/pr.json",
            "config must be relative to the host",
        ),
        (
            ".chrono-harness/../.chrono-harness/pr.json",
            "config must be relative to the host",
        ),
    ] {
        let (code, result) = host.run(&[
            "pr-status",
            "--pr",
            "42",
            "--head-sha",
            HEAD,
            "--config",
            path,
        ]);
        assert_eq!(code, 2, "{path}");
        assert!(
            result["error"].as_str().unwrap().ends_with(error),
            "{result}"
        );
        assert_eq!(result["receipts"], json!([]));
    }
    assert!(host.calls().is_empty());
    assert_eq!(
        host.run(&[
            "pr-status",
            "--pr",
            "42",
            "--head-sha",
            HEAD,
            "--config",
            ".chrono-harness/pr.json"
        ])
        .0,
        0
    );
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn configuration_reports_identity_before_fields_and_before_resolution() {
    let host = Host::new(vec![]);
    let original = config_value(&host);
    let mut bad = original.clone();
    bad["schema"] = json!("chrono-pr-config/v2");
    bad["gh"] = json!("");
    host.write_config(bad);
    assert_eq!(
        host.status().1["error"],
        "invalid config schema or owner/repository"
    );
    for (key, value) in [
        ("gh", json!("bad\0exe")),
        ("gh_app", json!("")),
        ("base", json!("bad..base")),
        ("required_checks", json!(["check", "check"])),
        ("required_checks", json!([" \t"])),
        ("required_checks", json!(["x\ny"])),
        ("watch_timeout_seconds", json!(86401)),
        ("output_limit_bytes", json!(4095)),
        ("api_timeout_seconds", json!(3601)),
    ] {
        let mut bad = original.clone();
        bad[key] = value;
        host.write_config(bad);
        let (code, result) = host.status();
        assert_eq!(code, 2, "{key}");
        assert_eq!(
            result["error"], "invalid PR config: branch, tool, checks or resource bounds",
            "{key}"
        );
        assert_eq!(result["receipts"], json!([]));
    }
    assert!(host.calls().is_empty());
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn helper_output_requires_a_complete_successful_graphic_line() {
    for (reply, exit, expected) in [
        ("synthetic-helper-token\r\n", 0, "repository"),
        ("synthetic-helper-token", 1, "fallback"),
        ("synthetic-helper-token extra\n", 0, "fallback"),
        ("two\nlines", 0, "fallback"),
        ("é", 0, "fallback"),
        ("\r\n", 0, "fallback"),
    ] {
        let mut read = api(snapshot());
        read["credential"] = json!(expected);
        read["client_env"] = json!(true);
        let helper = json!({"prefix":["token","--auto"],"stdin":"","stdout":reply,"exit":exit,
            "credential":"fallback","client_env":true,"stderr":"synthetic-helper-diagnostic"});
        let host = Host::new(vec![helper, read]);
        let mut config = config_value(&host);
        config["gh_app"] = config["gh"].clone();
        host.write_config(config);
        let out = Command::new(env!("CARGO_BIN_EXE_chrono-pr"))
            .env_clear()
            .env("PATH", host.root.path())
            .env("GH_TOKEN", "synthetic-inherited-token")
            .env("GITHUB_TOKEN", "synthetic-repository-token")
            .env("GH_HOST", "unrelated.example")
            .env("GH_PROMPT_DISABLED", "0")
            .env("GH_PAGER", "bad")
            .env("NO_COLOR", "0")
            .env("UNRELATED_MARKER", "ignored")
            .args(["pr-status", "--pr", "42", "--head-sha", HEAD, "--host-root"])
            .arg(host.root.path())
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(0));
        assert!(out.stderr.is_empty());
        let json: Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(json["receipts"].as_array().unwrap().len(), 1);
        assert!(!json.to_string().contains("synthetic-"));
        let calls = host.calls();
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[0]["args"], json!(["token", "--auto"]));
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn message_consumes_just_one_crlf_separator_and_preserves_the_remaining_bytes() {
    for (text, expected) in [
        ("T\r\n\r\nB", "B"),
        ("T\n\r\n\r\nB\n", "\r\nB\n"),
        ("T\r\n\rB", "\rB"),
        ("T\nB\r\n", "B\r\n"),
        ("T", ""),
    ] {
        let h = Host::new(vec![
            resolve(),
            list(json!([])),
            json!({"prefix":["pr","create"],"stdout":"https://github.com/example/host/pull/42\n"}),
            api(snapshot()),
        ]);
        fs::write(h.root.path().join("message.md"), text).unwrap();
        let (code, _) = h.run(&[
            "pr-open",
            "--head",
            "integration/change",
            "--resolve-head",
            "--message-file",
            "message.md",
        ]);
        assert_eq!(code, 0);
        let calls = h.calls();
        assert_eq!(calls.len(), 4);
        assert_eq!(calls[2]["stdin"], expected);
        assert!(
            calls[2]["args"]
                .as_array()
                .unwrap()
                .windows(2)
                .any(|a| a == [json!("--title"), json!("T")])
        );
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn oversized_body_is_not_truncated_into_a_create_request() {
    let host = Host::new(vec![
        resolve(),
        list(json!([])),
        json!({"prefix":["pr","create"],"stdout":"https://github.com/example/host/pull/42\n"}),
        api(snapshot()),
    ]);
    let mut config = config_value(&host);
    config["output_limit_bytes"] = json!(4096);
    host.write_config(config);
    fs::write(host.root.path().join("body.md"), vec![b'x'; 4097]).unwrap();
    let (code, result) = host.run(&open_args());
    assert!(host.calls().is_empty());
    assert_eq!(result["receipts"], json!([]));
    assert_eq!(code, 2);
    assert!(
        result["error"]
            .as_str()
            .unwrap()
            .ends_with("body.md exceeds byte limit")
    );
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn watch_timeout_overrides_are_parsed_in_order_before_config_validation() {
    let host = Host::new(vec![api(snapshot())]);
    let mut config = config_value(&host);
    config["required_checks"] = json!([]);
    host.write_config(config);
    for (watch, api, message) in [
        ("bad", "bad", "invalid watch timeout"),
        ("60", "bad", "invalid API timeout"),
        (
            "60",
            "5",
            "invalid PR config: branch, tool, checks or resource bounds",
        ),
    ] {
        let (code, result) = host.run(&[
            "pr-watch",
            "--pr",
            "42",
            "--head-sha",
            HEAD,
            "--timeout-seconds",
            watch,
            "--api-timeout-seconds",
            api,
        ]);
        assert_eq!(code, 2, "{result}");
        assert_eq!(result["error"], message);
        assert_eq!(result["receipts"], json!([]));
    }
    assert!(host.calls().is_empty());
}

#[cfg(not(verus_keep_ghost))]
fn bootstrap(steps: Vec<Value>, changes: Value) -> Host {
    let host = Host::new(steps);
    register_pr_policy(&host);
    let path = host.root.path().join(".chrono-harness/pr-policy.json");
    let mut policy: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    for (key, value) in changes.as_object().unwrap() {
        if value.is_null() {
            policy.as_object_mut().unwrap().remove(key);
        } else {
            policy[key] = value.clone();
        }
    }
    fs::write(path, policy.to_string()).unwrap();
    host
}

#[cfg(not(verus_keep_ghost))]
fn origin_query(url: &str) -> Value {
    json!({"prefix":["config","--get"],"stdin":"","stdout":url,"credential":"native","local_env":true})
}

#[cfg(not(verus_keep_ghost))]
fn head_query(refs: &str) -> Value {
    json!({"prefix":["ls-remote","--symref"],"stdin":"","stdout":refs,"credential":"native","local_env":true})
}

#[cfg(not(verus_keep_ghost))]
fn bootstrap_failure(host: &Host, expected: &str, count: usize) {
    assert_eq!(bootstrap_error(host, count), expected);
}

// For a fast producer the signal can race with exit. A Darwin denial that
// was not resolved by an immediate reap must follow the original error.
#[cfg(not(verus_keep_ghost))]
fn fast_overflow(error: &str, primary: &str) {
    if error != primary {
        assert!(cfg!(target_os = "macos"), "{error}");
        let denied = std::io::Error::from_raw_os_error(libc::EPERM);
        assert_eq!(error, format!("{primary}; cancel process group: {denied}"));
    }
}

#[cfg(not(verus_keep_ghost))]
fn bootstrap_error(host: &Host, count: usize) -> String {
    let (code, result) = host.run(&open_args());
    assert_eq!(code, 2, "{result}");
    assert_eq!(result["command_exit_code"], 2);
    assert_eq!(result["outcome"], "unknown");
    assert!(!result.to_string().contains("private-marker"));
    assert!(!result.to_string().contains("private diagnostic"));
    assert_eq!(result["receipts"], json!([]));
    assert!(!host.root.path().join(".chrono-harness/pr.json").exists());
    let calls = host.calls();
    assert_eq!(calls.len(), count);
    for (call, argv) in calls.iter().zip([
        json!(["config", "--get", "remote.origin.url"]),
        json!(["ls-remote", "--symref", "origin", "HEAD"]),
    ]) {
        assert_eq!(call, &json!({"args":argv,"stdin":""}));
    }
    result["error"].as_str().unwrap().to_owned()
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn bootstrap_policy_errors_precede_git_and_keep_json() {
    for key in ["repository", "base"] {
        let h = bootstrap(vec![], json!({(key):"forced","api_timeout_seconds":0}));
        bootstrap_failure(
            &h,
            "pr-policy.json must leave repository and base to the origin binding",
            0,
        );
    }
    for timeout in [json!(0), json!(3601), json!("5"), Value::Null] {
        let h = bootstrap(vec![], json!({"api_timeout_seconds":timeout}));
        bootstrap_failure(&h, "invalid pr-policy.json API timeout", 0);
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn bootstrap_rejects_unbound_origins_before_reading_the_event() {
    for url in [
        "ftp://github.com/example/host",
        "https://github.com@elsewhere/example/host.git",
        "github.com:no-owner",
        "git@github.com:example/host/extra",
    ] {
        let h = bootstrap(vec![origin_query(url)], json!({"api_timeout_seconds":3600}));
        fs::write(h.root.path().join("event.json"), "{").unwrap();
        bootstrap_failure(&h, "origin must identify a GitHub owner/repository", 1);
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn bootstrap_event_and_symref_choose_the_first_error() {
    let origin = origin_query("ssh://git@GITHUB.com:22/example/host.git/\n");
    let malformed = bootstrap(vec![origin.clone()], json!({}));
    fs::write(malformed.root.path().join("event.json"), "{").unwrap();
    let (code, result) = malformed.run(&open_args());
    assert_eq!(code, 2);
    assert!(
        result["error"]
            .as_str()
            .unwrap()
            .starts_with("GitHub event:"),
        "{result}"
    );
    assert_eq!(malformed.calls().len(), 1);
    assert!(
        !malformed
            .root
            .path()
            .join(".chrono-harness/pr.json")
            .exists()
    );
    for (refs, error) in [
        (
            "ref: refs/heads/bad..name\tHEAD\nref: refs/heads/dev\tHEAD\n",
            "origin does not advertise a valid default branch",
        ),
        (
            "ref: refs/heads/dev\tHEAD\nref: refs/heads/dev\tHEAD\n",
            "origin advertises more than one default branch",
        ),
        (
            "ref: refs/tags/dev\tHEAD\nref: refs/heads/dev\tOTHER\n",
            "origin does not advertise a valid default branch",
        ),
    ] {
        let h = bootstrap(
            vec![origin.clone(), head_query(refs)],
            json!({"required_checks":false}),
        );
        fs::write(
            h.root.path().join("event.json"),
            r#"{"repository":{"full_name":"example/host","default_branch":"bad..ref"}}"#,
        )
        .unwrap();
        bootstrap_failure(&h, error, 2);
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn bootstrap_rejects_git_failures_without_exposing_diagnostics() {
    for (extra, suffix) in [
        (
            json!({"exit":9,"bad_bytes":true}),
            " failed (exit Some(9), signal None)",
        ),
        (
            json!({"signal":"TERM"}),
            " failed (exit None, signal Some(15))",
        ),
        (json!({"bad_bytes":true}), ": output is not UTF-8"),
    ] {
        let mut step = origin_query("https://private-marker@github.com/example/host");
        step["stderr"] = json!("private diagnostic");
        step.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        let h = bootstrap(vec![step], json!({}));
        bootstrap_failure(
            &h,
            &format!("git config --get remote.origin.url{suffix}"),
            1,
        );
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn bootstrap_checks_all_scopes_before_publication() {
    for (scoped, error) in [
        (
            json!({"other/host":["\t"]}),
            "pr-policy.json: invalid check for other/host",
        ),
        (
            json!({"A/repo":[],"a/Repo":[]}),
            "pr-policy.json: invalid or duplicate repository a/Repo",
        ),
        (
            json!({"bad":[""]}),
            "pr-policy.json: invalid or duplicate repository bad",
        ),
        (
            json!({"example/host":["a\nb"]}),
            "pr-policy.json: invalid check for example/host",
        ),
    ] {
        let h = bootstrap(
            vec![
                origin_query("git://github.com/example/host"),
                head_query("ref: refs/heads/dev\tHEAD\n"),
            ],
            json!({"additional_required_checks_by_repository":scoped}),
        );
        bootstrap_failure(&h, error, 2);
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn bootstrap_keeps_and_revalidates_a_competing_config() {
    let mut step = head_query("ref: refs/heads/dev\tHEAD\n");
    step["config_winner"] = json!(true);
    let h = bootstrap(
        vec![origin_query("http://github.com/example/host"), step],
        json!({}),
    );
    let (code, result) = h.run(&open_args());
    assert_eq!(code, 2, "{result}");
    assert!(
        result["error"].as_str().unwrap().contains("missing field"),
        "{result}"
    );
    assert_eq!(
        fs::read(h.root.path().join(".chrono-harness/pr.json")).unwrap(),
        b"{}"
    );
    assert_eq!(h.calls().len(), 2);
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn bootstrap_checks_git_and_generated_byte_limits_separately() {
    let limit = 1048576;
    let mut step = origin_query(&"x".repeat(limit + 1));
    step["exit"] = json!(9);
    let expected = "git config --get remote.origin.url: gh output limit exceeded";
    let fast = bootstrap(vec![step.clone()], json!({}));
    fast_overflow(&bootstrap_error(&fast, 1), expected);

    // Keep the writer live after flushing, so cancellation must kill it.
    step["sleep_ms"] = json!(6000);
    let overflow = bootstrap(vec![step], json!({}));
    bootstrap_failure(&overflow, expected, 1);

    let steps = || {
        vec![
            origin_query("https://github.com/example/host"),
            head_query("ref: refs/heads/dev\tHEAD\n"),
        ]
    };
    let invalid = bootstrap(steps(), json!({"watch_timeout_seconds":0}));
    bootstrap_failure(
        &invalid,
        "invalid PR config: branch, tool, checks or resource bounds",
        2,
    );
    let generated = bootstrap(
        steps(),
        json!({"additional_required_checks_by_repository":null}),
    );
    let policy = generated.root.path().join(".chrono-harness/pr-policy.json");
    let mut bytes = fs::read(&policy).unwrap();
    bytes.pop();
    let mut prefix = String::from_utf8(bytes).unwrap();
    prefix.push_str(",\"pad\":\"");
    prefix.push_str(&"x".repeat(limit - prefix.len() - 2));
    prefix.push_str("\"}");
    fs::write(policy, prefix).unwrap();
    bootstrap_failure(&generated, "generated PR config exceeds byte limit", 2);
}

#[cfg(not(verus_keep_ghost))]
fn run_origin(h: &Host) -> (i32, Value) {
    let args = open_args();
    let root = h.root.path();
    let out = Command::new(env!("CARGO_BIN_EXE_chrono-pr"))
        .current_dir("/")
        .env_clear()
        .env("PATH", root)
        .env("HOME", "synthetic-home")
        .env("GH_TOKEN", "synthetic-helper-token")
        .env("GITHUB_TOKEN", "synthetic-repository-token")
        .env("SSH_AUTH_SOCK", "synthetic-socket")
        .env("UNRELATED_MARKER", "synthetic")
        .args(&args)
        .arg("--host-root")
        .arg(root)
        .output()
        .unwrap();
    Host::json_output(&args, out)
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn origin_program_receives_only_path_and_the_registered_relative_context() {
    let line = origin_line("integration/change");
    let body = "review\r\n\nlast line without a newline";
    for (program, ending) in [("origin-printer", "\r\n"), ("./origin-printer", "")] {
        let h = Host::new(vec![]);
        let root = h.root.path();
        std::os::unix::fs::symlink(
            env!("CARGO_BIN_EXE_chrono-pr-test-gh"),
            root.join("origin-printer"),
        )
        .unwrap();
        fs::create_dir_all(root.join(ORIGIN_CONTEXT).parent().unwrap()).unwrap();
        fs::write(root.join(ORIGIN_CONTEXT), b"local context").unwrap();
        fs::write(root.join("body.md"), body).unwrap();
        let stdout = format!("{line}{ending}");
        let steps = [
            resolve(),
            list(json!([])),
            json!({"prefix":["worktree-origin","--context"], "stdin":"", "stdout":stdout,
                "stderr":"local note", "origin_path":root,"credential":"native"}),
            json!({"prefix":["pr","create"],"stdin":format!("{line}\n\n{body}"),
                "stdout":"https://github.com/example/host/pull/42\n"}),
            api(snapshot()),
        ];
        fs::write(root.join("steps.json"), serde_json::to_vec(&steps).unwrap()).unwrap();
        h.worktree_origin(program, ORIGIN_CONTEXT);
        let (code, result) = run_origin(&h);
        assert_eq!(code, 0, "{result}");
        assert_eq!(result["outcome"], "opened");
        let calls = h.calls();
        assert_eq!(calls.len(), 5);
        assert_eq!(
            calls[2],
            json!({"args":["worktree-origin","--context",ORIGIN_CONTEXT],"stdin":""})
        );
        assert_eq!(calls[3]["stdin"], format!("{line}\n\n{body}"));
        let receipt = &result["receipts"][2];
        let argv = receipt["argv"].as_array().unwrap();
        assert_eq!(
            fs::canonicalize(argv[0].as_str().unwrap()).unwrap(),
            fs::canonicalize(root.join("origin-printer")).unwrap()
        );
        assert_eq!(
            argv[1..],
            [
                json!("worktree-origin"),
                json!("--context"),
                json!(ORIGIN_CONTEXT)
            ]
        );
        assert_eq!(receipt["exit_code"], 0);
        assert_eq!(receipt["stdout_bytes"], json!(stdout.as_bytes()));
        assert_eq!(receipt["stderr_bytes"], json!(b"local note"));
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn bad_origin_settings_stop_before_launch_but_not_reuse() {
    for (program, context) in [
        (" ", ORIGIN_CONTEXT),
        ("bad\0program", ORIGIN_CONTEXT),
        ("./absent", "  "),
        ("./absent", "path\0tail"),
    ] {
        let h = Host::new(vec![resolve(), list(json!([]))]);
        h.worktree_origin(program, context);
        let (code, result) = run_origin(&h);
        assert_eq!(code, 2, "{result}");
        assert_eq!(
            result["error"],
            "worktree_origin requires a program and a context path"
        );
        assert_eq!(result["receipts"].as_array().unwrap().len(), 2);
        assert_eq!(h.calls().len(), 2);
    }
    let reuse = Host::new(vec![
        resolve(),
        list(json!([{"number":42}])),
        api(snapshot()),
    ]);
    reuse.worktree_origin(" ", "");
    let (code, result) = run_origin(&reuse);
    assert_eq!(code, 0, "{result}");
    assert_eq!(result["outcome"], "existing");
    assert_eq!(reuse.calls().len(), 3);
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn origin_rejects_bad_envelopes_and_preserves_raw_bytes() {
    let line = origin_line("integration/change");
    for (text, bad_bytes) in [
        (line.replace("/v1 ", "/v2 "), false),
        (line.replace(" -->", "-->"), false),
        (line.replace(" {", "  {"), false),
        (line.replace("{", "{\r"), false),
        (line.replace("2026", "<2026"), false),
        (line.replace("2026", "2026>"), false),
        (line.replace("2026", "2026\n"), false),
        (format!("{line}\n\n"), false),
        (line.clone(), true),
    ] {
        let h = Host::new(vec![
            resolve(),
            list(json!([])),
            json!({"prefix":["worktree-origin","--context"],"stdout":text,"bad_bytes":bad_bytes}),
        ]);
        h.worktree_origin(env!("CARGO_BIN_EXE_chrono-pr-test-gh"), ORIGIN_CONTEXT);
        let (code, result) = run_origin(&h);
        assert_eq!(code, 2, "{result}");
        assert_eq!(result["outcome"], "unknown");
        assert_eq!(
            result["error"],
            "invalid worktree origin header; see original receipt"
        );
        assert_eq!(h.calls().len(), 3);
        let mut expected = Vec::new();
        if bad_bytes {
            expected.push(0xff);
        }
        expected.extend_from_slice(text.as_bytes());
        assert_eq!(result["receipts"][2]["stdout_bytes"], json!(expected));
    }
}

#[test]
#[cfg(not(verus_keep_ghost))]
fn origin_failure_precedes_valid_output_and_never_creates() {
    let line = origin_line("integration/change");
    for (settings, diagnostic) in [
        (json!({"exit":9}), "worktree origin process exited 9"),
        (
            json!({"signal":"TERM"}),
            "worktree origin process terminated by signal 15",
        ),
        (
            json!({"sleep_ms":1800}),
            "worktree origin process: process timed out",
        ),
        (
            json!({"stderr":"x".repeat(4097), "sleep_ms":1800}),
            "worktree origin process: gh output limit exceeded",
        ),
        (
            json!({"stderr":"x".repeat(4097)}),
            "worktree origin process: gh output limit exceeded",
        ),
    ] {
        let mut step = json!({"prefix":["worktree-origin","--context"], "stdout":line,"stderr":"producer note"});
        step.as_object_mut()
            .unwrap()
            .extend(settings.as_object().unwrap().clone());
        let h = Host::new(vec![resolve(), list(json!([])), step]);
        let mut config: Value = serde_json::from_slice(
            &fs::read(h.root.path().join(".chrono-harness/pr.json")).unwrap(),
        )
        .unwrap();
        config["api_timeout_seconds"] = json!(1);
        config["output_limit_bytes"] = json!(4096);
        h.write_config(config);
        h.worktree_origin(env!("CARGO_BIN_EXE_chrono-pr-test-gh"), ORIGIN_CONTEXT);
        let (code, result) = run_origin(&h);
        assert_eq!(code, 2, "{result}");
        assert_eq!(result["outcome"], "unknown");
        assert!(result["pr"].is_null());
        assert_eq!(h.calls().len(), 3);
        let receipts = result["receipts"].as_array().unwrap();
        assert_eq!(receipts.len(), 3);
        let receipt = &receipts[2];
        if settings.get("stderr").is_some() {
            assert_eq!(receipt["stderr_bytes"], json!(vec![b'x'; 4096]));
            assert_eq!(receipt["timed_out"], false);
            let failure = receipt["failure"].as_str().unwrap();
            assert_eq!(
                result["error"],
                format!("worktree origin process: {failure}; see original receipt")
            );
            if settings.get("sleep_ms").is_some() || receipt["exit_signal"] == libc::SIGKILL {
                assert_eq!(receipt["exit_signal"], libc::SIGKILL);
                assert!(receipt["exit_code"].is_null());
                assert_eq!(failure, "gh output limit exceeded");
            } else {
                assert_eq!(receipt["exit_code"], 0);
                assert!(receipt["exit_signal"].is_null());
                fast_overflow(failure, "gh output limit exceeded");
            }
        } else {
            assert_eq!(
                result["error"],
                format!("{diagnostic}; see original receipt")
            );
            assert_eq!(receipt["stdout_bytes"], json!(line.as_bytes()));
            assert_eq!(receipt["stderr_bytes"], json!(b"producer note"));
            if settings.get("exit").is_some() {
                assert_eq!(receipt["exit_code"], 9);
            }
            if settings.get("signal").is_some() {
                assert_eq!(receipt["exit_signal"], 15);
            }
            if settings.get("sleep_ms").is_some() {
                assert_eq!(receipt["failure"], "process timed out");
            }
        }
    }
}
