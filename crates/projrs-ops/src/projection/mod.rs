//! Map projections.

mod adams;
mod aea;
mod aeqd;
mod airocean;
mod airocean_faces;
mod airy;
mod aitoff;
mod august;
mod bacon;
mod bertin1953;
mod bipc;
mod boggs;
mod bonne;
mod calcofi;
mod cass;
mod cc;
mod ccon;
mod cea;
mod chamb;
mod col_urban;
mod collg;
mod comill;
mod complex_polynomial;
mod crast;
mod denoy;
mod eck1;
mod eck2;
mod eck3;
mod eck4;
mod eck5;
mod eqc;
mod eqdc;
mod eqearth;
mod fahey;
mod fouc_s;
mod gall;
mod geos;
mod gins8;
mod gn_sinu;
mod gnom;
mod goode;
mod gstmerc;
mod hammer;
mod hatano;
mod healpix;
mod hourglass;
mod igh;
mod igh_o;
mod imoll;
mod imoll_o;
mod imw_p;
mod interrupted;
mod krovak;
mod labrd;
mod laea;
mod lagrng;
mod larr;
mod lask;
mod lcc;
mod lcca;
mod loxim;
mod mbt_fps;
mod mbtfpp;
mod mbtfpq;
mod merc;
mod meridian_series;
mod mill;
mod mod_ster;
mod moll;
mod natearth;
mod natearth2;
mod nell;
mod nell_h;
mod newton;
mod nicol;
mod nsper;
mod nzmg;
mod ob_tran;
mod ocea;
mod oea;
mod omerc;
mod ortho;
mod patterson;
mod poly;
mod polyhedral;
mod putp2;
mod putp3;
mod putp4p;
mod putp5;
mod putp6;
mod qsc;
mod robin;
mod rouss;
mod rpoly;
mod s2;
mod sch;
mod sconics;
mod som;
mod somerc;
mod spilhaus;
mod stere;
mod sterea;
mod sts;
mod tcc;
mod tcea;
mod times;
mod tmerc;
mod tmerczoned;
mod tobmerc;
mod tpeqd;
mod urm5;
mod urmfps;
mod vandg;
mod vandg2;
mod vandg4;
mod wag2;
mod wag3;
mod wag7;
mod wink1;
mod wink2;
mod zone;

