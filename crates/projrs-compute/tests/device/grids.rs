//! `hgridshift` and `vgridshift` against the Rust code for the CPU.

use std::collections::HashMap;
use std::sync::Arc;

use projrs_compute::Threads;
use projrs_core::device_program::{GridTable, OpCode, Program, grid_header};
use projrs_core::file_system::{Access, FileSystem, StdFileSystem};
use projrs_core::float_math::sin;
use projrs_core::{Coord, DEG_TO_RAD, IoUnits, Operation};
use projrs_grids::{BlockCache, GridError, GridFile, GridFiles, LocalFile, MemoryFile};
use projrs_kernels::{KernelPlan, status};
use projrs_ops::{NoProgram, ProjOperation, Resources};

use crate::programs::{compare, statuses};
use crate::{devices, fractions};

/// Random points per case and area.
const POINTS: usize = 6_000;

/// The files of `PROJ/data`, and files made here.
#[derive(Clone, Default)]
struct Files {
    cache: Arc<BlockCache>,
    made: Arc<HashMap<&'static str, Vec<u8>>>,
}

impl Files {
    fn new() -> Self {
        let made = [
            ("nested.gsb", nested_ntv2()),
            ("world.gtx", gtx([-90.0, -180.0], [10.0, 10.0], [19, 36])),
            ("east.gtx", gtx([-20.0, 150.0], [2.0, 2.5], [21, 25])),
            ("single.gtx", gtx([10.0, 10.0], [1.0, 1.0], [1, 1])),
            (
                "https://example.invalid/remote.gtx",
                gtx([0.0, 0.0], [1.0, 1.0], [3, 3]),
            ),
        ];
        Self {
            cache: Arc::default(),
            made: Arc::new(made.into_iter().collect()),
        }
    }
}

impl GridFiles for Files {
    fn open(&self, name: &str) -> Result<Arc<dyn GridFile>, GridError> {
        if let Some(content) = self.made.get(name) {
            return Ok(Arc::new(MemoryFile::new(name.to_owned(), content.clone())));
        }
        let path = projrs_test_support::data_file(name).unwrap_or_default();
        match StdFileSystem.open(&path, Access::Read) {
            Ok(file) => Ok(Arc::new(LocalFile::new(name.to_owned(), file))),
            Err(_) => Err(GridError::NotFound {
                name: name.to_owned(),
            }),
        }
    }

    fn cache(&self) -> &Arc<BlockCache> {
        &self.cache
    }
}

impl Resources for Files {
    fn grid_files(&self) -> Arc<dyn GridFiles> {
        Arc::new(self.clone())
    }
}

/// A GTX file from south-west, steps, and rows and columns. Some nodes have no data.
fn gtx([south, west]: [f64; 2], [dy, dx]: [f64; 2], [rows, columns]: [i32; 2]) -> Vec<u8> {
    let mut content = Vec::new();
    for number in [south, west, dy, dx] {
        content.extend(number.to_be_bytes());
    }
    content.extend(rows.to_be_bytes());
    content.extend(columns.to_be_bytes());
    for row in 0..rows {
        for column in 0..columns {
            let is_missing = (3 * row + column) % 11 == 0 || (row / 4, column / 4) == (2, 2);
            // As in real grids, a row at a pole has one value: a longitude means
            // nothing there, so a kernel and the CPU may have different ones.
            let latitude = south + f64::from(row) * dy;
            let value = if latitude.abs() >= 90.0 {
                12.5
            } else if is_missing && rows > 1 {
                -88.8888f32
            } else {
                sin(f64::from(row) * 0.7) as f32 * 40.0 + column as f32 * 0.31
            };
            content.extend(value.to_be_bytes());
        }
    }
    content
}

/// One record of an NTv2 header.
fn record(content: &mut Vec<u8>, name: &str, value: &[u8]) {
    let mut record = [b' '; 16];
    record[..name.len()].copy_from_slice(name.as_bytes());
    record[8..8 + value.len()].copy_from_slice(value);
    content.extend(record);
}

