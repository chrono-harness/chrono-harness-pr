#![allow(unexpected_cfgs)]

#[cfg(not(verus_keep_ghost))]
use verus_builtin_macros::verus;
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

verus! {
/// Compare only the presence and value requested by this test fixture.
fn matches_value(actual: Option<&str>, expected: Option<&str>) -> (same: bool)
    ensures same == match (actual, expected) {
        (Some(a), Some(e)) => a@ == e@,
        (None, None) => true,
        _ => false,
    },
{
    match (actual, expected) {
        (Some(a), Some(e)) => a.to_string() == e.to_string(),
        (None, None) => true,
        _ => false,
    }
}
}

#[cfg(not(verus_keep_ghost))]
use serde_json::{Value, json};
#[cfg(not(verus_keep_ghost))]
use std::{fs, io::Read};

/// Consume one entry of a controlled gh request tape and publish its streams.
#[cfg(not(verus_keep_ghost))]
pub(crate) fn replay(args: &[String]) -> Value {
    let mut input = String::new();
    std::io::stdin().read_to_string(&mut input).unwrap();
    let steps: Vec<Value> = serde_json::from_slice(&fs::read("steps.json").unwrap()).unwrap();
    let index: usize = fs::read_to_string("index")
        .unwrap_or_default()
        .parse()
        .unwrap_or(0);
    let mut log = fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open("calls.jsonl")
        .unwrap();
    use std::io::Write;
    let mut record = serde_json::to_vec(&json!({"args":args,"stdin":input})).unwrap();
    record.push(b'\n');
    log.write_all(&record).unwrap();
    let step = steps
        .get(index)
        .unwrap_or_else(|| panic!("unexpected invocation {args:?}"));
    assert_eq!(
        args[0..2],
        serde_json::from_value::<Vec<String>>(step["prefix"].clone()).unwrap()
    );
    if let Some(path) = step["origin_path"].as_str() {
        assert!(matches_value(
            std::env::var("PATH").ok().as_deref(),
            Some(path)
        ));
        for key in [
            "HOME",
            "GH_HOST",
            "GH_PROMPT_DISABLED",
            "SSH_AUTH_SOCK",
            "UNRELATED_MARKER",
        ] {
            assert!(
                std::env::var_os(key).is_none(),
                "unexpected origin setting {key}"
            );
        }
        assert_eq!(fs::read(&args[2]).unwrap(), b"local context");
    }
    if step["local_env"] == true {
        assert!(matches_value(
            std::env::var("SSH_AUTH_SOCK").ok().as_deref(),
            Some("synthetic-socket")
        ));
        assert!(matches_value(
            std::env::var("XDG_CONFIG_HOME").ok().as_deref(),
            Some("synthetic-xdg")
        ));
        assert_eq!(std::env::var("GIT_TERMINAL_PROMPT").as_deref(), Ok("0"));
        assert!(std::env::var_os("UNRELATED_MARKER").is_none());
        assert!(std::env::var_os("GITHUB_ACTIONS").is_none());
        assert!(std::env::var_os("GITHUB_EVENT_PATH").is_none());
    }
    if step["config_winner"] == true {
        fs::write(".chrono-harness/pr.json", b"{}").unwrap();
    }
    if step["bad_bytes"] == true {
        std::io::stdout().write_all(&[0xff]).unwrap();
    }
    if step["client_env"] == true {
        for (key, expected) in [
            ("GH_HOST", "github.com"),
            ("GH_PROMPT_DISABLED", "1"),
            ("GH_PAGER", "cat"),
            ("NO_COLOR", "1"),
        ] {
            assert!(
                matches_value(std::env::var(key).ok().as_deref(), Some(expected)),
                "unexpected client setting {key}"
            );
        }
        assert!(std::env::var_os("UNRELATED_MARKER").is_none());
    }
    if let Some(expected) = step["credential"].as_str() {
        let app = std::env::var("GH_TOKEN").ok();
        let repository = std::env::var("GITHUB_TOKEN").ok();
        let matches = match expected {
            "app" => matches_value(app.as_deref(), Some("synthetic-helper-token")),
            "repository" => {
                app.is_none()
                    && matches_value(repository.as_deref(), Some("synthetic-helper-token"))
            }
            "native" => app.is_none() && repository.is_none(),
            "fallback" => {
                app.is_none()
                    && matches_value(repository.as_deref(), Some("synthetic-repository-token"))
            }
            _ => false,
        };
        assert!(matches, "unexpected credential source");
    }
    if let Some(expected) = step["stdin"].as_str() {
        assert_eq!(input, expected);
    }
    fs::write("index", (index + 1).to_string()).unwrap();
    print!("{}", step["stdout"].as_str().unwrap_or(""));
    eprint!("{}", step["stderr"].as_str().unwrap_or(""));
    std::io::stdout().flush().unwrap();
    std::io::stderr().flush().unwrap();
    step.clone()
}