pub use adams::{Adams, PeirceShape};
pub use aea::AlbersEqualArea;
pub use aeqd::AzimuthalEquidistant;
pub use airocean::Airocean;
pub use airy::Airy;
pub use aitoff::Aitoff;
pub use august::AugustEpicycloidal;
pub use bacon::Bacon;
pub use bertin1953::Bertin1953;
pub use bipc::BipolarConic;
pub use boggs::BoggsEumorphic;
pub use bonne::Bonne;
pub use calcofi::CalCofi;
pub use cass::Cassini;
pub use cc::CentralCylindrical;
pub use ccon::CentralConic;
pub use cea::EqualAreaCylindrical;
pub use chamb::Chamberlin;
pub use col_urban::ColombiaUrban;
pub use collg::Collignon;
pub use comill::CompactMiller;
pub use crast::CrasterParabolic;
pub use denoy::Denoyer;
pub use eck1::Eckert1;
pub use eck2::Eckert2;
pub use eck3::Eckert3;
pub use eck4::Eckert4;
pub use eck5::Eckert5;
pub use eqc::EquidistantCylindrical;
pub use eqdc::EquidistantConic;
pub use eqearth::EqualEarth;
pub use fahey::Fahey;
pub use fouc_s::FoucautSinusoidal;
pub use gall::Gall;
pub use geos::{Geostationary, SweepAxis};
pub use gins8::Ginsburg8;
pub use gn_sinu::GeneralSinusoidal;
pub use gnom::Gnomonic;
pub use goode::GoodeHomolosine;
pub use gstmerc::GaussSchreiberTransverseMercator;
pub use hammer::Hammer;
pub use hatano::Hatano;
pub use healpix::{Healpix, RHealpix};
pub use hourglass::Hourglass;
pub use igh::InterruptedGoodeHomolosine;
pub use igh_o::InterruptedGoodeHomolosineOcean;
pub use imoll::InterruptedMollweide;
pub use imoll_o::InterruptedMollweideOcean;
pub use imw_p::ImwPolyconic;
pub use interrupted::{Interrupted, InterruptedBase};
pub use krovak::{Krovak, KrovakForm};
pub use labrd::Laborde;
pub use laea::LambertAzimuthalEqualArea;
pub use lagrng::Lagrange;
pub use larr::Larrivee;
pub use lask::Laskowski;
pub use lcc::LambertConformalConic;
pub use lcca::LambertConformalConicAlternative;
pub use loxim::Loximuthal;
pub use mbt_fps::McBrydeThomasFlatPoleSine;
pub use mbtfpp::McBrideThomasFlatPolarParabolic;
pub use mbtfpq::McBrydeThomasFlatPolarQuartic;
pub use merc::{Mercator, MercatorScale};
pub use mill::MillerCylindrical;
pub use mod_ster::ModifiedStereographic;
pub use moll::Mollweide;
pub use natearth::NaturalEarth;
pub use natearth2::NaturalEarth2;
pub use nell::Nell;
pub use nell_h::NellHammer;
pub use nicol::NicolosiGlobular;
pub use nsper::NearSidedPerspective;
pub use nzmg::NewZealandMapGrid;
pub use ocea::ObliqueCylindricalEqualArea;
pub use oea::OblatedEqualArea;
pub use omerc::ObliqueMercator;
pub use ortho::Orthographic;
pub use patterson::Patterson;
pub use poly::Polyconic;
pub use polyhedral::{Polyhedral, PolyhedralNet, PolyhedralPosition};
pub use putp2::PutninsP2;
pub use putp3::PutninsP3;
pub use putp4p::PutninsP4p;
pub use putp5::PutninsP5;
pub use putp6::PutninsP6;
pub use qsc::QuadrilateralizedSphericalCube;
pub use robin::Robinson;
pub use rouss::Roussilhe;
pub use rpoly::RectangularPolyconic;
pub use s2::{S2, S2Transform};
pub use sch::SphericalCrossTrackHeight;
pub use sconics::{ConicKind, SimpleConic};
pub use som::SpaceObliqueMercator;
pub use somerc::SwissObliqueMercator;
pub use spilhaus::Spilhaus;
pub use stere::Stereographic;
pub use sterea::ObliqueStereographicAlternative;
pub use sts::Sts;
pub use tcc::TransverseCentralCylindrical;
pub use tcea::TransverseCylindricalEqualArea;
pub use times::Times;
pub use tmerc::{TransverseMercator, TransverseMercatorAlgorithm};
pub use tmerczoned::ZonedTransverseMercator;
pub use tobmerc::ToblerMercator;
pub use tpeqd::TwoPointEquidistant;
pub use urm5::UrmaevV;
pub use urmfps::UrmaevFlatPolarSinusoidal;
pub use vandg::VanDerGrinten;
pub use vandg2::VanDerGrinten2;
pub use vandg4::VanDerGrinten4;
pub use wag2::Wagner2;
pub use wag3::Wagner3;
pub use wag7::Wagner7;
pub use wink1::Winkel1;
pub use wink2::Winkel2;

use projrs_core::device_program::{OpCode, Program, ProjectionKind};
use projrs_core::{Coord, Ellipsoid, TransformError};

use crate::OperationError;
use crate::frame::Frame;
use crate::registry::RegisteredOperation;
use crate::step::{Kernel, NoProgram, Setup, Units};

