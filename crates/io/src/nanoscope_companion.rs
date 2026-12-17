use super::{global_number, global_values, header_end, parse, parse_header, warning};
use crate::{
    AfmData, AfmFormat, AfmFrameDirection, AfmImageChannel, DataFormat, LoadWarning,
    LoadWarningCode,
};
use std::fs;
use std::path::{Path, PathBuf};

pub(super) fn companion_candidates(path: &Path) -> Vec<PathBuf> {
    let Some(stem) = path.file_stem().map(|value| value.to_string_lossy()) else {
        return Vec::new();
    };
    let base = stem
        .strip_suffix("-PeakForceCapture")
        .or_else(|| stem.strip_suffix("_PeakForceCapture"))
        .unwrap_or(&stem);
    let same_stem = path.with_extension("spm");
    let exact = path.with_file_name(format!("{base}-AllImages.spm"));
    let mut candidates = Vec::new();
    if same_stem.is_file() {
        candidates.push(same_stem);
    }
    if exact.is_file() {
        candidates.push(exact);
    }
    let Some(parent) = path.parent() else {
        return candidates;
    };
    let Ok(entries) = fs::read_dir(parent) else {
        return candidates;
    };
    let normalized_base = normalize_companion_stem(base);
    let mut discovered: Vec<(usize, PathBuf)> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|candidate| {
            candidate
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("spm"))
        })
        .filter_map(|candidate| {
            let candidate_stem = candidate.file_stem()?.to_string_lossy();
            if candidate_stem == stem {
                return Some((usize::MAX, candidate));
            }
            let lower = candidate_stem.to_ascii_lowercase();
            let marker = lower.find("allimages")?;
            let prefix = candidate_stem[..marker].trim_end_matches(['-', '_', ' ']);
            let normalized = normalize_companion_stem(prefix);
            let score = common_prefix_len(&normalized_base, &normalized);
            (score > 0 && score == normalized_base.len()).then_some((score, candidate))
        })
        .collect();
    discovered.sort_by(|left, right| right.0.cmp(&left.0).then_with(|| left.1.cmp(&right.1)));
    for (_, candidate) in discovered {
        if !candidates.contains(&candidate) {
            candidates.push(candidate);
        }
    }
    candidates
}

