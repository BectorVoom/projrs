//! What changes when upstream writes a text, reads it, and writes it again. Its
//! library showed each of these. A comparison leaves out only them.

use serde_json::Value;

/// Upstream's reader of PROJJSON drops the identifiers of units and coordinate
/// systems: it looks for `authority` and `code` in a unit, not for `id`, and it
/// gives a coordinate system no properties. It reads the version 7.0 as 7.
pub fn projjson(text: &str, _: &str) -> String {
    fn strip(value: &mut Value, key: &str) {
        match value {
            Value::Object(object) => {
                if let Some(version) = object.get_mut("version")
                    && let Some(number) = version.as_f64()
                    && number.fract() == 0.0
                    && number.abs() < 2_147_483_647.0
                {
                    *version = Value::from(number as i64);
                }
                let is_unit = object
                    .get("type")
                    .and_then(Value::as_str)
                    .is_some_and(|kind| kind.ends_with("Unit"));
                if is_unit || key == "coordinate_system" {
                    object.shift_remove("id");
                    object.shift_remove("ids");
                }
                object.iter_mut().for_each(|(key, value)| strip(value, key));
            }
            Value::Array(values) => values.iter_mut().for_each(|value| strip(value, key)),
            _ => {}
        }
    }
    let Ok(mut value) = serde_json::from_str::<Value>(text) else {
        return text.to_owned();
    };
    strip(&mut value, "");
    format!("{value:#}")
}

/// Returns whether two texts are equal but for the last digits of numbers. A
/// unit conversion may change them on every round trip, in upstream too.
pub fn is_close(first: &str, second: &str) -> bool {
    let pieces = |text: &str| -> Vec<String> {
        let ends = [',', '[', ']', ' ', '=', '"'];
        text.split_inclusive(ends).map(str::to_owned).collect()
    };
    let number = |piece: &str| {
        let end = piece.trim_end_matches([',', '[', ']', ' ', '=', '"']).len();
        let (value, mark) = piece.split_at(end);
        value
            .parse::<f64>()
            .ok()
            .map(|value| (value, mark.to_owned()))
    };
    let (first, second) = (pieces(first), pieces(second));
    first.len() == second.len()
        && first.iter().zip(&second).all(|(a, b)| {
            a == b
                || matches!((number(a), number(b)), (Some((x, m)), Some((y, n)))
                    if m == n && (x - y).abs() <= 1e-12 * x.abs().max(y.abs()))
        })
}

/// Returns whether a value is written as 0.
fn is_zero(value: &str) -> bool {
    value.parse::<f64>().is_ok_and(|number| number.abs() < 1e-4)
}

/// A tiny value is written as 0.
fn number_token(key: &str, value: &str) -> String {
    match value.parse::<f64>() {
        Ok(number) if number.abs() < 1e-4 => format!("{key}=0"),
        _ => format!("{key}={value}"),
    }
}

/// The parts of a PROJ string that upstream loses. `second` is the string of the
/// reread CRS.
pub fn proj_string(text: &str, second: &str) -> String {
    // `+f=0` marks the spherical form of orthographic. With `+b`, it is a sphere
    // with the semi-major axis when read.
    let is_spherical = text.contains(" +f=0 ") && text.contains(" +b=");
    // The south polar stereographic with `+lat_ts=0` comes back as the north one.
    let is_flipped = text.contains("+proj=stere ") && text.contains(" +lat_ts=0 ");
    let has_height_unit = second.contains("+vunits") || second.contains("+vto_meter");
    let tokens = text.split(' ').filter_map(|token| {
        let (key, value) = token.split_once('=').unwrap_or((token, ""));
        match key {
            "+R_C" | "+guam" | "+hyperbolic" => None,
            // The local orthographic with these values is the usual one.
            "+alpha" if is_zero(value) && text.contains("+proj=ortho ") => None,
            "+k" if value == "1" && text.contains("+proj=ortho ") => None,
            "+f" if value == "0" => None,
            "+b" if is_spherical => None,
            "+a" if is_spherical => Some(number_token("+R", value)),
            "+lat_0" if is_flipped && value == "-90" => Some(number_token(key, "90")),
            "+k_0" if value == "1" && text.contains("+proj=lcc ") => None,
            "+pm" if value == "greenwich" => None,
            "+vunits" | "+vto_meter" if !has_height_unit => None,
            _ if value.is_empty() => Some(token.to_owned()),
            _ => Some(number_token(key, value)),
        }
    });
    // `+proj=ob_tran` of a CRS that was read has `+pm` twice.
    let tokens: Vec<String> = tokens.collect();
    let is_repeated =
        |i: usize| tokens[i].starts_with("+pm=") && tokens[i + 1..].contains(&tokens[i]);
    let mut kept: Vec<&str> = (0..tokens.len())
        .filter(|i| !is_repeated(*i))
        .map(|i| tokens[i].as_str())
        .collect();
    // The one-parallel form of the Lambert conic has `+k_0` elsewhere when
    // written again.
    if text.contains("+proj=lcc ") {
        kept.sort_unstable();
    }
    kept.join(" ")
}

/// Removes ` (x)` from the end of the names of axes.
fn without_abbreviations(text: &str) -> String {
    let mut parts = text.split("AXIS[\"");
    let mut out = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        let end = end_of_name(part);
        let name = &part[..end];
        let kept = match name.rfind(" (") {
            Some(start) if name.ends_with(')') => &name[..start],
            _ => name,
        };
        out.push_str("AXIS[\"");
        out.push_str(kept);
        out.push_str(&part[end..]);
    }
    out
}

