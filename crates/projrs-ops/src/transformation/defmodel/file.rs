// Upstream: PROJ/src/transformations/defmodel.hpp
// Upstream: PROJ/src/transformations/defmodel_impl.hpp
// Upstream: PROJ/src/transformations/defmodel_exceptions.hpp

//! Reading and checking the master file of a deformation model. An error is the
//! description of the problem.

use projrs_core::DEG_TO_RAD;
use serde_json::{Map, Value};

use super::time::{Epoch, Extrapolation, TimeFunction};

type Object = Map<String, Value>;

/// The content of a master file.
#[derive(Clone, Debug)]
#[allow(missing_docs)] // The names are those of the members of the file.
pub struct MasterFile {
    pub file_type: String,
    pub format_version: String,
    pub name: String,
    pub version: String,
    pub license: String,
    pub description: String,
    pub publication_date: String,
    pub authority: Authority,
    pub links: Vec<Link>,
    pub source_crs: String,
    pub target_crs: String,
    pub definition_crs: String,
    pub reference_epoch: String,
    pub uncertainty_reference_epoch: String,
    pub horizontal_offset_unit: Option<HorizontalUnit>,
    pub vertical_offset_unit: String,
    pub horizontal_uncertainty_type: String,
    pub horizontal_uncertainty_unit: String,
    pub vertical_uncertainty_type: String,
    pub vertical_uncertainty_unit: String,
    pub horizontal_offset_method: Option<HorizontalMethod>,
    /// West, south, east, and north, in the units of the definition CRS.
    pub extent: [f64; 4],
    /// The first and last time of the model.
    pub time_extent: [Epoch; 2],
    pub components: Vec<Component>,
}

/// The agency that is responsible for a model.
#[derive(Clone, Debug, Default)]
#[allow(missing_docs)]
pub struct Authority {
    pub name: String,
    pub url: String,
    pub address: String,
    pub email: String,
}

/// A link to more information.
#[derive(Clone, Debug)]
#[allow(missing_docs)]
pub struct Link {
    pub href: String,
    pub rel: String,
    pub kind: String,
    pub title: String,
}

/// The unit of horizontal offsets.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[allow(missing_docs)]
pub enum HorizontalUnit {
    Metre,
    Degree,
}

/// How horizontal offsets are added to geographic coordinates.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[allow(missing_docs)]
pub enum HorizontalMethod {
    Addition,
    Geocentric,
}

/// What a component changes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[allow(missing_docs)]
pub enum Displacement {
    None,
    Horizontal,
    Vertical,
    ThreeD,
}

/// How values between nodes are found.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[allow(missing_docs)]
pub enum Interpolation {
    Bilinear,
    GeocentricBilinear,
}

/// One part of a model: a grid and how it changes with time.
#[derive(Clone, Debug)]
#[allow(missing_docs)]
pub struct Component {
    pub description: String,
    /// West, south, east, and north.
    pub extent: [f64; 4],
    pub displacement: Displacement,
    pub uncertainty_type: String,
    pub horizontal_uncertainty: Option<f64>,
    pub vertical_uncertainty: Option<f64>,
    pub model_type: String,
    pub interpolation: Interpolation,
    pub filename: String,
    pub md5_checksum: String,
    pub time_function: TimeFunction,
}

fn member<'a>(object: &'a Object, key: &str) -> Result<&'a Value, String> {
    object.get(key).ok_or_else(|| format!("missing \"{key}\""))
}

fn wrong(key: &str, expected: &str) -> String {
    format!("the value of \"{key}\" should be {expected}")
}

fn text(object: &Object, key: &str) -> Result<String, String> {
    let value = member(object, key)?.as_str();
    value
        .map(str::to_owned)
        .ok_or_else(|| wrong(key, "a string"))
}

/// A text that may be left out. It is empty then.
fn optional_text(object: &Object, key: &str) -> Result<String, String> {
    if object.contains_key(key) {
        text(object, key)
    } else {
        Ok(String::new())
    }
}

