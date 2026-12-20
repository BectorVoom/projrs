//! Tests for splitting PROJ strings into steps.

#![allow(clippy::unwrap_used)]

use projrs_core::proj_string::{ProjString, Step};
use proptest::prelude::*;

fn parse(text: &str) -> ProjString {
    ProjString::parse(text).unwrap()
}

fn pairs(step: &Step) -> Vec<(&str, Option<&str>)> {
    step.parameters
        .iter()
        .map(|p| (p.key.as_str(), p.value.as_deref()))
        .collect()
}

#[test]
fn single_operation() {
    let string = parse("+proj=utm +zone=31  +ellps=GRS80\t+south");
    assert_eq!(string.steps.len(), 1);
    let step = &string.steps[0];
    assert_eq!(
        (step.name.as_str(), step.is_init, step.is_inverted),
        ("utm", false, false)
    );
    assert_eq!(
        pairs(step),
        [
            ("zone", Some("31")),
            ("ellps", Some("GRS80")),
            ("south", None)
        ]
    );
    // The plus signs are optional.
    assert_eq!(parse("proj=utm zone=31 ellps=GRS80 south"), string);
}

#[test]
fn values_may_contain_equals_signs_and_quotes() {
    let string = parse("+proj=longlat +a=b=c +note=\"two words\" +other=\"a \"\"b\"\"\"");
    assert_eq!(
        pairs(&string.steps[0]),
        [
            ("a", Some("b=c")),
            ("note", Some("two words")),
            ("other", Some("a \"b\""))
        ]
    );
}

#[test]
fn init_and_title() {
    let string = parse("+init=epsg:4326 +over");
    assert_eq!(string.steps[0].name, "epsg:4326");
    assert!(string.steps[0].is_init);
    let string = parse("+title=several words +proj=longlat");
    assert_eq!(string.title, "several words");
    assert_eq!(string.steps[0].name, "longlat");
}

#[test]
fn pipelines() {
    let string = parse(
        "+proj=pipeline +ellps=GRS80 +step +proj=cart +step +inv +proj=helmert +x=1 +step +init=a:b",
    );
    assert_eq!(string.global_parameters[0].key, "ellps");
    let names: Vec<_> = string
        .steps
        .iter()
        .map(|s| (s.name.as_str(), s.is_inverted))
        .collect();
    assert_eq!(names, [("cart", false), ("helmert", true), ("a:b", false)]);
    assert_eq!(pairs(&string.steps[1]), [("x", Some("1"))]);
    assert!(string.steps[2].is_init);
}

#[test]
fn inverted_pipelines_are_reversed() {
    let string = parse("+proj=pipeline +inv +step +proj=cart +step +inv +proj=helmert");
    let names: Vec<_> = string
        .steps
        .iter()
        .map(|s| (s.name.as_str(), s.is_inverted))
        .collect();
    assert_eq!(names, [("helmert", false), ("cart", true)]);
}

#[test]
fn wrong_pipelines_are_rejected() {
    for text in [
        "+proj=pipeline +step +proj=pipeline",
        "+step +proj=pipeline",
        "+proj=pipeline +proj=pipeline +step +proj=cart",
    ] {
        assert!(ProjString::parse(text).is_err(), "{text}");
    }
}

proptest! {
    #[test]
    fn any_text_gives_a_result(text in any::<String>()) {
        let _ = ProjString::parse(&text);
    }
}
