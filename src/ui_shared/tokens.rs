//! Single source of truth for design tokens shared by the NSH (`ui`) and
//! CPUI (`ui_cpui`) frontends. Color values are `0xRRGGBB`; each tone keeps
//! its dark (night) and light (day) variant exactly as the NSH palette had
//! them, so both frontends render identical surfaces.

/// A color with a dark-mode and a light-mode value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tone {
    pub dark: u32,
    pub light: u32,
}

impl Tone {
    pub const fn new(dark: u32, light: u32) -> Self {
        Self { dark, light }
    }
    pub const fn fixed(rgb: u32) -> Self {
        Self {
            dark: rgb,
            light: rgb,
        }
    }
    pub const fn pick(self, dark: bool) -> u32 {
        if dark { self.dark } else { self.light }
    }
}

pub const RAIL: Tone = super::theme_custom::RAIL;
pub const BACKDROP: Tone = super::theme_custom::BACKDROP;
pub const SURFACE: Tone = super::theme_custom::SURFACE;
pub const SURFACE_ALT: Tone = super::theme_custom::SURFACE_ALT;
pub const CONTROL: Tone = super::theme_custom::CONTROL;
pub const EDGE: Tone = super::theme_custom::EDGE;
pub const INK: Tone = super::theme_custom::INK;
pub const MUTED: Tone = super::theme_custom::MUTED;
pub const UPLOAD_TINT: Tone = super::theme_custom::UPLOAD_TINT;
pub const MINT: Tone = super::theme_custom::MINT;
pub const WARN: Tone = super::theme_custom::WARN;
pub const DANGER: Tone = super::theme_custom::DANGER;
pub const HOVER_FILL: Tone = super::theme_custom::HOVER_FILL;
pub const RAIL_HOVER: Tone = super::theme_custom::RAIL_HOVER;
pub const DANGER_SOFT: Tone = super::theme_custom::DANGER_SOFT;
pub const WARN_SOFT: Tone = super::theme_custom::WARN_SOFT;
pub const INVERSE_FILL: Tone = super::theme_custom::INVERSE_FILL;
pub const INVERSE_FILL_HOVER: Tone = super::theme_custom::INVERSE_FILL_HOVER;
pub const INVERSE_EDGE: Tone = super::theme_custom::INVERSE_EDGE;
pub const INVERSE_FG: Tone = super::theme_custom::INVERSE_FG;
pub const ON_PRIMARY: Tone = super::theme_custom::ON_PRIMARY;
pub const TOGGLE_TRACK_OFF: Tone = super::theme_custom::TOGGLE_TRACK_OFF;
pub const TOGGLE_TRACK_OFF_EDGE: Tone = super::theme_custom::TOGGLE_TRACK_OFF_EDGE;
pub const TOGGLE_GRIP: Tone = super::theme_custom::TOGGLE_GRIP;
pub const TOGGLE_RING: Tone = super::theme_custom::TOGGLE_RING;
pub const DANGER_FILL: Tone = super::theme_custom::DANGER_FILL;
pub const DANGER_FILL_HOVER: Tone = super::theme_custom::DANGER_FILL_HOVER;
pub const ACCENT_DEFAULT: Tone = super::theme_custom::ACCENT_DEFAULT;
pub const PRIMARY_FILL_DEFAULT: Tone = super::theme_custom::PRIMARY_FILL_DEFAULT;
pub const PRIMARY_FILL_HOVER_DEFAULT: Tone = super::theme_custom::PRIMARY_FILL_HOVER_DEFAULT;
pub const SELECTED_FILL_DEFAULT: Tone = super::theme_custom::SELECTED_FILL_DEFAULT;
pub const SELECTED_EDGE_DEFAULT: Tone = super::theme_custom::SELECTED_EDGE_DEFAULT;

/// Linear blend of two `0xRRGGBB` colors; `weight` 0 keeps `base`, 1 takes `target`.
pub fn blend_rgb(base: u32, target: u32, weight: f32) -> u32 {
    let w = weight.clamp(0.0, 1.0);
    let mix = |a: u32, b: u32| -> u32 { ((a as f32) * (1.0 - w) + (b as f32) * w).round() as u32 };
    let r = mix((base >> 16) & 0xff, (target >> 16) & 0xff);
    let g = mix((base >> 8) & 0xff, (target >> 8) & 0xff);
    let b = mix(base & 0xff, target & 0xff);
    (r << 16) | (g << 8) | b
}

/// Accent color for a custom accent (`None` = built-in blue), per palette.
pub fn accent_rgb(dark: bool, custom: Option<u32>) -> u32 {
    match custom {
        Some(rgb) => {
            if dark {
                blend_rgb(rgb, 0xffffff, 0.22)
            } else {
                rgb & 0x00ff_ffff
            }
        }
        None => ACCENT_DEFAULT.pick(dark),
    }
}

pub fn primary_fill_rgb(dark: bool, custom: Option<u32>) -> u32 {
    match custom {
        Some(rgb) => {
            if dark {
                blend_rgb(rgb, 0xffffff, 0.08)
            } else {
                rgb & 0x00ff_ffff
            }
        }
        None => PRIMARY_FILL_DEFAULT.pick(dark),
    }
}

