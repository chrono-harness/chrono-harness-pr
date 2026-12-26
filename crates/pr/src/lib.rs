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
mod reminders;
#[path = "run_watch.rs"]
pub(crate) mod run_watch;
#[path = "snapshot.rs"]
pub(crate) mod snapshot;
#[cfg(not(verus_keep_ghost))]
pub mod verified_snapshot;
#[cfg(not(verus_keep_ghost))]
#[path = "notification.rs"]
mod watch_timer;

#[cfg(verus_keep_ghost)]
use super::same_text;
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
use verified_snapshot::same_text;

#[cfg(not(verus_keep_ghost))]
// verus-boundary 5722b040550b855ee41c280f20a97b7d476d104b6ab76f9c692a750f7d12fe9d Read the locale environment variable.
fn chinese() -> bool {
    std::env::var_os("CHRONO_CLI_LOCALE")
        .as_deref()
        .and_then(|value| value.to_str())
        .is_some_and(|locale| same_text(locale, "zh-CN"))
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary f4dc6246e8041cbc8611e768f22af29b435a483380b8fd7b231ebbc03ecdceaf Render localized usage strings.
fn help() -> String {
    const COMMANDS: &str = "chrono-pr contribution-queue --repo ORGANIZATION/REPOSITORY [--pr NUMBER]\nchrono-pr pr-open --head [OWNER:]BRANCH (--head-sha SHA | --resolve-head) (--title TITLE --body-file FILE | --message-file FILE) [--allow-conflict] [--draft] [--auto-merge] [--watch-receipt] [--base BRANCH] [--repository OWNER/REPO] [--timeout-seconds N] [--api-timeout-seconds N] [--interval-seconds N]\nchrono-pr pr-status --pr NUMBER --head-sha SHA [--allow-conflict] [--base BRANCH]\nchrono-pr pr-watch --pr NUMBER --head-sha SHA [--run ID] [--allow-conflict] [--until-terminal] [--protected-receipt | --legacy-receipt] [--base BRANCH] [--repository OWNER/REPO] [--timeout-seconds N] [--api-timeout-seconds N] [--interval-seconds N]\nchrono-pr pr-merge-watch --pr NUMBER [--head-sha SHA] [--repository OWNER/REPO] [--timeout-seconds N | --no-deadline]\nchrono-pr pr-reminders [--host-root ROOT]\nchrono-pr run-watch --run ID [--head-sha SHA]\n";
    let usage = if chinese() {
        "PR 等待只通过 gh 出站核实原 PR，不接收 Webhook 或标准输入事件。核实间隔为 60 到 3600 秒，默认 60 秒。\npr-watch --run ID 等待一次指定的 Actions 运行并核实原 PR。\n所有远端命令可加 [--host-root ROOT] [--config .chrono-harness/pr.json]\nJSON 结果的退出码为 0 完成、1 失败或关闭或冲突、2 未知或错误、3 待定或变化、4 提交已更新。\n"
    } else {
        "PR waits recheck the original PR through outbound gh calls only. Webhooks and stdin events are never accepted. The interval is 60 to 3600 seconds and defaults to 60.\npr-watch --run ID waits for one Actions run and rechecks the original PR.\nAll remote commands accept [--host-root ROOT] [--config .chrono-harness/pr.json]\nJSON exits 0 complete, 1 failed/closed/conflict, 2 unknown/error, 3 pending/changed, 4 stale.\n"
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
    // verus-boundary 25177ce85fd28ad03a6f84ec5f529d3ec4571a62f8d6fb2f1cc3dee3be64c86e Decode strings and check names for validate_host, valid_config and config_limits.
    fn validate(&self) -> Result<(), String> {
        verified_snapshot::validate_host(&self.schema, valid_repository(&self.repository), || {
            let tool = |s: &str| !s.is_empty() && !s.contains('\0');
            verified_snapshot::valid_config(
                branch(&self.base),
                tool(&self.gh),
                self.gh_app.as_deref().is_none_or(tool),
                self.required_checks.len(),
                self.required_checks
                    .iter()
                    .collect::<std::collections::BTreeSet<_>>()
                    .len(),
                self.required_checks.iter().all(|s| {
                    verified_snapshot::protected_name(
                        s,
                        s.trim().is_empty(),
                        s.chars().any(char::is_control),
                    )
                    .is_ok()
                }),
                verified_snapshot::config_limits(
                    self.api_timeout_seconds,
                    self.watch_timeout_seconds,
                    self.watch_interval_seconds,
                    self.output_limit_bytes,
                ),
            )
        })
        .map_err(str::to_owned)
    }
}

#[cfg(not(verus_keep_ghost))]
struct Args {
    command: String,
    values: BTreeMap<String, String>,
    interval_seconds: Option<u64>,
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
    // verus-boundary 25d4e05709d9dcb2bde5acbb26d56abd74a568721c098e0b3005b24703bef4b0 Decode OS strings and spellings for parse_action, check_switch, check_value, cli_interval, initial_id, watch_run_options, cli_head and message_options.
    fn parse(raw: &[OsString]) -> Result<Self, String> {
        let raw = raw
            .iter()
            .map(|s| s.to_str().ok_or("arguments must be UTF-8"))
            .collect::<Result<Vec<_>, _>>()?;
        let command = *raw.first().ok_or("missing command; use --help")?;
        use verified_snapshot::{ClientAction, InitialId, OptionError, Switch, ValueKey};
        let action = verified_snapshot::parse_action(command)?;
        let mut result = Self {
            command: command.into(),
            values: BTreeMap::new(),
            interval_seconds: None,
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
            let switch = match flag {
                "--allow-conflict" => Some((Switch::Conflict, &mut result.allow_conflict)),
                "--resolve-head" => Some((Switch::Open, &mut result.resolve_head)),
                "--draft" => Some((Switch::Open, &mut result.draft)),
                "--auto-merge" => Some((Switch::Open, &mut result.auto_merge)),
                "--watch-receipt" => Some((Switch::Open, &mut result.watch_receipt)),
                "--protected-receipt" | "--legacy-receipt" => {
                    Some((Switch::Receipt, &mut result.protected_receipt))
                }
                "--until-terminal" => Some((Switch::Terminal, &mut result.until_terminal)),
                "--no-deadline" => Some((Switch::NoDeadline, &mut result.no_deadline)),
                _ => None,
            };
            let diagnostic = |error| match error {
                OptionError::Unknown => format!("unknown option {flag}"),
                OptionError::Duplicate => format!("duplicate {flag}"),
                OptionError::Receipt => "select exactly one receipt mode".into(),
                OptionError::Missing => format!("missing value for {flag}"),
                OptionError::Invalid => format!("invalid or repeated option {flag}"),
            };
            if let Some((key, field)) = switch {
                verified_snapshot::check_switch(&action, key, *field).map_err(diagnostic)?;
                *field = true;
                if flag == "--legacy-receipt" {
                    result.legacy_receipt = true;
                }
                index += 1;
                continue;
            }
            let key = match flag {
                "--host-root" | "--config" | "--head-sha" => ValueKey::Common,
                "--head" | "--title" | "--body-file" | "--message-file" => ValueKey::Open,
                "--pr" => ValueKey::Pr,
                "--run" => ValueKey::Run,
                "--base" => ValueKey::Base,
                "--repository" => ValueKey::Repository,
                "--timeout-seconds" => ValueKey::Timeout,
                "--api-timeout-seconds" => ValueKey::ApiTimeout,
                "--interval-seconds" => ValueKey::Interval,
                _ => ValueKey::Unknown,
            };
            let next = raw.get(index + 1).copied();
            let value = verified_snapshot::check_value(
                &action,
                key,
                result.values.contains_key(flag),
                next,
                next.is_some_and(|value| value.contains('\0')),
            )
            .map_err(diagnostic)?;
            result.values.insert(flag.into(), value.into());
            index += 2;
        }
        if let Some(interval) = result.values.get("--interval-seconds") {
            let seconds =
                verified_snapshot::cli_interval(interval.as_bytes(), interval.parse().ok())
                    .ok_or("--interval-seconds requires an integer from 60 to 3600")?;
            result.interval_seconds = Some(seconds);
        }
        match verified_snapshot::initial_id(
            &action,
            result.values.contains_key("--run"),
            result.no_deadline,
            result.values.contains_key("--timeout-seconds"),
        )? {
            InitialId::SelectedRun => {
                result.run_id()?;
                if !verified_snapshot::watch_run_options(
                    result.protected_receipt,
                    result.until_terminal,
                    result.interval_seconds.is_some(),
                ) {
                    return Err("--run selects one run using the configured interval; incompatible with receipt modes, --until-terminal and --interval-seconds".into());
                }
            }
            InitialId::Run => {
                result.run_id()?;
            }
            InitialId::Merge => {
                result.number()?;
            }
            InitialId::None => {}
        }
        if verified_snapshot::cli_head(
            &action,
            result.resolve_head,
            result.values.contains_key("--head-sha"),
        )? && !snapshot::sha(result.get("--head-sha")?)
        {
            return Err("--head-sha must be 40 lowercase hex digits".into());
        }
        match action {
            ClientAction::Open => {
                open_head(result.get("--head")?)?;
                verified_snapshot::message_options(
                    result.values.contains_key("--message-file"),
                    result.values.contains_key("--title"),
                    result.values.contains_key("--body-file"),
                )?;
            }
            ClientAction::Snapshot(_) => {
                result.number()?;
            }
            ClientAction::RunWatch | ClientAction::MergeWatch => {}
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
    // verus-boundary 08b35f75069833394a7389c834f4e63ca36ffd5a4eb31e723b6c6b8c47f72119 Pass CLI bytes and Rust's bounded u64 conversion to run_number.
    fn run_id(&self) -> Result<u64, String> {
        let raw = self.get("--run")?;
        run_watch::run_number(raw.as_bytes(), raw.parse::<u64>().ok())
            .ok_or_else(|| "invalid run ID".into())
    }
    // verus-boundary 95dbeef6685be74e2ef59e4cb8cf9ad9c8cafc1aa13d916f8e2e05de72f66a49 Decode the PR argument for parse_pr_number.
    fn number(&self) -> Result<u64, String> {
        verified_snapshot::parse_pr_number(self.get("--pr")?.as_bytes(), 0)
            .ok_or_else(|| "invalid PR number".into())
    }
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary 77a6f032b3c0580c9bf23313266c374214cc6e5ae4b9bc02cf3090dd0025290f Split the GitHub path for repository_path and github_name.
fn valid_repository(value: &str) -> bool {
    value.split_once('/').is_some_and(|(owner, name)| {
        verified_snapshot::repository_path(repository_part(owner), name, repository_part(name))
    })
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary 6977886325734c9f3aeb392ba867bcf9850ab6ff58c89323882b0d885cc501e5 Pass repository string bytes to github_name in RepositoryPart mode.
fn repository_part(part: &str) -> bool {
    verified_snapshot::github_name(part.as_bytes(), verified_snapshot::NameKind::RepositoryPart)
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary 42c81b4c4f7f9e12ef7f62b2d0f7ada973465bc9d02fd19c431d720755ffd2a5 Decode the optional owner and pass both components to head_syntax.
fn open_head(value: &str) -> Result<(Option<&str>, &str), String> {
    let (owner, name) = match value.split_once(':') {
        Some((owner, name)) => (Some(owner), name),
        None => (None, value),
    };
    verified_snapshot::head_syntax(owner.map(repository_part), branch(name))?;
    Ok((owner, name))
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary b34dbae2d8a1a3f2dba6504ecf4874a95228be06702b7e83471e91d42b9ccf12 Supply UTF-8 bytes and Unicode control and whitespace observations to valid_branch.
fn branch(value: &str) -> bool {
    verified_snapshot::valid_branch(
        value.as_bytes(),
        value.chars().any(|c| c.is_control() || c.is_whitespace()),
    )
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary d8075b756da6566ffe6e843078dab1a22c832d7d48fcd7548dabbe6d18d24d10 Open the file and return the bytes requested by bounded_file.
fn read_bounded(path: &Path, limit: usize) -> Result<Vec<u8>, String> {
    verified_snapshot::bounded_file(
        limit,
        |count| {
            let mut data = Vec::new();
            fs::File::open(path)
                .map_err(|e| format!("{}: {e}", path.display()))?
                .take(count)
                .read_to_end(&mut data)
                .map_err(|e| e.to_string())?;
            Ok(data)
        },
        format!("{} exceeds byte limit", path.display()),
    )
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
// verus-boundary 47b6254907ee2cc78bce8443feed0cd8b0d06e372841fc23c27a7f7c730bf57e Decode UTF-8 and the JSON slice selected by origin_payload, then bind_origin to the requested branch.
fn worktree_origin_line<'a>(bytes: &'a [u8], branch: &str) -> Result<&'a str, String> {
    #[derive(Deserialize)]
    struct OriginBranch {
        branch_ref: String,
    }

    let invalid = "invalid worktree origin header; see original receipt";
    let text = std::str::from_utf8(bytes).map_err(|_| invalid)?;
    let (start, stop, end) = verified_snapshot::origin_payload(bytes).ok_or(invalid)?;
    let payload = text.get(start..stop).ok_or(invalid)?;
    let origin: OriginBranch = serde_json::from_str(payload).map_err(|_| invalid)?;
    verified_snapshot::bind_origin(
        text.get(..end).ok_or(invalid)?,
        &origin.branch_ref,
        branch,
        || {
            format!(
                "worktree origin branch {:?} does not match requested branch {branch:?}",
                origin.branch_ref
            )
        },
    )
}

#[cfg(not(verus_keep_ghost))]
use verified_snapshot::{GitQuery, PR_CONFIG_LIMIT};

#[cfg(not(verus_keep_ghost))]
// verus-boundary cca739cf668b8d705cd37ed3ac05c80feba557b958416dd52d2402a660031a12 Report filesystem canonicalization and path equality to host_path.
fn checked_host_path(path: &Path) -> Result<(), String> {
    verified_snapshot::host_path(
        fs::canonicalize(path)
            .map(|observed| observed == path)
            .map_err(|e| format!("{}: {e}", path.display())),
        format!("{} must not contain symlinks", path.display()),
    )
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary 15b5598b130659150dc130b8215cde2c97ca6f740b9732dfd3dedcd73b9721b7 Split the Git URL and pass scheme, host comparison and repository syntax to git_origin.
fn origin_repository(url: &str) -> Option<&str> {
    let (scheme, host, path) = match url.split_once("://") {
        Some((scheme, rest)) => {
            let (authority, path) = rest.split_once('/')?;
            let host = authority.rsplit('@').next()?.split(':').next()?;
            (Some(scheme), host, path)
        }
        None => {
            let (authority, path) = url.split_once(':')?;
            (None, authority.rsplit('@').next()?, path)
        }
    };
    let path = path.trim_end_matches('/');
    let repository = path.strip_suffix(".git").unwrap_or(path);
    verified_snapshot::git_origin(
        scheme,
        host.eq_ignore_ascii_case("github.com"),
        repository,
        valid_repository(repository),
    )
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary c18a173463bdb1746b16eef1276af5c78f8aff4131bf325727e5e57913fdf490 Read the file selected by actions_event and pass decoded observations to event_target.
fn event_base(repository: &str) -> Result<Option<String>, String> {
    let Some(path) = verified_snapshot::actions_event(
        std::env::var("GITHUB_ACTIONS").ok().as_deref(),
        std::env::var_os("GITHUB_EVENT_PATH"),
    ) else {
        return Ok(None);
    };
    let event: Value =
        serde_json::from_slice(&read_bounded(Path::new(&path), 16 * PR_CONFIG_LIMIT)?)
            .map_err(|e| format!("GitHub event: {e}"))?;
    let identity = &event["repository"];
    let same = identity["full_name"]
        .as_str()
        .is_some_and(|name| name.eq_ignore_ascii_case(repository));
    let target = identity["default_branch"].as_str();
    Ok(
        verified_snapshot::event_target(same, target, target.is_some_and(branch))
            .map(str::to_owned),
    )
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary 7dbe2522bb374629c39c80e4ee4b228f9ccf001ded89b3067bc441a54d6f6c75 Read available Unicode values for local_settings and apply its prompt override.
fn local_env() -> BTreeMap<String, String> {
    let (keys, prompt, value) = verified_snapshot::local_settings();
    let mut env: BTreeMap<String, String> = keys
        .into_iter()
        .filter_map(|key| std::env::var(key).ok().map(|value| (key.into(), value)))
        .collect();
    env.insert(prompt.into(), value.into());
    env
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary 7649a77d63006952c5c3e09f93c8f70274398fe5432431ef2a9205cfd0bf3017 Execute git_arguments under bounded IO and decode only the output accepted by git_output.
fn git_query(
    root: &Path,
    program: &str,
    timeout: u64,
    query: GitQuery<'_>,
) -> Result<String, String> {
    let env = local_env();
    let git = which::which_in(program, env.get("PATH"), root)
        .map_err(|e| format!("cannot resolve git: {e}"))?;
    let (args, seconds, limit) = verified_snapshot::git_arguments(query, timeout);
    let operation = args.join(" ");
    let argv = args.into_iter().map(str::to_owned).collect::<Vec<_>>();
    let process = gh_process::run(
        root,
        &git,
        &argv,
        &env,
        &[],
        Duration::from_secs(seconds),
        limit,
    )
    .map_err(|e| format!("git {operation}: {e}"))?;
    // Git diagnostics and an origin URL may contain credentials.
    verified_snapshot::git_output(
        process
            .failure
            .map(|failure| format!("git {operation}: {failure}")),
        process.exit_code,
        process.signal,
        || {
            format!(
                "git {operation} failed (exit {:?}, signal {:?})",
                process.exit_code, process.signal
            )
        },
        || {
            String::from_utf8(process.stdout)
                .map_err(|_| format!("git {operation}: output is not UTF-8"))
        },
    )
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary 299f0729b068047a65b716d8c2145ec3e0f9110d27e05fb34ea1aa4ca504d4ae Read JSON, Git and file observations for policy_timeout, default_branch, policy_scope, policy_check and install_policy.
fn initialize_pr_config(root: &Path, path: &Path) -> Result<(), String> {
    use std::io::{ErrorKind, Write};

    let directory = path.parent().expect("default config has a parent");
    checked_host_path(directory)?;
    let policy_path = directory.join("pr-policy.json");
    checked_host_path(&policy_path)?;
    let mut policy: serde_json::Map<String, Value> =
        serde_json::from_slice(&read_bounded(&policy_path, PR_CONFIG_LIMIT)?)
            .map_err(|e| format!("{}: {e}", policy_path.display()))?;
    let timeout = verified_snapshot::policy_timeout(
        policy.contains_key("repository"),
        policy.contains_key("base"),
        policy.get("api_timeout_seconds").and_then(Value::as_u64),
    )?;
    let query = |request| git_query(root, "git", timeout, request);
    let url = query(GitQuery::Origin)?;
    let repository =
        origin_repository(url.trim()).ok_or("origin must identify a GitHub owner/repository")?;
    let base = verified_snapshot::default_branch(event_base(repository), || {
        let refs = query(GitQuery::Head)?;
        let mut targets = refs.lines().filter_map(|line| {
            line.strip_prefix("ref: refs/heads/")?
                .strip_suffix("\tHEAD")
        });
        let first = targets.next();
        let target =
            verified_snapshot::symref(first, first.is_some_and(branch), targets.next().is_some())?;
        Ok(target.to_owned())
    })?;

    if let Some(scoped) = policy.remove("additional_required_checks_by_repository") {
        let scoped: BTreeMap<String, Vec<String>> =
            serde_json::from_value(scoped).map_err(|e| format!("pr-policy.json: {e}"))?;
        let required = policy
            .get_mut("required_checks")
            .and_then(Value::as_array_mut)
            .ok_or("pr-policy.json: expected a required_checks array")?;
        let mut repositories = std::collections::BTreeSet::new();
        for (name, checks) in scoped {
            if !verified_snapshot::policy_scope(valid_repository(&name), || {
                repositories.insert(name.to_ascii_lowercase())
            }) {
                return Err(format!(
                    "pr-policy.json: invalid or duplicate repository {name}"
                ));
            }
            let selected = name.eq_ignore_ascii_case(repository);
            for check in checks {
                let add = verified_snapshot::policy_check(
                    &check,
                    check.trim().is_empty(),
                    check.chars().any(char::is_control),
                    selected,
                    || required.iter().any(|existing| existing == &check),
                )
                .ok_or_else(|| format!("pr-policy.json: invalid check for {name}"))?;
                if add {
                    required.push(Value::String(check));
                }
            }
        }
    }

    policy.insert("repository".into(), json!(repository));
    policy.insert("base".into(), json!(base));
    let mut bytes = serde_json::to_vec(&policy).map_err(|e| e.to_string())?;
    bytes.push(b'\n');
    verified_snapshot::install_policy(
        bytes.len(),
        PR_CONFIG_LIMIT,
        "generated PR config exceeds byte limit".to_owned(),
        || {
            serde_json::from_slice::<Config>(&bytes)
                .map_err(|e| format!("pr-policy.json: {e}"))?
                .validate()
        },
        || {
            let publish_error = |e| (false, format!("{}: {e}", path.display()));
            let mut temp = tempfile::NamedTempFile::new_in(directory).map_err(publish_error)?;
            temp.write_all(&bytes).map_err(publish_error)?;
            temp.persist_noclobber(path).map(|_| ()).map_err(|e| {
                (
                    e.error.kind() == ErrorKind::AlreadyExists,
                    format!("{}: {}", path.display(), e.error),
                )
            })
        },
    )
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary d3bb8aad343b5b158a9d3b3a0d0ca358bc2470d90376f7d1e0f218da4c08896b Decode gh error metadata and render the status and diagnosis selected by diagnose_github.
fn github_guidance(code: u32, stderr: &[u8], body: Option<&Value>) -> Option<String> {
    let mut message = String::from_utf8_lossy(stderr).to_ascii_lowercase();
    if let Some(body) = body {
        // Inspect only error metadata. A successful response can contain arbitrary PR text.
        for item in std::iter::once(body).chain(body["errors"].as_array().into_iter().flatten()) {
            for key in ["message", "type"] {
                if let Some(text) = item[key].as_str() {
                    message.push('\n');
                    message.push_str(&text.to_ascii_lowercase());
                }
            }
        }
    }
    let status = body.and_then(|v| v["status"].as_str()).unwrap_or("");
    let (status, failure) = verified_snapshot::diagnose_github(code, status, message.as_bytes());
    let hint = match failure {
        GithubFailure::RateLimit => "GitHub rate limit reached. Check the reset time.",
        GithubFailure::Authentication => {
            "GitHub authentication failed. Check the active gh credentials and their expiry."
        }
        GithubFailure::Integration => {
            "GitHub denied access to the integration. Ask the GitHub App administrator to verify installation access and permissions for this operation."
        }
        GithubFailure::Permission => {
            "GitHub denied access. Ask the repository administrator to verify the active credential's permissions for this operation."
        }
        GithubFailure::Other => return None,
    };
    Some(match status {
        Some(status) => format!("HTTP {status}. {hint}"),
        None => hint.to_owned(),
    })
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary 1ff053853c169d1a2abb839d61a43364128626f29c070bd5cbe1f727a243dcf8 Decode generated gh fields and render the label and optional fork selected by request_identity.
fn github_request(argv: &[String], repository: &str) -> String {
    let field = |prefix: &str| argv.iter().find_map(|arg| arg.strip_prefix(prefix));
    let (operation, fork) = verified_snapshot::request_identity(
        &argv[0],
        &argv[1],
        repository.as_bytes(),
        argv.get(3).map_or("", String::as_str),
        field("ref=").is_some(),
        field("owner=").zip(field("name=")),
    );
    match fork {
        Some((owner, name)) => format!("{operation} for {owner}/{name}"),
        None => format!("{operation} for {repository}"),
    }
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary bc62a49872f9191442f20657f5d83b61e1654e46195a2b7ab187b7a552e79c50 Pass both environment values to mask_credentials before the client publishes either stream.
fn redact_credentials(stream: &mut Vec<u8>, env: &BTreeMap<String, String>) {
    verified_snapshot::mask_credentials(
        stream,
        env.get("GH_TOKEN").map_or("", String::as_str),
        env.get("GITHUB_TOKEN").map_or("", String::as_str),
    );
}

#[cfg(not(verus_keep_ghost))]
struct Client<'a> {
    root: PathBuf,
    host_repository: bool,
    config: Config,
    executable: String,
    env: BTreeMap<String, String>,
    started: Instant,
    budget: Duration,
    wait: &'a mut dyn FnMut(Duration),
    no_deadline: bool,
    result: Value,
    watch_head_branch: Option<(String, String)>,
    required_apps: verified_snapshot::AppBindings,
}

#[cfg(not(verus_keep_ghost))]
impl<'a> Client<'a> {
    // verus-boundary ac8f35f4c5f8fa6dba22dc6486b8dd03ba0a55b8e22e0dcb7db7d78b7abf377c Apply config_source, client_settings and client_budget to OS paths, config and clock observations.
    fn new(args: &Args, result: Value, wait: &'a mut dyn FnMut(Duration)) -> Result<Self, String> {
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
        use verified_snapshot::ConfigSource;
        let action = verified_snapshot::client_action(&args.command);
        let normal = Path::new(config_path)
            .components()
            .all(|part| matches!(part, std::path::Component::Normal(_)));
        let path = root.join(config_path);
        match verified_snapshot::config_source(
            normal,
            &action,
            args.values.contains_key("--config"),
            || fs::symlink_metadata(&path).is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound),
        ) {
            ConfigSource::Reject => return Err("config must be relative to the host".into()),
            ConfigSource::Initialize => initialize_pr_config(&root, &path)?,
            ConfigSource::Read => {}
        }
        checked_host_path(&path)?;
        let config_bytes = read_bounded(&path, PR_CONFIG_LIMIT)?;
        let mut config: Config =
            serde_json::from_slice(&config_bytes).map_err(|e| e.to_string())?;
        let requested = args.values.get("--repository");
        let settings = verified_snapshot::client_settings(
            &action,
            requested.map(|repo| repo.eq_ignore_ascii_case(&config.repository)),
        );
        if settings.overrides {
            if let Some(repository) = requested {
                config.repository = repository.clone();
            }
            let seconds = |key: &str| args.values.get(key).map(|s| s.parse::<u64>()).transpose();
            (config.watch_timeout_seconds, config.api_timeout_seconds) =
                verified_snapshot::request_limits(
                    config.watch_timeout_seconds,
                    config.api_timeout_seconds,
                    seconds("--timeout-seconds"),
                    seconds("--api-timeout-seconds"),
                )?;
        }
        config.validate()?;
        config.watch_interval_seconds = args.interval_seconds.or(config.watch_interval_seconds);
        if settings.bind_base {
            let target = verified_snapshot::checked_target(
                &config.base,
                args.values.get("--base").map(String::as_str),
                branch,
            )?;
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
        let budget = Duration::from_secs(verified_snapshot::client_budget(
            settings.waiting,
            config.watch_timeout_seconds,
            config.api_timeout_seconds,
        ));
        let mut client = Self {
            root,
            host_repository: settings.host,
            config,
            executable: executable.to_str().ok_or("gh path must be UTF-8")?.into(),
            env,
            started: Instant::now(),
            budget,
            wait,
            no_deadline: args.no_deadline,
            result,
            watch_head_branch: None,
            required_apps: verified_snapshot::AppBindings::new(),
        };
        client.result["repository"] = json!(client.config.repository);
        client.result["base"] = json!(client.config.base);
        Ok(client)
    }

    // verus-boundary 0aa079a3b341ef64d1a7496c106c9a83ba36bbb545d433bebc17e355dba63037 Resolve the helper and project credentials, helper_success and graphic_token into the per-command environment.
    fn command_env(&self, creating: bool, deadline: Instant) -> BTreeMap<String, String> {
        let mut env = self.env.clone();
        use verified_snapshot::Credentials;
        let has_token = env.get("GITHUB_TOKEN").is_some_and(|s| !s.is_empty());
        let plan =
            verified_snapshot::credentials(self.config.gh_app.as_deref(), creating, has_token);
        if matches!(plan, Credentials::Inherit) {
            return env;
        }
        env.remove("GH_TOKEN");
        let Credentials::Refresh(helper, key) = plan else {
            return env;
        };
        let Ok(executable) = which::which_in(helper, env.get("PATH"), &self.root) else {
            return env;
        };
        let remaining = deadline.saturating_duration_since(Instant::now());
        if gh_process::launch_window(remaining.as_nanos()).is_err() {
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
        if !verified_snapshot::helper_success(
            secret.exit_code,
            secret.failure.is_some(),
            secret.signal.is_some(),
        ) {
            return env;
        }
        if let Ok(text) = std::str::from_utf8(&secret.stdout) {
            let token = text.trim_end_matches(['\n', '\r']);
            if verified_snapshot::graphic_token(token.as_bytes()) {
                env.insert(key.into(), token.into());
            }
        }
        env
    }

    // verus-boundary 5c911378b8e46eec5986e3f2f6b746c42eb0363c1996ff95aa61d6ff364a3be2 Pass gh argv through the bounded process adapter.
    fn call(&mut self, argv: Vec<String>, input: &[u8]) -> Result<Value, String> {
        self.call_bounded(argv, input, self.config.output_limit_bytes)
            .map(|(value, _)| value)
    }

    // verus-boundary 1e60aff684eff93ba96c0a9f924e0a0b1ed542ca3543c020f77a9589af348085 Apply command_plan and launch_window to the OS clock, record streams and decode command_reply.
    fn call_bounded(
        &mut self,
        argv: Vec<String>,
        input: &[u8],
        limit: usize,
    ) -> Result<(Value, usize), String> {
        let plan = gh_process::command_plan(
            &argv,
            self.no_deadline,
            self.budget
                .saturating_sub(self.started.elapsed())
                .as_nanos(),
            Duration::from_secs(self.config.api_timeout_seconds).as_nanos(),
        )?;
        let deadline = Instant::now() + Duration::from_nanos(plan.timeout_ns);
        let env = self.command_env(plan.creating, deadline);
        let remaining = gh_process::launch_window(
            deadline
                .saturating_duration_since(Instant::now())
                .as_nanos(),
        )?;
        let mut process = gh_process::run(
            &self.root,
            Path::new(&self.executable),
            &argv,
            &env,
            input,
            Duration::from_nanos(remaining),
            limit,
        )
        .map_err(|err| format!("gh process: {err}"))?;
        let bytes = process.stdout.len().saturating_add(process.stderr.len());
        redact_credentials(&mut process.stderr, &env);
        redact_credentials(&mut process.stdout, &env);
        let mut receipt = process_receipt(Path::new(&self.executable), &argv, &process);
        if plan.watching {
            receipt["stdout_discarded"] = json!(true);
        }
        self.result["receipts"]
            .as_array_mut()
            .unwrap()
            .push(receipt);
        use verified_snapshot::CommandReply;
        let value = match verified_snapshot::command_reply(
            process.failure,
            process.exit_code,
            process.signal,
            plan.creating,
        ) {
            CommandReply::TransportFailure(failure) => Err(failure),
            CommandReply::Signal(signal) => Err(format!(
                "GitHub command terminated by signal {signal}; see original receipt"
            )),
            CommandReply::MissingStatus => Err(
                "GitHub command ended without an exit code or signal; see original receipt".into(),
            ),
            CommandReply::Nonzero(code) => {
                let body = snapshot::response(&process.stdout).ok();
                let mut error = format!("GitHub command exited {code}; see original receipt");
                if let Some(hint) = github_guidance(code, &process.stderr, body.as_ref()) {
                    let request = github_request(&argv, &self.config.repository);
                    error = format!("GitHub command exited {code}. {request}. {hint}");
                }
                Err(error)
            }
            CommandReply::CreationUrl => {
                let number = verified_snapshot::decode_creation_receipt(
                    &process.stdout,
                    &self.config.repository,
                )?;
                Ok(json!(number))
            }
            CommandReply::Json if plan.ignore_body => Ok(Value::Null),
            CommandReply::Json => {
                let body = snapshot::response(&process.stdout)?;
                if plan.graphql
                    && body["errors"]
                        .as_array()
                        .is_some_and(|errors| !errors.is_empty())
                {
                    if let Some(hint) = github_guidance(0, &[], Some(&body)) {
                        let request = github_request(&argv, &self.config.repository);
                        return Err(format!("GitHub returned GraphQL errors. {request}. {hint}"));
                    }
                }
                Ok(body)
            }
        }?;
        Ok((value, bytes))
    }

    // verus-boundary e9eadde2cb9553746e40c4eb4063b211979af3a1ddd891f1e9a39e6fa745f740 Write the SQLite reminder or report its error.
    fn update_reminder(&mut self, number: u64, head: Option<&str>) {
        if let Some(err) = reminder_problem(reminders::update(
            &self.root,
            &self.config.repository,
            number,
            head,
        )) {
            self.result["reminder_error"] = json!(err.to_string());
        }
    }

    // verus-boundary 6551e366f7db77060024228c189212ae5099a7f7230e83aef37003fcea5eb6d7 Render SQLite reminders on stderr for PR commands.
    fn reminder_hint(&mut self, command: &str) -> String {
        if !show_hint(command, self.result.get("reminder_error").is_some()) {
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

    // verus-boundary f611e6cbc2dd2ff49f9fc9c5a475debb8513578da3c1b871aa552d92079024eb Encode GraphQL argv with graphql_field before call_bounded.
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
            argv.push(verified_snapshot::graphql_field(key).into());
            argv.push(format!("{key}={value}"));
        }
        self.call_bounded(argv, &[], limit)
    }

    // verus-boundary 4febbdb81d46ccaac3bee7789b79895795dafbadfe59f1ded496adff4b558355 Pass the shared byte budget to fetch_page, bind protected sources with check_source and publish according to record_pr_observation.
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
        use snapshot::Query;
        let apps = self.required_apps.clone();
        let mut fetch = |client: &mut Self, query: Query| {
            let (value, left) = verified_snapshot::fetch_page(remaining, |limit| match query {
                Query::Graphql(doc, variables) => {
                    let (value, used) = client.graphql_bounded(&repo, doc, variables, limit)?;
                    snapshot::repository(&value, &repo)?;
                    Ok((value, used))
                }
                Query::Runs(page) => {
                    let path = format!(
                        "repos/{repo}/actions/runs?head_sha={head}&event=pull_request&per_page=100&page={page}"
                    );
                    client.call_bounded(vec!["api".into(), path], &[], limit)
                }
                Query::Jobs(run, attempt, page) => {
                    let path = format!(
                        "repos/{repo}/actions/runs/{run}/attempts/{attempt}/jobs?per_page=100&page={page}"
                    );
                    client.call_bounded(vec!["api".into(), path], &[], limit)
                }
            })?;
            remaining = left;
            Ok(value)
        };
        let raw = fetch(
            self,
            Query::Graphql(
                snapshot::QUERY,
                vec![("number", number.to_string()), ("head", head.into())],
            ),
        )?;
        let mut parsed = snapshot::pull_request(&raw, &repo, &base, number)?;
        let active = verified_snapshot::pull_request_open(&parsed.state);
        let protected = verified_snapshot::protected_snapshot(
            args.protected_receipt,
            args.watch_receipt,
            args.draft,
            parsed.draft,
        );
        let bind_source = if protected {
            let prior = self.watch_head_branch.as_ref().map(|(repository, name)| {
                verified_snapshot::matching_head(
                    &parsed.head_repository,
                    repository,
                    &parsed.branch,
                    name,
                )
            });
            verified_snapshot::check_source(
                &parsed.head,
                &parsed.pr_head_oid,
                branch(&parsed.branch),
                prior,
            )?
        } else {
            false
        };
        let checks = snapshot::evaluate_checks(
            &raw,
            &mut parsed,
            head,
            snapshot::CheckPolicy {
                required: &required,
                protected,
                apps: &apps,
                args,
            },
            &repo,
            &mut |query| fetch(self, query),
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
        if bind_source {
            self.watch_head_branch = Some((parsed.head_repository.clone(), parsed.branch.clone()));
        }
        self.result["checks"] = json!(parsed.checks);
        self.result["outcome"] = json!(parsed.outcome);
        Ok(parsed)
    }

    // verus-boundary 4fae70ff1336ca29eefbd8d02e0d62c17f53e8d5f47037a848dad7fa5b7654fd Decode UTF-8 and split the first line for body_start.
    fn open_message(&self, args: &Args) -> Result<(String, String), String> {
        let file = args.values.get("--message-file");
        let path = match file {
            Some(path) => path,
            None => args.get("--body-file")?,
        };
        let bytes = read_bounded(&self.root.join(path), self.config.output_limit_bytes)?;
        let text = String::from_utf8(bytes).map_err(|_| "PR message must be UTF-8")?;
        let (title, rest) = if file.is_some() {
            let (line, rest) = text.split_once('\n').unwrap_or((&text, ""));
            (line.strip_suffix('\r').unwrap_or(line), rest)
        } else {
            (args.get("--title")?, text.as_str())
        };
        let start = verified_snapshot::body_start(
            file.is_some(),
            rest.as_bytes(),
            title.trim().is_empty(),
            title.chars().any(char::is_control),
        )?;
        let title = title.to_owned();
        let body = if file.is_some() {
            rest[start..].to_owned()
        } else {
            text
        };
        Ok((title, body))
    }

    // verus-boundary c5e7047dd8db57cd0f3634cc7801eaf6ed0b8da983fa91286366e8b7329da139 Resolve and run origin_command in origin_window, retain the receipt, and supply origin_status and with_origin.
    fn creation_body(&mut self, branch: &str, body: String) -> Result<String, String> {
        use verified_snapshot::{
            OriginFailure, origin_command, origin_status, origin_window, with_origin,
        };

        with_origin(self.config.worktree_origin.as_ref(), body, |config| {
            let path = self.env.get("PATH");
            let command = origin_command(
                &config.program,
                &config.context,
                path.map(String::as_str),
                config.program.trim().is_empty(),
                config.program.contains('\0'),
                config.context.trim().is_empty(),
                config.context.contains('\0'),
            )?;
            let executable = which::which_in(command.program, path, &self.root).map_err(|err| {
                format!(
                    "cannot resolve worktree origin program {}: {err}",
                    command.program
                )
            })?;
            let env = command
                .env
                .into_iter()
                .map(|(key, value)| (key.to_owned(), value.to_owned()))
                .collect();
            let (timeout, limit) = origin_window(
                &command.argv,
                self.budget
                    .saturating_sub(self.started.elapsed())
                    .as_nanos(),
                Duration::from_secs(self.config.api_timeout_seconds).as_nanos(),
                self.config.output_limit_bytes,
            )?;
            let process = gh_process::run(
                &self.root,
                &executable,
                &command.argv,
                &env,
                &[],
                Duration::from_nanos(timeout),
                limit,
            )
            .map_err(|err| format!("worktree origin process: {err}"))?;
            self.result["receipts"]
                .as_array_mut()
                .unwrap()
                .push(process_receipt(&executable, &command.argv, &process));
            origin_status(process.failure, process.exit_code, process.signal).map_err(|why| {
                match why {
                    OriginFailure::Process(e) => format!("worktree origin process: {e}; see original receipt"),
                    OriginFailure::Exit(code) => format!("worktree origin process exited {code}; see original receipt"),
                    OriginFailure::Signal(signal) => format!("worktree origin process terminated by signal {signal}; see original receipt"),
                    OriginFailure::Missing => "worktree origin process ended without an exit status; see original receipt".to_owned(),
                }
            })?;
            worktree_origin_line(&process.stdout, branch).map(str::to_owned)
        })
    }

    // verus-boundary 96ca885df05928e42d6980300263b064075c52689b39dcff8109dac617bb7ec3 Project GraphQL and list rows for open_candidate, materialize_open and open_readback. Supply live covers_checks and the pinned queue operation to queue_on_open.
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
        if verified_snapshot::observed_head_is_stale(observed, head) {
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
        let mut count = 0;
        let mut only_number = None;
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
            // Keep validating all rows. Only a singleton uses its number.
            count += 1;
            only_number = item["number"].as_u64();
        }
        let candidate = verified_snapshot::open_candidate(count, only_number)?;
        let (number, outcome) = verified_snapshot::materialize_open(
            candidate,
            head_repository.eq_ignore_ascii_case(&self.config.repository),
            |no_maintainer_edit| -> Result<u64, String> {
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
                if no_maintainer_edit {
                    argv.push("--no-maintainer-edit".into());
                }
                if args.draft {
                    argv.push("--draft".into());
                }
                let created = self.call(argv, body.as_bytes())?;
                let number = created.as_u64().ok_or("invalid create response")?;
                self.update_reminder(number, Some(head));
                Ok(number)
            },
        )?;
        self.result["pr"] = json!(number);
        let parsed = self.snapshot(number, head, args)?;
        let accepted = verified_snapshot::accept_open_readback(
            &parsed.branch,
            branch,
            &parsed.head_repository,
            &head_repository,
            &parsed.outcome,
            &parsed.state,
            args.draft,
            parsed.draft,
        )?;
        use verified_snapshot::OpenReadback;
        match verified_snapshot::open_readback(
            accepted,
            args.watch_receipt,
            parsed.draft,
            &parsed.mergeable,
            parsed.outcome,
        ) {
            OpenReadback::Preserve => return Ok(()),
            OpenReadback::Publish => {}
            OpenReadback::EvaluateMerge => match verified_snapshot::open_auto_merge(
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
                    let (_, publish) = verified_snapshot::queue_on_open(
                        &mut *self,
                        (&parsed, head),
                        parsed.defer_queue,
                        |client| {
                            let covered = client.protected_checks().map(|(names, _)| {
                                verified_snapshot::covers_checks(
                                    &names,
                                    &client.config.required_checks,
                                )
                            });
                            (client, covered)
                        },
                        |client, (snapshot, pin)| {
                            let result = client.queue_auto_merge(snapshot, pin);
                            (client, result)
                        },
                    );
                    if !publish? {
                        return Ok(());
                    }
                }
                verified_snapshot::AutoMerge::Request => {
                    self.request_auto_merge(number, head)?;
                }
            },
        }
        self.result["outcome"] = json!(outcome);
        Ok(())
    }

    // verus-boundary b0bc20295b79c835e2eba1c50c59d32f7de8b2b138970478e1fa507112e8d8f0 Send the queue_target mutation and supply identity and nonblank enablement to queue_receipt.
    fn queue_auto_merge(&mut self, parsed: &snapshot::Snapshot, head: &str) -> Result<(), String> {
        let Some(id) =
            verified_snapshot::queue_target(parsed.auto_merge_enabled, parsed.node_id.as_deref())?
        else {
            return Ok(());
        };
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
        let enabled = same_pr
            && same_head
            && !snapshot::field(pr, "/autoMergeRequest/enabledAt")?
                .trim()
                .is_empty();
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

    // verus-boundary 2c0e3ee1e9079469382321db24a7df2c0c92379ee0715fd43c5b4bd26a5ac87c Decode the protection arrays and Unicode name facts, sort the union and project checks in response order into app_bindings.
    fn protected_checks(&mut self) -> Result<verified_snapshot::Requirements, String> {
        let encoded_base = contribution_queue::transport::encoded(&self.config.base);
        let path = format!("repos/{}/branches/{encoded_base}", self.config.repository);
        let raw = self.call(vec!["api".into(), path], &[])?;
        let policy = &raw["protection"]["required_status_checks"];
        let (contexts, checks) = verified_snapshot::protection_arrays(
            &self.config.base,
            raw["name"].as_str(),
            raw["protected"] == true,
            policy["contexts"].as_array(),
            policy["checks"].as_array(),
        )?;
        let mut names = std::collections::BTreeSet::new();
        for name in contexts
            .iter()
            .chain(checks.iter().map(|check| &check["context"]))
        {
            let name = name.as_str().unwrap_or("");
            names.insert(
                verified_snapshot::protected_name(
                    name,
                    name.trim().is_empty(),
                    name.chars().any(char::is_control),
                )?
                .to_owned(),
            );
        }
        // All names, including those in checks, were validated before any ID.
        let apps = verified_snapshot::app_bindings(checks, |row| {
            let app = row.get("app_id");
            (
                row["context"].as_str().unwrap_or("").to_owned(),
                app.is_none_or(Value::is_null),
                app.and_then(Value::as_i64),
            )
        })?;
        Ok((names.into_iter().collect(), apps))
    }

    // verus-boundary b4ecd7a3120e0695ae4fb24b304525df16ed86f81d66838815b2c68fa3c2da29 Supply the initial and fresh policy to protected_observation and same_requirements. Project CLI receipts and elapsed time.
    fn protected_watch(&mut self, args: &Args) -> CliOutput {
        let required = self.protected_checks();
        let (_, mut step, observation) = verified_snapshot::protected_observation(
            &mut *self,
            required,
            |client, (names, apps)| {
                client.config.required_checks = names;
                client.required_apps = apps;
                let run = client.execute(args);
                let deadline = client.result["watch_deadline_reached"] == true;
                let outcome = client.result["outcome"]
                    .as_str()
                    .unwrap_or("unknown")
                    .to_owned();
                (client, run, deadline, outcome)
            },
            |client| {
                let confirmation = client.protected_checks().map(|(names, apps)| {
                    (
                        verified_snapshot::same_requirements(
                            &client.config.required_checks,
                            &client.required_apps,
                            &names,
                            &apps,
                        ),
                        client.started.elapsed() >= client.budget,
                    )
                });
                (client, confirmation)
            },
        );
        let verdict: Result<(&str, String), String> = (|| {
            let outcome = observation?;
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
            let head = self.result["observed_head"]
                .as_str()
                .ok_or("missing observed head")?;
            let expected = args.get("--head-sha")?;
            let complete = verified_snapshot::complete_rows(
                &observed_names,
                states.len(),
                &self.config.required_checks,
            );
            let policy_states: Vec<_> = states
                .iter()
                .map(|state| verified_snapshot::receipt_state(state, args.legacy_receipt))
                .collect();
            use verified_snapshot::ReceiptDetail;
            let detail = verified_snapshot::receipt_detail(
                &outcome,
                expected,
                head,
                complete,
                &policy_states,
                self.result["watch_deadline_reached"] == true,
                args.legacy_receipt,
            )?;
            let label = verified_snapshot::receipt_label(&detail);
            let message = match detail {
                ReceiptDetail::Green => {
                    if verified_snapshot::request_after_green(
                        args.auto_merge,
                        self.result["pr_state"] == "OPEN",
                        self.result["draft"] == false,
                        self.result["auto_merge_requested"] == true,
                    ) {
                        step = "auto-merge";
                        self.request_auto_merge(args.number()?, expected)?;
                    }
                    String::new()
                }
                ReceiptDetail::LegacyDeadline | ReceiptDetail::Stale => {
                    format!(" observed_head={head}")
                }
                ReceiptDetail::Closed => String::new(),
                ReceiptDetail::Conflict => " check=mergeability state=CONFLICTING".into(),
                ReceiptDetail::Failure => {
                    let i = verified_snapshot::first_failed_check(&policy_states)
                        .ok_or("no failed context")?;
                    format!(" check={} state={}", observed_names[i], states[i])
                }
                ReceiptDetail::Timeout => {
                    let (pending, missing) = verified_snapshot::timeout_counts(&states)?;
                    format!(" pending={pending} missing={missing}")
                }
            };
            Ok((label, message))
        })();
        match verdict {
            Ok((outcome, detail)) => protected_receipt(args, outcome, &detail),
            Err(error) => {
                let mut output = protected_receipt(
                    args,
                    "query-unavailable",
                    &format!(" step={step} attempts=1"),
                );
                output.stderr = if chinese() {
                    format!("无法等待检查：{error}\n")
                } else {
                    format!("watch unavailable: {error}\n")
                };
                output
            }
        }
    }

    // verus-boundary 10352b864cdf9ed6f969819b6a7d3548f126ed7da8f9328faec7d1866d42e84d Decode worktree settings, URL observations and receipts for sync_remote, sync_program, sync_command, git_output and sync_report.
    fn sync_default_branch(&mut self) -> Result<Option<Value>, String> {
        let path = self.root.join(".chrono-harness/worktree.json");
        if !path.try_exists().map_err(|e| e.to_string())? {
            return Ok(None);
        }
        checked_host_path(&path)?;
        let config = snapshot::response(&read_bounded(&path, PR_CONFIG_LIMIT)?)?;
        let Some(remote) = verified_snapshot::sync_remote(
            config["schema"].as_str(),
            config.get("sync_default_branch").map(Value::as_bool),
            config["remote"].as_str().map(|r| (r, branch(r))),
        )?
        else {
            return Ok(None);
        };
        let git = snapshot::field(&config, "/git/program")?;
        let timeout = self.config.api_timeout_seconds;
        let urls = git_query(&self.root, git, timeout, GitQuery::Remote(remote))?;
        let mut lines = urls.lines();
        let repo = lines.next().and_then(origin_repository);
        let Some(program) = verified_snapshot::sync_program(
            repo.is_some_and(|r| r.eq_ignore_ascii_case(&self.config.repository)),
            lines.next().is_some(),
            self.config.worktree_program.as_deref(),
        ) else {
            return Ok(Some(
                json!({"status":"skipped","reason":"remote_repository_mismatch"}),
            ));
        };
        let env = local_env();
        let executable = which::which_in(program, env.get("PATH"), &self.root)
            .map_err(|e| format!("cannot resolve worktree program: {e}"))?;
        let (argv, seconds, limit) = verified_snapshot::sync_command(
            self.root.to_str().ok_or("worktree root must be UTF-8")?,
            timeout,
            self.config.output_limit_bytes,
        );
        let process = gh_process::run(
            &self.root,
            &executable,
            &argv,
            &env,
            &[],
            Duration::from_secs(seconds),
            limit,
        )
        .map_err(|e| format!("sync-default: {e}"))?;
        self.result["receipts"]
            .as_array_mut()
            .unwrap()
            .push(process_receipt(&executable, &argv, &process));
        verified_snapshot::git_output(
            process.failure.map(|e| format!("sync-default: {e}")),
            process.exit_code,
            process.signal,
            || {
                format!(
                    "sync-default failed (exit {:?}, signal {:?})",
                    process.exit_code, process.signal
                )
            },
            || {
                let mut reply = snapshot::response(&process.stdout)?;
                let sync = reply
                    .get_mut("default_branch_sync")
                    .ok_or("missing default_branch_sync")?;
                verified_snapshot::sync_report(
                    sync["status"].as_str().map(str::trim),
                    sync["reason"].as_str().map(str::trim),
                )?;
                Ok(Some(sync.take()))
            },
        )
    }

    // verus-boundary edcf657a382353e9a4fbe38a62c5ab101d556be51519d19be343cf35921a239a Decode REST fields for merge_head, merge_result and merge_action and report local sync separately.
    fn read_merge(&mut self, number: u64, expected: Option<&str>) -> Result<bool, String> {
        let repository = self.config.repository.clone();
        let endpoint = format!("repos/{repository}/pulls/{number}");
        let pr = self.call(vec!["api".into(), endpoint], &[])?;
        let head = verified_snapshot::merge_head(
            number,
            pr["number"].as_u64(),
            &repository,
            pr["base"]["repo"]["full_name"].as_str(),
            pr["head"]["sha"].as_str(),
        )?;
        let base = snapshot::field(&pr, "/base/ref")?;
        let state = snapshot::field(&pr, "/state")?;
        let (reported, commit) = verified_snapshot::merge_result(
            state,
            pr["merged"].as_bool(),
            pr["merge_commit_sha"].as_str(),
        )?;
        let ci = ["CI", "GITHUB_ACTIONS"]
            .iter()
            .any(|key| std::env::var_os(key).is_some_and(|v| !v.is_empty()));
        let action = verified_snapshot::merge_action(
            expected,
            head,
            state,
            commit.is_some(),
            base,
            pr["base"]["repo"]["default_branch"]
                .as_str()
                .map(|name| (name, branch(name))),
            self.host_repository,
            ci,
        );
        if action.clear_reminder {
            self.update_reminder(number, None);
        }
        self.result["pr_state"] = json!(reported);
        self.result["base"] = json!(base);
        self.result["observed_head"] = json!(head);
        self.result["merge_commit"] = json!(commit);
        self.result["outcome"] = json!(action.outcome);
        if action.sync {
            match self.sync_default_branch() {
                Ok(None) => {}
                Ok(Some(sync)) => self.result["default_branch_sync"] = sync,
                Err(reason) => {
                    self.result["default_branch_sync"] = json!({"status":"failed","reason":reason})
                }
            }
        }
        Ok(action.pending)
    }

    // verus-boundary 48bcb279e5b979748870017e0a7c484f8cb03ff046c1fec87f14472d404cac40 Supply monotonic observations to watch_delay, wait_charge and readback_step and apply the receipt bound.
    fn wait_for_readback(&mut self) -> Result<(), String> {
        let remaining = (!self.no_deadline).then(|| {
            self.budget
                .saturating_sub(self.started.elapsed())
                .as_nanos()
        });
        let (nanos, read) = verified_snapshot::watch_delay(
            self.config.watch_interval_seconds.unwrap_or(60),
            remaining,
        );
        if nanos != 0 {
            let delay = Duration::from_nanos(nanos);
            let before = Instant::now();
            (self.wait)(delay);
            // Charge at least the requested interval without double-counting elapsed time.
            let extra = verified_snapshot::wait_charge(nanos, before.elapsed().as_nanos());
            self.budget = self.budget.saturating_sub(Duration::from_nanos(extra));
        }
        let Some((next, keep)) = verified_snapshot::readback_step(
            read,
            self.no_deadline,
            self.started.elapsed().as_nanos(),
            self.budget.as_nanos(),
            self.result["watch_readbacks"].as_u64().unwrap_or(0),
        ) else {
            self.result["watch_deadline_reached"] = json!(true);
            return Err("watch deadline reached".into());
        };
        self.result["watch_readbacks"] = json!(next);
        self.result["receipts"]
            .as_array_mut()
            .expect("initialized receipt list")
            .truncate(keep);
        Ok(())
    }

    // verus-boundary b642a11ad553d9a53a2dd016c62a88b035c337c0c71479863e080ef4a315eacc Recheck the same PR while merge_observation is pending.
    fn watch_merge(&mut self, args: &Args) -> Result<(), String> {
        let number = args.number()?;
        let expected = args.values.get("--head-sha").map(String::as_str);
        while self.read_merge(number, expected)? {
            self.wait_for_readback()?;
        }
        Ok(())
    }

    // verus-boundary 58999ad85e843407e0fbd47bba41298529b0806aa47ad8db213f63aaf66736bd Supply separate empty and deferred observations and the pinned request to queue_on_watch. Apply begin_wait and after_readback.
    fn execute(&mut self, args: &Args) -> Result<(), String> {
        use verified_snapshot::{ClientAction, Readback};
        let status_only = match verified_snapshot::client_action(&args.command) {
            ClientAction::MergeWatch => return self.watch_merge(args),
            ClientAction::RunWatch => {
                return run_watch::watch(
                    self,
                    args.run_id()?,
                    args.values.get("--head-sha").map(String::as_str),
                    None,
                    None,
                );
            }
            ClientAction::Open => return self.open(args),
            ClientAction::Snapshot(status) => status,
        };
        let number = args.number()?;
        let head = args.get("--head-sha")?;
        let read_snapshot = |client: &mut Self| -> Result<snapshot::Snapshot, String> {
            let observed = client.snapshot(number, head, args)?;
            // Protected watch has loaded live requirements and verified the source branch.
            let requested = client.result["auto_merge_requested"] == true;
            let (_, queued) = verified_snapshot::queue_on_watch(
                client,
                (&observed, head),
                args.protected_receipt,
                requested,
                observed.auto_merge_enabled,
                observed.empty_latest,
                observed.defer_queue,
                &observed.state,
                &observed.mergeable,
                verified_snapshot::open_auto_merge(
                    args.auto_merge,
                    args.draft,
                    observed.draft,
                    head,
                    &observed.head,
                    &observed.pr_head_oid,
                    observed.outcome,
                ),
                |client, (snapshot, pin)| {
                    let result = client.queue_auto_merge(snapshot, pin);
                    (client, result)
                },
            );
            queued?;
            Ok(observed)
        };
        let mut current = read_snapshot(self)?;
        let (_, poll) = verified_snapshot::begin_wait(
            &mut *self,
            status_only,
            current.outcome,
            args.legacy_receipt,
            args.values.contains_key("--run"),
            |client| {
                let result = args.run_id().and_then(|id| {
                    run_watch::watch(
                        client,
                        id,
                        Some(head),
                        Some(&current.branch),
                        current.run_pin,
                    )
                });
                (client, result)
            },
            |client| {
                let result = read_snapshot(client).map(|_| ());
                (client, result)
            },
        );
        if !poll? {
            return Ok(());
        }
        loop {
            self.wait_for_readback()?;
            let next = read_snapshot(self)?;
            let base_changed = verified_snapshot::report_base_change(
                &next.state,
                &current.head,
                &next.head,
                &current.base_oid,
                &next.base_oid,
                next.outcome,
            );
            match verified_snapshot::after_readback(
                args.until_terminal,
                args.protected_receipt,
                args.legacy_receipt,
                next.outcome,
                base_changed,
                next.checks != current.checks,
                &current.mergeable,
                &next.mergeable,
            ) {
                Readback::Continue => current = next,
                Readback::Return => return Ok(()),
                Readback::Changed => {
                    self.result["outcome"] = json!("changed");
                    return Ok(());
                }
            }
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
// verus-boundary 6f2256df0e2d7c80d2403482914abd31f305b42f4774a6e6d628a769da3ca779 Supply the blocking thread sleep for CLI waits.
pub fn run_with_open_number(
    raw: &[OsString],
    publish: impl FnMut(u64) -> std::io::Result<()>,
) -> CliOutput {
    run_with_callbacks(raw, publish, std::thread::sleep)
}

/// Exercise the same CLI with the mock gh and account for each delay without sleeping.
#[cfg(all(not(verus_keep_ghost), feature = "test-gh"))]
// verus-boundary 8a1f18dc3015c70c0005a1b0553d27fc22f604495a5b27d89dd0ac4a2e3125b0 Pass the mock wait callback to the CLI driver.
pub fn run_with_wait(
    raw: &[OsString],
    publish: impl FnMut(u64) -> std::io::Result<()>,
    wait: impl FnMut(Duration),
) -> CliOutput {
    run_with_callbacks(raw, publish, wait)
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary 46963e473384b24bbf6458178a54c7b05ebb70ff41eeeeb86e0664f6d98194c9 Decode the command and publish results through the caller's sink.
fn run_with_callbacks(
    raw: &[OsString],
    publish: impl FnMut(u64) -> std::io::Result<()>,
    mut wait: impl FnMut(Duration),
) -> CliOutput {
    let command = raw.first().and_then(|s| s.to_str());
    let mut result = match cli_route(command.unwrap_or_default(), raw.len()) {
        CliRoute::Help => {
            return CliOutput {
                exit_code: 0,
                stdout: help(),
                stderr: String::new(),
            };
        }
        CliRoute::Queue(start) => return contribution_queue::run(&raw[start..]),
        CliRoute::Reminders => return reminders::list(raw),
        CliRoute::Run => {
            json!({"schema":"chrono-run-result/v1","command":"run-watch","repository":null,"run_id":null,"run":null,
            "expected_head":null,"observed_head":null,"outcome":"unknown","error":null,"receipts":[]})
        }
        CliRoute::PullRequest => {
            json!({"schema":"chrono-pr-result/v3","pr_state":null,"merge_commit":null,"command":command,"repository":null,"base":null,"pr":null,"expected_head":null,"observed_head":null,"outcome":"unknown","checks":[],"error":null,"receipts":[]})
        }
    };
    let mut stderr = String::new();
    match Args::parse(raw) {
        Err(error) => result["error"] = json!(error),
        Ok(mut args) => {
            result["expected_head"] = json!(args.values.get("--head-sha"));
            if let Ok(number) = args.number() {
                result["pr"] = json!(number);
            }
            match setup(
                Client::new(&args, result.clone(), &mut wait),
                args.protected_receipt,
            ) {
                Setup::Unavailable => {
                    return protected_receipt(&args, "query-unavailable", " step=setup attempts=0");
                }
                Setup::JsonError(error) => result["error"] = json!(error),
                Setup::Ready(mut client) => {
                    let receipt = execute_with_receipt(&mut client, &mut args, publish);
                    stderr = client.reminder_hint(&args.command);
                    if let Some(output) = receipt_with_hint(receipt, &stderr) {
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
// verus-boundary d85c64e3a0186852c1900893971191a46f241a831ecdd6771de5828cb70a1c0e Supply the PR number sink to publish_opened and project the selected receipt or protected wait.
fn execute_with_receipt(
    client: &mut Client,
    args: &mut Args,
    publish: impl FnMut(u64) -> std::io::Result<()>,
) -> Option<CliOutput> {
    use verified_snapshot::Published;
    if args.protected_receipt {
        return Some(client.protected_watch(args));
    }
    if let Err(error) = client.execute(args) {
        client.result["outcome"] = json!("unknown");
        client.result["error"] = json!(error);
        return None;
    }
    let outcome = client.result["outcome"].as_str().unwrap_or("unknown");
    if !verified_snapshot::should_publish(args.watch_receipt, outcome) {
        return None;
    }
    let number = client.result["pr"].as_u64().expect("accepted PR number");
    let action = match verified_snapshot::publish_opened(
        number,
        outcome,
        args.draft,
        client.result["draft"] == true,
        publish,
    ) {
        Ok(action) => action,
        Err(error) => {
            return Some(CliOutput {
                exit_code: 2,
                stdout: String::new(),
                stderr: format!("cannot publish opened PR number: {error}\n"),
            });
        }
    };
    let head = client.result["expected_head"]
        .as_str()
        .expect("accepted PR head");
    args.values.insert("--pr".into(), number.to_string());
    args.values.insert("--head-sha".into(), head.into());
    match action {
        Published::Conflict => Some(protected_receipt(
            args,
            "red",
            " check=mergeability state=CONFLICTING",
        )),
        Published::Draft(failed) => {
            if failed {
                if let Some(checks) = client.result["checks"].as_array() {
                    let states: Vec<_> = checks
                        .iter()
                        .map(|row| row["state"].as_str().unwrap_or(""))
                        .collect();
                    if let Some(i) = verified_snapshot::first_failed_check(&states) {
                        let row = &checks[i];
                        return Some(protected_receipt(
                            args,
                            "red",
                            &format!(
                                " check={} state={}",
                                row["name"].as_str().unwrap(),
                                states[i]
                            ),
                        ));
                    }
                }
            }
            Some(CliOutput {
                exit_code: 0,
                stdout: String::new(),
                stderr: String::new(),
            })
        }
        Published::Watch => {
            args.command = "pr-watch".into();
            args.protected_receipt = true;
            client.started = Instant::now();
            client.budget = Duration::from_secs(client.config.watch_timeout_seconds);
            Some(client.protected_watch(args))
        }
    }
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
pub struct CliOutput {
    pub exit_code: u8,
    pub stdout: String,
    pub stderr: String,
}

pub(crate) enum CliRoute { Help, Queue(usize), Reminders, Run, PullRequest }

pub(crate) fn cli_route(command: &str, count: usize) -> (route: CliRoute)
    ensures route == if count == 1 && (command@ == "--help"@ || command@ == "-h"@) {
        CliRoute::Help
    } else if command@ == "contribution-queue"@ { CliRoute::Queue(1) }
    else if command@ == "pr-reminders"@ { CliRoute::Reminders }
    else if command@ == "run-watch"@ { CliRoute::Run }
    else { CliRoute::PullRequest },
{
    if count == 1 && (same_text(command, "--help") || same_text(command, "-h")) {
        CliRoute::Help
    } else if same_text(command, "contribution-queue") { CliRoute::Queue(1) }
    else if same_text(command, "pr-reminders") { CliRoute::Reminders }
    else if same_text(command, "run-watch") { CliRoute::Run }
    else { CliRoute::PullRequest }
}

pub(crate) enum Setup<C,E> { Ready(C), Unavailable, JsonError(E) }

pub(crate) fn setup<C,E>(result: Result<C,E>, protected: bool) -> (out: Setup<C,E>)
    ensures out == match result {
        Ok(client) => Setup::Ready(client),
        Err(e) => if protected { Setup::Unavailable } else { Setup::JsonError(e) },
    },
{
    match result {
        Ok(client) => Setup::Ready(client),
        Err(_) if protected => Setup::Unavailable,
        Err(e) => Setup::JsonError(e),
    }
}

/// A structured receipt retains its original status and output. Only a
/// command without a receipt falls through to the JSON result.
pub(crate) fn receipt_with_hint(receipt: Option<CliOutput>, hint: &str) -> (out: Option<CliOutput>)
    ensures match receipt {
        None => out.is_none(),
        Some(r) => out matches Some(o) && o.exit_code == r.exit_code
            && o.stdout == r.stdout && o.stderr@ == r.stderr@ + hint@,
    },
{
    match receipt {
        Some(mut output) => {
            output.stderr.push_str(hint);
            Some(output)
        }
        None => None,
    }
}

pub(crate) fn reminder_problem<E>(update: Result<(),E>) -> (problem: Option<E>)
    ensures problem == match update { Ok(()) => None, Err(e) => Some(e) },
{
    match update { Ok(()) => None, Err(e) => Some(e) }
}

/// A failed update is already the authoritative diagnostic. Do not
/// replace it with a second failure from a local summary query.
pub(crate) fn show_hint(command: &str, failed: bool) -> (show: bool)
    ensures show == (!failed && (command@ == "pr-open"@ || command@ == "pr-status"@
        || command@ == "pr-watch"@ || command@ == "pr-merge-watch"@)),
{
    !failed && (same_text(command, "pr-open") || same_text(command, "pr-status")
        || same_text(command, "pr-watch") || same_text(command, "pr-merge-watch"))
}

pub(crate) enum GithubFailure { RateLimit, Authentication, Integration, Permission, Other }

/// GitHub may return 403 for primary and secondary rate limits.
pub(crate) fn github_failure(limited: bool, unauthenticated: bool, integration: bool, denied: bool)
    -> (failure: GithubFailure)
    ensures
        (failure == GithubFailure::RateLimit) == limited,
        (failure == GithubFailure::Authentication) == (!limited && unauthenticated),
        (failure == GithubFailure::Integration) == (!limited && !unauthenticated && integration),
        (failure == GithubFailure::Permission) ==
            (!limited && !unauthenticated && !integration && denied),
        (failure == GithubFailure::Other) == !(limited || unauthenticated || integration || denied),
{
    if limited { GithubFailure::RateLimit }
    else if unauthenticated { GithubFailure::Authentication }
    else if integration { GithubFailure::Integration }
    else if denied { GithubFailure::Permission }
    else { GithubFailure::Other }
}

/// An already validated terminal PR can settle its object even when the
/// separate check rollup is ambiguous. An OPEN snapshot needs valid checks.
pub fn record_pr_observation(active: bool, checks_valid: bool) -> (record: bool)
    ensures record == (!active || checks_valid),
{
    !active || checks_valid
}
}

#[cfg(test)]
#[test]
fn credential_masks_apply_in_order_to_exact_nonoverlapping_bytes() {
    for (first, second, input, expected) in [
        ("", "", &b"plain"[..], &b"plain"[..]),
        ("", "two", b"two|two", b"[REDACTED]|[REDACTED]"),
        ("aba", "", b"\xffababa\0ab", b"\xff[REDACTED]ba\0ab"),
        ("a", "ab", b"aab", b"[REDACTED][REDACTED]b"),
        ("ab", "[REDACTED]x", b"abx", b"[REDACTED]"),
        (
            "one",
            "two",
            b"onetwoone",
            b"[REDACTED][REDACTED][REDACTED]",
        ),
        ("λ", "", &[206, 187, 206], b"[REDACTED]\xce"),
    ] {
        let env = BTreeMap::from([
            ("GH_TOKEN".into(), first.into()),
            ("GITHUB_TOKEN".into(), second.into()),
        ]);
        let mut stream = input.to_vec();
        redact_credentials(&mut stream, &env);
        assert_eq!(stream, expected);
    }
    let mut untouched = vec![0, 0xff];
    redact_credentials(&mut untouched, &BTreeMap::new());
    assert_eq!(untouched, [0, 0xff]);
}
