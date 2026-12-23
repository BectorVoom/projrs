//! Every operation of `proj.db` gives upstream's WKT2:2019, PROJJSON, and PROJ
//! string. So do its inverse, and the operation that its WKT gives when it is
//! read again.
//!
//! The hashes in `tests/data/reference/operations/` come from upstream. The
//! texts themselves are in `target/reference-build/operations/`.

#![allow(clippy::panic, clippy::unwrap_used)]

mod proj_db;

use projrs_core::conversion::{ConversionOperation, CoordinateOperation};
use projrs_core::proj_string::{ProjStringExport, ProjStringOptions};
use projrs_core::projjson::ProjJsonOptions;
use projrs_core::wkt::{WktExport, WktObject, WktOptions, WktReader, WktVersion};
use sha2::{Digest, Sha256};

/// Upstream cannot read its own WKT of these: `MAX_PROPERTY_SIZE reached`.
const TOO_LONG_FOR_UPSTREAM: [&str; 3] = ["EPSG:8363", "EPSG:10495", "EPSG:10496"];

fn wkt(operation: &CoordinateOperation) -> String {
    let options = WktOptions::new(WktVersion::Wkt2_2019).with_multi_line(false);
    operation.to_wkt(&options).unwrap_or_default()
}

/// The first 16 digits of a hash of the three texts, or `-` without any text.
fn digest(operation: Option<&CoordinateOperation>) -> String {
    let Some(operation) = operation else {
        return "-".to_owned();
    };
    let json = ProjJsonOptions::new().with_multi_line(false);
    let texts = [
        wkt(operation),
        operation.to_projjson(&json).unwrap_or_default(),
        operation
            .to_proj_string(&ProjStringOptions::new())
            .unwrap_or_default(),
    ];
    if texts.iter().all(String::is_empty) {
        return "-".to_owned();
    }
    let mut hash = Sha256::new();
    for text in texts {
        hash.update(text);
        hash.update([0]);
    }
    let mut digits: String = hash
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    digits.truncate(16);
    digits
}

fn read(text: &str) -> Option<CoordinateOperation> {
    Some(match WktReader::new().read(text).ok()?.value {
        WktObject::Conversion(conversion) => {
            CoordinateOperation::Conversion(ConversionOperation::new(conversion))
        }
        WktObject::InverseConversion(operation) => operation,
        WktObject::Transformation(operation) => CoordinateOperation::Transformation(operation),
        WktObject::PointMotion(operation) => CoordinateOperation::PointMotion(operation),
        WktObject::ConcatenatedOperation(chain) => CoordinateOperation::Concatenated(chain),
        WktObject::ProjBased(operation) => CoordinateOperation::ProjBased(operation),
        _ => return None,
    })
}

#[track_caller]
fn check(reference: &str) {
    let catalog = proj_db::sqlite();
    let mut problems = Vec::new();
    let mut count = 0;
    for line in reference.lines().skip(1) {
        let [id, forward, inverse, reread] = line.split(' ').collect::<Vec<_>>()[..] else {
            panic!("bad reference line: {line}");
        };
        let (authority, code) = id.split_once(':').unwrap();
        let Ok(operation) = catalog.coordinate_operation(authority, code, false) else {
            // Upstream cannot create it either.
            if [forward, inverse, reread] != ["-"; 3] {
                problems.push(format!("{id} is missing"));
            }
            continue;
        };
        let mut compare = |kind: &str, found: String, expected: &str| {
            if found != expected {
                problems.push(format!("{id} {kind}"));
            }
        };
        compare("forward", digest(Some(&operation)), forward);
        compare(
            "inverse",
            digest(operation.inverse().ok().as_ref()),
            inverse,
        );
        let again = read(&wkt(&operation));
        if TOO_LONG_FOR_UPSTREAM.contains(&id) {
            assert_eq!(reread, "-");
            assert_eq!(again.as_ref().map(wkt), Some(wkt(&operation)), "{id}");
        } else {
            compare("read", digest(again.as_ref()), reread);
        }
        count += 1;
    }
    assert!(count > 1000, "{count}");
    assert!(
        problems.is_empty(),
        "{} differences: {:?}",
        problems.len(),
        &problems[..problems.len().min(40)]
    );
}

macro_rules! parts {
    ($($name:ident: $file:literal,)*) => {$(
        #[test]
        fn $name() {
            check(include_str!(concat!("../../../tests/data/reference/operations/", $file)));
        }
    )*};
}

parts! {
    operations_of_part_1: "part-1.txt",
    operations_of_part_2: "part-2.txt",
    operations_of_part_3: "part-3.txt",
    operations_of_part_4: "part-4.txt",
    operations_of_part_5: "part-5.txt",
    operations_of_part_6: "part-6.txt",
}