/// An NTv2 file with a grid, two grids inside, and one inside the first of them. Their
/// shifts differ by many cells of the fine grids, so that the inverse moves from one
/// grid to another. West is positive in the file. Bounds are in degrees.
fn nested_ntv2() -> Vec<u8> {
    // Name, parent, south, north, west, east (both east positive), step, shift in
    // seconds of latitude and longitude.
    let grids: [(&str, &str, [f64; 5], [f64; 2]); 5] = [
        ("TOP", "NONE", [40.0, 50.0, 0.0, 12.0, 1.0], [40.0, 60.0]),
        (
            "FIRST",
            "TOP",
            [42.0, 46.0, 2.0, 6.0, 0.25],
            [-700.0, -500.0],
        ),
        ("SECOND", "TOP", [42.0, 46.0, 6.0, 9.0, 0.5], [500.0, 900.0]),
        (
            "DEEP",
            "FIRST",
            [43.0, 44.0, 3.0, 4.0, 0.05],
            [300.0, -800.0],
        ),
        // A part is outside of its parent, and no search may find it there.
        ("BEYOND", "TOP", [48.0, 52.0, 9.0, 11.0, 0.5], [30.0, 20.0]),
    ];
    let mut content = Vec::new();
    let count = grids.len() as u32;
    record(&mut content, "NUM_OREC", &11u32.to_le_bytes());
    record(&mut content, "NUM_SREC", &11u32.to_le_bytes());
    record(&mut content, "NUM_FILE", &count.to_le_bytes());
    record(&mut content, "GS_TYPE", b"SECONDS ");
    for name in ["VERSION", "SYSTEM_F", "SYSTEM_T"] {
        record(&mut content, name, b"TEST    ");
    }
    for name in ["MAJOR_F", "MINOR_F", "MAJOR_T", "MINOR_T"] {
        record(&mut content, name, &6_378_137f64.to_le_bytes());
    }
    for (name, parent, [south, north, west, east, step], [latitude, longitude]) in grids {
        let columns = ((east - west) / step).round() as u32 + 1;
        let rows = ((north - south) / step).round() as u32 + 1;
        record(&mut content, "SUB_NAME", format!("{name:8}").as_bytes());
        record(&mut content, "PARENT", format!("{parent:8}").as_bytes());
        record(&mut content, "CREATED", b"        ");
        record(&mut content, "UPDATED", b"        ");
        let numbers = [south, north, -east, -west, step, step];
        let names = ["S_LAT", "N_LAT", "E_LONG", "W_LONG", "LAT_INC", "LONG_INC"];
        for (name, number) in names.into_iter().zip(numbers) {
            record(&mut content, name, &(number * 3600.0).to_le_bytes());
        }
        record(&mut content, "GS_COUNT", &(columns * rows).to_le_bytes());
        for row in 0..rows {
            for column in 0..columns {
                let wave = |a: u32, b: u32| sin(f64::from(a) * 0.9 + f64::from(b) * 0.4);
                let values = [
                    (latitude + 20.0 * wave(row, column)) as f32,
                    // West is positive.
                    -(longitude + 20.0 * wave(column, row)) as f32,
                    0.0,
                    0.0,
                ];
                for value in values {
                    content.extend(value.to_le_bytes());
                }
            }
        }
    }
    content
}

fn create(definition: &str, files: &Files) -> ProjOperation {
    ProjOperation::with_resources(definition, files).unwrap()
}

fn tables(program: &Program) -> Vec<Arc<GridTable>> {
    KernelPlan::new(program).grids().to_vec()
}

