//! Valorant field of view and sensitivity math.

/// Valorant's horizontal FOV. It is locked for every aspect ratio: wider screens
/// lose vertical view instead of gaining horizontal view.
pub const VALORANT_HFOV_DEG: f32 = 103.0;

/// Degrees of view rotation per mouse count at sensitivity 1.0 (yaw and pitch).
pub const VALORANT_YAW_DEG_PER_COUNT: f64 = 0.07;

/// Vertical FOV (radians) that gives `hfov_deg` horizontally at `aspect` (width / height).
pub fn vertical_fov(hfov_deg: f32, aspect: f32) -> f32 {
    let half_h = (hfov_deg.to_radians() * 0.5).tan();
    2.0 * (half_h / aspect).atan()
}

/// Rotation in radians for a raw mouse delta. Raw counts map straight to an
/// angle; frame time is deliberately absent.
pub fn counts_to_radians(counts: f32, sensitivity: f32) -> f32 {
    (counts as f64 * sensitivity as f64 * VALORANT_YAW_DEG_PER_COUNT).to_radians() as f32
}

/// Physical mouse travel for one full turn.
pub fn cm_per_360(sensitivity: f32, dpi: f32) -> f32 {
    if sensitivity <= 0.0 || dpi <= 0.0 {
        return f32::INFINITY;
    }
    let counts = 360.0 / (VALORANT_YAW_DEG_PER_COUNT * sensitivity as f64);
    (counts / dpi as f64 * 2.54) as f32
}

/// Sensitivity multiplier while zoomed, as the spec defines it: the angular
/// delta shrinks with the zoomed vertical FOV, then the user's scoped multiplier
/// applies. Kept in one place so it can be swapped for a tan-ratio if in-game
/// measurements disagree.
pub fn zoom_sens_scale(base_vfov: f32, zoom: f32, scoped_multiplier: f32) -> f32 {
    let zoom_vfov = 2.0 * ((base_vfov * 0.5).tan() / zoom).atan();
    zoom_vfov / base_vfov * scoped_multiplier
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vfov_at_16_9() {
        let v = vertical_fov(VALORANT_HFOV_DEG, 16.0 / 9.0).to_degrees();
        assert!((v - 70.5328).abs() < 1e-3, "got {v}");
    }

    #[test]
    fn vfov_shrinks_on_ultrawide() {
        let wide = vertical_fov(VALORANT_HFOV_DEG, 21.0 / 9.0);
        let normal = vertical_fov(VALORANT_HFOV_DEG, 16.0 / 9.0);
        assert!(wide < normal);
    }

    #[test]
    fn cm360_reference() {
        // 0.4 @ 800 DPI is a common Valorant setup: ~40.8 cm per turn.
        let cm = cm_per_360(0.4, 800.0);
        assert!((cm - 40.82).abs() < 0.05, "got {cm}");
    }

    #[test]
    fn counts_for_full_turn() {
        let counts = 360.0 / (0.07 * 0.5);
        let rad = counts_to_radians(counts as f32, 0.5);
        assert!((rad - std::f32::consts::TAU).abs() < 1e-4);
    }

    #[test]
    fn zoom_scale_is_below_one() {
        let base = vertical_fov(VALORANT_HFOV_DEG, 16.0 / 9.0);
        let s = zoom_sens_scale(base, 1.25, 1.0);
        assert!(s < 1.0 && s > 0.7, "got {s}");
    }
}
