//! Comparing a render with its baseline PNG, or rewriting the baseline.

use std::path::{Path, PathBuf};

use image::{Rgba, RgbaImage};

/// The most a channel may differ before the pixel counts as changed.
/// Absorbs antialiasing noise between GPUs.
pub const CHANNEL_TOLERANCE: u8 = 4;
/// The share of changed pixels a render may have and still match.
/// 0.005% of a 2560×1600 render is 204 pixels: less than a changed
/// tab label, more than stray edge pixels.
pub const MAX_DIFF_RATIO: f64 = 0.00005;

fn baselines() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/snapshots")
}

fn failures() -> PathBuf {
    let target = std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target"));
    target.join("forska-workspace-snapshots")
}

fn updating() -> bool {
    std::env::var("UPDATE_SNAPSHOTS").is_ok_and(|value| !value.is_empty() && value != "0")
}

fn save(image: &RgbaImage, path: &Path) -> PathBuf {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    image
        .save(path)
        .unwrap_or_else(|err| panic!("write {}: {err}", path.display()));
    path.canonicalize().unwrap_or_else(|_| path.to_path_buf())
}

/// Compares `actual` with the baseline `name`, or rewrites the baseline
/// under `UPDATE_SNAPSHOTS=1`.
pub fn check(name: &str, actual: &RgbaImage) -> Result<(), String> {
    let baseline_path = baselines().join(format!("{name}.png"));
    let actual_path = failures().join(format!("{name}.actual.png"));
    let diff_path = failures().join(format!("{name}.diff.png"));
    let _ = std::fs::remove_file(&actual_path);
    let _ = std::fs::remove_file(&diff_path);

    if updating() {
        save(actual, &baseline_path);
        return Ok(());
    }
    let baseline = match image::open(&baseline_path) {
        Ok(baseline) => baseline.to_rgba8(),
        Err(err) => {
            let actual_path = save(actual, &actual_path);
            return Err(format!(
                "no baseline at {} ({err}).\n  render: {}\n  \
                 Run with UPDATE_SNAPSHOTS=1 to create it.",
                baseline_path.display(),
                actual_path.display(),
            ));
        }
    };
    if baseline.dimensions() != actual.dimensions() {
        let actual_path = save(actual, &actual_path);
        return Err(format!(
            "{name}: the render is {:?}, the baseline {:?}.\n  render: {}",
            actual.dimensions(),
            baseline.dimensions(),
            actual_path.display(),
        ));
    }

    if baseline.as_raw() == actual.as_raw() {
        return Ok(());
    }
    let mut diff = RgbaImage::new(actual.width(), actual.height());
    let mut changed = 0usize;
    let mut max_delta = 0u8;
    for ((expected, got), out) in baseline
        .pixels()
        .zip(actual.pixels())
        .zip(diff.pixels_mut())
    {
        let delta = expected
            .0
            .iter()
            .zip(got.0)
            .map(|(a, b)| a.abs_diff(b))
            .max()
            .unwrap_or(0);
        max_delta = max_delta.max(delta);
        *out = if delta > CHANNEL_TOLERANCE {
            changed += 1;
            Rgba([255, 0, 0, 255])
        } else {
            let [r, g, b, _] = expected.0.map(u32::from);
            let luma = ((r * 299 + g * 587 + b * 114) / 1000 / 3) as u8;
            Rgba([luma, luma, luma, 255])
        };
    }
    let total = (actual.width() * actual.height()) as usize;
    let ratio = changed as f64 / total as f64;
    if ratio <= MAX_DIFF_RATIO {
        return Ok(());
    }
    let actual_path = save(actual, &actual_path);
    let diff_path = save(&diff, &diff_path);
    Err(format!(
        "{name}: {changed} of {total} pixels ({:.4}%) differ by more than {CHANNEL_TOLERANCE} \
         (largest difference {max_delta}); at most {:.4}% may.\n  \
         baseline: {}\n  render:   {}\n  diff:     {}\n  \
         If the change is intended, rerun with UPDATE_SNAPSHOTS=1.",
        ratio * 100.,
        MAX_DIFF_RATIO * 100.,
        baseline_path.display(),
        actual_path.display(),
        diff_path.display(),
    ))
}