/// Whether a point is on a line between two nodes. If these have no data, rounding decides
/// about the weight of the others.
fn is_on_line(tables: &[Arc<GridTable>], point: Coord) -> bool {
    let is_near = |position: f64| (position - position.round()).abs() < 1e-5;
    tables.iter().any(|table| {
        table.headers().chunks(grid_header::LENGTH).any(|header| {
            is_near((point.x - header[grid_header::WEST]) * header[grid_header::PER_STEP_X])
                || is_near((point.y - header[grid_header::SOUTH]) * header[grid_header::PER_STEP_Y])
        })
    })
}

/// Longitude and latitude in degrees: points on nodes, on cell edges, and on the edges
/// of each grid, just inside and outside of the tolerance.
fn edge_points(table: &GridTable) -> Vec<[f64; 2]> {
    let mut points = Vec::new();
    for header in table.headers().chunks(grid_header::LENGTH) {
        if header[grid_header::IS_NULL] != 0.0 {
            continue;
        }
        let along = |start: usize, end: usize, step: usize| {
            let (start, end, step) = (header[start], header[end], header[step]);
            // At least the rounding of a longitude, for grids without tolerance.
            let near = header[grid_header::TOLERANCE].max(1e-9);
            [
                start - 2.0 * near,
                start - 0.5 * near,
                start,
                start + 0.5 * near,
                start + step,
                start + 1.5 * step,
                start + 3.0 * step,
                (start + end) / 2.0,
                end - step,
                end,
                end + 0.5 * near,
                end + 2.0 * near,
            ]
        };
        let xs = along(grid_header::WEST, grid_header::EAST, grid_header::STEP_X);
        let ys = along(grid_header::SOUTH, grid_header::NORTH, grid_header::STEP_Y);
        for x in xs {
            for y in ys {
                points.push([x / DEG_TO_RAD, y / DEG_TO_RAD]);
            }
        }
    }
    points
}

/// Numbers around the antimeridian and the poles, and ones that no point has.
fn special_degrees() -> Vec<[f64; 2]> {
    let longitudes = [
        0.0,
        -0.0,
        45.0,
        179.999_999,
        180.0,
        -180.0,
        -179.999_999,
        180.1,
        -180.1,
        360.0,
        572.9,
        573.0,
        1e9,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
    ];
    let latitudes = [
        0.0,
        -0.0,
        45.0,
        89.999_999,
        90.0,
        -90.0,
        90.1,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
    ];
    longitudes
        .iter()
        .flat_map(|x| latitudes.map(|y| [*x, y]))
        .collect()
}

/// Areas as longitude, latitude, half width, and half height in degrees.
type Areas = &'static [[f64; 4]];

