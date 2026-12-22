//! The text of the PROJ string writer. Expected strings come from upstream.

#![allow(clippy::unwrap_used)]

use projrs_core::proj_string::{ProjConvention, ProjString, ProjStringOptions, ProjStringWriter};

fn new_writer() -> ProjStringWriter {
    ProjStringWriter::new(&ProjStringOptions::new())
}

fn ingested(text: &str) -> ProjStringWriter {
    let mut writer = new_writer();
    writer.ingest(&ProjString::parse(text).unwrap());
    writer
}

// Upstream: test_io.cpp io.projstringformatter
#[test]
fn single_steps_need_no_pipeline() {
    let mut writer = new_writer();
    writer.add_step("my_proj");
    assert_eq!(writer.finish(), "+proj=my_proj");

    let mut writer = new_writer();
    writer.add_step("my_proj");
    writer.set_current_step_inverted(true);
    assert_eq!(writer.finish(), "+proj=pipeline +step +inv +proj=my_proj");

    let mut writer = new_writer();
    writer.add_step("my_proj1");
    writer.add_step("my_proj2");
    assert_eq!(
        writer.finish(),
        "+proj=pipeline +step +proj=my_proj1 +step +proj=my_proj2"
    );

    let mut writer = new_writer();
    writer.add_step("my_proj1");
    writer.set_current_step_inverted(true);
    writer.add_step("my_proj2");
    assert_eq!(
        writer.finish(),
        "+proj=pipeline +step +inv +proj=my_proj1 +step +proj=my_proj2"
    );

    let mut writer = new_writer();
    writer.start_inversion();
    writer.add_step("my_proj1");
    writer.set_current_step_inverted(true);
    writer.add_step("my_proj2");
    writer.stop_inversion();
    assert_eq!(
        writer.finish(),
        "+proj=pipeline +step +inv +proj=my_proj2 +step +proj=my_proj1"
    );

    let mut writer = new_writer();
    writer.start_inversion();
    writer.add_step("my_proj1");
    writer.set_current_step_inverted(true);
    writer.start_inversion();
    writer.add_step("my_proj2");
    writer.stop_inversion();
    writer.stop_inversion();
    assert_eq!(
        writer.finish(),
        "+proj=pipeline +step +proj=my_proj2 +step +proj=my_proj1"
    );
}

// Upstream: test_io.cpp io.projstringformatter_helmert_3_param_noop
#[test]
fn empty_helmert_is_a_noop() {
    let mut writer = new_writer();
    writer.add_step("helmert");
    writer.add_int("x", 0);
    writer.add_int("y", 0);
    writer.add_int("z", 0);
    assert_eq!(writer.finish(), "+proj=noop");
}

// Upstream: test_io.cpp io.projstringformatter_helmert_7_param_noop
#[test]
fn empty_seven_term_helmert_is_a_noop() {
    let mut writer = new_writer();
    writer.add_step("helmert");
    writer.add_int("x", 0);
    writer.add_int("y", 0);
    writer.add_int("z", 0);
    writer.add_int("rx", 0);
    writer.add_int("ry", 0);
    writer.add_int("rz", 0);
    writer.add_int("s", 0);
    writer.add_value("convention", "position_vector");
    assert_eq!(writer.finish(), "+proj=noop");
}

// Upstream: test_io.cpp io.projstringformatter_merge_consecutive_helmert_3_param
#[test]
fn consecutive_translations_merge() {
    let mut writer = new_writer();
    writer.add_step("helmert");
    writer.add_int("x", 10);
    writer.add_int("y", 20);
    writer.add_int("z", 30);
    writer.add_step("helmert");
    writer.add_int("x", -1);
    writer.add_int("y", -2);
    writer.add_int("z", -3);
    assert_eq!(writer.finish(), "+proj=helmert +x=9 +y=18 +z=27");

    let mut writer = new_writer();
    writer.add_step("helmert");
    writer.add_int("x", 10);
    writer.add_int("y", 20);
    writer.add_int("z", 30);
    writer.add_step("helmert");
    writer.set_current_step_inverted(true);
    writer.add_int("x", -10);
    writer.add_int("y", -20);
    writer.add_int("z", -30);
    assert_eq!(writer.finish(), "+proj=helmert +x=20 +y=40 +z=60");

    let mut writer = new_writer();
    writer.add_step("helmert");
    writer.set_current_step_inverted(true);
    writer.add_int("x", 10);
    writer.add_int("y", 20);
    writer.add_int("z", 30);
    writer.add_step("helmert");
    writer.add_int("x", -10);
    writer.add_int("y", -20);
    writer.add_int("z", -30);
    assert_eq!(writer.finish(), "+proj=helmert +x=-20 +y=-40 +z=-60");
}

