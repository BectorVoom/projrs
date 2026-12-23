//! Every operation with grids opens a file again after it has changed on its server.

#![allow(clippy::unwrap_used)]

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use projrs_core::{Coord, DEG_TO_RAD, Operation, TransformError};
use projrs_grids::{BlockCache, GridError, GridFile, GridFiles, MemoryFile};
use projrs_ops::{ProjOperation, Resources};

/// A file that can be replaced.
#[derive(Debug)]
struct Remote {
    content: MemoryFile,
    has_changed: Arc<AtomicBool>,
}

impl GridFile for Remote {
    fn name(&self) -> &str {
        self.content.name()
    }

    fn size(&self) -> Result<u64, GridError> {
        self.content.size()
    }

    fn read_at(&self, offset: u64, buffer: &mut [u8]) -> Result<usize, GridError> {
        self.content.read_at(offset, buffer)
    }

    fn has_changed(&self) -> bool {
        self.has_changed.load(Ordering::Relaxed)
    }
}

/// The files of `PROJ/data/tests`, some of them with the content of another one.
#[derive(Clone, Default)]
struct Server {
    replaced: Arc<Mutex<HashMap<String, String>>>,
    opened: Arc<Mutex<HashMap<String, Arc<AtomicBool>>>>,
    cache: Arc<BlockCache>,
}

impl Server {
    fn replace(&self, name: &str, other: &str) {
        let mut replaced = self.replaced.lock().unwrap();
        replaced.insert(name.to_owned(), other.to_owned());
        // The files that are open now.
        let opened = self.opened.lock().unwrap().remove(name);
        opened.unwrap().store(true, Ordering::Relaxed);
    }
}

impl GridFiles for Server {
    fn open(&self, name: &str) -> Result<Arc<dyn GridFile>, GridError> {
        let source = self.replaced.lock().unwrap().get(name).cloned();
        let path = projrs_test_support::data_file(source.as_deref().unwrap_or(name)).unwrap();
        let mut opened = self.opened.lock().unwrap();
        Ok(Arc::new(Remote {
            content: MemoryFile::new(name.to_owned(), std::fs::read(path).unwrap()),
            has_changed: Arc::clone(opened.entry(name.to_owned()).or_default()),
        }))
    }

    fn cache(&self) -> &Arc<BlockCache> {
        &self.cache
    }
}

impl Resources for Server {
    fn grid_files(&self) -> Arc<dyn GridFiles> {
        Arc::new(self.clone())
    }
}

#[test]
fn operations_never_use_an_old_file() {
    let geocentric = |x, y| {
        let cartesian = ProjOperation::new("+proj=cart +ellps=GRS80").unwrap();
        cartesian.forward(degrees(x, y)).unwrap()
    };
    for (operation, name, other, point) in [
        (
            "hgridshift +grids",
            "tests/conus",
            "tests/ntv2_0_downsampled.gsb",
            degrees(-100.0, 49.0),
        ),
        (
            "vgridshift +grids",
            "tests/egm96_15_downsampled.gtx",
            "tests/test_nodata.gtx",
            degrees(5.7, 53.2),
        ),
        (
            "gridshift +grids",
            "tests/us_noaa_nadcon5_nad83_2007_nad83_2011_conus_extract.tif",
            "tests/us_noaa_nadcon5_nad83_1986_nad83_harn_conus_extract_sanfrancisco.tif",
            degrees(-95.5, 37.0),
        ),
        (
            "xyzgridshift +ellps=GRS80 +grids",
            "tests/subset_of_gr3df97a.tif",
            "tests/test_hgrid.tif",
            geocentric(4.9, 44.1),
        ),
        (
            "deformation +dt=1 +ellps=GRS80 +grids",
            "tests/nkgrf03vel_realigned_extract.tif",
            "tests/test_hgrid.tif",
            geocentric(21.3, 63.0),
        ),
        // The second one has another unit.
        (
            "defmodel +ellps=GRS80 +model=tests/simple_model_metre_horizontal.json +grids",
            "tests/simple_model_metre_3d_grid.tif",
            "tests/simple_model_degree_3d_grid.tif",
            degrees(2.0, 49.0),
        ),
    ] {
        let definition = format!("+proj={operation}={name}");
        let server = Server::default();
        let create = || ProjOperation::with_resources(&definition, &server).unwrap();
        let used = create();
        let before = used.forward(point).unwrap();
        assert_ne!(before, point, "{definition}");
        server.replace(name, other);
        let after = used.forward(point);
        assert_ne!(after, Ok(before), "{definition}");
        assert_eq!(after, create().forward(point), "{definition}");
        if operation.starts_with("defmodel") {
            assert_eq!(after, Err(TransformError::UnusableGrid));
        }
    }
}

fn degrees(x: f64, y: f64) -> Coord {
    Coord::new(x * DEG_TO_RAD, y * DEG_TO_RAD, 0.0, 2020.0)
}