pub(super) fn normalize_companion_stem(value: &str) -> String {
    value
        .chars()
        .filter(|character| character.is_ascii_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

pub(super) fn common_prefix_len(left: &str, right: &str) -> usize {
    left.bytes()
        .zip(right.bytes())
        .take_while(|(left, right)| left == right)
        .count()
}

pub(super) fn attach(
    path: &Path,
    bytes: &[u8],
    data: &mut AfmData,
    warnings: &mut Vec<LoadWarning>,
    companion_paths: &mut Vec<PathBuf>,
) {
    let scan = scan_metadata(bytes);
    let mut failure = None;
    for candidate in companion_candidates(path) {
        let result = fs::read(&candidate)
            .map_err(|error| error.to_string())
            .and_then(|bytes| {
                let (sidecar, warnings) = parse(&bytes, &candidate, DataFormat::Afm(AfmFormat::BrukerNanoScopeSpm))
                    .map_err(|error| error.to_string())?;
                if !geometries_match(data, &sidecar, scan, scan_metadata(&bytes)) {
                    return Err("the scan grid, size, position or direction does not match PeakForce Capture".into());
                }
                Ok((sidecar, warnings))
            });
        match result {
            Ok((sidecar, sidecar_warnings)) => {
                for image in sidecar.images {
                    if !data
                        .images
                        .iter()
                        .any(|current| current.name.eq_ignore_ascii_case(&image.name))
                    {
                        data.images.push(image);
                    }
                }
                warnings.extend(sidecar_warnings);
                companion_paths.push(candidate);
                return;
            }
            Err(reason) => {
                if failure.is_none() {
                    failure = Some((candidate, reason));
                }
            }
        }
    }
    warnings.push(match failure {
        Some((candidate, reason)) => warning(
            LoadWarningCode::CompanionMismatch,
            format!("Could not pair the SPM companion: {reason}; PFC data remains available"),
            Some(candidate),
        ),
        None => warning(
            LoadWarningCode::MissingCompanion,
            "no same-name or matching AllImages SPM companion was found; PFC data remains available",
            path.parent().map(Path::to_path_buf),
        ),
    });
}

#[derive(Clone, Copy, Default)]
struct ScanMetadata {
    extent_m: Option<[f64; 2]>,
    position: [Option<f64>; 3],
    vertical: Option<bool>,
}

fn scan_metadata(bytes: &[u8]) -> ScanMetadata {
    let Ok(end) = header_end(bytes) else {
        return ScanMetadata::default();
    };
    let sections = parse_header(&bytes[..end]);
    let globals = global_values(&sections);
    let direction = |value: &str| match value.to_ascii_lowercase().as_str() {
        "up" => Some(true),
        "down" => Some(false),
        _ => None,
    };
    let mut vertical = None;
    let mut extent_m = None;
    for section in sections
        .iter()
        .filter(|section| section.usize(&["Data offset"]).is_some())
    {
        vertical = vertical.or_else(|| section.value(&["Frame direction"]).and_then(direction));
        let (x, y, unit) = super::scan_size(section, &globals);
        extent_m = extent_m.or_else(|| extent_in_metres(x, y, &unit));
    }
    let offset = |key| {
        let (value, unit) =
            super::calibration::display_quantity(super::global_value(&globals, &[key])?)?;
        Some(value * super::calibration::length_factor_nm(unit)? * 1e-9)
    };
    ScanMetadata {
        extent_m,
        position: [
            offset("X Offset"),
            offset("Y Offset"),
            global_number(&globals, &["Rotate Ang.", "Scan Angle"]),
        ],
        vertical,
    }
}

fn extent_in_metres(x: f64, y: f64, unit: &str) -> Option<[f64; 2]> {
    let factor = super::calibration::length_factor_nm(unit)? * 1e-9;
    let extent = [x * factor, y * factor];
    extent
        .iter()
        .all(|value| value.is_finite() && *value > 0.0)
        .then_some(extent)
}

fn close(left: f64, right: f64) -> bool {
    (left - right).abs() <= 1e-6 * left.abs().max(right.abs())
}

fn directions_match(left: AfmFrameDirection, right: AfmFrameDirection) -> bool {
    left == right || left == AfmFrameDirection::Unknown || right == AfmFrameDirection::Unknown
}

pub fn registered_image_grids(left: &AfmImageChannel, right: &AfmImageChannel) -> bool {
    left.width == right.width
        && left.height == right.height
        && directions_match(left.frame_direction, right.frame_direction)
        && extents_match(left, right)
}

fn extents_match(left: &AfmImageChannel, right: &AfmImageChannel) -> bool {
    match (
        extent_in_metres(left.scan_size_x, left.scan_size_y, &left.lateral_unit),
        extent_in_metres(right.scan_size_x, right.scan_size_y, &right.lateral_unit),
    ) {
        (Some(left), Some(right)) => close(left[0], right[0]) && close(left[1], right[1]),
        (None, None) => {
            left.lateral_unit == right.lateral_unit
                && left.scan_size_x.is_finite()
                && left.scan_size_x > 0.0
                && left.scan_size_y.is_finite()
                && left.scan_size_y > 0.0
                && close(left.scan_size_x, right.scan_size_x)
                && close(left.scan_size_y, right.scan_size_y)
        }
        _ => false,
    }
}

fn geometries_match(
    left: &AfmData,
    right: &AfmData,
    capture: ScanMetadata,
    companion: ScanMetadata,
) -> bool {
    let Some(force) = &left.forces else {
        return false;
    };
    if right.images.is_empty()
        || matches!((capture.vertical, companion.vertical), (Some(a), Some(b)) if a != b)
        || capture
            .position
            .into_iter()
            .zip(companion.position)
            .any(|pair| matches!(pair, (Some(a), Some(b)) if !close(a, b)))
    {
        return false;
    }
    right.images.iter().all(|image| {
        image.width == force.grid_width
            && image.height == force.grid_height
            && match left
                .images
                .iter()
                .find(|reference| reference.name.eq_ignore_ascii_case(&image.name))
                .or_else(|| left.images.first())
            {
                Some(reference) => registered_image_grids(reference, image),
                None => match (
                    capture.extent_m,
                    extent_in_metres(image.scan_size_x, image.scan_size_y, &image.lateral_unit),
                ) {
                    (Some(a), Some(b)) => close(a[0], b[0]) && close(a[1], b[1]),
                    _ => {
                        image.scan_size_x.is_finite()
                            && image.scan_size_x > 0.0
                            && image.scan_size_y.is_finite()
                            && image.scan_size_y > 0.0
                    }
                },
            }
    })
}