// Upstream: test_io.cpp io.projstringformatter_merge_consecutive_helmert_3_param_noop
#[test]
fn opposite_translations_cancel() {
    let mut writer = new_writer();
    writer.add_step("helmert");
    writer.add_int("x", 10);
    writer.add_int("y", 20);
    writer.add_int("z", 30);
    writer.add_step("helmert");
    writer.add_int("x", -10);
    writer.add_int("y", -20);
    writer.add_int("z", -30);
    assert_eq!(writer.finish(), "+proj=noop");

    let mut writer = new_writer();
    writer.add_step("helmert");
    writer.set_current_step_inverted(true);
    writer.add_int("x", 10);
    writer.add_int("y", 20);
    writer.add_int("z", 30);
    writer.add_step("helmert");
    writer.set_current_step_inverted(true);
    writer.add_int("x", -10);
    writer.add_int("y", -20);
    writer.add_int("z", -30);
    assert_eq!(writer.finish(), "+proj=noop");
}

fn seven_term_helmert(inverted: bool, convention: &str, values: [i32; 7]) -> ProjStringWriter {
    let mut writer = new_writer();
    writer.add_step("helmert");
    if inverted {
        writer.set_current_step_inverted(true);
    }
    for (name, value) in ["x", "y", "z", "rx", "ry", "rz", "s"]
        .into_iter()
        .zip(values)
    {
        writer.add_int(name, value);
    }
    writer.add_value("convention", convention);
    writer
}

// Upstream: test_io.cpp io.projstringformatter_merge_consecutive_helmert_7_param_noop
#[test]
fn mirrored_seven_term_helmert_is_a_noop() {
    let mut first = seven_term_helmert(false, "position_vector", [10, 20, 30, 1, 2, 3, 4]);
    first.add_step("helmert");
    first.add_int("x", -10);
    first.add_int("y", -20);
    first.add_int("z", -30);
    first.add_int("rx", -1);
    first.add_int("ry", -2);
    first.add_int("rz", -3);
    first.add_int("s", -4);
    first.add_value("convention", "position_vector");
    assert_eq!(first.finish(), "+proj=noop");

    let mut second = seven_term_helmert(true, "position_vector", [10, 20, 30, 1, 2, 3, 4]);
    second.add_step("helmert");
    second.set_current_step_inverted(true);
    second.add_int("x", -10);
    second.add_int("y", -20);
    second.add_int("z", -30);
    second.add_int("rx", -1);
    second.add_int("ry", -2);
    second.add_int("rz", -3);
    second.add_int("s", -4);
    second.add_value("convention", "position_vector");
    assert_eq!(second.finish(), "+proj=noop");
}

// Upstream: test_io.cpp io.projstringformatter_merge_inverted_helmert_with_opposite_conventions
#[test]
fn helmert_with_opposite_conventions_cancels() {
    let mut writer = seven_term_helmert(false, "position_vector", [10, 20, 30, 1, 2, 3, 4]);
    writer.add_step("helmert");
    writer.set_current_step_inverted(true);
    writer.add_int("x", 10);
    writer.add_int("y", 20);
    writer.add_int("z", 30);
    writer.add_int("rx", -1);
    writer.add_int("ry", -2);
    writer.add_int("rz", -3);
    writer.add_int("s", 4);
    writer.add_value("convention", "coordinate_frame");
    assert_eq!(writer.finish(), "+proj=noop");

    let mut writer = seven_term_helmert(true, "position_vector", [10, 20, 30, 1, 2, 3, 4]);
    writer.add_step("helmert");
    writer.add_int("x", 10);
    writer.add_int("y", 20);
    writer.add_int("z", 30);
    writer.add_int("rx", -1);
    writer.add_int("ry", -2);
    writer.add_int("rz", -3);
    writer.add_int("s", 4);
    writer.add_value("convention", "coordinate_frame");
    assert_eq!(writer.finish(), "+proj=noop");

    let mut writer = seven_term_helmert(true, "coordinate_frame", [10, 20, 30, 1, 2, 3, 4]);
    writer.add_step("helmert");
    writer.add_int("x", 10);
    writer.add_int("y", 20);
    writer.add_int("z", 30);
    writer.add_int("rx", -1);
    writer.add_int("ry", -2);
    writer.add_int("rz", -3);
    writer.add_int("s", 4);
    writer.add_value("convention", "position_vector");
    assert_eq!(writer.finish(), "+proj=noop");

    // The second step runs forward, so the rotations do not cancel.
    let mut writer = seven_term_helmert(false, "position_vector", [10, 20, 30, 1, 2, 3, 4]);
    writer.add_step("helmert");
    writer.add_int("x", 10);
    writer.add_int("y", 20);
    writer.add_int("z", 30);
    writer.add_int("rx", -1);
    writer.add_int("ry", -2);
    writer.add_int("rz", -3);
    writer.add_int("s", 4);
    writer.add_value("convention", "coordinate_frame");
    assert_ne!(writer.finish(), "+proj=noop");

    // The conventions match, so the rotations do not cancel.
    let mut writer = seven_term_helmert(false, "position_vector", [10, 20, 30, 1, 2, 3, 4]);
    writer.add_step("helmert");
    writer.set_current_step_inverted(true);
    writer.add_int("x", 10);
    writer.add_int("y", 20);
    writer.add_int("z", 30);
    writer.add_int("rx", -1);
    writer.add_int("ry", -2);
    writer.add_int("rz", -3);
    writer.add_int("s", 4);
    writer.add_value("convention", "position_vector");
    assert_ne!(writer.finish(), "+proj=noop");
}

