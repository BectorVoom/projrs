//! Stops the build with a clear message if the catalog is not there.

use std::path::Path;

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    if std::env::var_os("CARGO_FEATURE_CATALOG").is_none() {
        return;
    }
    let file = "data/projrs.catalog";
    println!("cargo::rerun-if-changed={file}");
    if !Path::new(file).is_file() {
        println!(
            "cargo::error=the catalog crates/projrs-data/{file} is missing: \
             run `cargo xtask build-db`"
        );
    }
}
