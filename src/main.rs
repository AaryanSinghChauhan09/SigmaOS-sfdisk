//! SigmaOS-sfdisk — thin CLI entry point.
//!
//! The library lives in `src/lib.rs`; this binary only wires argv/stdout.

use sigmaos_sfdisk_lib::{Component, ComponentLifecycle};

fn main() {
    let mut component = Component::new();
    if let Err(e) = component.init().and_then(|_| component.run()) {
        eprintln!("SigmaOS-sfdisk: {e}");
        std::process::exit(1);
    }
    println!("SigmaOS-sfdisk: ok");
}