// Upstream: test_io.cpp io.projstringformatter_cart_grs80_wgs84
#[test]
fn cart_round_trip_between_grs80_and_wgs84_is_a_noop() {
    let mut writer = new_writer();
    writer.add_step("cart");
    writer.add_value("ellps", "WGS84");
    writer.add_step("cart");
    writer.set_current_step_inverted(true);
    writer.add_value("ellps", "GRS80");
    assert_eq!(writer.finish(), "+proj=noop");
}

// Upstream: test_io.cpp io.projstringformatter_axisswap_unitconvert_axisswap
#[test]
fn swap_around_a_conversion_cancels() {
    let mut writer = new_writer();
    writer.add_step("axisswap");
    writer.add_value("order", "2,1");
    writer.add_step("unitconvert");
    writer.add_value("xy_in", "rad");
    writer.add_value("xy_out", "deg");
    writer.add_step("axisswap");
    writer.add_value("order", "2,1");
    assert_eq!(writer.finish(), "+proj=unitconvert +xy_in=rad +xy_out=deg");
}

// Upstream: test_io.cpp io.projstringformatter_axisswap_one_minus_two_inv
#[test]
fn inverted_swap_of_one_minus_two_keeps_its_order() {
    let writer = ingested("+proj=pipeline +step +inv +proj=axisswap +order=1,-2");
    assert_eq!(writer.finish(), "+proj=axisswap +order=1,-2");
}

// Upstream: test_io.cpp io.projstringformatter_axisswap_two_one_followed_two_minus_one
#[test]
fn swap_two_one_then_two_minus_one_folds() {
    let writer =
        ingested("+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=axisswap +order=2,-1");
    assert_eq!(writer.finish(), "+proj=axisswap +order=1,-2");
}

// Upstream: test_io.cpp io.projstringformatter_axisswap_minus_two_one_followed_two_one
#[test]
fn swap_minus_two_one_then_two_one_folds() {
    let writer =
        ingested("+proj=pipeline +step +proj=axisswap +order=-2,1 +step +proj=axisswap +order=2,1");
    assert_eq!(writer.finish(), "+proj=axisswap +order=1,-2");
}

// Upstream: test_io.cpp io.projstringformatter_axisswap_two_minus_one_followed_minus_two_one
#[test]
fn opposite_swaps_cancel() {
    let writer = ingested(
        "+proj=pipeline +step +proj=axisswap +order=2,-1 +step +proj=axisswap +order=-2,1",
    );
    assert_eq!(writer.finish(), "+proj=noop");
}

// Upstream: test_io.cpp io.projstringformatter_axisswap_two_minus_one_followed_one_minus_two
#[test]
fn swap_two_minus_one_then_one_minus_two_folds() {
    let writer = ingested(
        "+proj=pipeline +step +proj=axisswap +order=2,-1 +step +proj=axisswap +order=1,-2",
    );
    assert_eq!(writer.finish(), "+proj=axisswap +order=2,1");
}

