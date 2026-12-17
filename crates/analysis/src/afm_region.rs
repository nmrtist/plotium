use crate::statistics::{DescriptiveStatistics, StatisticsError, describe};

#[derive(Debug)]
pub struct ModulusRegion {
    pub pixel_count: usize,
    pub invalid: Vec<usize>,
    pub outliers: Vec<usize>,
    pub upper_code_count: usize,
    pub before: Option<DescriptiveStatistics>,
    pub after: Option<DescriptiveStatistics>,
}

/// Select grid cells by their centers in normalized image coordinates.
/// The even–odd rule supports concave polygons and includes their boundary.
pub fn modulus_region(
    size: [usize; 2],
    polygon: &[[f64; 2]],
    raw: &[i32],
    calibrate: impl Fn(i32) -> f64,
) -> Result<ModulusRegion, StatisticsError> {
    let [width, height] = size;
    let mut result = ModulusRegion {
        pixel_count: 0,
        invalid: Vec::new(),
        outliers: Vec::new(),
        upper_code_count: 0,
        before: None,
        after: None,
    };
    if width == 0 || height == 0 || polygon.len() < 3 {
        return Ok(result);
    }
    let mut valid = Vec::new();
    for (index, &code) in raw.iter().enumerate() {
        let x = (index % width) as f64 + 0.5;
        let y = (index / width) as f64 + 0.5;
        if !contains(polygon, [x / width as f64, y / height as f64]) {
            continue;
        }
        result.pixel_count += 1;
        result.upper_code_count += usize::from(code == i32::MAX);
        let value = calibrate(code);
        if value.is_finite() && value > 0.0 {
            valid.push((index, value));
        } else {
            result.invalid.push(index);
        }
    }
    if valid.is_empty() {
        return Ok(result);
    }
    let values: Vec<_> = valid.iter().map(|&(_, value)| value).collect();
    result.before = Some(describe(&values)?);
    // Quartiles of very small regions and collapsed distributions do not
    // establish a useful fence. Apply Tukey fences in log space elsewhere.
    let fence = if values.len() >= 4 {
        let logs: Vec<_> = values.iter().map(|value| value.ln()).collect();
        let summary = describe(&logs)?;
        (summary.interquartile_range > 0.0).then(|| {
            let margin = 1.5 * summary.interquartile_range;
            [
                summary.first_quartile - margin,
                summary.third_quartile + margin,
            ]
        })
    } else {
        None
    };
    let mut kept = Vec::new();
    if let Some([low, high]) = fence {
        for (index, value) in valid {
            let log = value.ln();
            if log < low || log > high {
                result.outliers.push(index);
            } else {
                kept.push(value);
            }
        }
    }
    result.after = if result.outliers.is_empty() {
        result.before.clone()
    } else {
        Some(describe(&kept)?)
    };
    Ok(result)
}

fn contains(polygon: &[[f64; 2]], [x, y]: [f64; 2]) -> bool {
    let mut inside = false;
    for (&[ax, ay], &[bx, by]) in polygon.iter().zip(polygon.iter().cycle().skip(1)) {
        let cross = (x - ax) * (by - ay) - (y - ay) * (bx - ax);
        if cross.abs() <= 8.0 * f64::EPSILON
            && (ax.min(bx)..=ax.max(bx)).contains(&x)
            && (ay.min(by)..=ay.max(by)).contains(&y)
        {
            return true;
        }
        if (ay > y) != (by > y) && x < ax + (y - ay) * (bx - ax) / (by - ay) {
            inside = !inside;
        }
    }
    inside
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_grid_locations_and_counts_upper_codes_separately_from_invalid_values() {
        let polygon = [[0.0, 0.0], [0.75, 0.0], [0.75, 1.0], [0.0, 1.0]];
        let raw = [0, 10, 11, 999, 10, 12, 13, 999, 11, 12, i32::MAX, 999];
        let result = modulus_region([4, 3], &polygon, &raw, f64::from).unwrap();
        assert_eq!(result.pixel_count, 9);
        assert_eq!(result.invalid, [0]);
        assert_eq!(result.outliers, [10]);
        assert_eq!(result.upper_code_count, 1);
        assert_eq!(result.before.unwrap().count, 8);
        assert_eq!(result.after.unwrap().count, 7);
    }

    #[test]
    fn selects_pixel_centres_in_concave_polygon_in_either_order() {
        let mut polygon = [
            [0.0, 0.0],
            [1.0, 0.0],
            [1.0, 0.5],
            [0.5, 0.5],
            [0.5, 1.0],
            [0.0, 1.0],
        ];
        let raw = [0; 16];
        for _ in 0..2 {
            let result = modulus_region([4, 4], &polygon, &raw, f64::from).unwrap();
            assert_eq!(result.invalid, [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 12, 13]);
            assert!(result.before.is_none());
            polygon.reverse();
        }
    }
}