/// The projections that `+proj` can name.
pub(crate) const OPERATIONS: &[RegisteredOperation] = &[
    RegisteredOperation::new("bonne", "Bonne (Werner lat_1=90)", bonne::create),
    RegisteredOperation::new("cea", "Equal Area Cylindrical", cea::create),
    RegisteredOperation::new("eqdc", "Equidistant Conic", eqdc::create),
    RegisteredOperation::new("geos", "Geostationary Satellite View", geos::create),
    RegisteredOperation::new("gnom", "Gnomonic", gnom::create),
    RegisteredOperation::new("krovak", "Krovak", krovak::create),
    RegisteredOperation::new("mod_krovak", "Modified Krovak", krovak::create_modified),
    RegisteredOperation::new("labrd", "Laborde", labrd::create),
    RegisteredOperation::new("nzmg", "New Zealand Map Grid", nzmg::create),
    RegisteredOperation::new("ortho", "Orthographic", ortho::create),
    RegisteredOperation::new("poly", "Polyconic (American)", poly::create),
    RegisteredOperation::new(
        "tmerczoned",
        "Transverse Mercator Zoned Grid System",
        tmerczoned::create,
    ),
    RegisteredOperation::with_files("ob_tran", "General Oblique Transformation", ob_tran::create),
    RegisteredOperation::new("mill", "Miller Cylindrical", mill::create),
    RegisteredOperation::new("natearth", "Natural Earth", natearth::create),
    RegisteredOperation::new("natearth2", "Natural Earth 2", natearth2::create),
    RegisteredOperation::new("nell", "Nell", nell::create),
    RegisteredOperation::new("nell_h", "Nell-Hammer", nell_h::create),
    RegisteredOperation::new("nicol", "Nicolosi Globular", nicol::create),
    RegisteredOperation::new("patterson", "Patterson Cylindrical", patterson::create),
    RegisteredOperation::new("putp2", "Putnins P2", putp2::create),
    RegisteredOperation::new("putp3", "Putnins P3", putp3::create),
    RegisteredOperation::new("putp3p", "Putnins P3'", putp3::create_prime),
    RegisteredOperation::new("putp4p", "Putnins P4'", putp4p::create),
    RegisteredOperation::new("putp5", "Putnins P5", putp5::create),
    RegisteredOperation::new("putp5p", "Putnins P5'", putp5::create_prime),
    RegisteredOperation::new("putp6", "Putnins P6", putp6::create),
    RegisteredOperation::new("putp6p", "Putnins P6'", putp6::create_prime),
    RegisteredOperation::new("qua_aut", "Quartic Authalic", sts::create_qua_aut),
    RegisteredOperation::new("robin", "Robinson", robin::create),
    RegisteredOperation::new("rpoly", "Rectangular Polyconic", rpoly::create),
    RegisteredOperation::new("fouc", "Foucaut", sts::create_fouc),
    RegisteredOperation::new("kav5", "Kavrayskiy V", sts::create_kav5),
    RegisteredOperation::new(
        "mbt_s",
        "McBryde-Thomas Flat-Polar Sine (No. 1)",
        sts::create_mbt_s,
    ),
    RegisteredOperation::new("tcc", "Transverse Central Cylindrical", tcc::create),
    RegisteredOperation::new("tcea", "Transverse Cylindrical Equal Area", tcea::create),
    RegisteredOperation::new("times", "Times", times::create),
    RegisteredOperation::new("tobmerc", "Tobler-Mercator", tobmerc::create),
    RegisteredOperation::new("urm5", "Urmaev V", urm5::create),
    RegisteredOperation::new("urmfps", "Urmaev Flat-Polar Sinusoidal", urmfps::create),
    RegisteredOperation::new("vandg", "van der Grinten (I)", vandg::create),
    RegisteredOperation::new("vandg2", "van der Grinten II", vandg2::create),
    RegisteredOperation::new("vandg3", "van der Grinten III", vandg2::create_vdg3),
    RegisteredOperation::new("vandg4", "van der Grinten IV", vandg4::create),
    RegisteredOperation::new("wag1", "Wagner I (Kavrayskiy VI)", urmfps::create_wag1),
    RegisteredOperation::new("wag2", "Wagner II", wag2::create),
    RegisteredOperation::new("wag3", "Wagner III", wag3::create),
    RegisteredOperation::new("wag7", "Wagner VII", wag7::create),
    RegisteredOperation::new("weren", "Werenskiold I", putp4p::create_weren),
    RegisteredOperation::new("wink1", "Winkel I", wink1::create),
    RegisteredOperation::new("wink2", "Winkel II", wink2::create),
    RegisteredOperation::new("hammer", "Hammer & Eckert-Greifendorff", hammer::create),
    RegisteredOperation::new(
        "adams_hemi",
        "Adams Hemisphere in a Square",
        adams::create_hemi,
    ),
    RegisteredOperation::new("adams_ws1", "Adams World in a Square I", adams::create_ws1),
    RegisteredOperation::new("adams_ws2", "Adams World in a Square II", adams::create_ws2),
    RegisteredOperation::new("airocean", "Airocean", airocean::create),
    RegisteredOperation::new(
        "dsea",
        "Dodecahedral Snyder Equal Area",
        polyhedral::create_dsea,
    ),
    RegisteredOperation::new("eck6", "Eckert VI", gn_sinu::create_eck6),
    RegisteredOperation::new("gn_sinu", "General Sinusoidal Series", gn_sinu::create),
    RegisteredOperation::new("goode", "Goode Homolosine", goode::create),
    RegisteredOperation::new("guyou", "Guyou", adams::create_guyou),
    RegisteredOperation::new("healpix", "HEALPix", healpix::create),
    RegisteredOperation::new("hourglass", "Hourglass", hourglass::create),
    RegisteredOperation::new("igh", "Interrupted Goode Homolosine", igh::create),
    RegisteredOperation::new(
        "igh_o",
        "Interrupted Goode Homolosine Oceanic View",
        igh_o::create,
    ),
    RegisteredOperation::new("imoll", "Interrupted Mollweide", imoll::create),
    RegisteredOperation::new(
        "imoll_o",
        "Interrupted Mollweide Oceanic View",
        imoll_o::create,
    ),
    RegisteredOperation::new("interrupted", "Interrupted", interrupted::create),
    RegisteredOperation::new(
        "isea",
        "Icosahedral Snyder Equal Area",
        polyhedral::create_isea,
    ),
    RegisteredOperation::new(
        "ivea",
        "Icosahedral Vertex Equal Area",
        polyhedral::create_ivea,
    ),
    RegisteredOperation::new(
        "mbtfps",
        "McBryde-Thomas Flat-Polar Sinusoidal",
        gn_sinu::create_mbtfps,
    ),
    RegisteredOperation::new("moll", "Mollweide", moll::create),
    RegisteredOperation::new("peirce_q", "Peirce Quincuncial", adams::create_peirce_q),
    RegisteredOperation::new("qsc", "Quadrilateralized Spherical Cube", qsc::create),
    RegisteredOperation::new("rhealpix", "rHEALPix", healpix::create_rhealpix),
    RegisteredOperation::new("s2", "S2", s2::create),
    RegisteredOperation::new(
        "sinu",
        "Sinusoidal (Sanson-Flamsteed)",
        gn_sinu::create_sinu,
    ),
    RegisteredOperation::new("spilhaus", "Spilhaus", spilhaus::create),
    RegisteredOperation::new(
        "tsea",
        "Tetrahedral Snyder Equal Area",
        polyhedral::create_tsea,
    ),
    RegisteredOperation::new("wag4", "Wagner IV", moll::create_wag4),
    RegisteredOperation::new("wag5", "Wagner V", moll::create_wag5),
    RegisteredOperation::new("august", "August Epicycloidal", august::create),
    RegisteredOperation::new("boggs", "Boggs Eumorphic", boggs::create),
    RegisteredOperation::new("cc", "Central Cylindrical", cc::create),
    RegisteredOperation::new("ccon", "Central Conic", ccon::create),
    RegisteredOperation::new("collg", "Collignon", collg::create),
    RegisteredOperation::new("comill", "Compact Miller", comill::create),
    RegisteredOperation::new("crast", "Craster Parabolic (Putnins P4)", crast::create),
    RegisteredOperation::new("denoy", "Denoyer Semi-Elliptical", denoy::create),
    RegisteredOperation::new("eck1", "Eckert I", eck1::create),
    RegisteredOperation::new("eck2", "Eckert II", eck2::create),
    RegisteredOperation::new("eck3", "Eckert III", eck3::create),
    RegisteredOperation::new("putp1", "Putnins P1", eck3::create_putp1),
    RegisteredOperation::new("wag6", "Wagner VI", eck3::create_wag6),
    RegisteredOperation::new("kav7", "Kavrayskiy VII", eck3::create_kav7),
    RegisteredOperation::new("eck4", "Eckert IV", eck4::create),
    RegisteredOperation::new("eck5", "Eckert V", eck5::create),
    RegisteredOperation::new("fahey", "Fahey", fahey::create),
    RegisteredOperation::new("fouc_s", "Foucaut Sinusoidal", fouc_s::create),
    RegisteredOperation::new("gall", "Gall (Gall Stereographic)", gall::create),
    RegisteredOperation::new("gins8", "Ginsburg VIII (TsNIIGAiK)", gins8::create),
    RegisteredOperation::new("hatano", "Hatano Asymmetrical Equal Area", hatano::create),
    RegisteredOperation::new("lagrng", "Lagrange", lagrng::create),
    RegisteredOperation::new("larr", "Larrivee", larr::create),
    RegisteredOperation::new("lask", "Laskowski", lask::create),
    RegisteredOperation::new("loxim", "Loximuthal", loxim::create),
    RegisteredOperation::new(
        "mbt_fps",
        "McBryde-Thomas Flat-Pole Sine (No. 2)",
        mbt_fps::create,
    ),
    RegisteredOperation::new(
        "mbtfpp",
        "McBride-Thomas Flat-Polar Parabolic",
        mbtfpp::create,
    ),
    RegisteredOperation::new(
        "mbtfpq",
        "McBryde-Thomas Flat-Polar Quartic",
        mbtfpq::create,
    ),
    RegisteredOperation::new("aitoff", "Aitoff", aitoff::create),
    RegisteredOperation::new("wintri", "Winkel Tripel", aitoff::create_wintri),
    RegisteredOperation::new("airy", "Airy", airy::create),
    RegisteredOperation::new("apian", "Apian Globular I", bacon::create_apian),
    RegisteredOperation::new("ortel", "Ortelius Oval", bacon::create_ortel),
    RegisteredOperation::new("bacon", "Bacon Globular", bacon::create),
    RegisteredOperation::new("bertin1953", "Bertin 1953", bertin1953::create),
    RegisteredOperation::new("bipc", "Bipolar conic of western hemisphere", bipc::create),
    RegisteredOperation::new(
        "calcofi",
        "Cal Coop Ocean Fish Invest Lines/Stations",
        calcofi::create,
    ),
    RegisteredOperation::new("chamb", "Chamberlin Trimetric", chamb::create),
    RegisteredOperation::new("tpeqd", "Two Point Equidistant", tpeqd::create),
    RegisteredOperation::new(
        "imw_p",
        "International Map of the World Polyconic",
        imw_p::create,
    ),
    RegisteredOperation::new("lcca", "Lambert Conformal Conic Alternative", lcca::create),
    RegisteredOperation::new("euler", "Euler", sconics::create_euler),
    RegisteredOperation::new("murd1", "Murdoch I", sconics::create_murd1),
    RegisteredOperation::new("murd2", "Murdoch II", sconics::create_murd2),
    RegisteredOperation::new("murd3", "Murdoch III", sconics::create_murd3),
    RegisteredOperation::new("pconic", "Perspective Conic", sconics::create_pconic),
    RegisteredOperation::new("tissot", "Tissot", sconics::create_tissot),
    RegisteredOperation::new("vitk1", "Vitkovsky I", sconics::create_vitk1),
    RegisteredOperation::new("rouss", "Roussilhe Stereographic", rouss::create),
    RegisteredOperation::new("oea", "Oblated Equal Area", oea::create),
    RegisteredOperation::new("ocea", "Oblique Cylindrical Equal Area", ocea::create),
    RegisteredOperation::new(
        "gstmerc",
        "Gauss-Schreiber Transverse Mercator (aka Gauss-Laborde Reunion)",
        gstmerc::create,
    ),
    RegisteredOperation::new(
        "mil_os",
        "Miller Oblated Stereographic",
        mod_ster::create_mil_os,
    ),
    RegisteredOperation::new(
        "lee_os",
        "Lee Oblated Stereographic",
        mod_ster::create_lee_os,
    ),
    RegisteredOperation::new(
        "gs48",
        "Modified Stereographic of 48 U.S.",
        mod_ster::create_gs48,
    ),
    RegisteredOperation::new(
        "alsk",
        "Modified Stereographic of Alaska",
        mod_ster::create_alsk,
    ),
    RegisteredOperation::new(
        "gs50",
        "Modified Stereographic of 50 U.S.",
        mod_ster::create_gs50,
    ),
    RegisteredOperation::new("som", "Space Oblique Mercator", som::create),
    RegisteredOperation::new("misrsom", "Space oblique for MISR", som::create_misrsom),
    RegisteredOperation::new("lsat", "Space oblique for LANDSAT", som::create_lsat),
    RegisteredOperation::new("sch", "Spherical Cross-track Height", sch::create),
    RegisteredOperation::new("nsper", "Near-sided perspective", nsper::create_nsper),
    RegisteredOperation::new("tpers", "Tilted perspective", nsper::create_tpers),
    RegisteredOperation::new("aea", "Albers Equal Area", aea::create),
    RegisteredOperation::new("aeqd", "Azimuthal Equidistant", aeqd::create),
    RegisteredOperation::new("cass", "Cassini", cass::create),
    RegisteredOperation::new("col_urban", "Colombia Urban", col_urban::create),
    RegisteredOperation::new("eqc", "Equidistant Cylindrical (Plate Carree)", eqc::create),
    RegisteredOperation::new("eqearth", "Equal Earth", eqearth::create),
    RegisteredOperation::new("laea", "Lambert Azimuthal Equal Area", laea::create),
    RegisteredOperation::new("leac", "Lambert Equal Area Conic", aea::create_leac),
    RegisteredOperation::new(
        "etmerc",
        "Extended Transverse Mercator",
        tmerc::create_etmerc,
    ),
    RegisteredOperation::new("lcc", "Lambert Conformal Conic", lcc::create),
    RegisteredOperation::new("merc", "Mercator", merc::create),
    RegisteredOperation::new("omerc", "Oblique Mercator", omerc::create),
    RegisteredOperation::new("somerc", "Swiss. Obl. Mercator", somerc::create),
    RegisteredOperation::new("stere", "Stereographic", stere::create),
    RegisteredOperation::new(
        "sterea",
        "Oblique Stereographic Alternative",
        sterea::create,
    ),
    RegisteredOperation::new("tmerc", "Transverse Mercator", tmerc::create),
    RegisteredOperation::new("ups", "Universal Polar Stereographic", stere::create_ups),
    RegisteredOperation::new(
        "utm",
        "Universal Transverse Mercator (UTM)",
        tmerc::create_utm,
    ),
    RegisteredOperation::new(
        "webmerc",
        "Web Mercator / Pseudo Mercator",
        merc::create_web_mercator,
    ),
];