// Upstream: test_io.cpp io.projstringformatter_unitconvert
#[test]
fn neighboring_conversions_fold() {
    // +xy +z parts of two steps combine into one step.
    let writer = ingested(
        "+proj=pipeline +step +proj=unitconvert +xy_in=deg +xy_out=rad \
         +step +proj=unitconvert +xy_in=rad +z_in=m +xy_out=deg +z_out=ft",
    );
    assert_eq!(writer.finish(), "+proj=unitconvert +z_in=m +z_out=ft");

    // A +z step folds into a neighboring +xyz step.
    let writer = ingested(
        "+proj=pipeline +step +proj=unitconvert +xy_in=deg +z_in=m +xy_out=rad +z_out=ft \
         +step +proj=unitconvert +z_in=ft +z_out=us-ft",
    );
    assert_eq!(
        writer.finish(),
        "+proj=unitconvert +xy_in=deg +z_in=m +xy_out=rad +z_out=us-ft"
    );

    let writer = ingested(
        "+proj=pipeline +step +proj=unitconvert +z_in=ft +z_out=m \
         +step +proj=unitconvert +xy_in=deg +z_in=m +xy_out=rad +z_out=us-ft",
    );
    assert_eq!(
        writer.finish(),
        "+proj=unitconvert +xy_in=deg +z_in=ft +xy_out=rad +z_out=us-ft"
    );

    // The +xy parts cancel, keeping the heights apart.
    let writer = ingested(
        "+proj=pipeline +step +proj=unitconvert +xy_in=deg +z_in=m +xy_out=rad +z_out=ft \
         +step +proj=unitconvert +xy_in=rad +xy_out=grad",
    );
    assert_eq!(
        writer.finish(),
        "+proj=unitconvert +xy_in=deg +z_in=m +xy_out=grad +z_out=ft"
    );

    // Two +xyz steps that differ only in +xy fold into one.
    let writer = ingested(
        "+proj=pipeline +step +proj=unitconvert +xy_in=deg +z_in=ft +xy_out=rad +z_out=us-ft \
         +step +proj=unitconvert +xy_in=rad +z_in=m +xy_out=grad +z_out=m",
    );
    assert_eq!(
        writer.finish(),
        "+proj=unitconvert +xy_in=deg +z_in=ft +xy_out=grad +z_out=us-ft"
    );

    // Two +xyz steps that differ only in +z fold into one.
    let writer = ingested(
        "+proj=pipeline +step +proj=unitconvert +xy_in=deg +z_in=m +xy_out=rad +z_out=m \
         +step +proj=unitconvert +xy_in=rad +z_in=ft +xy_out=grad +z_out=us-ft",
    );
    assert_eq!(
        writer.finish(),
        "+proj=unitconvert +xy_in=deg +z_in=ft +xy_out=grad +z_out=us-ft"
    );
}

// Upstream: test_io.cpp io.projstringformatter_unmodified
#[test]
fn unrelated_swaps_stay() {
    for text in [
        "+proj=pipeline +step +proj=axisswap +order=2,-1 +step +proj=axisswap +order=2,1",
        "+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=axisswap +order=-2,1",
        "+proj=pipeline +step +inv +proj=axisswap +order=-2,1 +step +proj=axisswap +order=2,1",
    ] {
        assert_eq!(ingested(text).finish(), text);
    }
}

