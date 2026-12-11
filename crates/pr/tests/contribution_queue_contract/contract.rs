//! Standalone source-build entry for the installed binary contract.
#![allow(unexpected_cfgs)]

#[cfg(not(verus_keep_ghost))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os();
    chrono_pr::offline_contract::dispatch_fixture(&args.next().unwrap());
    chrono_pr::offline_contract::verify(&args.collect::<Vec<_>>())
}
