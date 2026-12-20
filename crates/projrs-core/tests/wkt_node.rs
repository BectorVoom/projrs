//! Tests for reading WKT text into a tree.
//!
//! Ported from `PROJ/test/unit/test_io.cpp`.

#![allow(clippy::unwrap_used)]

use projrs_core::wkt::WktNode;
use proptest::prelude::*;

fn parse(text: &str) -> WktNode {
    WktNode::parse(text).unwrap()
}

// Upstream: test_io.cpp io.wkt_parsing
#[test]
fn nodes_and_children() {
    let node = parse("  MYNODE  [  ]  ");
    assert_eq!((node.value(), node.children().len()), ("MYNODE", 0));
    assert_eq!(node.to_string(), "MYNODE");

    let node = parse("MYNODE[  \"x[\" , 1 ]");
    assert_eq!(node.children()[0].value(), "\"x[\"");
    assert_eq!(node.children()[1].value(), "1");
    assert_eq!(node.to_string(), "MYNODE[\"x[\",1]");

    let text = "A[\"a\",B[\"b\",C[\"c\"]],D[\"d\"]]";
    assert_eq!(parse(text).to_string(), text);
}

// Upstream: test_io.cpp io.wkt_parsing
#[test]
fn incomplete_text_is_rejected() {
    for text in [
        "",
        "  ",
        "x",
        "x,",
        "x[",
        "[",
        "MYNODE[\"x\"",
        "MYNODE[\"x\",",
        "A[B[",
        "A[\"x",
        "A[“x]",
    ] {
        assert!(WktNode::parse(text).is_err(), "{text}");
    }
}

// Upstream: test_io.cpp io.wkt_parsing
#[test]
fn nesting_is_limited() {
    let nested = |levels| format!("{}x{}", "A[".repeat(levels), "]".repeat(levels));
    assert!(WktNode::parse(&nested(15)).is_ok());
    assert!(WktNode::parse(&nested(16)).is_err());
    // Must not use up the stack.
    assert!(WktNode::parse(&"A[".repeat(1_000_000)).is_err());
}

// Upstream: test_io.cpp io.wkt_parsing_with_parenthesis
#[test]
fn parentheses_work_like_brackets() {
    assert_eq!(parse("A(\"x\",B(\"y\"))").to_string(), "A[\"x\",B[\"y\"]]");
}

// Upstream: test_io.cpp io.wkt_parsing_with_double_quotes_inside
#[test]
fn doubled_quotes() {
    let node = parse("A[\"xy\"\"z\"]");
    assert_eq!(node.children()[0].value(), "\"xy\"z\"");
    assert_eq!(node.children()[0].quoted_text(), Some("xy\"z"));
    assert_eq!(node.to_string(), "A[\"xy\"\"z\"]");
}

// Upstream: test_io.cpp io.wkt_parsing_with_printed_quotes
#[test]
fn printed_quotes() {
    let node = parse("A[“x”]");
    assert_eq!(node.children()[0].value(), "\"x\"");
    assert_eq!(node.to_string(), "A[\"x\"]");
}

#[test]
fn errors_give_the_position() {
    assert_eq!(WktNode::parse("A[B").unwrap_err().position(), 3);
    assert_eq!(WktNode::parse("é[“x").unwrap_err().position(), 7);
}

#[test]
fn children_are_found_without_case() {
    let node = parse("DATUM[\"d\",Ellipsoid[\"e\"],ID[\"EPSG\",1],ID[\"OGC\",2]]");
    assert_eq!(
        node.child("ELLIPSOID").unwrap().children()[0].quoted_text(),
        Some("e")
    );
    assert!(node.child("PRIMEM").is_none());
    assert_eq!(node.children_named("id").count(), 2);
    assert_eq!(node.count_children_named("id"), 2);
    assert_eq!(node.count_children_named("PRIMEM"), 0);
}

#[test]
fn nodes_are_built_from_parts() {
    let mut node = WktNode::new("ID");
    node.add_child(WktNode::quoted("a \"b\""));
    node.add_child(WktNode::new("1"));
    assert_eq!(node.to_string(), "ID[\"a \"\"b\"\"\",1]");
}

fn any_node() -> impl Strategy<Value = String> {
    // Quoted text of any characters, as in the proof in `Quoting.lean`.
    let quoted = any::<String>().prop_map(|text| format!("\"{}\"", text.replace('"', "\"\"")));
    let leaf = prop_oneof![quoted, "[A-Za-z0-9.+-]{1,8}"];
    leaf.prop_recursive(4, 32, 4, |inner| {
        ("[A-Z]{1,8}", prop::collection::vec(inner, 1..4))
            .prop_map(|(name, children)| format!("{name}[{}]", children.join(",")))
    })
}

proptest! {
    #[test]
    fn written_trees_read_back(inner in any_node()) {
        let text = format!("ROOT[{inner}]");
        let node = parse(&text);
        prop_assert_eq!(WktNode::parse(&node.to_string()).unwrap(), node.clone());
        prop_assert_eq!(node.to_string(), text);
    }

    #[test]
    fn quoted_text_is_kept(text in any::<String>()) {
        let node = WktNode::quoted(&text);
        let read = parse(&format!("A[{node},B]"));
        prop_assert_eq!(read.children()[0].quoted_text(), Some(text.as_str()));
    }

    #[test]
    fn any_text_gives_a_result(text in any::<String>()) {
        let _ = WktNode::parse(&text);
    }
}