// Upstream: test_io.cpp io.projstringformatter_optim_hgridshift_vgridshift_hgridshift_inv
#[test]
fn grid_shifts_around_heights_split() {
    fn grid(writer: &mut ProjStringWriter, step: &str, name: &str) {
        writer.add_step(step);
        writer.add_value("grids", name);
    }

    // Nominal case
    let mut writer = new_writer();
    grid(&mut writer, "hgridshift", "foo");
    grid(&mut writer, "vgridshift", "bar");
    writer.start_inversion();
    grid(&mut writer, "hgridshift", "foo");
    writer.stop_inversion();
    assert_eq!(
        writer.finish(),
        "+proj=pipeline \
         +step +proj=push +v_1 +v_2 \
         +step +proj=hgridshift +grids=foo +omit_inv \
         +step +proj=vgridshift +grids=bar \
         +step +inv +proj=hgridshift +grids=foo +omit_fwd \
         +step +proj=pop +v_1 +v_2"
    );

    // Inverting the pipeline swaps `omit_fwd` and `omit_inv`.
    for (before, after) in [("omit_fwd", "omit_inv"), ("omit_inv", "omit_fwd")] {
        let text = format!("+proj=hgridshift +grids=foo +{before}");
        let mut writer = new_writer();
        writer.start_inversion();
        writer.ingest(&ProjString::parse(&text).unwrap());
        writer.stop_inversion();
        assert_eq!(
            writer.finish(),
            format!("+proj=pipeline +step +inv +proj=hgridshift +grids=foo +{after}")
        );
    }

    // The first shift inverted and the second forward
    let mut writer = new_writer();
    writer.start_inversion();
    grid(&mut writer, "hgridshift", "foo");
    writer.stop_inversion();
    grid(&mut writer, "vgridshift", "bar");
    grid(&mut writer, "hgridshift", "foo");
    assert_eq!(
        writer.finish(),
        "+proj=pipeline \
         +step +proj=push +v_1 +v_2 \
         +step +inv +proj=hgridshift +grids=foo +omit_inv \
         +step +proj=vgridshift +grids=bar \
         +step +proj=hgridshift +grids=foo +omit_fwd \
         +step +proj=pop +v_1 +v_2"
    );

    // Not the same grid name
    let mut writer = new_writer();
    grid(&mut writer, "hgridshift", "foo");
    grid(&mut writer, "vgridshift", "bar");
    writer.start_inversion();
    grid(&mut writer, "hgridshift", "foo2");
    writer.stop_inversion();
    assert_eq!(
        writer.finish(),
        "+proj=pipeline \
         +step +proj=hgridshift +grids=foo \
         +step +proj=vgridshift +grids=bar \
         +step +inv +proj=hgridshift +grids=foo2"
    );

    // No inversion
    let mut writer = new_writer();
    grid(&mut writer, "hgridshift", "foo");
    grid(&mut writer, "vgridshift", "bar");
    grid(&mut writer, "hgridshift", "foo");
    assert_eq!(
        writer.finish(),
        "+proj=pipeline \
         +step +proj=hgridshift +grids=foo \
         +step +proj=vgridshift +grids=bar \
         +step +proj=hgridshift +grids=foo"
    );
}

// Upstream: test_io.cpp io.projstringformatter_optim_as_uc_vgridshift_uc_as_push_as_uc
#[test]
fn conversions_around_a_height_shift_shorten() {
    let mut writer = new_writer();
    writer.add_step("axisswap");
    writer.add_value("order", "2,1");
    writer.add_step("unitconvert");
    writer.add_value("xy_in", "deg");
    writer.add_value("xy_out", "rad");
    writer.add_step("vgridshift");
    writer.add_value("grids", "foo");
    writer.add_step("unitconvert");
    writer.add_value("xy_in", "rad");
    writer.add_value("xy_out", "deg");
    writer.add_step("axisswap");
    writer.add_value("order", "2,1");
    writer.add_step("push");
    writer.add_flag("v_1");
    writer.add_flag("v_2");
    writer.add_step("axisswap");
    writer.add_value("order", "2,1");
    writer.add_step("unitconvert");
    writer.add_value("xy_in", "deg");
    writer.add_value("xy_out", "rad");
    assert_eq!(
        writer.finish(),
        "+proj=pipeline +step +proj=push +v_1 +v_2 +step +proj=axisswap +order=2,1 \
         +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=vgridshift +grids=foo"
    );
}

// Upstream: test_io.cpp io.projstringformatter_krovak_to_krovak_east_north
#[test]
fn inverted_krovak_against_plain_krovak_folds() {
    let writer = ingested(
        "+proj=pipeline +step +inv +proj=krovak +axis=swu +lat_0=49.5 +lon_0=24.8333333333333 \
         +alpha=30.2881397527778 +k=0.9999 +x_0=0 +y_0=0 +ellps=bessel \
         +step +proj=krovak +lat_0=49.5 +lon_0=24.8333333333333 +alpha=30.2881397527778 \
         +k=0.9999 +x_0=0 +y_0=0 +ellps=bessel",
    );
    assert_eq!(writer.finish(), "+proj=axisswap +order=-2,-1");

    // A missing parameter stops the fold.
    let writer = ingested(
        "+proj=pipeline +step +inv +proj=krovak +axis=swu +lat_0=49.5 +lon_0=24.8333333333333 \
         +alpha=30.2881397527778 +k=0.9999 +x_0=0 +y_0=0 +ellps=bessel \
         +step +proj=krovak +lat_0=49.5 +lon_0=24.8333333333333 +alpha=30.2881397527778 \
         +k=0.9999 +x_0=0 +y_0=0",
    );
    assert_ne!(writer.finish(), "+proj=axisswap +order=-2,-1");

    // A different value stops the fold.
    let writer = ingested(
        "+proj=pipeline +step +inv +proj=krovak +axis=swu +lat_0=49.5 +lon_0=24.8333333333333 \
         +alpha=30.2881397527778 +k=0.9999 +x_0=0 +y_0=0 +ellps=bessel \
         +step +proj=krovak +lat_0=FOO +lon_0=24.8333333333333 +alpha=30.2881397527778 \
         +k=0.9999 +x_0=0 +y_0=0 +ellps=bessel",
    );
    assert_ne!(writer.finish(), "+proj=axisswap +order=-2,-1");
}

