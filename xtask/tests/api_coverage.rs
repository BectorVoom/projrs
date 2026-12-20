//! Tests for the header scanner and the coverage rules.

#![allow(clippy::unwrap_used)]

use std::collections::BTreeMap;

use xtask::api_coverage::{Coverage, declarations, problems};
use xtask::rust_index::RustIndex;

fn names(source: &str) -> Vec<String> {
    declarations(source).into_iter().collect()
}

#[test]
fn c_functions_are_found() {
    let source = "
        #define PROJ_MACRO(x) \\
            proj_not_this(x);
        /* proj_comment(void); */
        typedef void (*proj_callback_type)(int);
        PJ PROJ_DLL *proj_create(PJ_CONTEXT *ctx, const char *definition);
        /*! @cond Doxygen_Suppress */
        void PROJ_DLL proj_hidden(void);
        /*! @endcond */
        PROJ_DEPRECATED(int PROJ_DLL proj_old(void), \"use proj_create()\");
    ";
    assert_eq!(names(source), ["proj_create", "proj_hidden", "proj_old"]);
}

#[test]
fn cpp_members_are_found_without_hidden_ones() {
    let source = "
        namespace crs {
        class PROJ_GCC_DLL Crs : public Base {
          public:
            enum class Kind { A, B };
            PROJ_DLL static const Crs WGS84;
            PROJ_DLL const std::string &name() PROJ_PURE_DECL;
            PROJ_DLL static CrsPtr create(int a = f());
            PROJ_DLL bool operator==(const Crs &other);
            PROJ_INTERNAL void internal();
            //! @cond Doxygen_Suppress
            PROJ_DLL ~Crs() override;
            //! @endcond
        };
        }
    ";
    assert_eq!(
        names(source),
        ["Crs::WGS84", "Crs::create", "Crs::name", "Crs::operator=="]
    );
}

fn problems_for(item: &str) -> Vec<String> {
    let text = format!("finished_phase = 1\n[headers.\"a.h\"]\nproj_a = {item}\n");
    let coverage: Coverage = toml::from_str(&text).unwrap();
    let declared = BTreeMap::from([("a.h".to_owned(), ["proj_a".to_owned()].into())]);
    let mut index = RustIndex::default();
    index
        .add_crate(
            "projrs",
            &BTreeMap::from([(
                "lib.rs".to_owned(),
                "pub struct Transformer; pub struct Other;".to_owned(),
            )]),
        )
        .unwrap();
    index
        .add_tests(
            "#[test] fn creates_transformer() { Transformer; }
             #[test] #[ignore] fn ignored() { Transformer; }
             #[test] fn empty() {}
             fn not_a_test() { Transformer; }",
        )
        .unwrap();
    problems(&coverage, &declared, &index)
}

#[test]
fn coverage_rules_are_enforced() {
    let done = "{ phase = 1, status = \"done\", rust = \"projrs::Transformer\", test = \"creates_transformer\" }";
    assert!(problems_for(done).is_empty());
    assert!(problems_for("{ phase = 2, status = \"planned\" }").is_empty());

    let wrong_path = done.replace("Transformer\"", "Missing\"");
    let wrong_test = done.replace("creates_transformer", "missing");
    let ignored_test = done.replace("creates_transformer", "ignored");
    let empty_test = done.replace("creates_transformer", "empty");
    let plain_function = done.replace("creates_transformer", "not_a_test");
    let unrelated_test = done.replace("projrs::Transformer", "projrs::Other");
    for item in [
        "{ phase = 1, status = \"planned\" }",
        "{ phase = 1, status = \"language\" }",
        &wrong_path,
        &wrong_test,
        &ignored_test,
        &empty_test,
        &plain_function,
        &unrelated_test,
    ] {
        assert_eq!(problems_for(item).len(), 1, "{item}");
    }
}

#[test]
fn undeclared_and_missing_items_are_reported() {
    let coverage: Coverage = toml::from_str(
        "finished_phase = 0\n[headers.\"a.h\"]\nold = { phase = 1, status = \"planned\" }",
    )
    .unwrap();
    let declared = BTreeMap::from([("a.h".to_owned(), ["new".to_owned()].into())]);
    assert_eq!(
        problems(&coverage, &declared, &RustIndex::default()).len(),
        2
    );
}