/// The definition of a case and where its random points are.
const CASES: &[(&str, Areas)] = &[
    (
        "+proj=hgridshift +grids=tests/ntf_r93.gsb",
        &[[2.0, 46.5, 14.0, 8.0]],
    ),
    (
        "+proj=hgridshift +grids=tests/ntv1_can.dat",
        &[[-95.0, 60.0, 60.0, 30.0]],
    ),
    (
        "+proj=hgridshift +grids=tests/BETA2007.gsb",
        &[[10.0, 51.0, 8.0, 6.0]],
    ),
    (
        "+proj=hgridshift +grids=tests/conus",
        &[[-97.0, 37.0, 40.0, 20.0]],
    ),
    (
        "+proj=hgridshift +grids=tests/alaska",
        &[[180.0, 62.0, 60.0, 25.0]],
    ),
    (
        "+proj=hgridshift +grids=tests/ntv2_0_downsampled.gsb",
        &[
            [-95.0, 62.0, 55.0, 25.0],
            [-82.45, 42.15, 1.0, 0.5],
            [-115.0, 51.1, 2.0, 2.0],
        ],
    ),
    (
        "+proj=hgridshift +grids=nested.gsb",
        &[
            [6.0, 45.0, 8.0, 7.0],
            [4.0, 44.0, 3.0, 3.0],
            [6.0, 44.0, 0.5, 2.5],
        ],
    ),
    (
        "+proj=hgridshift +grids=@nothing,nested.gsb,tests/ntf_r93.gsb,null",
        &[[4.0, 45.0, 20.0, 15.0]],
    ),
    (
        "+proj=hgridshift +grids=tests/conus,tests/alaska,tests/ntv2_0_downsampled.gsb",
        &[[-130.0, 50.0, 60.0, 25.0]],
    ),
    ("+proj=hgridshift +grids=null", &[[0.0, 0.0, 180.0, 90.0]]),
    (
        "+proj=hgridshift +grids=tests/test_hgrid_with_subgrid.tif",
        &[[5.0, 53.0, 20.0, 10.0]],
    ),
    (
        "+proj=hgridshift +grids=tests/test_hgrid_with_two_level_of_subgrids_no_grid_name.tif",
        &[[5.0, 53.0, 20.0, 10.0]],
    ),
    (
        "+proj=hgridshift +grids=nested.gsb +t_epoch=2015 +t_final=2020",
        &[[6.0, 45.0, 7.0, 6.0]],
    ),
    (
        "+proj=hgridshift +grids=nested.gsb +t_epoch=2020 +t_final=2015",
        &[[6.0, 45.0, 7.0, 6.0]],
    ),
    (
        "+proj=hgridshift +grids=nested.gsb +t_epoch=2010 +t_final=now",
        &[[6.0, 45.0, 7.0, 6.0]],
    ),
    (
        "+proj=hgridshift +grids=nested.gsb +t_epoch=2010",
        &[[6.0, 45.0, 7.0, 6.0]],
    ),
    (
        "+proj=vgridshift +grids=egm96_15.gtx",
        &[[0.0, 0.0, 180.0, 90.0]],
    ),
    (
        "+proj=vgridshift +grids=egm96_15.gtx +multiplier=2.5",
        &[[180.0, 0.0, 10.0, 90.0]],
    ),
    (
        "+proj=vgridshift +grids=tests/test_nodata.gtx",
        &[[4.15, 52.15, 0.3, 0.3]],
    ),
    (
        "+proj=vgridshift +grids=world.gtx",
        &[[0.0, 0.0, 180.0, 90.0], [180.0, 0.0, 12.0, 90.0]],
    ),
    (
        "+proj=vgridshift +grids=east.gtx +multiplier=1",
        &[[180.0, 0.0, 40.0, 25.0]],
    ),
    (
        "+proj=vgridshift +grids=single.gtx",
        &[[10.0, 10.0, 2.0, 2.0]],
    ),
    (
        "+proj=vgridshift +grids=@nothing,east.gtx,tests/test_nodata.gtx,world.gtx",
        &[[0.0, 0.0, 180.0, 90.0]],
    ),
    (
        "+proj=vgridshift +grids=east.gtx,null",
        &[[180.0, 0.0, 60.0, 30.0]],
    ),
    (
        "+proj=vgridshift +grids=tests/test_vgrid_with_subgrid.tif",
        &[[5.0, 53.0, 20.0, 10.0]],
    ),
    (
        "+proj=vgridshift +grids=tests/test_vgrid_nodata.tif",
        &[[5.0, 53.0, 4.0, 4.0]],
    ),
    (
        "+proj=vgridshift +grids=world.gtx +t_epoch=2015 +t_final=2020 +multiplier=-1",
        &[[0.0, 0.0, 180.0, 90.0]],
    ),
    (
        "+proj=utm +zone=31 +ellps=GRS80 +nadgrids=tests/ntf_r93.gsb",
        &[[3.0, 46.0, 10.0, 8.0]],
    ),
    (
        "+proj=utm +zone=32 +ellps=bessel +nadgrids=nested.gsb,null +geoidgrids=world.gtx",
        &[[9.0, 45.0, 9.0, 8.0]],
    ),
    (
        "+proj=longlat +ellps=clrk66 +nadgrids=@tests/conus +geoidgrids=egm96_15.gtx",
        &[[-97.0, 37.0, 35.0, 15.0]],
    ),
];