// Upstream: test_io.cpp io.projstringformatter_krovak_east_north_to_krovak
#[test]
fn plain_krovak_against_inverted_krovak_folds() {
    let writer = ingested(
        "+proj=pipeline +step +inv +proj=krovak +lat_0=49.5 +lon_0=24.8333333333333 \
         +alpha=30.2881397527778 +k=0.9999 +x_0=0 +y_0=0 +ellps=bessel \
         +step +proj=krovak +axis=swu +lat_0=49.5 +lon_0=24.8333333333333 \
         +alpha=30.2881397527778 +k=0.9999 +x_0=0 +y_0=0 +ellps=bessel",
    );
    assert_eq!(writer.finish(), "+proj=axisswap +order=-2,-1");

    // A missing parameter stops the fold.
    let writer = ingested(
        "+proj=pipeline +step +inv +proj=krovak +lat_0=49.5 +lon_0=24.8333333333333 \
         +alpha=30.2881397527778 +k=0.9999 +x_0=0 +y_0=0 +ellps=bessel \
         +step +proj=krovak +axis=swu +lat_0=FOO +lon_0=24.8333333333333 \
         +alpha=30.2881397527778 +k=0.9999 +x_0=0 +y_0=0",
    );
    assert_ne!(writer.finish(), "+proj=axisswap +order=-2,-1");

    let writer = ingested(
        "+proj=pipeline +step +inv +proj=krovak +lat_0=49.5 +lon_0=24.8333333333333 \
         +alpha=30.2881397527778 +k=0.9999 +x_0=0 +y_0=0 +ellps=bessel \
         +step +proj=krovak +axis=swu +lat_0=FOO +lon_0=24.8333333333333 \
         +alpha=30.2881397527778 +k=0.9999 +x_0=0 +y_0=0 +ellps=bessel",
    );
    assert_ne!(writer.finish(), "+proj=axisswap +order=-2,-1");
}

// The options are off by default and shape the text when set.
#[test]
fn options_shape_the_text() {
    let options = ProjStringOptions::new();
    let mut writer = ProjStringWriter::new(&options);
    writer.add_step("utm");
    writer.add_int("zone", 31);
    assert_eq!(writer.finish(), "+proj=utm +zone=31");

    let options = ProjStringOptions::new().with_approx_tmerc(true);
    let mut writer = ProjStringWriter::new(&options);
    writer.add_step("utm");
    writer.add_int("zone", 31);
    assert_eq!(writer.finish(), "+proj=utm +zone=31");

    let options = ProjStringOptions::new()
        .with_convention(ProjConvention::Proj4)
        .with_multi_line(true)
        .with_indentation(4)
        .with_line_length(0);
    let mut writer = ProjStringWriter::new(&options);
    writer.add_step("utm");
    writer.add_int("zone", 31);
    writer.add_step("unitconvert");
    writer.add_value("xy_in", "m");
    writer.add_value("xy_out", "deg");
    assert_eq!(
        writer.finish(),
        "+proj=pipeline\n    +step +proj=utm +zone=31\n    +step +proj=unitconvert +xy_in=m +xy_out=deg"
    );
}

// A `unitconvert` step that changes nothing is kept, unless optimizations
// for coordinate operations are on (I 8911).
#[test]
fn equal_xy_unitconvert_needs_optimizations() {
    let text = || {
        let mut writer = new_writer();
        writer.add_step("unitconvert");
        writer.add_value("xy_in", "deg");
        writer.add_value("xy_out", "deg");
        writer.add_step("tmerc");
        writer.finish()
    };
    assert_eq!(
        text(),
        "+proj=pipeline +step +proj=unitconvert +xy_in=deg +xy_out=deg +step +proj=tmerc"
    );

    let mut writer = new_writer();
    writer.set_coord_operation_optimizations(true);
    writer.add_step("unitconvert");
    writer.add_value("xy_in", "deg");
    writer.add_value("xy_out", "deg");
    writer.add_step("tmerc");
    assert_eq!(writer.finish(), "+proj=tmerc");
}