/// The mathematical part of a map projection.
///
/// Longitudes are relative to the central meridian, and plane coordinates are
/// relative to the semi-major axis, without false easting or northing.
pub trait Projection: Send + Sync + std::fmt::Debug {
    /// Projects longitude and latitude to `(x, y)`.
    ///
    /// # Errors
    /// Returns an error if the point is outside the projection domain.
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError>;

    /// Converts `(x, y)` back to longitude and latitude.
    ///
    /// # Errors
    /// Returns an error if the point is outside the projection domain.
    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError>;

    /// Whether [`Projection::unproject`] is available.
    fn has_inverse(&self) -> bool {
        true
    }

    /// The formulas and parameters for a device, or `None` if a device cannot run
    /// this projection. They are for both directions.
    fn device_form(&self) -> Option<(ProjectionKind, Vec<f64>)> {
        None
    }
}

/// A projection as a kernel. It keeps `z` and `t`.
#[derive(Debug)]
pub(crate) struct PlaneKernel<P>(pub(crate) P);

impl<P: Projection> Kernel for PlaneKernel<P> {
    fn forward(&self, coord: Coord) -> Result<Coord, TransformError> {
        let (x, y) = self.0.project(coord.x, coord.y)?;
        Ok(Coord { x, y, ..coord })
    }