/// Random points, then the points at the edges, in degrees.
fn input(operation: &ProjOperation, areas: Areas) -> Vec<Coord> {
    let program = operation.program(true).unwrap();
    let mut degrees = Vec::new();
    for (seed, [x, y, width, height]) in areas.iter().enumerate() {
        let mut random = fractions(seed as u64 + 1);
        let mut next = |size: f64| (2.0 * random.next().unwrap() - 1.0) * size;
        degrees.extend((0..POINTS).map(|_| [x + next(*width), y + next(*height)]));
    }
    for table in tables(&program) {
        degrees.extend(edge_points(&table));
    }
    degrees.extend(special_degrees());
    let times = [
        2000.0,
        2009.999,
        2010.0,
        2_014.999_999,
        2015.0,
        2016.0,
        2030.0,
        f64::INFINITY,
        f64::NEG_INFINITY,
    ];
    let mut random = fractions(99);
    let points = degrees.into_iter().enumerate();
    points
        .map(|(index, [x, y])| {
            let z = (random.next().unwrap() - 0.5) * 1000.0;
            Coord::new(
                x * DEG_TO_RAD,
                y * DEG_TO_RAD,
                z,
                times[index % times.len()],
            )
        })
        .collect()
}

#[test]
fn grid_shifts_match_the_cpu() {
    let files = Files::new();
    let mut problems = Vec::new();
    for device in devices() {
        for (definition, areas) in CASES {
            let operation = create(definition, &files);
            let input = input(&operation, areas);
            let output: Vec<_> = input
                .iter()
                .filter_map(|point| operation.forward(*point).ok())
                .collect();
            // Where a point lands is a good input for the way back, and the input
            // itself has the edges.
            let mut back = output;
            if operation.output_units() == IoUnits::Radians {
                back.extend_from_slice(&input);
            }
            for (is_forward, points) in [(true, input), (false, back)] {
                let program = operation.program(is_forward).unwrap();
                let statuses = statuses(&device, &program, &points);
                // One point for the CPU ends the whole batch, so they are left out.
                let mut rest = Vec::new();
                let mut left = Vec::new();
                for (point, code) in points.iter().zip(statuses) {
                    if code == status::NEEDS_CPU {
                        left.push(*point);
                    } else {
                        rest.push(*point);
                    }
                }
                let name = format!("{} {definition} forward={is_forward}", device.info().index);
                let result = compare(&device, &operation, is_forward, definition, &rest);
                println!(
                    "{name}: {result:?}, {} points, {} for the CPU",
                    rest.len(),
                    left.len()
                );
                if let Err(problem) = result {
                    problems.push(format!("{name}: {problem}"));
                }
                // Only values that are not finite, huge angles, a NaN of the CPU, and
                // points on the lines of a grid may be left to it.
                let tables = tables(&program);
                let unusual = left.iter().find(|point| {
                    let is_plain = point.x.is_finite() && point.y.is_finite();
                    let is_small = operation.input_units() != IoUnits::Radians
                        || point.x.abs() < 10.0 && point.y.abs() < 10.0;
                    let value = if is_forward {
                        operation.forward(**point)
                    } else {
                        operation.inverse(**point)
                    };
                    let is_nan = value.is_ok_and(|value| value.has_nan());
                    is_plain
                        && is_small
                        && !is_nan
                        && !is_on_line(&tables, **point)
                        && (is_forward || point.x.abs() < 1e7)
                });
                if let Some(point) = unusual {
                    problems.push(format!("{name}: {point:?} was left to the CPU"));
                }
            }
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}

/// The inverse of `nested.gsb` must have changed the grid for some points, or the test
/// above would not show that the kernel does it.
#[test]
fn the_inverse_moves_between_grids() {
    let files = Files::new();
    let operation = create("+proj=hgridshift +grids=nested.gsb", &files);
    let program = operation.program(true).unwrap();
    let table = &tables(&program)[0];
    let finest = |point: Coord| {
        let inside = |header: &&[f64]| {
            point.x >= header[grid_header::WEST]
                && point.x <= header[grid_header::EAST]
                && point.y >= header[grid_header::SOUTH]
                && point.y <= header[grid_header::NORTH]
        };
        let headers = table.headers().chunks(grid_header::LENGTH);
        headers
            .enumerate()
            .filter(|(_, h)| inside(h))
            .map(|(i, _)| i)
            .max()
    };
    let moved = input(&operation, &[[6.0, 45.0, 8.0, 7.0]])
        .into_iter()
        .filter(|point| {
            let back = operation.inverse(*point);
            back.is_ok_and(|back| finest(back) != finest(*point))
        })
        .count();
    assert!(moved > 100, "{moved}");
}

#[test]
fn grids_that_cannot_be_on_a_device_are_named() {
    let files = Files::new();
    for definition in [
        "+proj=vgridshift +grids=https://example.invalid/remote.gtx",
        "+proj=vgridshift +grids=tests/test_gridshift_projected.tif",
        "+proj=hgridshift +grids=tests/test_gridshift_projected.tif",
    ] {
        match ProjOperation::with_resources(definition, &files) {
            Ok(operation) => {
                let result = operation.program(true);
                println!("{definition}: {result:?}");
                assert!(
                    matches!(result, Err(NoProgram::Grids { .. })),
                    "{definition}"
                );
            }
            Err(error) => println!("{definition}: not an operation: {error}"),
        }
    }
    // Without any grid, there is nothing to do.
    let operation = create("+proj=vgridshift +grids=@nothing", &files);
    assert_eq!(
        operation
            .program(true)
            .unwrap()
            .instructions()
            .iter()
            .filter(|i| i.grids.is_some())
            .count(),
        0
    );
}

#[test]
fn a_plan_holds_each_table_once_and_does_not_depend_on_the_grids() {
    let files = Files::new();
    let shape = |names: &str| {
        let operation = create(&format!("+proj=vgridshift +grids={names}"), &files);
        let program = operation.program(true).unwrap();
        KernelPlan::new(&program).shape().clone()
    };
    assert_eq!(shape("world.gtx"), shape("east.gtx,tests/test_nodata.gtx"));
    let operation = create("+proj=vgridshift +grids=world.gtx", &files);
    let mut program = operation.program(true).unwrap();
    let table = tables(&program)[0].clone();
    let code = OpCode::VerticalShift {
        is_forward: true,
        has_limit: false,
    };
    program.push_with_grids(code, &[0.0, 1.0], table);
    assert_eq!(tables(&program).len(), 1);
}

#[test]
fn nodes_are_uploaded_once() {
    let files = Files::new();
    let device = devices().remove(0);
    let points = [Coord::new(0.1, 0.2, 0.0, 0.0); 3];
    let run = |operation: &ProjOperation| {
        let program = operation.program(true).unwrap();
        let (values, failed) = device
            .transform(&Threads::default(), &program, &points)
            .unwrap();
        assert!(failed.is_empty(), "{failed:?}");
        let expected = operation.forward(points[0]).unwrap();
        assert!((values[0].z - expected.z).abs() < 1e-9);
    };
    let definition = "+proj=vgridshift +grids=world.gtx";
    let first = create(definition, &files);
    let before = device.node_uploads();
    run(&first);
    run(&first);
    assert_eq!(device.node_uploads(), before + 1);
    // Another operation has its own table. After 4 others, the first one is gone.
    for _ in 0..4 {
        run(&create(definition, &files));
    }
    assert_eq!(device.node_uploads(), before + 5);
    run(&first);
    assert_eq!(device.node_uploads(), before + 6);
}