fn number(object: &Object, key: &str) -> Result<f64, String> {
    let value = member(object, key)?.as_f64();
    value.ok_or_else(|| wrong(key, "a number"))
}

fn optional_number(object: &Object, key: &str) -> Result<Option<f64>, String> {
    object
        .contains_key(key)
        .then(|| number(object, key))
        .transpose()
}

fn object<'a>(parent: &'a Object, key: &str) -> Result<&'a Object, String> {
    let value = member(parent, key)?.as_object();
    value.ok_or_else(|| wrong(key, "an object"))
}

fn array<'a>(parent: &'a Object, key: &str) -> Result<&'a [Value], String> {
    let value = member(parent, key)?.as_array();
    value
        .map(Vec::as_slice)
        .ok_or_else(|| wrong(key, "an array"))
}

/// The objects of an array.
fn objects<'a>(parent: &'a Object, key: &str) -> Result<Vec<&'a Object>, String> {
    let items = array(parent, key)?.iter();
    let items = items.map(|item| item.as_object().ok_or_else(|| wrong(key, "objects")));
    items.collect()
}

/// A text that is one of the given names.
fn choice<T: Copy>(key: &str, value: &str, names: &[(&str, T)]) -> Result<T, String> {
    let found = names.iter().find(|(name, _)| *name == value);
    found
        .map(|(_, choice)| *choice)
        .ok_or_else(|| format!("unsupported value for {key}"))
}

/// A choice that may be left out or be empty.
fn optional_choice<T: Copy>(
    parent: &Object,
    key: &str,
    names: &[(&str, T)],
) -> Result<Option<T>, String> {
    let value = optional_text(parent, key)?;
    let value = (!value.is_empty()).then_some(value);
    value.map(|value| choice(key, &value, names)).transpose()
}

fn read_extent(parent: &Object) -> Result<[f64; 4], String> {
    let extent = object(parent, "extent")?;
    if text(extent, "type")? != "bbox" {
        return Err("unsupported type of extent".to_owned());
    }
    let bbox = array(object(extent, "parameters")?, "bbox")?;
    let values: Option<Vec<f64>> = bbox.iter().map(Value::as_f64).collect();
    values
        .and_then(|values| <[f64; 4]>::try_from(values).ok())
        .ok_or_else(|| "bbox is not an array of 4 numeric elements".to_owned())
}

fn epoch(object: &Object, key: &str) -> Result<Epoch, String> {
    Epoch::new(&text(object, key)?)
}

fn read_time_function(component: &Object) -> Result<TimeFunction, String> {
    let function = object(component, "time_function")?;
    let kind = text(function, "type")?;
    if kind == "constant" {
        return Ok(TimeFunction::Constant);
    }
    let parameters = object(function, "parameters")?;
    Ok(match kind.as_str() {
        "velocity" => TimeFunction::Velocity {
            reference: epoch(parameters, "reference_epoch")?,
        },
        "step" => TimeFunction::Step {
            step: epoch(parameters, "step_epoch")?,
        },
        "reverse_step" => TimeFunction::ReverseStep {
            step: epoch(parameters, "step_epoch")?,
        },
        "piecewise" => {
            let names = [
                ("zero", Extrapolation::Zero),
                ("constant", Extrapolation::Constant),
                ("linear", Extrapolation::Linear),
            ];
            let outside = |key| choice(key, &text(parameters, key)?, &names);
            let before_first = outside("before_first")?;
            let after_last = outside("after_last")?;
            let points = objects(parameters, "model")?.into_iter();
            let points = points.map(|point| {
                Ok::<_, String>((epoch(point, "epoch")?, number(point, "scale_factor")?))
            });
            TimeFunction::Piecewise {
                before_first,
                after_last,
                model: points.collect::<Result<_, _>>()?,
            }
        }
        "exponential" => {
            let reference = epoch(parameters, "reference_epoch")?;
            let end = Epoch::new(&optional_text(parameters, "end_epoch")?)?;
            let relaxation_constant = number(parameters, "relaxation_constant")?;
            if relaxation_constant <= 0.0 {
                return Err("invalid value for relaxation_constant".to_owned());
            }
            TimeFunction::Exponential {
                reference,
                end,
                relaxation_constant,
                before_scale_factor: number(parameters, "before_scale_factor")?,
                initial_scale_factor: number(parameters, "initial_scale_factor")?,
                final_scale_factor: number(parameters, "final_scale_factor")?,
            }
        }
        _ => return Err(format!("unsupported type of time function: {kind}")),
    })
}

