//! Insert statements compared with the output of upstream's library.
//!
//! `data/insert_from_upstream.txt` holds what `proj_get_insert_statements`
//! returns for the same calls, in one session, on the same database.

#![allow(clippy::panic, clippy::unwrap_used)]

mod proj_db;

use projrs_db::insert::{InsertObject, InsertSession, get_insert_statements_for};

const EXPECTED: &str = include_str!("data/insert_from_upstream.txt");

// The base CRS and the compound part refer to the copy of the new authority,
// not to EPSG:4326: the last authority with a match wins.
#[test]
fn a_session_gives_the_statements_of_upstream() {
    let default = ["EPSG".to_owned(), "PROJ".to_owned()];
    let own = ["HOBU".to_owned()];
    for catalog in proj_db::catalogs() {
        let mut session = InsertSession::new(catalog.rows());
        let mut text = String::new();
        let geographic = catalog.geodetic_crs("EPSG", "4326").unwrap();
        let projected = catalog.projected_crs("EPSG", "32631").unwrap();
        let compound = catalog.compound_crs("EPSG", "9518").unwrap();
        let calls = [
            (
                "geog",
                InsertObject::GeodeticCrs(&geographic),
                "MYGEOG",
                &own[..],
            ),
            (
                "again",
                InsertObject::GeodeticCrs(&geographic),
                "MYGEOG",
                &default[..],
            ),
            (
                "proj default",
                InsertObject::ProjectedCrs(&projected),
                "MYPROJ",
                &default[..],
            ),
            (
                "compound default",
                InsertObject::CompoundCrs(&compound),
                "MYCOMP",
                &default[..],
            ),
        ];
        for (title, object, code, allowed) in calls {
            let statements =
                get_insert_statements_for(&mut session, &object, "HOBU", code, false, allowed)
                    .unwrap();
            text.push_str(&format!("-- {title}\n"));
            for statement in &statements {
                text.push_str(&format!("{statement}\n"));
            }
            if statements.is_empty() {
                text.push_str("(empty)\n");
            }
        }
        for (ours, theirs) in text.lines().zip(EXPECTED.lines()) {
            assert_eq!(ours, theirs);
        }
        assert_eq!(text, EXPECTED);
    }
}
