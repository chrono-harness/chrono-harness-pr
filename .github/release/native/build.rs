#![allow(unexpected_cfgs)]
#[cfg(not(verus_keep_ghost))]
// verus-boundary 73a7dc739693084ee972effe8bad0d33e52e3170b426efe616dbb5f26101d228 Emit PyO3 linker options supplied by the build environment.
fn main() {
    pyo3_build_config::add_extension_module_link_args();
}