    fn inverse(&self, coord: Coord) -> Result<Coord, TransformError> {
        let (x, y) = self.0.unproject(coord.x, coord.y)?;
        Ok(Coord { x, y, ..coord })
    }

    fn has_inverse(&self) -> bool {
        self.0.has_inverse()
    }

    fn write_program(&self, is_forward: bool, program: &mut Program) -> Result<(), NoProgram> {
        let (kind, parameters) = self.0.device_form().ok_or_else(NoProgram::default)?;
        program.push(OpCode::Projection { kind, is_forward }, &parameters);
        Ok(())
    }
}

/// The setup of a projection that has only spherical formulas (`P->es = 0`).
fn spherical_setup(
    frame: &mut Frame,
    projection: impl Projection + 'static,
) -> Result<Setup, OperationError> {
    frame.ellipsoid = Ellipsoid::sphere(frame.ellipsoid.semi_major())?;
    Ok(relative_setup(projection))
}

/// The setup of a projection that writes coordinates relative to the semi-major
/// axis. Nearly all projections use this.
pub(crate) fn relative_setup(projection: impl Projection + 'static) -> Setup {
    Setup::new(PlaneKernel(projection), Units::Radians, Units::Relative)
}

/// Checks a scale factor, as upstream does for `k_0`.
fn validate_scale(value: f64) -> Result<f64, OperationError> {
    if value > 0.0 {
        Ok(value)
    } else {
        Err(OperationError::InvalidParameter {
            parameter: "k_0",
            value,
            requirement: "must be positive",
        })
    }
}

/// Checks the latitude of origin, as upstream does for `lat_0`.
fn validate_origin_latitude(value: f64) -> Result<f64, OperationError> {
    if value.abs() <= std::f64::consts::FRAC_PI_2 {
        Ok(value)
    } else {
        Err(OperationError::InvalidParameter {
            parameter: "lat_0",
            value,
            requirement: "must be between -90° and 90°",
        })
    }
}

/// The error for a projection that has no formulas for a sphere.
fn needs_eccentricity() -> OperationError {
    OperationError::InvalidParameter {
        parameter: "es",
        value: 0.0,
        requirement: "must not be zero",
    }
}
