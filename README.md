# chrono-harness-pr

[简体中文](README.zh-CN.md) · [Development guide](.chrono-harness/USAGE.md) · [Product SPEC](spec/catalog.json)

Use `chrono-pr` with GitHub CLI to open pull requests, check a specific commit and wait for CI. PR operations show other local reminders automatically.

<a id="安装与更新"></a>

## Install or update

In this repository, follow the [development setup](.chrono-harness/USAGE.md). Each `mise run harness-setup` selects the latest public stable release of `chrono-pr` by default. Run the examples below with `mise exec --` before `chrono-pr` to use that selection, for example `mise exec -- chrono-pr --help`.

For a standalone installation, choose a fixed [release](https://github.com/chrono-harness/chrono-harness-pr/releases). Download `chrono-pr-macos-aarch64` or `chrono-pr-linux-x86_64` and that release's `SHA256SUMS`. Compare the binary's SHA-256 to the listed digest. Install it outside the worktree as executable `chrono-pr`. To upgrade or roll back, verify and replace the executable from the chosen tag. Use your existing `gh` login.

Run `chrono-pr --help`. Set `CHRONO_CLI_LOCALE=zh-CN` for Chinese help, contribution queue guidance, reminders and watch diagnostics. English is the default for absent or unrecognized settings. JSON and external errors retain their original text.

<a id="配置与使用"></a>

## Configure and check a commit

In `.chrono-harness/pr.json`, specify the repository, base, check names and limits. Use `--host-root` for a different worktree or `--config` for a file under it. Replace the example repository, branch and checks with those required by your host.

```json
{
  "schema": "chrono-pr-config/v3",
  "repository": "chrono-harness/chrono-harness-runner",
  "base": "main",
  "gh": "gh",
  "required_checks": ["check"],
  "api_timeout_seconds": 60,
  "watch_timeout_seconds": 3600,
  "output_limit_bytes": 1048576
}
```

Hosts with `.chrono-harness/pr-policy.json` may ignore the local default config. If it is missing, the first `pr-open` reads the policy, binds the GitHub repository from Git's `origin` and derives the default branch from a matching Actions event or remote HEAD. Generated config retains common and repository-specific checks and worktree origin settings. Opening and readback then proceed normally. Explicit and existing config files still undergo normal validation.

Start with `pr-status`. Replace 42 with the PR number and set `head_sha` to its full expected commit. Use the following examples individually. From v0.3.0 remove any event pipe or input redirection. Watches ignore stdin. Chrono PR permanently prohibits Webhooks, including third-party relays and GitHub App subscriptions. A host needs outbound access to GitHub via `gh` and no public address or inbound port.

```sh
chrono-pr pr-merge-watch --pr 42 --head-sha "$head_sha"
chrono-pr pr-open --head my-branch --head-sha "$head_sha" --title "$title" --body-file body.md
chrono-pr pr-open --head my-branch --resolve-head --message-file message.md
chrono-pr pr-status --pr 42 --head-sha "$head_sha"
chrono-pr pr-status --pr 42 --head-sha "$head_sha" --base integration/topic
chrono-pr pr-watch --pr 42 --head-sha "$head_sha" --run "$run_id"
chrono-pr contribution-queue --repo ORGANIZATION/REPOSITORY
chrono-pr contribution-queue --repo ORGANIZATION/REPOSITORY --pr 42
chrono-pr pr-watch --pr 42 --head-sha "$head_sha"
chrono-pr pr-watch --pr 42 --head-sha "$head_sha" --until-terminal
chrono-pr pr-watch --pr 42 --head-sha "$head_sha" --protected-receipt --base dev
```

`pr-status --base BRANCH` binds a different target for one query. First confirm that the configured check list applies. A different base yields unknown (2), a changed head stale (4). Omit the option to use the configured base.

### Open or reuse a PR

Use `--draft` for a draft. A matching open PR is reused. For a same-name fork, `--head OWNER:BRANCH` resolves the source branch and commit in the fork and looks up, creates and reads the PR in the target repository.

`--message-file FILE` takes the first line as the title. An optional blank line separates the body. Further blank lines and line endings are submitted byte for byte. With `--resolve-head`, the first remote branch read pins the commit.

Optional `gh_app` names a credential program. Before creation, `token --auto` requests app credentials. Other GitHub calls refresh credentials if `GITHUB_TOKEN` is present. The new credential takes priority, falling back to GitHub CLI's repository token or local authentication if unavailable. Credential and GitHub calls share the command deadline.

`pr-open --watch-receipt` immediately prints the new or reused number. Drafts stop there. Ready PRs wait for GitHub checks directly and report `PR_WATCH_RESULT` using live required checks from the protected branch. Opening and waiting share the selected repository, base and head.

For CI provenance, register a `chrono-ci` supporting `worktree-origin` and the local check context in `.chrono-harness/pr.json`.

```json
{
  "worktree_origin": {
    "program": "chrono-ci",
    "context": ".chrono-harness/state/local/context.json"
  }
}
```

Only creation runs `PROGRAM worktree-origin --context PATH` at the worktree root. Relative paths resolve there and bare programs use PATH. The program inherits only PATH and uses `api_timeout_seconds` and `output_limit_bytes`. The reported branch must match the branch part of `--head`. Both message inputs prepend the origin line and one blank line, preserving the body and final agent record. A launch failure, failed exit or invalid output stops creation before the GitHub creation call and yields unknown. JSON retains original receipts for started processes. Reuse skips the program. Omitting this field leaves the body unchanged.

### Interpret the result

Remote PR commands normally emit `chrono-pr-result/v3` JSON with commits, checks, merge identity and child receipts containing argv, status and bounded output bytes. A signal sets `exit_signal` and leaves `exit_code` null. A `reminder_error` means local update failed. The remote observation is still usable.

| Exit | Meaning | Next step |
| --- | --- | --- |
| 0 | Operation succeeded | Check whether the result confirms opening, checks or a merge. |
| 1 | Failed check, closed PR or conflict | Inspect checks and mergeability. |
| 2 | Error or unknown | Keep receipts and recheck the same object. |
| 3 | Pending or changed | Check remaining jobs or base changes. |
| 4 | Stale head | Verify the new commit before acting. |

With explicit `--auto-merge`, the tool verifies the open PR and head. For a non-draft it preserves a check failure and exits 1. While pending, it requests queuing for the pinned head only if target protection covers all registered checks. Incomplete protection stays pending. An unreadable policy yields unknown. Only passing checks allow immediate merge. `auto_merge_requested: true` records a successful request. Confirm actual merge from GitHub.

### Local reminders

At exit `pr-open`, `pr-status`, `pr-watch` and `pr-merge-watch` print up to three other pending numbers from the same repository and worktree on stderr. In `Local PR reminders: #41 #43 #44 ...`, the ellipsis indicates more. With none, output stays silent. Reminders add no remote calls and preserve stdout and exit status. Query GitHub for current state.

Ignore `.chrono-harness/pr-reminders.sqlite3` in Git. Only PRs created by this tool are recorded. A valid creation number is saved before readback, so a failed read can be retried by number. Closed and merged observations remove reminders. PR operations expire records after 30 days. For offline diagnosis `pr-reminders` expires old entries and lists all remaining records. SQLite releases free pages when deletion commits and converts existing databases once on first use. Reclaiming the worktree removes the database. See [report retention](.chrono-harness/USAGE.md).

### Handle conflicts and wait for checks

A confirmed conflict on the pinned head makes `pr-open`, `pr-status` and `pr-watch` return conflict (1) immediately. Opening preserves the number and stops before auto-merge. To evaluate checks anyway, pass `--allow-conflict` on this invocation. For example, `chrono-pr pr-status --pr 42 --head-sha "$head_sha" --allow-conflict` reports checks with `mergeable` still CONFLICTING. Failed checks still exit 1. Watch applies the option to every reread.

`pr-watch` first reads the PR, head, base and merge state. A pending PR is checked again at `watch_interval_seconds` (60 by default, 60 to 3600 seconds). One wait keeps its original deadline. `watch_readbacks` counts additional reads. With a 130-second budget and 60-second interval, at most two more reads fit. Query time also counts.

Read `observed_base`, `observed_head`, `head_repository` and `mergeable` together. A changed head returns stale (4). A changed base with conflict yields conflict. A changed base still computing mergeability yields changed (3) in ordinary mode. Progress can end the default wait. Use `--until-terminal` to wait through pending updates.

Wait expiry sets `watch_deadline_reached`. Query errors and timeouts leave unconfirmed results unknown. If GitHub denies access, verify the current credential and ask the repository owner or App administrator to check installation scope and the permission for the failed operation. For rate limits follow GitHub's reset time. Keep the PR number and original receipts before resuming.

### Protected receipts and merge verification

Required Actions checks triggered by `pull_request` need Actions read access. Chrono PR lists the head's PR runs once per snapshot and checks the run's repository, branch, commit, workflow, suite and attempt. A shared head requires a repository-local reusable workflow with the PR's merge ref and current merge SHA. A dependency pinned to a tag, branch or commit supplies no merge evidence.

Without a merge ref, the source ref and commit must identify a single PR and the matching run must have been created no earlier than PR creation. The run's PR list may be empty for a fork or a merged PR with a recorded merge commit and no potential merge commit. Missing or conflicting evidence yields unknown.

Only the latest matching run of each workflow contributes checks. For completed reruns, Chrono PR also lists jobs once per selected attempt. Both lists use pages of 100 under the existing deadline and output limit. If a workflow supplied a required check for this PR, its latest run must supply that check. A missing job or unfinished rerun keeps the check pending and defers automatic merge even if another workflow reports success under the same name. With a shared head, Chrono PR defers automatic merge even before the first required job appears. Protected receipts also match and recheck App IDs supplied by branch protection. Commit statuses and other Apps need no Actions query.

`--protected-receipt` reads required checks from the protected branch and rechecks the set before success. Override `--repository`, `--base`, `--timeout-seconds` or `--api-timeout-seconds` for this query. The single line `PR_WATCH_RESULT` accompanies exit 0 for success, 1 for failure or conflict, 4 for closure or changed head, 69 for missing evidence, no required checks, and 124 for a wait deadline after pending.

`pr-watch --legacy-receipt` also accepts NEUTRAL and SKIPPED alongside SUCCESS on the expected head. It rechecks the entire protected set. Another head keeps the original deadline and the same read interval. Expiry after pending returns 124.

`pr-merge-watch` reads the same PR at the configured interval while it remains open, even after green checks. A confirmed merge returns 0 with `merge_commit`. Closed unmerged returns 1. A changed pinned `--head-sha` returns 4. Timeout or read failure returns 2 with the cause in JSON. `--no-deadline` removes the overall deadline and keeps the API limit for every read.

On a local merge into GitHub's current default branch, `pr-merge-watch` checks the host repository and the fetch URL of the remote in `.chrono-harness/worktree.json`. A matching registration runs `chrono-worktree sync-default --host-root ROOT` once from the caller checkout. Set `worktree_program` in the PR config to choose another executable. Arguments are passed directly. Set `sync_default_branch` to `false` in the worktree config to opt out. CI (`CI` or `GITHUB_ACTIONS` set to a nonempty value), missing registration, a different repository or base, and unconfirmed merges never trigger sync.

Read `default_branch_sync.status` and `reason` separately from the merge. A successful child returns the worktree report, including any `remote`, `branch`, `target` and `after`. Missing programs, timeouts, nonzero exits and invalid reports yield a sync failure while the confirmed merge still exits 0. The command uses the API timeout and output limit and retains the child receipt. Hosts without this integration keep the existing result.

For the old v0.1.0-alpha.1 preview with v2 configuration and an operation ledger, upgrade to v3, remove `state_directory` and `state_producer` and requery the PR. The old tag retains that preview and its checksums.

<a id="只有-actions-运行编号时等待-pr-检查"></a>

### Wait with only a run ID

For ordinary JSON, use `pr-watch --run ID` from the PR's Actions URL. A terminal first read returns directly. When pending, the run watcher checks repository, run ID, pull_request event, source branch and expected commit. It calls `gh run watch` at most once under the same deadline and checks the original attempt.

After completion it rereads PR requirements once. JSON `run` retains the observation and `outcome` reports the PR verdict. Remaining checks yield pending (3), a changed commit stale (4), mismatch or interruption unknown (2). This mode uses `watch_interval_seconds`, ignores stdin and cannot be combined with `--until-terminal`, either receipt mode or `--interval-seconds`.

<a id="在本地查看-github-actions-运行结果"></a>

### Inspect Actions locally

Use the run ID from Actions and pin the attempt. With Actions read access, inspect the run and its jobs.

```sh
gh run view 46544716462 --attempt 1 -R the-omega-institute/trureturing \
  --json status,conclusion,jobs --jq '{status, conclusion, jobs: [.jobs[] | {name, conclusion}]}'
```

For automation call `chrono-pr run-watch --run ID --head-sha SHA` once. It checks the commit via `gh run view`. Completed runs return after one query. Otherwise `gh run watch` blocks with GitHub CLI polling every `watch_interval_seconds` (default 60). The command retrieves jobs and steps for the first observed attempt.

`chrono-run-result/v1` reports passed (0), failed (1) or stale (4). The overall limit is `watch_timeout_seconds`. Timeout, CLI failure or unconfirmed completion yields unknown (2) with available snapshots and receipts.

### Review contributions and process exits

The contribution queue uses existing GitHub CLI credentials and GitHub.com GET only. Organization members need visibility of all administrators. Full mode puts external issues in triage and excludes administrator submissions. `--pr` restricts the snapshot to one PR. `contribution-queue.v1` separates eligible and waiting PRs. The tool rechecks protection rules, same-head checks, identity and administrators before output. Missing permissions or invalid evidence yield an error snapshot and exit 2.

Each gh invocation gets a private process group. After launcher exit, macOS uses kqueue and Linux uses pidfd to wait for remaining members, even those with closed standard streams. Recheck membership on exit events. Timeout cancels the original group. Unconfirmed group exit yields unknown.

<a id="构建测试与证明"></a>

## Build, test and prove

Follow [setup](.chrono-harness/USAGE.md) for pinned Rust and Verus `0.2026.12.06.d8ac11a`, then run `mise exec -- ./check.sh`. Tests, doubles and proof roots live in `crates/pr`. Build a release binary with `cargo build --release --locked --manifest-path crates/pr/Cargo.toml`.

### Verify contributions offline

Use a verifier build to check another installed version from any directory. Both binaries can travel to a machine without Cargo or networking. A Rust gh double replays 50 historical and 25 boundary cases in a temporary directory. Each pass prints one line and the complete suite exits 0.

```sh
/absolute/path/to/verifier/chrono-pr verify-contribution-queue /absolute/path/to/product/chrono-pr
```

Alternatively build the Rust contract driver from the pinned checkout, then give it the absolute path of an independently installed binary. It embeds the same 75 cases and uses a temporary Rust gh double.

```sh
cargo build --locked --manifest-path crates/pr/Cargo.toml --example contribution-queue-contract
/absolute/path/to/target/debug/examples/contribution-queue-contract /absolute/path/to/chrono-pr
```

The existing Python command also works. Keep `crates/pr/tests/contribution_queue_contract/contract.py` beside `historical.json`. Supply the absolute installed path from any directory. The launcher bundles Linux x86_64 and macOS arm64 verifiers. Offline execution requires CPython 3.7 or later and permission to execute temporary files.

```sh
python3 -I -B /absolute/path/to/contract.py /absolute/path/to/chrono-pr
```

`contract.py` is a Python zipapp. Readable `launcher/__main__.py` selects a Rust extension by interpreter platform and retains argument and platform diagnostics on unsupported systems. Both native verifiers come from [v0.1.31-alpha.335](https://github.com/chrono-harness/chrono-harness-pr/releases/tag/v0.1.31-alpha.335), verified against its SHA256SUMS. Rust reads adjacent history, reports each case and exits 0 after 75 passes. The same program handles `contract.py --mock-gh ...`. It reads `tape.json` in the current directory, appends `calls.jsonl` before sending and `delivered.jsonl` after delivery.

The launcher verifies the interpreter extension SHA-256 before loading the Rust program via CPython's stable ABI. Rust uses the current interpreter's argparse, zipfile, subprocess and exception APIs. It verifies the offline binary digest before passing arguments and processing receipts. Verus checks mode, platform, digest comparison, receipt selection, exception type and chain and exit codes.

Build on each platform with `cargo build --release --locked --manifest-path crates/pr/tests/contribution_queue_contract/launcher/Cargo.toml`. Name outputs `launcher-macos-aarch64.abi3.so` and `launcher-linux-x86_64.abi3.so`. Record their SHA-256 values in `launcher/__main__.py`. Place both extensions, both verified native binaries and `__main__.py` at the root of one stage. Run `python3 -m zipapp --compress STAGE -o contract.py`.

<a id="预览和正式发布"></a>

## Preview and stable releases

[Release configuration](.chrono-harness/release.json) declares the target version, binary and source check. After a passing dev push check, Release builds and runs the program on macOS arm64 and Linux x86_64 and publishes the matching preview tag, two binaries and SHA256SUMS.

For v0.1 to v0.2, supply an existing public preview tag in the `preview` field of `workflow_dispatch`. Before the first plan or publish from a source package, review `.github/release/mise.toml` and run `mise trust .github/release/mise.toml`. Both `.github/release/plan.py` and `.github/release/publish.py` use this pinned recipe.

Run `gh workflow run release.yml --ref dev -f preview="$PREVIEW_TAG"`. The publisher checks the tag's source commit, source CI, version and public asset digests, promotes accepted source to main and releases the original preview assets.

Stable publication updates installation on `component-actions/stable`. Consumers choose versions, platforms and adoption timing, optionally via Dependabot. Public assets cannot be overwritten. Retries check source and assets and resume uploads only for unfinished drafts. Release policy applies only in this repository's GitHub Actions.

Update behavior, acceptance and prerequisites in the implementation PR. From the organization entry repository run `mise exec -- chrono-spec list pr`. [SPEC protocol](https://github.com/chrono-harness/chrono-harness-main/blob/dev/spec/graph.md)
