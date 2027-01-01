//! The deployed release and roadmap hand their data to these GitHub Actions.
//! Dependabot may update their immutable commits while each job keeps its role.
#![allow(unexpected_cfgs)]
#[cfg(not(verus_keep_ghost))]
use verus_builtin_macros::verus;
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

verus! {
fn deployed_roadmap_script() -> (text: &'static str) { include_str!("../../../.github/roadmap.cjs") }
fn deployed_roadmap() -> (text: &'static str) { include_str!("../../../.github/workflows/issue-roadmap.yml") }
fn deployed_installer() -> (text: &'static str) { concat!(include_str!("../../../.chrono-harness/install-tools.sh"), "\0", include_str!("../../../.chrono-harness/installer/request.json")) }
fn deployed_ci_installer() -> (text: &'static str) { concat!(include_str!("../../../.chrono-harness/ci/install.sh"), "\0", include_str!("../../../.chrono-harness/ci/component.json")) }
fn deployed_retention_setup() -> (text: &'static str) { include_str!("../../../.chrono-harness/setup-check-retention.sh") }
fn deployed_maintenance_setup() -> (text: &'static str) { include_str!("../../../.chrono-harness/setup-maintenance.sh") }
fn deployed_actions_lock() -> (text: &'static str) { include_str!("../../../.github/workflows/actions.lock") }
fn deployed_release() -> (text: &'static str) { include_str!("../../../.github/workflows/release.yml") }

spec fn is_hex(c: u8) -> bool { (48 <= c <= 57) || (97 <= c <= 102) }

fn lowercase_hex(c: u8) -> (valid: bool)
    ensures valid == ((48 <= c <= 57) || (97 <= c <= 102))
{
    (48 <= c && c <= 57) || (97 <= c && c <= 102)
}

fn accepts_reference(expected: &String, actual: &String, commit: &[u8]) -> (valid: bool)
    ensures valid == (expected@ == actual@ && commit.len() == 40
        && forall|j: int| 0 <= j < commit.len() ==>
            is_hex(#[trigger] commit@[j]))
{
    if *expected != *actual || commit.len() != 40 { return false; }
    let mut i = 0;
    while i < commit.len()
        invariant i <= commit.len(), forall|j: int| 0 <= j < i ==>
            is_hex(#[trigger] commit@[j]),
        decreases commit.len() - i,
    {
        if !lowercase_hex(commit[i]) { return false; }
        i += 1;
    }
    true
}
}

#[cfg(not(verus_keep_ghost))]
mod native {
    use super::*;
    use serde_yaml::Value;

    fn check_job(workflow: &Value, path: &str, name: &str, expected: &[&str]) {
        let lock: Value = serde_yaml::from_str(deployed_actions_lock()).unwrap();
        let registered = lock["workflows"][path].as_sequence().unwrap();
        let steps = workflow["jobs"][name]["steps"].as_sequence().unwrap();
        let actions: Vec<_> = steps.iter().filter_map(|step| step.get("uses")).collect();
        assert_eq!(actions.len(), expected.len(), "{name}");
        for (action, expected) in actions.iter().zip(expected) {
            let reference = action.as_str().unwrap();
            assert!(
                registered.contains(action),
                "{name}: {reference} absent from workflow lock"
            );
            let (repository, _) = reference.split_once('@').unwrap();
            let commit = lock["dependencies"][reference]["commit"]
                .as_str()
                .unwrap()
                .strip_prefix("sha1-")
                .unwrap();
            assert!(
                accepts_reference(
                    &expected.to_string(),
                    &repository.to_string(),
                    commit.as_bytes()
                ),
                "{name}: {action:?}"
            );
        }
    }

    #[test]
    fn release_and_roadmap_use_their_registered_immutable_actions() {
        let release: Value = serde_yaml::from_str(deployed_release()).unwrap();
        check_job(
            &release,
            ".github/workflows/release.yml",
            "source",
            &["actions/checkout", "jdx/mise-action"],
        );
        check_job(
            &release,
            ".github/workflows/release.yml",
            "build",
            &[
                "actions/checkout",
                "jdx/mise-action",
                "actions/upload-artifact",
            ],
        );
        check_job(
            &release,
            ".github/workflows/release.yml",
            "publish",
            &[
                "actions/checkout",
                "actions/download-artifact",
                "jdx/mise-action",
                "actions/checkout",
            ],
        );
        let roadmap: Value = serde_yaml::from_str(deployed_roadmap()).unwrap();
        for job in ["release-issue", "reconcile"] {
            check_job(
                &roadmap,
                ".github/workflows/issue-roadmap.yml",
                job,
                &[
                    "actions/checkout",
                    "chrono-harness/chrono-harness-host-release",
                    "actions/github-script",
                ],
            );
        }
    }

    #[test]
    fn binary_release_has_its_host_build_and_checked_workflow() {
        use std::path::Path;
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let plan: serde_json::Value =
            serde_json::from_str(include_str!("../../../.chrono-harness/release.json")).unwrap();
        assert_eq!(plan["kind"], "binary");
        assert_eq!(plan["binary"], env!("CARGO_PKG_NAME"));
        let manifest = root.join(plan["build"]["cargo_manifest"].as_str().unwrap());
        assert_eq!(
            manifest.canonicalize().unwrap(),
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("Cargo.toml")
                .canonicalize()
                .unwrap()
        );
        assert!(
            root.join(".github/workflows")
                .join(plan["check"]["file"].as_str().unwrap())
                .is_file()
        );
    }

    #[test]
    fn hosted_bootstrap_requests_its_pinned_assets_with_a_fresh_redirect() {
        let (_, request) = deployed_ci_installer().split_once('\0').unwrap();
        let install: serde_json::Value = serde_json::from_str(request).unwrap();
        assert_eq!(install["recipe"], ".config/mise/conf.d/chrono-harness.toml");
        assert!(install.get("filter").is_none());
        assert_eq!(install["system_binutils"]["version"], "2.42-4ubuntu2.11");
        assert!(install["rustc_binding"].is_object());
    }

    #[test]
    fn ordinary_setup_selects_stable_for_pr_and_all_host_commands() {
        let answers: Value = serde_yaml::from_str(include_str!(
            "../../../.chrono-harness/template-answers.yml"
        ))
        .unwrap();
        assert_eq!(answers["tool_install_channels"], "stable");
        assert!(answers["tool_versions"].as_mapping().unwrap().is_empty());

        let (_, request) = deployed_installer().split_once('\0').unwrap();
        let request: serde_json::Value = serde_json::from_str(request).unwrap();
        assert_eq!(request["selection"], "receipt");
        assert_eq!(request["bind_registered"], false);
        let tools = request["tools"].as_array().unwrap();
        let mut commands = std::collections::BTreeSet::new();
        for tool in tools {
            let command = tool["command"].as_str().unwrap();
            assert!(commands.insert(command), "duplicate command {command}");
            assert_eq!(tool["selector"], "stable", "{command}");
            if command == env!("CARGO_PKG_NAME") {
                assert_eq!(tool["repository"], answers["repository"].as_str().unwrap());
            }
        }
        assert_eq!(commands.len(), 21);
        assert!(commands.contains(env!("CARGO_PKG_NAME")));
    }

    #[test]
    fn installation_request_and_roadmap_script_match_the_host_selection() {
        use sha2::{Digest, Sha256};

        let digest = |source: &str| {
            Sha256::digest(source.as_bytes())
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>()
        };
        assert_eq!(
            digest(deployed_installer()),
            "fb121ee7c8885afd87e4b2aa261a02756d5d41950cf2a6f8a9a408a9eb4d9dc0"
        );
        // Match the CI entry and request observed together in #249.
        assert_eq!(
            digest(deployed_ci_installer()),
            "81ca6b999dae4819110c72d53ec24a525391617c3616849d193856be5b21fb2b"
        );
        // #254 replayed the retention entry at the #256 landed tree.
        assert_eq!(
            digest(deployed_retention_setup()),
            "da66d348dea9dafeaf924c4e7cfa482c94a6c3483de8a9c318d7551f5d2d7fc2"
        );
        // Use the same template identity as Diagnostics at 9171586863c9.
        assert_eq!(
            digest(deployed_maintenance_setup()),
            "9f9266980667e120b253d2a2c1328ea5d6344d5c654d3d071902adb49255141d"
        );
        assert_eq!(
            digest(deployed_roadmap_script()),
            "f598cdf74c8d74c2b9cedd95d0a9c462f41bbee180f042634c399b72cd64c527"
        );
    }

    #[test]
    fn action_binding_rejects_other_repositories_tags_and_invalid_commits() {
        let repository = "actions/checkout".to_owned();
        let commit = b"0123456789abcdef0123456789abcdef01234567";
        assert!(accepts_reference(&repository, &repository, commit));
        assert!(!accepts_reference(
            &repository,
            &"another/checkout".to_owned(),
            commit
        ));
        assert!(!accepts_reference(&repository, &repository, b"v6"));
        let mut invalid = *commit;
        invalid[39] = b'g';
        assert!(!accepts_reference(&repository, &repository, &invalid));
    }
}