/// Hover fill of a primary button (delegated to `theme_custom`).
pub fn primary_hover_rgb(dark: bool, custom: Option<u32>) -> u32 {
    super::theme_custom::primary_hover_rgb(dark, custom)
}

/// Pressed fill of a primary button: one step darker than its hover fill
/// (NSH presses by opacity; the CPUI button widget takes a solid color).
pub fn primary_active_rgb(dark: bool, custom: Option<u32>) -> u32 {
    blend_rgb(primary_hover_rgb(dark, custom), 0x000000, 0.08)
}

/// Pressed fill of a danger button, one step darker than its hover fill.
pub fn danger_active_rgb() -> u32 {
    blend_rgb(DANGER_FILL_HOVER.dark, 0x000000, 0.08)
}

pub fn selected_fill_rgb(dark: bool, custom: Option<u32>) -> u32 {
    match custom {
        Some(rgb) => {
            if dark {
                blend_rgb(SURFACE.dark, rgb, 0.16)
            } else {
                blend_rgb(SURFACE.light, rgb, 0.10)
            }
        }
        None => SELECTED_FILL_DEFAULT.pick(dark),
    }
}

pub fn selected_edge_rgb(dark: bool, custom: Option<u32>) -> u32 {
    match custom {
        Some(rgb) => {
            if dark {
                blend_rgb(SURFACE.dark, rgb, 0.36)
            } else {
                blend_rgb(SURFACE.light, rgb, 0.30)
            }
        }
        None => SELECTED_EDGE_DEFAULT.pick(dark),
    }
}

// Type scale. Five steps tuned for compact desktop hierarchy.
pub const TEXT_CAPTION: f32 = 11.5;
pub const TEXT_SMALL: f32 = 12.5;
pub const TEXT_BODY: f32 = 13.5;
pub const TEXT_TITLE: f32 = 15.0;
pub const TEXT_PAGE: f32 = 20.0;

// Radius gradient (delegated to `theme_custom`).
pub const CHIP_RADIUS: f32 = super::theme_custom::CHIP_RADIUS;
pub const CONTROL_RADIUS: f32 = super::theme_custom::CONTROL_RADIUS;
pub const SUBCARD_RADIUS: f32 = super::theme_custom::SUBCARD_RADIUS;
pub const CARD_RADIUS: f32 = super::theme_custom::CARD_RADIUS;
pub const PILL_RADIUS: f32 = super::theme_custom::PILL_RADIUS;

// Control metrics.
pub const BTN_H: f32 = 32.0;
/// Fixed NSH settings-row dropdown width (`.w(px(160.))`), so a column of
/// dropdowns aligns instead of shrinking to the selected label.
pub const DROPDOWN_WIDTH: f32 = 160.0;
pub const DISABLED_OPACITY: f32 = 0.5;
pub const PRESSED_OPACITY: f32 = 0.82;

// Window geometry and responsive breakpoints.
pub const MIN_WINDOW_WIDTH: f32 = 740.0;
pub const MIN_WINDOW_HEIGHT: f32 = 520.0;
pub const TITLE_BAR_HEIGHT: f32 = 40.0;
pub const SIDEBAR_WIDTH: f32 = 176.0;
pub const SIDEBAR_COLLAPSED_WIDTH: f32 = 66.0;
/// Below this window width the sidebar folds to icons.
pub const NARROW_WINDOW: f32 = 860.0;
pub const CONTENT_MAX_WIDTH: f32 = 1160.0;
pub const SETTINGS_MAX_W: f32 = 750.0;

/// Maximum logical size of the advanced DNS/TUN dialog.
pub const NETWORK_DIALOG_WIDTH: f32 = 520.0;
pub const NETWORK_DIALOG_HEIGHT: f32 = 596.0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blend_endpoints_and_midpoint() {
        assert_eq!(blend_rgb(0x000000, 0xffffff, 0.0), 0x000000);
        assert_eq!(blend_rgb(0x000000, 0xffffff, 1.0), 0xffffff);
        assert_eq!(blend_rgb(0x000000, 0xffffff, 0.5), 0x808080);
        assert_eq!(blend_rgb(0x123456, 0xffffff, 2.0), 0xffffff);
    }

    #[test]
    fn accent_defaults_match_shared_tones() {
        assert_eq!(accent_rgb(false, None), ACCENT_DEFAULT.light);
        assert_eq!(accent_rgb(true, None), ACCENT_DEFAULT.dark);
        assert_eq!(primary_fill_rgb(false, None), PRIMARY_FILL_DEFAULT.light);
        assert_eq!(accent_rgb(false, Some(0x00bcdf)), 0x00bcdf);
        assert_eq!(selected_fill_rgb(false, None), SELECTED_FILL_DEFAULT.light);
    }

    #[test]
    fn geometry_is_ordered() {
        const {
            assert!(SIDEBAR_COLLAPSED_WIDTH < SIDEBAR_WIDTH);
            assert!(MIN_WINDOW_WIDTH < NARROW_WINDOW);
            assert!(CONTENT_MAX_WIDTH > SETTINGS_MAX_W);
        }
    }
}
