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

#[test]
fn cube_kernel_multiply_add_is_reported() {
    let file = "crates/projrs-kernels/src/example.rs";
    let source = r#"
#[cube]
fn kernel(a: f64, b: f64, c: f64, values: &mut [f64]) -> f64 {
    let x = a * b + c;
    let y = (a * b) - c;
    let z = c + -a * b;
    let mut w = 1.0;
    w += a * b;
    let v = f(a * b + c) + check!(a * b + c);
    if true {
        let n = a * b + c;
    }
    x + y + z + w + v + n
}

#[cube(launch_unchecked)]
fn kernel2(a: f64, b: f64, c: f64) -> f64 {
    a * b + c
}
"#;
    let violations = source_violations(file, source, "");
    assert_eq!(violations.len(), 8, "{violations:#?}");
    for v in &violations {
        assert!(v.contains("write this multiply-add as `fma`"), "{v}");
        assert!(v.starts_with(file), "{v}");
    }
}

#[test]
fn cube_kernel_allowed_forms_pass() {
    let file = "crates/projrs-kernels/src/example.rs";
    let source = r#"
#[cube]
fn kernel(a: f64, b: f64, c: f64, values: &mut [f64], index: usize) -> f64 {
    let first = a * b;
    let v = values[index * 4 + 1];
    let w = values[index * 2 - 1];
    let x = fma(a, b, c);
    let y = comptime!(1 * 2 + 3);
    let z = a + b;
    let p = a * b;
    z + p + x + y + v + w
}

fn not_a_kernel(a: f64, b: f64, c: f64) -> f64 {
    a * b + c
}
"#;
    let violations = source_violations(file, source, "");
    assert!(violations.is_empty(), "{violations:#?}");
}