/// Removes the first parameter with a name.
fn without_parameter(text: &mut String, name: &str) {
    if let Some(start) = text.find(&format!(",parameter[\"{name}\"")) {
        let end = text[start..]
            .find(']')
            .map_or(text.len(), |i| start + i + 1);
        text.replace_range(start..end, "");
    }
}

/// Returns whether a parameter is named as EPSG does, with spaces.
fn has_epsg_names(text: &str) -> bool {
    text.split("PARAMETER[\"").skip(1).any(|rest| {
        rest.split('"')
            .next()
            .is_some_and(|name| name.contains(' '))
    })
}

const SAME_METHODS: [(&str, &str); 3] = [
    ("transverse_mercator", "gauss_kruger"),
    (
        "rectified_skew_orthomorphic_natural_origin",
        "hotine_oblique_mercator_azimuth_natural_origin",
    ),
    (
        "rectified_skew_orthomorphic_center",
        "hotine_oblique_mercator_azimuth_center",
    ),
];

/// The parts of a WKT 1 text that upstream changes:
///
/// - the reader adds the usual `AXIS` of a projected CRS,
/// - names of axes start with a capital, and lose an abbreviation in brackets,
/// - GDAL's form of a datum name has `_` for other characters,
/// - a prime meridian is converted as if its value had the unit of the CRS,
/// - a tiny number is written as 0,
/// - `scale_factor` 1 is left out,
/// - an Esri `LOCAL_CS` with a `VERTCS` loses the latter,
/// - without a method of Esri's for a conversion, the Esri form has the
///   parameter names of EPSG, and they are read into those of Esri.
pub fn wkt1(text: &str, other: &str) -> String {
    let mut text: String = text.lines().map(str::trim).collect();
    if text.starts_with("LOCAL_CS")
        && let Some(end) = text.find(",VERTCS[")
    {
        text.truncate(end);
    }
    text = without_abbreviations(&text);
    if has_epsg_names(&text) || has_epsg_names(other) {
        while let Some(start) = text.find(",PARAMETER[") {
            let end = text[start..]
                .find(']')
                .map_or(text.len(), |i| start + i + 1);
            text.replace_range(start..end, "");
        }
    }
    let text = text
        .replace(r#",AXIS["Easting",EAST],AXIS["Northing",NORTH]"#, "")
        .to_ascii_lowercase()
        .replace(r#",parameter["scale_factor",1.0]"#, "")
        .replace(r#",parameter["scale_factor",1]"#, "");
    let mut text = text;
    let other = other.to_ascii_lowercase();
    // Esri has several names for one method. It picks by the values and by the
    // name of the CRS, which changes on the way.
    for (name, other_name) in SAME_METHODS {
        let names = [name, other_name].map(|name| format!("projection[\"{name}\"]"));
        if names.iter().any(|name| text.contains(name)) && names.iter().any(|n| other.contains(n)) {
            text = text.replace(&names[1], &names[0]);
        }
    }
    // Without a method of Esri's, variant A of Mercator with a small scale
    // comes back as variant B.
    if text.contains("mercator_variant_a") || other.contains("mercator_variant_a") {
        text = text.replace("mercator_variant_a", "mercator");
        without_parameter(&mut text, "scale_factor");
        without_parameter(&mut text, "standard_parallel_1");
    }
    if text.contains("rectified_skew") || other.contains("rectified_skew") {
        without_parameter(&mut text, "xy_plane_rotation");
    }
    let mut out = String::new();
    let mut rest = text.as_str();
    while let Some(start) = rest.find("datum[\"") {
        let (before, after) = rest.split_at(start + 7);
        out.push_str(before);
        let end = end_of_name(after);
        let mut name: String = after[..end]
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .collect();
        while name.contains("__") {
            name = name.replace("__", "_");
        }
        out.push_str(name.trim_matches('_'));
        rest = &after[end..];
    }
    out.push_str(rest);
    without_meridians_and_tiny_numbers(&out)
}

/// The quote that ends a name, where `""` stands for a quote in it.
fn end_of_name(text: &str) -> usize {
    let mut quotes = text.match_indices('"').map(|(i, _)| i).peekable();
    while let Some(i) = quotes.next() {
        if quotes.next_if_eq(&(i + 1)).is_none() {
            return i;
        }
    }
    text.len()
}

fn without_meridians_and_tiny_numbers(text: &str) -> String {
    let mut parts = text.split("primem[");
    let mut out = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        // `"name",value` and then `,` or `]`.
        let value = part
            .strip_prefix('"')
            .map_or(0, |name| 1 + end_of_name(name) + 2)
            .min(part.len());
        let end = part[value..]
            .find([',', ']'])
            .map_or(part.len(), |i| value + i);
        out.push_str("primem[");
        out.push_str(&part[..value]);
        out.push_str(&part[end..]);
    }
    let pieces = out.split_inclusive([',', '[', ']']).map(|piece| {
        let value = piece.trim_end_matches([',', '[', ']']);
        match value.parse::<f64>() {
            Ok(number) if number != 0.0 && number.abs() < 1e-4 => {
                format!("0{}", &piece[value.len()..])
            }
            _ => piece.to_owned(),
        }
    });
    pieces.collect()
}