fn read_component(component: &Object) -> Result<Component, String> {
    let description = optional_text(component, "description")?;
    let extent = read_extent(component)?;
    let displacement = choice(
        "displacement_type",
        &text(component, "displacement_type")?,
        &[
            ("none", Displacement::None),
            ("horizontal", Displacement::Horizontal),
            ("vertical", Displacement::Vertical),
            ("3d", Displacement::ThreeD),
        ],
    )?;
    let uncertainty_type = text(component, "uncertainty_type")?;
    let horizontal_uncertainty = optional_number(component, "horizontal_uncertainty")?;
    let vertical_uncertainty = optional_number(component, "vertical_uncertainty")?;
    let model = object(component, "spatial_model")?;
    let model_type = text(model, "type")?;
    let interpolation = choice(
        "interpolation_method",
        &text(model, "interpolation_method")?,
        &[
            ("bilinear", Interpolation::Bilinear),
            ("geocentric_bilinear", Interpolation::GeocentricBilinear),
        ],
    )?;
    Ok(Component {
        description,
        extent,
        displacement,
        uncertainty_type,
        horizontal_uncertainty,
        vertical_uncertainty,
        model_type,
        interpolation,
        filename: text(model, "filename")?,
        md5_checksum: optional_text(model, "md5_checksum")?,
        time_function: read_time_function(component)?,
    })
}

fn read_authority(root: &Object) -> Result<Authority, String> {
    if !root.contains_key("authority") {
        return Ok(Authority::default());
    }
    let authority = object(root, "authority")?;
    Ok(Authority {
        name: optional_text(authority, "name")?,
        url: optional_text(authority, "url")?,
        address: optional_text(authority, "address")?,
        email: optional_text(authority, "email")?,
    })
}

fn read_links(root: &Object) -> Result<Vec<Link>, String> {
    if !root.contains_key("links") {
        return Ok(Vec::new());
    }
    let links = objects(root, "links")?.into_iter();
    let links = links.map(|link| {
        Ok(Link {
            href: optional_text(link, "href")?,
            rel: optional_text(link, "rel")?,
            kind: optional_text(link, "type")?,
            title: optional_text(link, "title")?,
        })
    });
    links.collect()
}

/// Fails if a component needs a unit or a method that the file does not give.
fn check_units(file: &MasterFile, component: &Component) -> Result<(), String> {
    let displacement = component.displacement;
    let is_horizontal = matches!(
        displacement,
        Displacement::Horizontal | Displacement::ThreeD
    );
    if is_horizontal && file.horizontal_offset_unit.is_none() {
        return Err("horizontal_offset_unit should be defined".to_owned());
    }
    if is_horizontal && file.horizontal_offset_method.is_none() {
        return Err("horizontal_offset_method should be defined".to_owned());
    }
    let is_vertical = matches!(displacement, Displacement::Vertical | Displacement::ThreeD);
    if is_vertical && file.vertical_offset_unit.is_empty() {
        return Err("vertical_offset_unit should be defined".to_owned());
    }
    if file.horizontal_offset_unit == Some(HorizontalUnit::Degree)
        && component.interpolation != Interpolation::Bilinear
    {
        return Err("horizontal_offset_unit = degree needs bilinear interpolation".to_owned());
    }
    Ok(())
}