// The nine-step rule shortens the conversions around a height shift, but
// only when the `push` step is there (I 9783).
#[test]
fn nine_step_rule_needs_push() {
    let mut writer = new_writer();
    writer.add_step("unitconvert");
    writer.add_value("xy_in", "rad");
    writer.add_value("xy_out", "deg");
    writer.add_step("axisswap");
    writer.add_value("order", "2,1");
    writer.add_step("push");
    writer.add_flag("v_1");
    writer.add_flag("v_2");
    writer.add_step("axisswap");
    writer.add_value("order", "2,1");
    writer.add_step("unitconvert");
    writer.add_value("xy_in", "deg");
    writer.add_value("xy_out", "rad");
    writer.add_step("vgridshift");
    writer.add_value("grids", "foo");
    writer.add_step("unitconvert");
    writer.add_value("xy_in", "rad");
    writer.add_value("xy_out", "deg");
    writer.add_step("axisswap");
    writer.add_value("order", "2,1");
    writer.add_step("pop");
    writer.add_flag("v_1");
    writer.add_flag("v_2");
    assert_eq!(
        writer.finish(),
        "+proj=pipeline +step +proj=vgridshift +grids=foo +step +proj=unitconvert +xy_in=rad +xy_out=deg +step +proj=axisswap +order=2,1"
    );

    // Without the `push` step the conversions stay, except for the pairs
    // that other rules remove.
    let mut writer = new_writer();
    writer.add_step("unitconvert");
    writer.add_value("xy_in", "rad");
    writer.add_value("xy_out", "deg");
    writer.add_step("axisswap");
    writer.add_value("order", "2,1");
    writer.add_step("axisswap");
    writer.add_value("order", "2,1");
    writer.add_step("unitconvert");
    writer.add_value("xy_in", "deg");
    writer.add_value("xy_out", "rad");
    writer.add_step("vgridshift");
    writer.add_value("grids", "foo");
    writer.add_step("unitconvert");
    writer.add_value("xy_in", "deg");
    writer.add_value("xy_out", "rad");
    writer.add_step("axisswap");
    writer.add_value("order", "2,1");
    writer.add_step("pop");
    writer.add_flag("v_1");
    writer.add_flag("v_2");
    assert_eq!(
        writer.finish(),
        "+proj=pipeline +step +proj=vgridshift +grids=foo +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=axisswap +order=2,1 +step +proj=pop +v_1 +v_2"
    );
}

// A `set` step with `v_4` folds into its neighbor (I 9462, I 9476).
#[test]
fn neighboring_set_steps_fold() {
    let mut writer = new_writer();
    writer.add_step("set");
    writer.add_value("v_4", "1.5");
    writer.add_step("set");
    writer.add_value("v_4", "1.5");
    writer.add_flag("omit_fwd");
    assert_eq!(writer.finish(), "+proj=set +v_4=1.5");

    let mut writer = new_writer();
    writer.add_step("set");
    writer.add_value("v_4", "1.5");
    writer.add_flag("omit_inv");
    writer.add_step("set");
    writer.add_value("v_4", "1.5");
    assert_eq!(writer.finish(), "+proj=set +v_4=1.5");
}

// A `unitconvert` step moves past an `axisswap` step with one parameter
// when another `unitconvert` step follows (I 9367).
#[test]
fn unitconvert_moves_past_axisswap() {
    let mut writer = new_writer();
    writer.add_step("unitconvert");
    writer.add_value("xy_in", "deg");
    writer.add_value("xy_out", "rad");
    writer.add_step("axisswap");
    writer.add_value("order", "2,1");
    writer.add_step("unitconvert");
    writer.add_value("xy_in", "m");
    writer.add_value("xy_out", "ft");
    assert_eq!(
        writer.finish(),
        "+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=unitconvert +xy_in=m +xy_out=ft"
    );

    // With two parameters the swap stays put.
    let mut writer = new_writer();
    writer.add_step("unitconvert");
    writer.add_value("xy_in", "deg");
    writer.add_value("xy_out", "rad");
    writer.add_step("axisswap");
    writer.add_value("order", "2,1");
    writer.add_flag("extra");
    writer.add_step("unitconvert");
    writer.add_value("xy_in", "m");
    writer.add_value("xy_out", "ft");
    assert_eq!(
        writer.finish(),
        "+proj=pipeline +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=axisswap +order=2,1 +extra +step +proj=unitconvert +xy_in=m +xy_out=ft"
    );
}

