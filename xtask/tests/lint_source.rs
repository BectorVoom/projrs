//! Tests for the source rules.

use xtask::lint_source::source_violations;

const FILE: &str = "crates/projrs-ops/src/projection/merc.rs";
const HEADER: &str = "// Upstream: PROJ/src/projections/merc.cpp\n";
const PROVENANCE: &str =
    "| crates/projrs-ops/src/projection/merc.rs | PROJ/src/projections/merc.cpp |";

#[test]
fn clean_files_pass() {
    assert!(source_violations(FILE, HEADER, PROVENANCE).is_empty());
}

#[test]
fn each_rule_reports_its_violation() {
    let core = "crates/projrs-core/src/coord.rs";
    for (file, source, provenance) in [
        (FILE, "", PROVENANCE),
        (FILE, HEADER, ""),
        ("crates/projrs-core/src/utils.rs", "", ""),
        ("crates/projrs-core/src/common/mod.rs", "", ""),
        (core, "#[test]", ""),
        (core, "#[cfg(test)]", ""),
        (core, "#[allow(unsafe_code)]", ""),
        (core, "#[cube(fast_math = x)]", ""),
        (core, "Failed { message: String },", ""),
    ] {
        assert_eq!(
            source_violations(file, source, provenance).len(),
            1,
            "{file}: {source}"
        );
    }
}
