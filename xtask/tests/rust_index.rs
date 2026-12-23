//! Tests for finding public Rust paths and tests in source text.

#![allow(clippy::unwrap_used)]

use std::collections::BTreeMap;

use xtask::rust_index::RustIndex;

fn index() -> RustIndex {
    let mut index = RustIndex::default();
    let files = [
        (
            "lib.rs",
            "mod coord; pub mod unit; mod hidden; pub use coord::Coord; pub use unit::inner::*;
             pub use hidden::Secret as Known;",
        ),
        (
            "coord.rs",
            "pub struct Coord { pub x: f64, y: f64 }
             impl Coord { pub fn new() {} fn private() {} pub const ZERO: u8 = 0; }
             macro_rules! added { () => { pub fn added() {} fn added_private() {} }; }
             macro_rules! named { ($name:ident) => { pub fn $name() {} }; }
             impl Coord { added!(); named!(unseen); unknown!(); }",
        ),
        (
            "unit/mod.rs",
            "pub mod inner; pub enum Kind { Linear }
             impl Default for Kind { fn default() -> Self { Kind::Linear } }
             struct Closed; pub trait Named { fn name(&self); }",
        ),
        ("unit/inner.rs", "pub fn convert() {} fn secret() {}"),
        ("hidden.rs", "pub struct Secret; pub struct Unreachable;"),
    ];
    let files = files.map(|(path, text)| (path.to_owned(), text.to_owned()));
    index
        .add_crate("projrs_core", &BTreeMap::from(files))
        .unwrap();
    let facade = BTreeMap::from([(
        "lib.rs".to_owned(),
        "pub use {projrs_core}; pub use projrs_core::{Coord, unit};".to_owned(),
    )]);
    index.add_crate("projrs", &facade).unwrap();
    index
}

#[test]
fn public_paths_are_found() {
    let index = index();
    for path in [
        "projrs_core::Coord",
        "projrs_core::Coord::new",
        "projrs_core::Coord::ZERO",
        "projrs_core::Coord::x",
        "projrs_core::Coord::added",
        "projrs_core::unit",
        "projrs_core::unit::Kind::Linear",
        "projrs_core::unit::Kind::default",
        "projrs_core::unit::Named::name",
        "projrs_core::unit::inner::convert",
        "projrs_core::convert",
        "projrs_core::Known",
        "projrs::Coord::new",
        "projrs::unit::Kind",
        "projrs::projrs_core::unit::Kind",
    ] {
        assert!(index.is_public(path), "{path}");
    }
}

#[test]
fn hidden_and_wrong_paths_are_rejected() {
    let index = index();
    for path in [
        "projrs_core::Coord::added_private",
        "projrs_core::Coord::unseen",
        "",
        "projrs_core",
        "missing::Coord",
        "projrs_core::coord::Coord",
        "projrs_core::Coord::private",
        "projrs_core::Coord::y",
        "projrs_core::Coord::new::more",
        "projrs_core::new",
        "projrs_core::unit::Closed",
        "projrs_core::unit::Coord",
        "projrs_core::unit::inner::secret",
        "projrs_core::secret",
        "projrs_core::hidden::Secret",
        "projrs_core::Unreachable",
        "projrs::Known",
    ] {
        assert!(!index.is_public(path), "{path}");
    }
}

#[test]
fn only_real_tests_count() {
    let mut index = RustIndex::default();
    index
        .add_tests(
            "use projrs_core::Coord;
             #[test] fn plain() { Coord::new(); }
             mod inside { #[test] fn nested() { assert!(true); } }
             proptest! {
                 #![proptest_config(Config::default())]
                 #[test] fn generated(x in 0..1) { assert_eq!(x, x); }
                 #[test] #[ignore] fn generated_but_ignored(x in 0..1) { assert_eq!(x, x); }
             }
             #[test] #[ignore = \"slow\"] fn ignored() { assert!(true); }
             #[test] fn empty() {}
             fn ordinary() { assert!(true); }",
        )
        .unwrap();
    for test in ["plain", "nested", "generated"] {
        assert_eq!(index.check_test(test, None), Ok(()), "{test}");
    }
    for test in [
        "generated_but_ignored",
        "ignored",
        "empty",
        "ordinary",
        "",
        "missing",
    ] {
        assert!(index.check_test(test, None).is_err(), "{test}");
    }
    assert!(
        index
            .check_test("plain", Some("projrs_core::Coord::new"))
            .is_ok()
    );
    assert!(
        index
            .check_test("plain", Some("projrs_core::Datum"))
            .is_err()
    );
}
