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
    if step["record_delivery"] == true {
        let mut log = fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open("delivered.jsonl")
            .unwrap();
        writeln!(log, "{}", json!({"index": index, "exit": step["exit"]})).unwrap();
    }
    step.clone()
}