// Two translations merge by key, whatever the order of the keys (I 8901).
#[test]
fn translations_merge_in_any_key_order() {
    let mut writer = new_writer();
    writer.add_step("helmert");
    writer.add_int("z", 30);
    writer.add_int("x", 10);
    writer.add_int("y", 20);
    writer.add_step("helmert");
    writer.add_int("y", -2);
    writer.add_int("z", -3);
    writer.add_int("x", -1);
    assert_eq!(writer.finish(), "+proj=helmert +x=9 +y=18 +z=27");
}

// Normalized output sorts the keys of a step and keeps equal keys in order.
#[test]
fn normalized_output_sorts_keys() {
    let mut writer = new_writer();
    writer.set_normalize_output();
    writer.add_step("unitconvert");
    writer.add_value("xy_out", "rad");
    writer.add_value("xy_in", "deg");
    writer.add_step("set");
    writer.add_value("b", "1");
    writer.add_value("a", "2");
    writer.add_value("a", "3");
    assert_eq!(
        writer.finish(),
        "+proj=pipeline +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=set +a=2 +a=3 +b=1"
    );
}

// A `unitconvert` step that changes nothing stays without the optimizations
// for coordinate operations (I 8912).
#[test]
fn idle_unitconvert_stays_by_default() {
    let mut writer = new_writer();
    writer.add_step("unitconvert");
    writer.add_value("xy_in", "m");
    writer.add_value("xy_out", "m");
    assert_eq!(writer.finish(), "+proj=unitconvert +xy_in=m +xy_out=m");
}

// The same step goes with the optimizations for coordinate operations.
#[test]
fn idle_unitconvert_goes_with_optimizations() {
    let mut writer = new_writer();
    writer.set_coord_operation_optimizations(true);
    writer.add_step("unitconvert");
    writer.add_value("xy_in", "m");
    writer.add_value("xy_out", "m");
    assert_eq!(writer.finish(), "+proj=noop");
}

// Without the `push` step, the 9-step rule does not fire (I 9786: the `ok`
// flag starts false, so every step of the rule must match). The neighboring
// steps still merge through the other rules, but the `pop` step stays.
#[test]
fn vertical_shortening_needs_push() {
    let mut writer = new_writer();
    writer.add_step("unitconvert");
    writer.add_value("xy_in", "rad");
    writer.add_value("xy_out", "deg");
    writer.add_step("axisswap");
    writer.add_value("order", "2,1");
    writer.add_step("axisswap");
    writer.add_value("order", "2,1");
    writer.add_step("unitconvert");
    writer.add_value("xy_in", "deg");
    writer.add_value("xy_out", "rad");
    writer.add_step("vgridshift");
    writer.add_value("grids", "x");
    writer.add_step("unitconvert");
    writer.add_value("xy_in", "rad");
    writer.add_value("xy_out", "deg");
    writer.add_step("axisswap");
    writer.add_value("order", "2,1");
    writer.add_step("pop");
    writer.add_value("v_1", "");
    writer.add_value("v_2", "");
    assert_eq!(
        writer.finish(),
        "+proj=pipeline +step +proj=vgridshift +grids=x +step +proj=unitconvert \
         +xy_in=rad +xy_out=deg +step +proj=axisswap +order=2,1 +step +proj=pop \
         +v_1 +v_2"
    );
}

// Long lines wrap when several lines are written.
#[test]
fn long_lines_wrap() {
    let options = ProjStringOptions::new()
        .with_multi_line(true)
        .with_indentation(2)
        .with_line_length(40);
    let mut writer = ProjStringWriter::new(&options);
    writer.add_step("utm");
    writer.add_int("zone", 31);
    writer.add_step("unitconvert");
    writer.add_value("xy_in", "m");
    writer.add_value("xy_out", "deg");
    writer.add_value("z_in", "m");
    writer.add_value("z_out", "ft");
    let text = writer.finish();
    assert!(text.contains('\n'));
    for line in text.lines() {
        assert!(line.len() <= 40, "line too long: {line}");
    }
}
