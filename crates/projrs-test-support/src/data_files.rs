// Upstream: PROJ/data/CMakeLists.txt

//! The files that upstream's tests use.

use std::path::{Path, PathBuf};

/// The path of a file from `PROJ/data`, such as `tests/conus` or `proj.ini`.
///
/// Names from `tests/data/grids` work, too. Upstream's build copies some test grids under other names, such as `conus` and
/// `egm96_15.gtx`. This finds the originals.
#[must_use]
pub fn data_file(name: &str) -> Option<PathBuf> {
    let original = match name {
        "alaska" | "BETA2007.gsb" | "conus" | "MD" | "ntf_r93.gsb" | "ntv1_can.dat" => {
            &format!("tests/{name}")
        }
        "egm96_15.gtx" => "tests/egm96_15_downsampled.gtx",
        "ntv2_0.gsb" => "tests/ntv2_0_downsampled.gsb",
        _ => name,
    };
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../PROJ/data")
        .join(original);
    // Files that upstream does not have.
    let own = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/data/grids")
        .join(name);
    [path, own].into_iter().find(|path| path.is_file())
}
