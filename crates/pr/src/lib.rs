#![allow(unexpected_cfgs)]

#[path = "offline_contract.rs"]
pub mod offline_contract;

#[path = "contribution_queue.rs"]
pub(crate) mod contribution_queue;
#[path = "development_check.rs"]
pub mod development_check;
#[path = "development_command.rs"]
pub mod development_command;
#[cfg(not(verus_keep_ghost))]
mod gh_process;
#[cfg(not(verus_keep_ghost))]
mod notification;
#[cfg(not(verus_keep_ghost))]
mod reminders;
#[path = "run_watch.rs"]
pub(crate) mod run_watch;
#[path = "snapshot.rs"]
pub(crate) mod snapshot;
#[cfg(not(verus_keep_ghost))]
pub mod verified_snapshot;

#[cfg(not(verus_keep_ghost))]
pub struct CliOutput {
    pub exit_code: u8,
    pub stdout: String,
    pub stderr: String,
}
#[cfg(not(verus_keep_ghost))]
use serde::Deserialize;
#[cfg(not(verus_keep_ghost))]
use serde_json::{Value, json};
#[cfg(not(verus_keep_ghost))]
use std::{
    collections::BTreeMap,
    ffi::OsString,
    fs,
    io::Read,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

#[cfg(not(verus_keep_ghost))]
// verus-boundary a1235a80ecf1323e751afc29d2c3b5369d604a766e58851d75c3e93a68a80e7a Read the locale environment variable.
fn chinese() -> bool {
    std::env::var_os("CHRONO_CLI_LOCALE").is_some_and(|value| value == "zh-CN")
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary a66636b5552945a73b5349b33cbdcbb84515385794a7bd2d35e45193bd7087da Render localized usage strings.
fn help() -> String {
    const COMMANDS: &str = "chrono-pr contribution-queue --repo ORGANIZATION/REPOSITORY [--pr NUMBER]\nchrono-pr pr-open --head [OWNER:]BRANCH (--head-sha SHA | --resolve-head) (--title TITLE --body-file FILE | --message-file FILE) [--allow-conflict] [--draft] [--auto-merge] [--watch-receipt] [--base BRANCH] [--repository OWNER/REPO] [--timeout-seconds N] [--api-timeout-seconds N] [--interval-seconds N]\nchrono-pr pr-status --pr NUMBER --head-sha SHA [--allow-conflict] [--base BRANCH]\nchrono-pr pr-watch --pr NUMBER --head-sha SHA [--run ID] [--allow-conflict] [--until-terminal] [--protected-receipt | --legacy-receipt] [--base BRANCH] [--repository OWNER/REPO] [--timeout-seconds N] [--api-timeout-seconds N] [--interval-seconds N]\nchrono-pr pr-merge-watch --pr NUMBER [--head-sha SHA] [--repository OWNER/REPO] [--timeout-seconds N | --no-deadline]\nchrono-pr pr-reminders [--host-root ROOT]\nchrono-pr run-watch --run ID [--head-sha SHA]\n";
    let usage = if chinese() {
        "pr-watch 等待时需从标准输入读取 GitHub JSONL 通知，或使用 --run ID 等待一次 Actions 运行。\n所有远端命令可加 [--host-root ROOT] [--config .chrono-harness/pr.json]\nJSON 结果的退出码为 0 完成、1 失败或关闭或冲突、2 未知或错误、3 待定或变化、4 提交已更新。\n"
    } else {
        "Pending pr-watch needs a GitHub JSONL event stream on stdin or --run ID for one Actions run.\nAll remote commands: [--host-root ROOT] [--config .chrono-harness/pr.json]\nResults: JSON; exits 0 complete, 1 failed/closed/conflict, 2 unknown/error, 3 pending/changed, 4 stale.\n"
    };
    format!("{COMMANDS}{usage}CHRONO_CLI_LOCALE=en|zh-CN\n")
}

#[cfg(not(verus_keep_ghost))]
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Config {
    schema: String,
    repository: String,
    base: String,
    gh: String,
    gh_app: Option<String>,
    worktree_origin: Option<WorktreeOriginConfig>,
    worktree_program: Option<String>,
    required_checks: Vec<String>,
    api_timeout_seconds: u64,
    watch_timeout_seconds: u64,
    watch_interval_seconds: Option<u64>,
    output_limit_bytes: usize,
}

#[cfg(not(verus_keep_ghost))]
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WorktreeOriginConfig {
    program: String,
    context: String,
}

#[cfg(not(verus_keep_ghost))]
impl Config {
    // verus-boundary 592c7f7950350de2915d8a23d21c23901d4f0074e61efa1375e4ec12654e6b81 Decode host strings and sets for valid_config and config_limits.
    fn validate(&self) -> Result<(), String> {
        if self.schema != "chrono-pr-config/v3" || !valid_repository(&self.repository) {
            return Err("invalid config schema or owner/repository".into());
        }
        let tool = |s: &str| !s.is_empty() && !s.contains('\0');
        if !verified_snapshot::valid_config(
            branch(&self.base),
            tool(&self.gh),
            self.gh_app.as_deref().is_none_or(tool),
            self.required_checks.len(),
            self.required_checks
                .iter()
                .collect::<std::collections::BTreeSet<_>>()
                .len(),
            self.required_checks
                .iter()
                .all(|s| !s.trim().is_empty() && !s.chars().any(char::is_control)),
            verified_snapshot::config_limits(
                self.api_timeout_seconds,
                self.watch_timeout_seconds,
                self.watch_interval_seconds,
                self.output_limit_bytes,
            ),
        ) {
            return Err("invalid PR config: branch, tool, checks or resource bounds".into());
        }
        Ok(())
    }
}

#[cfg(not(verus_keep_ghost))]
struct Args {
    command: String,
    values: BTreeMap<String, String>,
    draft: bool,
    auto_merge: bool,
    allow_conflict: bool,
    resolve_head: bool,
    watch_receipt: bool,
    until_terminal: bool,
    no_deadline: bool,
    protected_receipt: bool,
    legacy_receipt: bool,
}
#[cfg(not(verus_keep_ghost))]
impl Args {
    // verus-boundary 5e911f40cc75061ddad05e6cc4e688529dddec7032ccb11629d6a8d03ce60694 Decode OS option syntax and apply watch_run_options and typed argument validators.
    fn parse(raw: &[OsString]) -> Result<Self, String> {
        let raw = raw
            .iter()
            .map(|s| s.to_str().ok_or("arguments must be UTF-8"))
            .collect::<Result<Vec<_>, _>>()?;
        let command = *raw.first().ok_or("missing command; use --help")?;
        if ![
            "pr-open",
            "pr-status",
            "pr-watch",
            "pr-merge-watch",
            "run-watch",
        ]
        .contains(&command)
        {
            return Err("unknown command; use --help".into());
        }
        let mut result = Self {
            command: command.into(),
            values: BTreeMap::new(),
            draft: false,
            auto_merge: false,
            allow_conflict: false,
            resolve_head: false,
            watch_receipt: false,
            until_terminal: false,
            no_deadline: false,
            protected_receipt: false,
            legacy_receipt: false,
        };
        let mut index = 1;
        while index < raw.len() {
            let flag = raw[index];
            if flag == "--allow-conflict" && matches!(command, "pr-open" | "pr-status" | "pr-watch")
            {
                if result.allow_conflict {
                    return Err("duplicate --allow-conflict".into());
                }
                result.allow_conflict = true;
                index += 1;
                continue;
            }
            if flag == "--resolve-head" && command == "pr-open" {
                if result.resolve_head {
                    return Err("duplicate --resolve-head".into());
                }
                result.resolve_head = true;
                index += 1;
                continue;
            }
            if matches!(flag, "--protected-receipt" | "--legacy-receipt") && command == "pr-watch" {
                if result.protected_receipt {
                    return Err("select exactly one receipt mode".into());
                }
                result.protected_receipt = true;
                result.legacy_receipt = flag == "--legacy-receipt";
                index += 1;
                continue;
            }
            if flag == "--no-deadline" && command == "pr-merge-watch" {
                if result.no_deadline {
                    return Err("duplicate --no-deadline".into());
                }
                result.no_deadline = true;
                index += 1;
                continue;
            }
            if flag == "--until-terminal" && command == "pr-watch" {
                if result.until_terminal {
                    return Err("duplicate --until-terminal".into());
                }
                result.until_terminal = true;
                index += 1;
                continue;
            }
            if command == "pr-open"
                && matches!(flag, "--draft" | "--auto-merge" | "--watch-receipt")
            {
                let option = match flag {
                    "--draft" => &mut result.draft,
                    "--auto-merge" => &mut result.auto_merge,
                    _ => &mut result.watch_receipt,
                };
                if *option {
                    return Err(format!("duplicate {flag}"));
                }
                *option = true;
                index += 1;
                continue;
            }
            let common = ["--host-root", "--config", "--head-sha"];
            let specific = if command == "run-watch" {
                &["--run"][..]
            } else if command == "pr-merge-watch" {
                &["--pr", "--repository", "--timeout-seconds"][..]
            } else if command == "pr-status" {
                &["--pr", "--base"][..]
            } else if command == "pr-open" {
                &[
                    "--head",
                    "--title",
                    "--body-file",
                    "--message-file",
                    "--base",
                    "--repository",
                    "--timeout-seconds",
                    "--api-timeout-seconds",
                    "--interval-seconds",
                ][..]
            } else {
                &[
                    "--pr",
                    "--run",
                    "--base",
                    "--repository",
                    "--timeout-seconds",
                    "--api-timeout-seconds",
                    "--interval-seconds",
                ][..]
            };
            if !common.contains(&flag) && !specific.contains(&flag) {
                return Err(format!("unknown option {flag}"));
            }
            let value = *raw
                .get(index + 1)
                .ok_or_else(|| format!("missing value for {flag}"))?;
            if value.is_empty()
                || value.contains('\0')
                || value.starts_with("--")
                || result.values.insert(flag.into(), value.into()).is_some()
            {
                return Err(format!("invalid or repeated option {flag}"));
            }
            index += 2;
        }
        if let Some(interval) = result.values.get("--interval-seconds") {
            if !matches!(interval.as_bytes().first(), Some(b'1'..=b'9'))
                || !interval.bytes().all(|b| b.is_ascii_digit())
            {
                return Err("--interval-seconds requires a positive integer".into());
            }
        }
        if command == "pr-watch" && result.values.contains_key("--run") {
            result.run_id()?;
            if !verified_snapshot::watch_run_options(
                result.protected_receipt,
                result.until_terminal,
                result.values.contains_key("--interval-seconds"),
            ) {
                return Err("--run selects one run using the configured interval; incompatible with receipt modes, --until-terminal and --interval-seconds".into());
            }
        }
        if command == "run-watch" {
            result.run_id()?;
            if !result.values.contains_key("--head-sha") {
                return Ok(result);
            }
        }
        if command == "pr-merge-watch" {
            if result.no_deadline && result.values.contains_key("--timeout-seconds") {
                return Err("choose either --no-deadline or --timeout-seconds".into());
            }
            result.number()?;
            if !result.values.contains_key("--head-sha") {
                return Ok(result);
            }
        }
        if result.resolve_head {
            if result.values.contains_key("--head-sha") {
                return Err("choose either --resolve-head or --head-sha".into());
            }
        } else if !snapshot::sha(result.get("--head-sha")?) {
            return Err("--head-sha must be 40 lowercase hex digits".into());
        }
        if command == "pr-open" {
            open_head(result.get("--head")?)?;
            if result.values.contains_key("--message-file") {
                if result.values.contains_key("--title")
                    || result.values.contains_key("--body-file")
                {
                    return Err("--message-file conflicts with --title and --body-file".into());
                }
            } else {
                result.get("--title")?;
                result.get("--body-file")?;
            }
        } else if command != "run-watch" {
            result.number()?;
        }
        Ok(result)
    }
    // verus-boundary 8cd62e3901d628710ca7f43789fa33dfa0aacde909a2355cb1c14ae7f6e167fd Look up a borrowed command-line value.
    fn get(&self, key: &str) -> Result<&str, String> {
        self.values
            .get(key)
            .map(String::as_str)
            .ok_or_else(|| format!("missing {key}"))
    }
    // verus-boundary f73657b9ac00d6d2f7c9b7f6041095752b682ed1270f4f6192009ee00c754c64 Decode a decimal CLI value for positive_id.
    fn run_id(&self) -> Result<u64, String> {
        let raw = self.get("--run")?;
        if !raw.bytes().all(|b| b.is_ascii_digit()) {
            return Err("invalid run ID".into());
        }
        verified_snapshot::positive_id(raw.parse::<u64>().ok())
            .ok_or_else(|| "invalid run ID".into())
    }
    // verus-boundary 95dbeef6685be74e2ef59e4cb8cf9ad9c8cafc1aa13d916f8e2e05de72f66a49 Decode the PR argument for parse_pr_number.
    fn number(&self) -> Result<u64, String> {
        verified_snapshot::parse_pr_number(self.get("--pr")?.as_bytes(), 0)
            .ok_or_else(|| "invalid PR number".into())
    }
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary d8a5da3b7c351091c6dd1c3672074bb7d20b13eda96773e392dc34bdf937a4c3 Split the GitHub path into owner and project strings.
fn valid_repository(value: &str) -> bool {
    value.split_once('/').is_some_and(|(owner, name)| {
        repository_part(owner) && (name == ".github" || repository_part(name))
    })
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary 4c1c4206ac66f8c78a990225e8becb2a461e5e1667b574df6ccf30bc1309ef41 Read the ASCII components of a repository name.
fn repository_part(part: &str) -> bool {
    part.as_bytes()
        .first()
        .is_some_and(u8::is_ascii_alphanumeric)
        && part
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary 5f2b51d03d5e231ac54378ae77e6ff720b54e078d607b7cbcdc1386ea5ea0c17 Split an optional owner from the CLI branch reference.
fn open_head(value: &str) -> Result<(Option<&str>, &str), String> {
    let (owner, name) = match value.split_once(':') {
        Some((owner, name)) if repository_part(owner) => (Some(owner), name),
        Some(_) => return Err("invalid head owner".into()),
        None => (None, value),
    };
    if !branch(name) {
        return Err("invalid head branch".into());
    }
    Ok((owner, name))
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary b5262843813fa1b78d8a49115eea6e071f92fee37357073f64cfa583787c244e Extract Git reference syntax facts for valid_branch.
fn branch(value: &str) -> bool {
    verified_snapshot::valid_branch(
        !value.is_empty(),
        value == "@",
        value.starts_with(['-', '/']) || value.ends_with('/'),
        value.contains("..") || value.contains("@{") || value.contains("//"),
        value
            .chars()
            .any(|c| c.is_control() || c.is_whitespace() || "~^:?*[\\".contains(c)),
        value
            .split('/')
            .any(|p| p.starts_with('.') || p.ends_with('.') || p.ends_with(".lock")),
    )
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary 47dcd976683ce859bc1ce115f92c57a643305f2fce70b4956d2416f9b9e025c7 Read file bytes with a bounded OS reader.
fn read_bounded(path: &Path, limit: usize) -> Result<Vec<u8>, String> {
    let mut data = Vec::new();
    fs::File::open(path)
        .map_err(|e| format!("{}: {e}", path.display()))?
        .take(limit as u64 + 1)
        .read_to_end(&mut data)
        .map_err(|e| e.to_string())?;
    if data.len() > limit {
        return Err(format!("{} exceeds byte limit", path.display()));
    }
    Ok(data)
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary 30cf1ea70f81119540b17be943b95b1124673b423b016c48a35509cb401e59ee Serialize original process streams, argv and status.
fn process_receipt(executable: &Path, argv: &[String], process: &gh_process::Call) -> Value {
    let executable = executable.to_string_lossy();
    let argv = std::iter::once(executable.as_ref())
        .chain(argv.iter().map(String::as_str))
        .collect::<Vec<_>>();
    json!({
        "argv":argv, "child_pid":process.child_pid, "exit_code":process.exit_code,"exit_signal":process.signal,
        "timed_out":process.timed_out,"failure":process.failure, "stdout_bytes":process.stdout,"stderr_bytes":process.stderr
    })
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary e3f9feac74684430c86e262122de3908f62fb674f866a90289a9c23d547bef00 Decode the single worktree JSON record and bind its requested branch.
fn worktree_origin_line<'a>(bytes: &'a [u8], branch: &str) -> Result<&'a str, String> {
    #[derive(Deserialize)]
    struct OriginBranch {
        branch_ref: String,
    }

    let invalid = "invalid worktree origin header; see original receipt";
    let text = std::str::from_utf8(bytes).map_err(|_| invalid)?;
    let mut lines = text.lines();
    let line = lines.next().ok_or(invalid)?;
    if lines.next().is_some() {
        return Err(invalid.into());
    }
    let payload = line
        .strip_prefix("<!-- chrono-ci-worktree-origin/v1 ")
        .and_then(|value| value.strip_suffix(" -->"))
        .filter(|value| value.starts_with('{') && !value.contains(['<', '>', '\r']))
        .ok_or(invalid)?;
    let origin: OriginBranch = serde_json::from_str(payload).map_err(|_| invalid)?;
    if origin.branch_ref != branch {
        return Err(format!(
            "worktree origin branch {:?} does not match requested branch {branch:?}",
            origin.branch_ref
        ));
    }
    Ok(line)
}

#[cfg(not(verus_keep_ghost))]
const PR_CONFIG_LIMIT: usize = 1048576;

#[cfg(not(verus_keep_ghost))]
// verus-boundary 1eca5e1c9775ecaed6d24abb7ded140e386054858adb2d9b7e4de22e794eb737 Compare the supplied path to the filesystem canonical path.
fn checked_host_path(path: &Path) -> Result<(), String> {
    if fs::canonicalize(path).map_err(|e| format!("{}: {e}", path.display()))? != path {
        return Err(format!("{} must not contain symlinks", path.display()));
    }
    Ok(())
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary d093a6863e3e29cb3e5a899efd4a5ce8a0aeaf9a33a14d367485859088f775c5 Split Git remote URL syntax into host and repository.
fn origin_repository(url: &str) -> Option<&str> {
    let (host, path) = match url.split_once("://") {
        Some(("https" | "http" | "ssh" | "git", rest)) => {
            let (authority, path) = rest.split_once('/')?;
            let host = authority.rsplit('@').next()?.split(':').next()?;
            (host, path)
        }
        None => {
            let (authority, path) = url.split_once(':')?;
            (authority.rsplit('@').next()?, path)
        }
        _ => return None,
    };
    let path = path.trim_end_matches('/');
    let repository = path.strip_suffix(".git").unwrap_or(path);
    (host.eq_ignore_ascii_case("github.com") && valid_repository(repository)).then_some(repository)
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary 066c7abde3ee789b28376bcc9e580c1375ef7e7acd2fe6ae7474cab370ed7f18 Read the Actions event file and decode its base ref.
fn event_base(repository: &str) -> Result<Option<String>, String> {
    if std::env::var("GITHUB_ACTIONS").as_deref() != Ok("true") {
        return Ok(None);
    }
    let Some(path) = std::env::var_os("GITHUB_EVENT_PATH") else {
        return Ok(None);
    };
    let event: Value =
        serde_json::from_slice(&read_bounded(Path::new(&path), 16 * PR_CONFIG_LIMIT)?)
            .map_err(|e| format!("GitHub event: {e}"))?;
    let identity = &event["repository"];
    Ok(identity["full_name"]
        .as_str()
        .filter(|name| name.eq_ignore_ascii_case(repository))
        .and_then(|_| identity["default_branch"].as_str())
        .filter(|name| branch(name))
        .map(str::to_owned))
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary c88928b9921ba3e69e95815321213b67e9fdb0516c8ff2ad24d75677f0b4cdf6 Collect allowed process environment entries.
fn local_env() -> BTreeMap<String, String> {
    let mut env: BTreeMap<String, String> = [
        "PATH",
        "HOME",
        "SSH_AUTH_SOCK",
        "XDG_CONFIG_HOME",
        "SSL_CERT_FILE",
        "SSL_CERT_DIR",
        "HTTPS_PROXY",
        "HTTP_PROXY",
        "NO_PROXY",
    ]
    .into_iter()
    .filter_map(|key| std::env::var(key).ok().map(|value| (key.into(), value)))
    .collect();
    env.insert("GIT_TERMINAL_PROMPT".into(), "0".into());
    env
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary 4c2c8f85899798d2bba136c55e95d9947ee76fbd279d09b2b9de5cdded84b0d5 Run Git with bounded streams and decode its response.
fn git_query(root: &Path, program: &str, timeout: u64, args: &[&str]) -> Result<String, String> {
    let env = local_env();
    let git = which::which_in(program, env.get("PATH"), root)
        .map_err(|e| format!("cannot resolve git: {e}"))?;
    let argv = args.iter().map(|arg| (*arg).to_owned()).collect::<Vec<_>>();
    let process = gh_process::run(
        root,
        &git,
        &argv,
        &env,
        &[],
        Duration::from_secs(timeout),
        PR_CONFIG_LIMIT,
    )
    .map_err(|e| format!("git {}: {e}", args.join(" ")))?;
    let operation = args.join(" ");
    if let Some(failure) = process.failure {
        return Err(format!("git {operation}: {failure}"));
    }
    if process.exit_code != Some(0) || process.signal.is_some() {
        // Git diagnostics and an origin URL may contain credentials.
        return Err(format!(
            "git {operation} failed (exit {:?}, signal {:?})",
            process.exit_code, process.signal
        ));
    }
    String::from_utf8(process.stdout).map_err(|_| format!("git {operation}: output is not UTF-8"))
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary 655ec5107a2726b9b5199f4b96c55dc8c77acbffd1dee51fe97f2c9675cadbb5 Read repo and policy JSON then install the host config without clobbering.
fn initialize_pr_config(root: &Path, path: &Path) -> Result<(), String> {
    use std::io::{ErrorKind, Write};

    let directory = path.parent().expect("default config has a parent");
    checked_host_path(directory)?;
    let policy_path = directory.join("pr-policy.json");
    checked_host_path(&policy_path)?;
    let mut policy: serde_json::Map<String, Value> =
        serde_json::from_slice(&read_bounded(&policy_path, PR_CONFIG_LIMIT)?)
            .map_err(|e| format!("{}: {e}", policy_path.display()))?;
    if policy.contains_key("repository") || policy.contains_key("base") {
        return Err("pr-policy.json must leave repository and base to the origin binding".into());
    }
    let timeout = policy["api_timeout_seconds"]
        .as_u64()
        .filter(|seconds| (1..=3600).contains(seconds))
        .ok_or("invalid pr-policy.json API timeout")?;
    let query = |args: &[&str]| git_query(root, "git", timeout, args);
    let url = query(&["config", "--get", "remote.origin.url"])?;
    let repository =
        origin_repository(url.trim()).ok_or("origin must identify a GitHub owner/repository")?;
    let base = match event_base(repository)? {
        Some(base) => base,
        None => {
            let refs = query(&["ls-remote", "--symref", "origin", "HEAD"])?;
            let mut targets = refs.lines().filter_map(|line| {
                line.strip_prefix("ref: refs/heads/")?
                    .strip_suffix("\tHEAD")
            });
            let target = targets
                .next()
                .filter(|name| branch(name))
                .ok_or("origin does not advertise a valid default branch")?;
            if targets.next().is_some() {
                return Err("origin advertises more than one default branch".into());
            }
            target.to_owned()
        }
    };

    if let Some(scoped) = policy.remove("additional_required_checks_by_repository") {
        let scoped: BTreeMap<String, Vec<String>> =
            serde_json::from_value(scoped).map_err(|e| format!("pr-policy.json: {e}"))?;
        let required = policy
            .get_mut("required_checks")
            .and_then(Value::as_array_mut)
            .ok_or("pr-policy.json: expected a required_checks array")?;
        let mut repositories = std::collections::BTreeSet::new();
        for (name, checks) in scoped {
            if !valid_repository(&name) || !repositories.insert(name.to_ascii_lowercase()) {
                return Err(format!(
                    "pr-policy.json: invalid or duplicate repository {name}"
                ));
            }
            for check in checks {
                if check.trim().is_empty() || check.chars().any(char::is_control) {
                    return Err(format!("pr-policy.json: invalid check for {name}"));
                }
                if name.eq_ignore_ascii_case(repository)
                    && !required.iter().any(|existing| existing == &check)
                {
                    required.push(Value::String(check));
                }
            }
        }
    }

    policy.insert("repository".into(), json!(repository));
    policy.insert("base".into(), json!(base));
    let mut bytes = serde_json::to_vec(&policy).map_err(|e| e.to_string())?;
    bytes.push(b'\n');
    if bytes.len() > PR_CONFIG_LIMIT {
        return Err("generated PR config exceeds byte limit".into());
    }
    serde_json::from_slice::<Config>(&bytes)
        .map_err(|e| format!("pr-policy.json: {e}"))?
        .validate()?;
    let publish_error = |e| format!("{}: {e}", path.display());
    let mut temp = tempfile::NamedTempFile::new_in(directory).map_err(publish_error)?;
    temp.write_all(&bytes).map_err(publish_error)?;
    match temp.persist_noclobber(path) {
        Ok(_) => Ok(()),
        // The ordinary read path validates a concurrent writer's file.
        Err(e) if e.error.kind() == ErrorKind::AlreadyExists => Ok(()),
        Err(e) => Err(publish_error(e.error)),
    }
}

#[cfg(not(verus_keep_ghost))]
struct Client {
    root: PathBuf,
    host_repository: bool,
    config: Config,
    executable: String,
    env: BTreeMap<String, String>,
    started: Instant,
    budget: Duration,
    no_deadline: bool,
    result: Value,
    watch_head_branch: Option<(String, String)>,
}

#[cfg(not(verus_keep_ghost))]
impl Client {
    // verus-boundary 86cf5c38ec3721096ea3c43f9380f3d88cc24f8b952a412dc12dfac7a0b2e9da Read and validate host config, process environment and clock budget.
    fn new(args: &Args, result: Value) -> Result<Self, String> {
        let root = fs::canonicalize(
            args.values
                .get("--host-root")
                .map(String::as_str)
                .unwrap_or("."),
        )
        .map_err(|e| e.to_string())?;
        let config_path = args
            .values
            .get("--config")
            .map(String::as_str)
            .unwrap_or(".chrono-harness/pr.json");
        if !Path::new(config_path)
            .components()
            .all(|part| matches!(part, std::path::Component::Normal(_)))
        {
            return Err("config must be relative to the host".into());
        }
        let path = root.join(config_path);
        if args.command == "pr-open"
            && !args.values.contains_key("--config")
            && fs::symlink_metadata(&path).is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound)
        {
            initialize_pr_config(&root, &path)?;
        }
        checked_host_path(&path)?;
        let config_bytes = read_bounded(&path, PR_CONFIG_LIMIT)?;
        let mut config: Config =
            serde_json::from_slice(&config_bytes).map_err(|e| e.to_string())?;
        let host_repository = args
            .values
            .get("--repository")
            .is_none_or(|repo| repo.eq_ignore_ascii_case(&config.repository));
        if matches!(
            args.command.as_str(),
            "pr-open" | "pr-watch" | "pr-merge-watch"
        ) {
            if let Some(repository) = args.values.get("--repository") {
                config.repository = repository.clone();
            }
            if let Some(seconds) = args.values.get("--timeout-seconds") {
                config.watch_timeout_seconds =
                    seconds.parse().map_err(|_| "invalid watch timeout")?;
            }
            if let Some(seconds) = args.values.get("--api-timeout-seconds") {
                config.api_timeout_seconds = seconds.parse().map_err(|_| "invalid API timeout")?;
            }
        }
        config.validate()?;
        if matches!(args.command.as_str(), "pr-open" | "pr-status" | "pr-watch") {
            let target = verified_snapshot::status_base(
                &config.base,
                args.values.get("--base").map(String::as_str),
            );
            if !branch(target) {
                return Err("invalid expected base branch".into());
            }
            config.base = target.to_owned();
        }
        let mut env = BTreeMap::new();
        for key in [
            "PATH",
            "HOME",
            "GH_TOKEN",
            "GITHUB_TOKEN",
            "GH_CONFIG_DIR",
            "SSH_AUTH_SOCK",
            "SSL_CERT_FILE",
            "SSL_CERT_DIR",
            "HTTPS_PROXY",
            "HTTP_PROXY",
            "NO_PROXY",
            "TMPDIR",
        ] {
            if let Ok(value) = std::env::var(key) {
                env.insert(key.into(), value);
            }
        }
        env.extend([
            ("GH_PROMPT_DISABLED".into(), "1".into()),
            ("GH_HOST".into(), "github.com".into()),
            ("GH_PAGER".into(), "cat".into()),
            ("NO_COLOR".into(), "1".into()),
        ]);
        let executable = which::which_in(&config.gh, env.get("PATH"), &root)
            .map_err(|e| format!("cannot resolve {}: {e}", config.gh))?;
        let budget = Duration::from_secs(
            if matches!(
                args.command.as_str(),
                "pr-watch" | "pr-merge-watch" | "run-watch"
            ) {
                config.watch_timeout_seconds
            } else {
                config.api_timeout_seconds.saturating_mul(4)
            },
        );
        let mut client = Self {
            root,
            host_repository,
            config,
            executable: executable.to_str().ok_or("gh path must be UTF-8")?.into(),
            env,
            started: Instant::now(),
            budget,
            no_deadline: args.no_deadline,
            result,
            watch_head_branch: None,
        };
        client.result["repository"] = json!(client.config.repository);
        client.result["base"] = json!(client.config.base);
        Ok(client)
    }

    // verus-boundary 6b8705f0b9efbfc4ed3238e8ff38daa0613322e1d853b5d26e818a5bb677f8ab Fetch application credentials under refresh_app_token and the OS deadline.
    fn command_env(&self, creating: bool, deadline: Instant) -> BTreeMap<String, String> {
        let mut env = self.env.clone();
        let Some(helper) = &self.config.gh_app else {
            return env;
        };
        env.remove("GH_TOKEN");
        let has_token = env.get("GITHUB_TOKEN").is_some_and(|s| !s.is_empty());
        if !verified_snapshot::refresh_app_token(creating, has_token) {
            return env;
        }
        let Ok(executable) = which::which_in(helper, env.get("PATH"), &self.root) else {
            return env;
        };
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return env;
        }
        // The helper's output is a credential. Its streams never enter a command receipt.
        let Ok(secret) = gh_process::run(
            &self.root,
            &executable,
            &["token".into(), "--auto".into()],
            &env,
            &[],
            remaining,
            16_384,
        ) else {
            return env;
        };
        if secret.exit_code != Some(0) || secret.failure.is_some() || secret.signal.is_some() {
            return env;
        }
        if let Ok(text) = std::str::from_utf8(&secret.stdout) {
            let token = text.trim_end_matches(['\n', '\r']);
            if !token.is_empty() && token.bytes().all(|b| b.is_ascii_graphic()) {
                env.insert(
                    if creating { "GH_TOKEN" } else { "GITHUB_TOKEN" }.into(),
                    token.into(),
                );
            }
        }
        env
    }

    // verus-boundary 5c911378b8e46eec5986e3f2f6b746c42eb0363c1996ff95aa61d6ff364a3be2 Pass gh argv through the bounded process adapter.
    fn call(&mut self, argv: Vec<String>, input: &[u8]) -> Result<Value, String> {
        self.call_bounded(argv, input, self.config.output_limit_bytes)
            .map(|(value, _)| value)
    }

    // verus-boundary edb8b12036e2bdb04b432937dcf896c7f156b9309212fd31da558ce82edfa06d Run gh with a monotonic budget and decode command_reply into JSON.
    fn call_bounded(
        &mut self,
        argv: Vec<String>,
        input: &[u8],
        limit: usize,
    ) -> Result<(Value, usize), String> {
        let remaining = if self.no_deadline {
            Duration::from_secs(self.config.api_timeout_seconds)
        } else {
            self.budget.saturating_sub(self.started.elapsed())
        };
        if remaining.is_zero() {
            return Err("operation deadline reached; remote result remains unverified".into());
        }
        let watching_run = gh_process::is_run_watch(&argv);
        let timeout = if watching_run {
            remaining
        } else {
            remaining.min(Duration::from_secs(self.config.api_timeout_seconds))
        };
        let creating =
            argv.first().is_some_and(|s| s == "pr") && argv.get(1).is_some_and(|s| s == "create");
        let deadline = Instant::now() + timeout;
        let env = self.command_env(creating, deadline);
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err("GitHub command deadline reached".into());
        }
        let process = gh_process::run(
            &self.root,
            Path::new(&self.executable),
            &argv,
            &env,
            input,
            remaining,
            limit,
        )
        .map_err(|err| format!("gh process: {err}"))?;
        let merge = argv.first().map(String::as_str) == Some("pr")
            && argv.get(1).map(String::as_str) == Some("merge");
        let mut receipt = process_receipt(Path::new(&self.executable), &argv, &process);
        if watching_run {
            receipt["stdout_discarded"] = json!(true);
        }
        self.result["receipts"]
            .as_array_mut()
            .unwrap()
            .push(receipt);
        let bytes = process.stdout.len().saturating_add(process.stderr.len());
        use verified_snapshot::CommandReply;
        let value = match verified_snapshot::command_reply(
            process.failure,
            process.exit_code,
            process.signal,
            creating,
        ) {
            CommandReply::TransportFailure(failure) => Err(failure),
            CommandReply::Signal(signal) => Err(format!(
                "GitHub command terminated by signal {signal}; see original receipt"
            )),
            CommandReply::MissingStatus => Err(
                "GitHub command ended without an exit code or signal; see original receipt".into(),
            ),
            CommandReply::Nonzero(code) => Err(format!(
                "GitHub command exited {code}; see original receipt"
            )),
            CommandReply::CreationUrl => {
                let number = verified_snapshot::decode_creation_receipt(
                    &process.stdout,
                    &self.config.repository,
                )?;
                Ok(json!(number))
            }
            CommandReply::Json if merge || watching_run => Ok(Value::Null),
            CommandReply::Json => snapshot::response(&process.stdout),
        }?;
        Ok((value, bytes))
    }

    // verus-boundary 3ea09690ec381f9b8ca66cce6dca020bed89e0182014b45a71b60a8c5503298a Write the SQLite reminder or report its error.
    fn update_reminder(&mut self, number: u64, head: Option<&str>) {
        if let Err(err) = reminders::update(&self.root, &self.config.repository, number, head) {
            self.result["reminder_error"] = json!(err.to_string());
        }
    }

    // verus-boundary 70251e7cfb4f65c90218ed8530d48af2d940cdddb065815cd32e860b6d6e1b33 Render SQLite reminders on stderr for PR commands.
    fn reminder_hint(&mut self, command: &str) -> String {
        if !matches!(
            command,
            "pr-open" | "pr-status" | "pr-watch" | "pr-merge-watch"
        ) || self.result.get("reminder_error").is_some()
        {
            return String::new();
        }
        reminders::summary(
            &self.root,
            &self.config.repository,
            self.result["pr"].as_u64(),
        )
        .unwrap_or_else(|error| {
            self.result["reminder_error"] = json!(error.to_string());
            String::new()
        })
    }

    // verus-boundary 228f5123dea4ccbf81fa025c7af4542c6eef56b381aed0afc4844085d06e15db Forward GraphQL variables to the bounded gh request.
    fn graphql_in(
        &mut self,
        repository: &str,
        query: &str,
        variables: Vec<(&str, String)>,
    ) -> Result<Value, String> {
        self.graphql_bounded(repository, query, variables, self.config.output_limit_bytes)
            .map(|(value, _)| value)
    }

    // verus-boundary 52893b74cdd92574ff276f8f0e65e934c74d5da63ee29ccd611eb2736be12fd9 Encode the GraphQL request as gh argv.
    fn graphql_bounded(
        &mut self,
        repository: &str,
        query: &str,
        variables: Vec<(&str, String)>,
        limit: usize,
    ) -> Result<(Value, usize), String> {
        let (owner, name) = repository
            .split_once('/')
            .ok_or("invalid query repository")?;
        let mut argv = vec![
            "api".into(),
            "graphql".into(),
            "-f".into(),
            format!("query={query}"),
            "-f".into(),
            format!("owner={owner}"),
            "-f".into(),
            format!("name={name}"),
        ];
        for (key, value) in variables {
            argv.push(if key == "number" {
                "-F".into()
            } else {
                "-f".into()
            });
            argv.push(format!("{key}={value}"));
        }
        self.call_bounded(argv, &[], limit)
    }

    // verus-boundary 481871cc8d91c370d096bc8e2997d1a6a4fd876e45b7f1ecd5948e39778351ce Read GraphQL pages and persist observations according to record_pr_observation.
    fn snapshot(
        &mut self,
        number: u64,
        head: &str,
        args: &Args,
    ) -> Result<snapshot::Snapshot, String> {
        let repo = self.config.repository.clone();
        let base = self.config.base.clone();
        let required = self.config.required_checks.clone();
        let mut remaining = self.config.output_limit_bytes;
        let mut fetch = |client: &mut Self, query: &str, variables: Vec<(&'static str, String)>| {
            if remaining == 0 {
                return Err("check pages exceed the configured output limit".into());
            }
            let (value, used) = client.graphql_bounded(&repo, query, variables, remaining)?;
            remaining = remaining
                .checked_sub(used)
                .ok_or("check pages exceed the configured output limit")?;
            snapshot::repository(&value, &repo)?;
            Ok(value)
        };
        let raw = fetch(
            self,
            snapshot::QUERY,
            vec![("number", number.to_string()), ("head", head.into())],
        )?;
        let mut parsed = snapshot::pull_request(&raw, &repo, &base, number)?;
        let active = verified_snapshot::pull_request_open(&parsed.state);
        let protected =
            args.protected_receipt || (args.watch_receipt && !args.draft && !parsed.draft);
        if protected {
            if parsed.head != parsed.pr_head_oid {
                return Err("recorded PR head does not match live head".into());
            }
            if !branch(&parsed.branch) {
                return Err("invalid PR head branch".into());
            }
            if let Some((repository, branch)) = &self.watch_head_branch {
                if parsed.head_repository != *repository || parsed.branch != *branch {
                    return Err("PR head branch mismatch".into());
                }
            }
        }
        let checks = snapshot::evaluate_checks(
            &raw,
            &mut parsed,
            head,
            &required,
            args.allow_conflict,
            args.legacy_receipt,
            protected,
            args.auto_merge,
            &repo,
            &mut |query, variables| fetch(self, query, variables),
        );
        if record_pr_observation(active, checks.is_ok()) {
            // A verified terminal PR ends object custody even if this commit's
            // checks cannot be interpreted. The check result still fails below.
            if !active {
                self.update_reminder(number, None);
            }
            self.result["pr"] = json!(parsed.number);
            self.result["url"] = json!(parsed.url);
            self.result["observed_head"] = json!(parsed.head);
            self.result["pr_state"] = json!(parsed.state);
            self.result["head_repository"] = json!(parsed.head_repository);
            self.result["observed_base"] = json!(parsed.base_oid);
            self.result["pr_base_oid"] = json!(parsed.pr_base_oid);
            self.result["pr_head_oid"] = json!(parsed.pr_head_oid);
            self.result["mergeable"] = json!(parsed.mergeable);
            self.result["merge_commit"] = json!(parsed.merge_commit);
            self.result["draft"] = json!(parsed.draft);
            self.result["checks"] = json!([]);
        }
        checks?;
        if protected && self.watch_head_branch.is_none() {
            self.watch_head_branch = Some((parsed.head_repository.clone(), parsed.branch.clone()));
        }
        self.result["checks"] = json!(parsed.checks);
        self.result["outcome"] = json!(parsed.outcome);
        Ok(parsed)
    }

    // verus-boundary c4d507d6f993fbd11dc6f2bf5b646747a66b86636487da88af2ca097c3277788 Read and split UTF-8 PR message files.
    fn open_message(&self, args: &Args) -> Result<(String, String), String> {
        let file = args.values.get("--message-file");
        let path = match file {
            Some(path) => path,
            None => args.get("--body-file")?,
        };
        let bytes = read_bounded(&self.root.join(path), self.config.output_limit_bytes)?;
        let text = String::from_utf8(bytes).map_err(|_| "PR message must be UTF-8")?;
        let (title, body) = if file.is_some() {
            let (line, rest) = text.split_once('\n').unwrap_or((&text, ""));
            (
                line.strip_suffix('\r').unwrap_or(line).to_owned(),
                rest.strip_prefix('\n').unwrap_or(rest).to_owned(),
            )
        } else {
            (args.get("--title")?.to_owned(), text)
        };
        if title.trim().is_empty() || title.chars().any(char::is_control) {
            return Err("invalid PR title".into());
        }
        Ok((title, body))
    }

    // verus-boundary 5da67c1f4bfa44d9ecdcb2a238263aab60a1f41c9753b58a2c2d60de086e378f Fetch the registered worktree origin record and render the PR body.
    fn creation_body(&mut self, branch: &str, body: String) -> Result<String, String> {
        let Some(config) = &self.config.worktree_origin else {
            return Ok(body);
        };
        if [&config.program, &config.context]
            .iter()
            .any(|value| value.trim().is_empty() || value.contains('\0'))
        {
            return Err("worktree_origin requires a program and a context path".into());
        }
        let path = self.env.get("PATH");
        let executable = which::which_in(&config.program, path, &self.root).map_err(|err| {
            format!(
                "cannot resolve worktree origin program {}: {err}",
                config.program
            )
        })?;
        let argv = vec![
            "worktree-origin".into(),
            "--context".into(),
            config.context.clone(),
        ];
        let env = path
            .map(|value| ("PATH".to_owned(), value.clone()))
            .into_iter()
            .collect();
        let remaining = self.budget.saturating_sub(self.started.elapsed());
        if remaining.is_zero() {
            return Err("operation deadline reached before worktree origin production".into());
        }
        let process = gh_process::run(
            &self.root,
            &executable,
            &argv,
            &env,
            &[],
            remaining.min(Duration::from_secs(self.config.api_timeout_seconds)),
            self.config.output_limit_bytes,
        )
        .map_err(|err| format!("worktree origin process: {err}"))?;
        self.result["receipts"]
            .as_array_mut()
            .unwrap()
            .push(process_receipt(&executable, &argv, &process));
        if let Some(failure) = process.failure {
            return Err(format!(
                "worktree origin process: {failure}; see original receipt"
            ));
        }
        match (process.exit_code, process.signal) {
            (Some(0), None) => {}
            (Some(code), _) => {
                return Err(format!(
                    "worktree origin process exited {code}; see original receipt"
                ));
            }
            (_, Some(signal)) => {
                return Err(format!(
                    "worktree origin process terminated by signal {signal}; see original receipt"
                ));
            }
            _ => {
                return Err(
                    "worktree origin process ended without an exit status; see original receipt"
                        .into(),
                );
            }
        }
        let line = worktree_origin_line(&process.stdout, branch)?;
        Ok(format!("{line}\n\n{body}"))
    }

    // verus-boundary bd6b405d594af979d384e5f767f0590d99eb0ffe0d74c80349041144c1359766 Issue GitHub reads and writes selected by open_candidate, accept_open_readback and open_auto_merge.
    fn open(&mut self, args: &Args) -> Result<(), String> {
        let head_arg = args.get("--head")?;
        let (owner, branch) = open_head(head_arg)?;
        let (base_owner, name) = self.config.repository.split_once('/').unwrap();
        let requested_owner = owner.unwrap_or(base_owner);
        let head_repository = format!("{requested_owner}/{name}");
        let (title, body) = self.open_message(args)?;
        let raw=self.graphql_in(&head_repository, "query($owner:String!,$name:String!,$ref:String!){repository(owner:$owner,name:$name){nameWithOwner ref(qualifiedName:$ref){target{... on Commit{oid}}}}}",vec![("ref",format!("refs/heads/{branch}"))])?;
        snapshot::repository(&raw, &head_repository)?;
        let observed = snapshot::field(&raw, "/data/repository/ref/target/oid")?;
        if !snapshot::sha(observed) {
            return Err("invalid remote branch SHA".into());
        }
        let head = verified_snapshot::open_expected_head(
            args.values.get("--head-sha").map(String::as_str),
            observed,
        );
        self.result["expected_head"] = json!(head);
        self.result["observed_head"] = json!(observed);
        if !verified_snapshot::same_text(observed, head) {
            self.result["outcome"] = json!("stale");
            return Ok(());
        }
        let list = self.call(
            vec![
                "pr".into(),
                "list".into(),
                "--repo".into(),
                self.config.repository.clone(),
                "--head".into(),
                branch.into(),
                "--base".into(),
                self.config.base.clone(),
                "--state".into(),
                "open".into(),
                "--json".into(),
                if owner.is_some() {
                    "number,headRepositoryOwner,headRefName"
                } else {
                    "number"
                }
                .into(),
            ],
            &[],
        )?;
        let mut items = Vec::new();
        for item in list.as_array().ok_or("invalid PR list")? {
            if let Some(requested_owner) = owner {
                let actual_owner = snapshot::field(item, "/headRepositoryOwner/login")?;
                let actual_branch = snapshot::field(item, "/headRefName")?;
                if !verified_snapshot::matching_head(
                    actual_owner,
                    requested_owner,
                    actual_branch,
                    branch,
                ) {
                    continue;
                }
            }
            items.push(item);
        }
        let first_number = items.first().and_then(|item| item["number"].as_u64());
        let (number, outcome) = match verified_snapshot::open_candidate(items.len(), first_number)?
        {
            verified_snapshot::OpenCandidate::Create => {
                let body = self.creation_body(branch, body)?;
                let mut argv = vec![
                    "pr".into(),
                    "create".into(),
                    "--repo".into(),
                    self.config.repository.clone(),
                    "--base".into(),
                    self.config.base.clone(),
                    "--head".into(),
                    head_arg.into(),
                    "--title".into(),
                    title,
                    "--body-file".into(),
                    "-".into(),
                ];
                if !head_repository.eq_ignore_ascii_case(&self.config.repository) {
                    argv.push("--no-maintainer-edit".into());
                }
                if args.draft {
                    argv.push("--draft".into());
                }
                let created = self.call(argv, body.as_bytes())?;
                let number = created.as_u64().ok_or("invalid create response")?;
                self.update_reminder(number, Some(head));
                (number, "opened")
            }
            verified_snapshot::OpenCandidate::Reuse(number) => (number, "existing"),
        };
        self.result["pr"] = json!(number);
        let parsed = self.snapshot(number, head, args)?;
        if verified_snapshot::accept_open_readback(
            &parsed.branch,
            branch,
            &parsed.head_repository,
            &head_repository,
            &parsed.outcome,
            &parsed.state,
            args.draft,
            parsed.draft,
        )? {
            if args.watch_receipt && !parsed.draft {
                // The protected watcher reads live requirements before deciding checks or merging.
                self.result["outcome"] = json!(outcome);
                return Ok(());
            }
            if parsed.mergeable == "CONFLICTING" && parsed.outcome == "failed" {
                return Ok(());
            }
            match verified_snapshot::open_auto_merge(
                args.auto_merge,
                args.draft,
                parsed.draft,
                head,
                &parsed.head,
                &parsed.pr_head_oid,
                parsed.outcome,
            ) {
                verified_snapshot::AutoMerge::Skip => {}
                verified_snapshot::AutoMerge::Stale => {
                    self.result["outcome"] = json!("stale");
                    return Ok(());
                }
                verified_snapshot::AutoMerge::Preserve => return Ok(()),
                verified_snapshot::AutoMerge::Queue => {
                    let protected = self.protected_checks()?;
                    if !self
                        .config
                        .required_checks
                        .iter()
                        .all(|name| protected.contains(name))
                    {
                        return Ok(());
                    }
                    self.queue_auto_merge(&parsed, head)?;
                }
                verified_snapshot::AutoMerge::Request => {
                    self.request_auto_merge(number, head)?;
                }
            }
            self.result["outcome"] = json!(outcome);
        }
        Ok(())
    }

    // verus-boundary 5a14f4e1d8935fa603d4818680d0a6383d9f546167beafdd3452f838bba599ac Send the GraphQL mutation and validate its decoded queue_receipt.
    fn queue_auto_merge(&mut self, parsed: &snapshot::Snapshot, head: &str) -> Result<(), String> {
        if parsed.auto_merge_enabled {
            return Ok(());
        }
        let id = parsed
            .node_id
            .as_deref()
            .filter(|value| !value.is_empty())
            .ok_or("missing PR node ID for auto-merge")?;
        let mutation = "mutation($pr:ID!,$head:GitObjectID!){enablePullRequestAutoMerge(input:{pullRequestId:$pr,expectedHeadOid:$head,mergeMethod:MERGE}){pullRequest{id headRefOid autoMergeRequest{enabledAt}}}}";
        let reply = self.call(
            vec![
                "api".into(),
                "graphql".into(),
                "-f".into(),
                format!("query={mutation}"),
                "-f".into(),
                format!("pr={id}"),
                "-f".into(),
                format!("head={head}"),
            ],
            &[],
        )?;
        let pr = &reply["data"]["enablePullRequestAutoMerge"]["pullRequest"];
        let same_pr = pr["id"].as_str() == Some(id);
        let same_head = pr["headRefOid"].as_str() == Some(head);
        let enabled =
            same_pr && same_head && !snapshot::field(pr, "/autoMergeRequest/enabledAt")?.is_empty();
        if !verified_snapshot::queue_receipt(same_pr, same_head, enabled) {
            return Err("auto-merge queue receipt does not match requested PR and head".into());
        }
        self.result["auto_merge_requested"] = json!(true);
        Ok(())
    }

    // verus-boundary 92e86001e8a10dfba90fc96367d58bdfeab2c14ae38dce52c25b60b9d1a01157 Issue the GitHub auto-merge command with the expected head.
    fn request_auto_merge(&mut self, number: u64, head: &str) -> Result<(), String> {
        self.call(
            vec![
                "pr".into(),
                "merge".into(),
                number.to_string(),
                "--repo".into(),
                self.config.repository.clone(),
                "--auto".into(),
                "--merge".into(),
                "--match-head-commit".into(),
                head.into(),
            ],
            &[],
        )?;
        self.result["auto_merge_requested"] = json!(true);
        Ok(())
    }

    // verus-boundary 62fcdc6b40409f197c5ca650fcf9635a95365b282c07daa6e5772d6dbaae700d Read branch protection JSON and collect GitHub context names.
    fn protected_checks(&mut self) -> Result<Vec<String>, String> {
        let mut encoded_base = String::new();
        for byte in self.config.base.bytes() {
            if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
                encoded_base.push(char::from(byte));
            } else {
                use std::fmt::Write;
                write!(encoded_base, "%{byte:02X}").unwrap();
            }
        }
        let path = format!("repos/{}/branches/{encoded_base}", self.config.repository);
        let raw = self.call(vec!["api".into(), path], &[])?;
        if raw["name"].as_str() != Some(&self.config.base) || raw["protected"] != true {
            return Err("branch protection not established".into());
        }
        let policy = &raw["protection"]["required_status_checks"];
        let contexts = policy["contexts"]
            .as_array()
            .ok_or("missing protection contexts")?;
        let checks = policy["checks"]
            .as_array()
            .ok_or("missing protected checks")?;
        let mut names = std::collections::BTreeSet::new();
        for name in contexts
            .iter()
            .chain(checks.iter().map(|check| &check["context"]))
        {
            let name = name.as_str().ok_or("invalid protected check name")?;
            if name.trim().is_empty() || name.chars().any(char::is_control) {
                return Err("invalid protected check name".into());
            }
            names.insert(name.to_owned());
        }
        if names.is_empty() {
            return Err("empty protected check set".into());
        }
        Ok(names.into_iter().collect())
    }

    // verus-boundary 79d4b74bdf7d9a35938b7a7d1a1b699ec53b3d1b6058c1fb0a399553796fa27b Read protection twice and dispatch watch_green and request_after_green using the OS deadline.
    fn protected_watch(&mut self, args: &Args) -> CliOutput {
        let mut step = "required-set";
        let verdict: Result<(&str, String), String> = (|| {
            self.config.required_checks = self.protected_checks()?;
            step = "snapshot";
            let run = self.execute(args);
            let deadline = self.result["notification_deadline_reached"] == true;
            if !deadline {
                run?;
            }
            let outcome = if deadline {
                "timeout"
            } else {
                self.result["outcome"].as_str().unwrap_or("unknown")
            }
            .to_owned();
            if outcome == "passed" {
                step = "required-set";
                let final_checks = self.protected_checks()?;
                if !verified_snapshot::confirmed_requirements(
                    final_checks == self.config.required_checks,
                    self.started.elapsed() >= self.budget,
                ) {
                    return Err("unconfirmed required check set at deadline".into());
                }
            }
            let rows = self.result["checks"]
                .as_array()
                .ok_or("missing check observations")?;
            let observed_names = rows
                .iter()
                .map(|row| snapshot::field(row, "/name"))
                .collect::<Result<Vec<_>, _>>()?;
            let states = rows
                .iter()
                .map(|row| snapshot::field(row, "/state"))
                .collect::<Result<Vec<_>, _>>()?;
            let required = self
                .config
                .required_checks
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>();
            let head = self.result["observed_head"]
                .as_str()
                .ok_or("missing observed head")?;
            let expected = args.get("--head-sha")?;
            let complete = observed_names == required && states.len() == required.len();
            let policy_states: Vec<_> = states
                .iter()
                .map(|state| verified_snapshot::receipt_state(state, args.legacy_receipt))
                .collect();
            let detail = if verified_snapshot::watch_green(
                &outcome,
                expected,
                head,
                complete,
                &policy_states,
            ) {
                if verified_snapshot::request_after_green(
                    args.auto_merge,
                    self.result["pr_state"] == "OPEN",
                    self.result["draft"] == false,
                    self.result["auto_merge_requested"] == true,
                ) {
                    step = "auto-merge";
                    self.request_auto_merge(args.number()?, expected)?;
                }
                ("green", String::new())
            } else if deadline && args.legacy_receipt && head != expected {
                ("timeout", format!(" observed_head={head}"))
            } else if outcome == "stale" && head != expected {
                ("stale", format!(" observed_head={head}"))
            } else if head != expected {
                return Err("head mismatch".into());
            } else {
                match outcome.as_str() {
                    "closed" => ("closed", String::new()),
                    "conflict" => ("red", " check=mergeability state=CONFLICTING".into()),
                    "failed" if complete => {
                        let i = policy_states
                            .iter()
                            .position(|s| {
                                matches!(
                                    verified_snapshot::classify_check(s),
                                    verified_snapshot::CheckClass::Failed
                                )
                            })
                            .ok_or("no failed context")?;
                        (
                            "red",
                            format!(" check={} state={}", observed_names[i], states[i]),
                        )
                    }
                    "timeout" if complete => {
                        let missing = states.iter().filter(|s| **s == "MISSING").count();
                        let unfinished = states
                            .iter()
                            .filter(|s| {
                                matches!(
                                    verified_snapshot::classify_check(s),
                                    verified_snapshot::CheckClass::Pending
                                )
                            })
                            .count();
                        if unfinished == 0 {
                            return Err("missing pending observation".into());
                        }
                        (
                            "timeout",
                            format!(" pending={} missing={missing}", unfinished - missing),
                        )
                    }
                    _ => return Err("incomplete terminal evidence".into()),
                }
            };
            Ok(detail)
        })();
        match verdict {
            Ok((outcome, detail)) => protected_receipt(args, outcome, &detail),
            Err(error) => {
                if chinese() {
                    eprintln!("无法等待检查：{error}");
                } else {
                    eprintln!("watch unavailable: {error}");
                }
                protected_receipt(
                    args,
                    "query-unavailable",
                    &format!(" step={step} attempts=1"),
                )
            }
        }
    }

    // verus-boundary 2acfc76abee5b0c16b1a370d001622ec52e12ad3f2f569d68204043e91a78dae Read worktree settings and invoke the registered synchronization process.
    fn sync_default_branch(&mut self) -> Result<Option<Value>, String> {
        let path = self.root.join(".chrono-harness/worktree.json");
        if !path.try_exists().map_err(|e| e.to_string())? {
            return Ok(None);
        }
        checked_host_path(&path)?;
        let config = snapshot::response(&read_bounded(&path, PR_CONFIG_LIMIT)?)?;
        if config["schema"] != "chrono-worktree-config/v3" {
            return Err("unsupported worktree registration".into());
        }
        match config.get("sync_default_branch").and_then(Value::as_bool) {
            Some(false) => return Ok(None),
            None if config.get("sync_default_branch").is_some() => {
                return Err("invalid sync_default_branch".into());
            }
            _ => {}
        }
        let remote = snapshot::field(&config, "/remote")?;
        if !branch(remote) {
            return Err("invalid registered remote".into());
        }
        let git = snapshot::field(&config, "/git/program")?;
        let timeout = self.config.api_timeout_seconds;
        let urls = git_query(
            &self.root,
            git,
            timeout,
            &["remote", "get-url", "--all", remote],
        )?;
        let mut lines = urls.lines();
        let repo = lines.next().and_then(origin_repository);
        if lines.next().is_some()
            || !repo.is_some_and(|r| r.eq_ignore_ascii_case(&self.config.repository))
        {
            return Ok(Some(
                json!({"status":"skipped","reason":"remote_repository_mismatch"}),
            ));
        }
        let program = self
            .config
            .worktree_program
            .as_deref()
            .unwrap_or("chrono-worktree");
        let env = local_env();
        let executable = which::which_in(program, env.get("PATH"), &self.root)
            .map_err(|e| format!("cannot resolve worktree program: {e}"))?;
        let argv = [
            "sync-default".into(),
            "--host-root".into(),
            self.root
                .to_str()
                .ok_or("worktree root must be UTF-8")?
                .to_owned(),
        ];
        let process = gh_process::run(
            &self.root,
            &executable,
            &argv,
            &env,
            &[],
            Duration::from_secs(timeout),
            self.config.output_limit_bytes,
        )
        .map_err(|e| format!("sync-default: {e}"))?;
        self.result["receipts"]
            .as_array_mut()
            .unwrap()
            .push(process_receipt(&executable, &argv, &process));
        if let Some(failure) = process.failure {
            return Err(format!("sync-default: {failure}"));
        }
        if process.exit_code != Some(0) || process.signal.is_some() {
            return Err(format!(
                "sync-default failed (exit {:?}, signal {:?})",
                process.exit_code, process.signal
            ));
        }
        let mut reply = snapshot::response(&process.stdout)?;
        let sync = reply
            .get_mut("default_branch_sync")
            .ok_or("missing default_branch_sync")?;
        for field in ["status", "reason"] {
            if !sync[field].as_str().is_some_and(|s| !s.trim().is_empty()) {
                return Err(format!("invalid default_branch_sync.{field}"));
            }
        }
        Ok(Some(sync.take()))
    }

    // verus-boundary 53065727791c93fdf6ebe4e8fd672233bc613441f740c080fb216a8c6af7f3ec Decode REST fields for merge_state, merge_observation and sync_after_merge.
    fn read_merge(&mut self, number: u64, expected: Option<&str>) -> Result<bool, String> {
        let repository = self.config.repository.clone();
        let endpoint = format!("repos/{repository}/pulls/{number}");
        let pr = self.call(vec!["api".into(), endpoint], &[])?;
        if pr["number"].as_u64() != Some(number)
            || snapshot::field(&pr, "/base/repo/full_name")? != repository
        {
            return Err("unexpected repository or pull request number".into());
        }
        let head = snapshot::field(&pr, "/head/sha")?;
        if !snapshot::sha(head) {
            return Err("invalid observed head".into());
        }
        let base = snapshot::field(&pr, "/base/ref")?;
        let state = snapshot::field(&pr, "/state")?;
        let merged = pr["merged"].as_bool().ok_or("missing merged flag")?;
        let reported = verified_snapshot::merge_state(state, merged)
            .ok_or("inconsistent pull request merge state")?;
        let commit = if merged {
            let oid = snapshot::field(&pr, "/merge_commit_sha")?;
            if !snapshot::sha(oid) {
                return Err("invalid pull request merge commit".into());
            }
            Some(oid)
        } else {
            None
        };
        let outcome = verified_snapshot::merge_observation(
            expected.is_some_and(|sha| sha != head),
            state == "open",
            merged,
        );
        if state == "closed" {
            self.update_reminder(number, None);
        }
        self.result["pr_state"] = json!(reported);
        self.result["base"] = json!(base);
        self.result["observed_head"] = json!(head);
        self.result["merge_commit"] = json!(commit);
        self.result["outcome"] = json!(outcome);
        let ci = ["CI", "GITHUB_ACTIONS"]
            .iter()
            .any(|key| std::env::var_os(key).is_some_and(|v| !v.is_empty()));
        if pr["base"]["repo"]["default_branch"]
            .as_str()
            .is_some_and(|default| {
                branch(default)
                    && verified_snapshot::sync_after_merge(
                        outcome,
                        base,
                        default,
                        self.host_repository,
                        ci,
                    )
            })
        {
            match self.sync_default_branch() {
                Ok(None) => {}
                Ok(Some(sync)) => self.result["default_branch_sync"] = sync,
                Err(reason) => {
                    self.result["default_branch_sync"] = json!({"status":"failed","reason":reason})
                }
            }
        }
        Ok(outcome == "pending")
    }

    // verus-boundary e19bacb16e3442d3bd51ba3b063cfbeb779a635d3399944160c1338a084bfcda Consume notification frames and re-read merge state on selected events.
    fn watch_merge(&mut self, args: &Args) -> Result<(), String> {
        let number = args.number()?;
        let expected = args.values.get("--head-sha").map(String::as_str);
        if !self.read_merge(number, expected)? {
            return Ok(());
        }
        let mut frames = notification::Frames::stdin(
            (!args.no_deadline).then(|| self.started + self.budget),
            self.config.output_limit_bytes,
        )?;
        let mut readbacks = 0u64;
        let mut seen = Vec::new();
        loop {
            let event = frames.next(&mut self.result)?;
            if event
                .pointer("/repository/full_name")
                .and_then(Value::as_str)
                != Some(&self.config.repository)
                || event
                    .pointer("/pull_request/number")
                    .and_then(Value::as_u64)
                    != Some(number)
            {
                continue;
            }
            let action = event["action"].as_str();
            if action != Some("closed") && !(expected.is_some() && action == Some("synchronize")) {
                continue;
            }
            let key = json!([
                action,
                event.pointer("/pull_request/head/sha"),
                event.pointer("/pull_request/updated_at"),
                event.get("after")
            ]);
            if !verified_snapshot::remember_pr_event(&mut seen, key.to_string()) {
                continue;
            }
            readbacks += 1;
            self.result["notification_readbacks"] = json!(readbacks);
            self.result["receipts"].as_array_mut().unwrap().truncate(1);
            if !self.read_merge(number, expected)? {
                return Ok(());
            }
        }
    }

    // verus-boundary 8a88b75fc2f225b3d74703f960a83fa2fbf2cb265dd3c5438c273254bb023f07 Dispatch client I/O and wait according to finish_watch_mode and run_watch_outcome.
    fn execute(&mut self, args: &Args) -> Result<(), String> {
        if args.command == "pr-merge-watch" {
            return self.watch_merge(args);
        }
        if args.command == "run-watch" {
            return run_watch::watch(
                self,
                args.run_id()?,
                args.values.get("--head-sha").map(String::as_str),
                None,
            );
        }
        if args.command == "pr-open" {
            return self.open(args);
        }
        let number = args.number()?;
        let head = args.get("--head-sha")?;
        let read_snapshot = |client: &mut Self| -> Result<snapshot::Snapshot, String> {
            let observed = client.snapshot(number, head, args)?;
            // Protected watch has loaded live requirements and verified the source branch.
            if args.protected_receipt
                && client.result["auto_merge_requested"] != true
                && !observed.auto_merge_enabled
                && !observed.empty_latest
                && verified_snapshot::pull_request_open(&observed.state)
                && observed.mergeable != "CONFLICTING"
                && matches!(
                    verified_snapshot::open_auto_merge(
                        args.auto_merge,
                        args.draft,
                        observed.draft,
                        head,
                        &observed.head,
                        &observed.pr_head_oid,
                        observed.outcome,
                    ),
                    verified_snapshot::AutoMerge::Queue
                )
            {
                client.queue_auto_merge(&observed, head)?;
            }
            Ok(observed)
        };
        let mut current = read_snapshot(self)?;
        let wait_outcome =
            |value| verified_snapshot::receipt_wait_outcome(value, args.legacy_receipt);
        if args.command == "pr-status"
            || !verified_snapshot::wait_for_pr(wait_outcome(current.outcome))
        {
            return Ok(());
        }
        if args.values.contains_key("--run") {
            // A completed run only wakes the reader. The PR can still be pending.
            run_watch::watch(self, args.run_id()?, Some(head), Some(&current.branch))?;
            read_snapshot(self)?;
            return Ok(());
        }
        let mut frames = notification::Frames::stdin(
            Some(self.started + self.budget),
            self.config.output_limit_bytes,
        )?;
        let mut seen_events = Vec::new();
        let mut readbacks = 0u64;
        loop {
            let body = frames.next(&mut self.result)?;
            let Some(event) =
                notification::pr_event(&body, &self.config.repository, &self.config.base, &current)
            else {
                continue;
            };
            if !verified_snapshot::remember_pr_event(&mut seen_events, event.to_string()) {
                continue;
            }
            self.result["notification"] = event;
            self.result["receipts"].as_array_mut().unwrap().truncate(1);
            readbacks += 1;
            self.result["notification_readbacks"] = json!(readbacks);
            let next = read_snapshot(self)?;
            let base_changed = verified_snapshot::report_base_change(
                &next.state,
                &current.head,
                &next.head,
                &current.base_oid,
                &next.base_oid,
                next.outcome,
            );
            let progress = verified_snapshot::finish_pr_wait(
                next.outcome,
                next.checks != current.checks,
                &current.mergeable,
                &next.mergeable,
            );
            if verified_snapshot::finish_watch_mode(
                args.until_terminal || args.protected_receipt,
                wait_outcome(next.outcome),
                base_changed,
                progress,
            ) {
                if base_changed && !(args.until_terminal || args.protected_receipt) {
                    self.result["outcome"] = json!("changed");
                }
                return Ok(());
            }
            current = next;
        }
    }
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary 9bb7ecb897aa28ccd6a46284a58c1dd9ce9b14af5d633209adbd1d85fa4e1fe4 Pass OS arguments to the CLI with the default output sink.
pub fn run(raw: &[OsString]) -> CliOutput {
    let mut prefix = String::new();
    let mut result = run_with_open_number(raw, |number| {
        prefix = format!("{number}\n");
        Ok(())
    });
    result.stdout.insert_str(0, &prefix);
    result
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary 100cbd94e932c9d156899b215c63e21e127c306939491840a1afecd636581f66 Decode the command and publish results through the caller's sink.
pub fn run_with_open_number(
    raw: &[OsString],
    publish: impl FnMut(u64) -> std::io::Result<()>,
) -> CliOutput {
    if raw.len() == 1 && (raw[0] == "--help" || raw[0] == "-h") {
        return CliOutput {
            exit_code: 0,
            stdout: help(),
            stderr: String::new(),
        };
    }
    if raw.first().is_some_and(|arg| arg == "contribution-queue") {
        return contribution_queue::run(&raw[1..]);
    }
    if raw.first().is_some_and(|arg| arg == "pr-reminders") {
        return reminders::list(raw);
    }
    let mut result = json!({"schema":"chrono-pr-result/v3","pr_state":null,"merge_commit":null,"command":raw.first().and_then(|s|s.to_str()),"repository":null,"base":null,"pr":null,"expected_head":null,"observed_head":null,"outcome":"unknown","checks":[],"error":null,"receipts":[]});
    if raw.first().is_some_and(|name| name == "run-watch") {
        result = json!({"schema":"chrono-run-result/v1","command":"run-watch","repository":null,"run_id":null,"run":null,
            "expected_head":null,"observed_head":null,"outcome":"unknown","error":null,"receipts":[]});
    }
    let mut stderr = String::new();
    match Args::parse(raw) {
        Err(error) => result["error"] = json!(error),
        Ok(mut args) => {
            result["expected_head"] = json!(args.values.get("--head-sha"));
            if let Ok(number) = args.number() {
                result["pr"] = json!(number);
            }
            match Client::new(&args, result.clone()) {
                Err(_) if args.protected_receipt => {
                    return protected_receipt(&args, "query-unavailable", " step=setup attempts=0");
                }
                Err(error) => result["error"] = json!(error),
                Ok(mut client) => {
                    let receipt = execute_with_receipt(&mut client, &mut args, publish);
                    stderr = client.reminder_hint(&args.command);
                    if let Some(mut output) = receipt {
                        output.stderr.push_str(&stderr);
                        return output;
                    }
                    result = client.result;
                }
            }
        }
    }
    let exit_code = exit_code(&result);
    result["command_exit_code"] = json!(exit_code);
    CliOutput {
        exit_code,
        stdout: format!("{}\n", serde_json::to_string(&result).unwrap()),
        stderr,
    }
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary 08588a852957a4aacb46948d0f3133c8238b5b5a2d9aeab70e2407c14d01adb1 Publish PR output and surface receipt callback failures.
fn execute_with_receipt(
    client: &mut Client,
    args: &mut Args,
    mut publish: impl FnMut(u64) -> std::io::Result<()>,
) -> Option<CliOutput> {
    if args.protected_receipt {
        return Some(client.protected_watch(args));
    }
    if let Err(error) = client.execute(args) {
        client.result["outcome"] = json!("unknown");
        client.result["error"] = json!(error);
    } else if args.watch_receipt
        && (matches!(
            client.result["outcome"].as_str(),
            Some("conflict" | "failed" | "pending")
        ) || verified_snapshot::opened_or_existing(
            client.result["outcome"].as_str().unwrap_or("unknown"),
        ))
    {
        let number = client.result["pr"].as_u64().expect("accepted PR number");
        if let Err(error) = publish(number) {
            return Some(CliOutput {
                exit_code: 2,
                stdout: String::new(),
                stderr: format!("cannot publish opened PR number: {error}\n"),
            });
        }
        let head = client.result["expected_head"]
            .as_str()
            .expect("accepted PR head");
        args.values.insert("--pr".into(), number.to_string());
        args.values.insert("--head-sha".into(), head.into());
        if client.result["outcome"] == "conflict" {
            return Some(protected_receipt(
                args,
                "red",
                " check=mergeability state=CONFLICTING",
            ));
        }
        let draft = args.draft || client.result["draft"] == true;
        if draft && client.result["outcome"] == "failed" {
            if let Some(row) = client.result["checks"].as_array().and_then(|checks| {
                checks.iter().find(|row| {
                    matches!(
                        verified_snapshot::classify_check(row["state"].as_str().unwrap_or("")),
                        verified_snapshot::CheckClass::Failed
                    )
                })
            }) {
                return Some(protected_receipt(
                    args,
                    "red",
                    &format!(
                        " check={} state={}",
                        row["name"].as_str().unwrap(),
                        row["state"].as_str().unwrap()
                    ),
                ));
            }
        }
        if draft {
            return Some(CliOutput {
                exit_code: 0,
                stdout: String::new(),
                stderr: String::new(),
            });
        }
        args.command = "pr-watch".into();
        args.protected_receipt = true;
        client.started = Instant::now();
        client.budget = Duration::from_secs(client.config.watch_timeout_seconds);
        return Some(client.protected_watch(args));
    }
    None
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary 11881a9f24e932395c58a57e80ad6d3c685b435134df05376ba796264ae00821 Format watch_receipt_exit and observed PR fields.
fn protected_receipt(args: &Args, outcome: &str, detail: &str) -> CliOutput {
    let number = args.number().unwrap();
    let head = args.get("--head-sha").unwrap();
    CliOutput {
        exit_code: verified_snapshot::watch_receipt_exit(outcome),
        stdout: format!("PR_WATCH_RESULT pr={number} outcome={outcome}{detail} head_sha={head}\n"),
        stderr: String::new(),
    }
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary 5d2f0fb4450c3190b4a5b4f4de654d82e13f1a3bbab1d6469d94377d698d68c6 Read a JSON outcome for outcome_exit.
fn exit_code(result: &Value) -> u8 {
    verified_snapshot::outcome_exit(result["outcome"].as_str().unwrap_or("unknown"))
}

#[cfg(not(verus_keep_ghost))]
use verus_builtin_macros::verus;
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

verus! {
/// An already validated terminal PR can settle its object even when the
/// separate check rollup is ambiguous. An OPEN snapshot needs valid checks.
pub fn record_pr_observation(active: bool, checks_valid: bool) -> (record: bool)
    ensures record == (!active || checks_valid),
{
    !active || checks_valid
}
}