impl MasterFile {
    /// Reads and checks the text of a master file.
    ///
    /// # Errors
    /// Returns a description of what is wrong.
    pub fn parse(content: &[u8]) -> Result<Self, String> {
        let content = content.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(content);
        // The reader limits the depth of nesting, as upstream does.
        let root: Value = serde_json::from_slice(content).map_err(|error| error.to_string())?;
        let root = root.as_object().ok_or("not an object")?;
        let file_type = text(root, "file_type")?;
        let format_version = text(root, "format_version")?;
        let name = optional_text(root, "name")?;
        let version = optional_text(root, "version")?;
        let license = optional_text(root, "license")?;
        let description = optional_text(root, "description")?;
        let publication_date = optional_text(root, "publication_date")?;
        let authority = read_authority(root)?;
        let links = read_links(root)?;
        let source_crs = text(root, "source_crs")?;
        let target_crs = text(root, "target_crs")?;
        let definition_crs = text(root, "definition_crs")?;
        if source_crs != definition_crs {
            return Err("source_crs != definition_crs not currently supported".to_owned());
        }
        let reference_epoch = optional_text(root, "reference_epoch")?;
        let uncertainty_reference_epoch = optional_text(root, "uncertainty_reference_epoch")?;
        let horizontal_offset_unit = optional_choice(
            root,
            "horizontal_offset_unit",
            &[
                ("metre", HorizontalUnit::Metre),
                ("degree", HorizontalUnit::Degree),
            ],
        )?;
        let vertical_offset_unit = optional_text(root, "vertical_offset_unit")?;
        if !matches!(vertical_offset_unit.as_str(), "" | "metre") {
            return Err("unsupported value for vertical_offset_unit".to_owned());
        }
        let horizontal_uncertainty_type = optional_text(root, "horizontal_uncertainty_type")?;
        let horizontal_uncertainty_unit = optional_text(root, "horizontal_uncertainty_unit")?;
        let vertical_uncertainty_type = optional_text(root, "vertical_uncertainty_type")?;
        let vertical_uncertainty_unit = optional_text(root, "vertical_uncertainty_unit")?;
        let horizontal_offset_method = optional_choice(
            root,
            "horizontal_offset_method",
            &[
                ("addition", HorizontalMethod::Addition),
                ("geocentric", HorizontalMethod::Geocentric),
            ],
        )?;
        let extent = read_extent(root)?;
        let time_extent = object(root, "time_extent")?;
        let time_extent = [epoch(time_extent, "first")?, epoch(time_extent, "last")?];
        let mut file = Self {
            file_type,
            format_version,
            name,
            version,
            license,
            description,
            publication_date,
            authority,
            links,
            source_crs,
            target_crs,
            definition_crs,
            reference_epoch,
            uncertainty_reference_epoch,
            horizontal_offset_unit,
            vertical_offset_unit,
            horizontal_uncertainty_type,
            horizontal_uncertainty_unit,
            vertical_uncertainty_type,
            vertical_uncertainty_unit,
            horizontal_offset_method,
            extent,
            time_extent,
            components: Vec::new(),
        };
        for component in array(root, "components")? {
            let component = component
                .as_object()
                .ok_or("a component is not an object")?;
            let component = read_component(component)?;
            check_units(&file, &component)?;
            file.components.push(component);
        }
        if file.horizontal_offset_unit == Some(HorizontalUnit::Degree)
            && file.horizontal_offset_method != Some(HorizontalMethod::Addition)
        {
            return Err("horizontal_offset_unit = degree needs \
                        horizontal_offset_method = addition"
                .to_owned());
        }
        Ok(file)
    }
}

/// An extent in the units of the coordinates, which are radians if geographic.
pub(super) fn in_coordinate_units(extent: [f64; 4], is_geographic: bool) -> [f64; 4] {
    if is_geographic {
        extent.map(|degrees| degrees * DEG_TO_RAD)
    } else {
        extent
    }
}
