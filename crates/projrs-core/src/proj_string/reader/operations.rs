// Upstream: PROJ/src/pj_list.h

//! The operations and the names of the parameters that each one reads.
//!
//! The names were found by creating every operation in upstream many times with
//! random parameters. Names that this cannot find were added from the sources.

/// The names that only some operations read. `None` if there is no such
/// operation.
#[must_use]
pub fn own_names(operation: &str) -> Option<&'static [&'static str]> {
    Some(match operation {
        "adams_hemi" | "adams_ws1" | "adams_ws2" | "aitoff" | "alsk" | "apian" | "august"
        | "bacon" | "bertin1953" | "boggs" | "calcofi" | "cart" | "cc" | "collg" | "comill"
        | "crast" | "denoy" | "eck1" | "eck2" | "eck3" | "eck4" | "eck5" | "eck6" | "eqearth"
        | "etmerc" | "fahey" | "fouc" | "gall" | "geoc" | "geocent" | "gins8" | "gnom"
        | "goode" | "gs48" | "gs50" | "gstmerc" | "guyou" | "hatano" | "igh" | "igh_o"
        | "imoll" | "imoll_o" | "kav5" | "kav7" | "laea" | "larr" | "lask" | "latlon"
        | "latlong" | "lcca" | "lee_os" | "longlat" | "lonlat" | "mbt_fps" | "mbt_s" | "mbtfpp"
        | "mbtfpq" | "mbtfps" | "mil_os" | "mill" | "moll" | "natearth" | "natearth2" | "nell"
        | "nell_h" | "nicol" | "noop" | "nzmg" | "ortel" | "patterson" | "pipeline" | "poly"
        | "putp1" | "putp2" | "putp3" | "putp3p" | "putp4p" | "putp5" | "putp5p" | "putp6"
        | "putp6p" | "qsc" | "qua_aut" | "robin" | "rouss" | "sinu" | "somerc" | "sterea"
        | "tcc" | "tcea" | "times" | "tobmerc" | "vandg" | "vandg2" | "vandg3" | "vandg4"
        | "wag1" | "wag2" | "wag4" | "wag5" | "wag6" | "wag7" | "webmerc" | "weren" => &[],
        "aea" | "eqdc" | "euler" | "lcc" | "murd1" | "murd2" | "murd3" | "pconic" | "tissot"
        | "vitk1" => &["lat_1", "lat_2"],
        "aeqd" => &["guam"],
        "affine" => &[
            "s11", "s12", "s13", "s21", "s22", "s23", "s31", "s32", "s33", "toff", "tscale",
            "xoff", "yoff", "zoff",
        ],
        "airocean" => &["orient"],
        "airy" => &["lat_b", "no_cut"],
        "axisswap" => &["angularunits", "order"],
        "bipc" => &["ns"],
        "bonne" | "ccon" | "loxim" | "wink2" | "wintri" => &["lat_1"],
        "cass" => &["hyperbolic"],
        "cea" | "eqc" | "merc" | "rpoly" | "stere" | "wag3" | "wink1" => &["lat_ts"],
        "chamb" | "tpeqd" => &["lat_1", "lat_2", "lon_1", "lon_2"],
        "col_urban" => &["h_0"],
        "defmodel" => &["model"],
        "deformation" => &["dt", "grids", "t_epoch", "t_obs", "xy_grids", "z_grids"],
        "dsea" | "tsea" => &["azi", "dual", "net"],
        "fouc_s" | "urmfps" => &["n"],
        "geogoffset" => &["dh", "dlat", "dlon"],
        "geos" => &["h", "sweep"],
        "gn_sinu" => &["m", "n"],
        "gridshift" => &["coord_type", "grids", "interpolation", "no_z_transform"],
        "hammer" => &["M", "W"],
        "healpix" => &["rot_xy"],
        "helmert" => &[
            "convention",
            "drx",
            "dry",
            "drz",
            "ds",
            "dtheta",
            "dx",
            "dy",
            "dz",
            "exact",
            "rx",
            "ry",
            "rz",
            "s",
            "t_epoch",
            "theta",
            "transpose",
            "x",
            "y",
            "z",
        ],
        "hgridshift" => &["grids", "t_epoch"],
        "horner" => &[
            "deg",
            "fwd_c",
            "fwd_origin",
            "fwd_u",
            "fwd_v",
            "inv_c",
            "inv_origin",
            "inv_tolerance",
            "inv_u",
            "inv_v",
            "range",
            "uneg",
            "vneg",
        ],
        "hourglass" => &["n", "outinvalid", "s"],
        "imw_p" => &["lat_1", "lat_2", "lon_1"],
        "interrupted" => &["base", "gores"],
        "isea" => &["azi", "dual", "orient"],
        "ivea" => &["azi", "orient"],
        "krovak" | "mod_krovak" => &["czech"],
        "labrd" => &["azi"],
        "lagrng" => &["W", "lat_1"],
        "leac" => &["lat_1", "south"],
        "lsat" => &["lsat", "path"],
        "misrsom" => &["path"],
        "molobadekas" => &[
            "convention",
            "exact",
            "px",
            "py",
            "pz",
            "rx",
            "ry",
            "rz",
            "s",
            "x",
            "y",
            "z",
        ],
        "molodensky" => &["abridged", "da", "df", "dx", "dy", "dz"],
        "nsper" => &["h"],
        "ob_tran" => &[
            "o_alpha", "o_lat_1", "o_lat_2", "o_lat_c", "o_lat_p", "o_lon_1", "o_lon_2", "o_lon_c",
            "o_lon_p", "o_proj",
        ],
        "ocea" => &["alpha", "lat_1", "lat_2", "lon_1", "lon_2", "lonc"],
        "oea" => &["m", "n", "theta"],
        "omerc" => &[
            "alpha", "gamma", "lat_1", "lat_2", "lon_1", "lon_2", "lonc", "no_off", "no_rot",
            "no_uoff",
        ],
        "ortho" => &["alpha"],
        "peirce_q" => &["scrollx", "scrolly", "shape"],
        "pop" | "push" | "set" => &["v_1", "v_2", "v_3", "v_4"],
        "rhealpix" => &["north_square", "south_square"],
        "s2" => &["UVtoST"],
        "sch" => &["h_0", "phdg_0", "plat_0", "plon_0"],
        "som" => &["asc_lon", "inc_angle", "ps_rev"],
        "spilhaus" => &["azi", "rot"],
        "tinshift" => &["file"],
        "tmerc" => &["algo", "approx"],
        "tmerczoned" => &["width"],
        "topocentric" => &["X_0", "Y_0", "Z_0", "h_0"],
        "tpers" => &["azi", "h", "tilt"],
        "unitconvert" => &["t_in", "t_out", "xy_in", "xy_out", "z_in", "z_out"],
        "ups" => &["south"],
        "urm5" => &["alpha", "n", "q"],
        "utm" => &["algo", "approx", "south", "zone"],
        "vertoffset" => &["dh", "slope_lat", "slope_lon"],
        "vgridshift" => &["grids", "multiplier", "t_epoch"],
        "xyzgridshift" => &["grid_ref", "grids", "multiplier"],
        _ => return None,
    })
}
