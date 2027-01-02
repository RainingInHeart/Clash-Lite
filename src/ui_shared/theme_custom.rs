//! Fork-owned warm paper & terracotta design tokens (拾则 / app-rule-picker
//! palette) shared by both the NSH (`ui`) and CPUI (`ui_cpui`) frontends.
//! Keeping every palette override, radius token, derived accent blender,
//! status button tuple, and custom SVG export here isolates upstream syncs
//! from recurring token merge conflicts.

use super::tokens::{self, Tone, blend_rgb};

// --- Core surface, hairline, and ink hierarchy ----------------------------
pub const RAIL: Tone = Tone::new(0x171614, 0xf0eee6);
pub const BACKDROP: Tone = Tone::new(0x1f1e1d, 0xfaf9f5);
pub const SURFACE: Tone = Tone::new(0x2a2927, 0xffffff);
pub const SURFACE_ALT: Tone = Tone::new(0x312f2c, 0xf3f1ea);
pub const CONTROL: Tone = Tone::new(0x242320, 0xffffff);
pub const EDGE: Tone = Tone::new(0x35332f, 0xe4e1d8);
/// Slightly firmer hairline for interactive controls, inputs, and buttons.
pub const EDGE_STRONG: Tone = Tone::new(0x4a4843, 0xd3cfc4);
pub const INK: Tone = Tone::new(0xf6f4ee, 0x1a1917);
pub const MUTED: Tone = Tone::new(0xb9b6ac, 0x615e56);

// --- Semantic tones -------------------------------------------------------
pub const UPLOAD_TINT: Tone = Tone::new(0x74b5a9, 0x266c62);
pub const MINT: Tone = Tone::new(0x5ec99a, 0x167855);
pub const MINT_SOFT: Tone = Tone::new(0x1b2e26, 0xe9f5ef);
pub const MINT_SOFT_HOVER: Tone = Tone::new(0x22382f, 0xdbede4);
pub const WARN: Tone = Tone::new(0xe8b65c, 0x9c620b);
pub const WARN_SOFT: Tone = Tone::new(0x332c20, 0xfbf4e4);
pub const DANGER: Tone = Tone::new(0xffa08d, 0xa3301f);
pub const DANGER_SOFT: Tone = Tone::new(0x3a2522, 0xfbeae7);
pub const DANGER_SOFT_HOVER: Tone = Tone::new(0x4b2e2a, 0xf7dcd7);
pub const DANGER_FILL: Tone = Tone::new(0xb84231, 0xa3301f);
pub const DANGER_FILL_HOVER: Tone = Tone::new(0xa23627, 0x8e2819);
pub const SAVE_SUCCESS: Tone = Tone::fixed(0x167855);

// --- Opaque warm-tinted interactive washes (pre-composited for crisp text) -
/// Subtle warm wash (~5% tint) for hovers on cards and control surfaces.
pub const HOVER_FILL: Tone = Tone::new(0x34312d, 0xf2eee7);
/// Subtle warm wash (~6% tint) for hover states on the darker sidebar rail.
pub const RAIL_HOVER: Tone = Tone::new(0x24221e, 0xe8e3d9);
/// Stronger warm wash (~10% tint) for active nav pills, pressed states, and
/// segmented control tracks.
pub const PRESS_FILL: Tone = Tone::new(0x3d3933, 0xeae5db);

// --- Inverted high-contrast actions ---------------------------------------
pub const INVERSE_FILL: Tone = Tone::new(0xf0eee6, 0x242320);
pub const INVERSE_FILL_HOVER: Tone = Tone::new(0xe2dfd5, 0x363430);
pub const INVERSE_EDGE: Tone = Tone::new(0xd3cfc4, 0x1a1917);
pub const INVERSE_FG: Tone = Tone::new(0x171614, 0xfaf9f5);

// --- Foreground on filled controls ----------------------------------------
/// Foreground on terracotta primary fill: dark ink on bright dark-mode
/// terracotta (`#d97757`), white on deeper light-mode terracotta (`#b04e2d`).
pub const ON_PRIMARY: Tone = Tone::new(0x171614, 0xffffff);
/// Pure white foreground for elements that stay white in both schemes
/// (toggle thumbs, danger buttons, close button hover, saved confirm state).
pub const ON_FILLED_WHITE: u32 = 0xffffff;

// --- Toggle track off-state pieces ----------------------------------------
pub const TOGGLE_TRACK_OFF: Tone = Tone::new(0x3e3c38, 0xd3cfc4);
pub const TOGGLE_TRACK_OFF_EDGE: Tone = Tone::new(0x4a4843, 0xc3beb3);
pub const TOGGLE_GRIP: Tone = Tone::new(0x9e9a90, 0xb8b3a8);
pub const TOGGLE_RING: Tone = Tone::new(0x87837a, 0x88847a);

// --- Default terracotta accent & derived fills ----------------------------
pub const ACCENT_DEFAULT: Tone = Tone::new(0xe88c69, 0xbd5635);
pub const PRIMARY_FILL_DEFAULT: Tone = Tone::new(0xd97757, 0xb04e2d);
pub const PRIMARY_FILL_HOVER_DEFAULT: Tone = Tone::new(0xc66e51, 0xb75f41);
pub const SELECTED_FILL_DEFAULT: Tone = Tone::new(0x2d241d, 0xf6ece4);
pub const SELECTED_EDGE_DEFAULT: Tone = Tone::new(0x5a4236, 0xe8cfc0);
pub const SELECTED_HOVER_DEFAULT: Tone = Tone::new(0x3a2e25, 0xefe0d4);
pub const ACTIVE_CARD_EDGE_DEFAULT: Tone = Tone::new(0x8a5842, 0xdba891);

// --- Shared component surfaces & modal scrim ------------------------------
/// Raised thumb fill inside warm-paper segmented controls.
pub const SEGMENT_THUMB: Tone = Tone::new(0x4a4843, 0xffffff);
/// Subtle track behind progress / quota / speed bars.
pub const PROGRESS_TRACK: Tone = PRESS_FILL;
/// Muted warm-stone fill for inactive subscription quota bars.
pub const PROGRESS_MUTED_FILL: Tone = Tone::new(0x8a857b, 0xa8a398);
/// Secondary action button fill inside subscription cards.
pub const CARD_ACTION_FILL: Tone = Tone::new(0x312f2c, 0xf6f4ee);
/// Warm charcoal modal scrim.
pub const SCRIM_RGB: u32 = 0x141413;
pub const SCRIM_RGBA: u32 = 0x1414_1358;
pub const SCRIM_ALPHA: f32 = 0.35;

// --- Site probe tile warm accents (token-only, zero DOM churn) ------------
pub const PROBE_FAIL_EDGE: Tone = Tone::new(0x6e4139, 0xe8c5be);
pub const PROBE_REFUSED_EDGE: Tone = Tone::new(0x665031, 0xe8d5b0);
pub const PROBE_LIP_BG: Tone = Tone::new(0x23211e, 0xe8e4da);
pub const PROBE_LIP_EDGE: Tone = Tone::new(0x2e2c28, 0xdcd7cb);

// --- Radius scale (拾则 crisp 4/6/8/10px hierarchy) ------------------------
pub const CHIP_RADIUS: f32 = 4.0;
pub const CONTROL_RADIUS: f32 = 6.0;
pub const SUBCARD_RADIUS: f32 = 8.0;
pub const CARD_RADIUS: f32 = 10.0;
pub const PILL_RADIUS: f32 = 999.0;

// --- Fork repository links (shared by NSH & CPUI About pages) -------------
pub const SOURCE_URL: &str = env!("CARGO_PKG_REPOSITORY");
pub const RELEASES_URL: &str = concat!(env!("CARGO_PKG_REPOSITORY"), "/releases");

// --- Fork-owned artwork (leaves upstream assets/settings/*.svg untouched) -
pub const THEME_LIGHT_SVG: &str = include_str!("../../assets/custom/theme-light.svg");
pub const THEME_DARK_SVG: &str = include_str!("../../assets/custom/theme-dark.svg");
pub const THEME_SYSTEM_SVG: &str = include_str!("../../assets/custom/theme-system.svg");
pub const ABOUT_SCENE_LIGHT: &str = include_str!("../../assets/custom/about-scene-light.svg");
pub const ABOUT_SCENE_DARK: &str = include_str!("../../assets/custom/about-scene-dark.svg");

/// Hover shade of `primary_fill`, mixed 10% toward the warm paper backdrop.
pub fn primary_hover_rgb(dark: bool, custom: Option<u32>) -> u32 {
    match custom {
        Some(rgb) => {
            let rgb = rgb & 0x00ff_ffff;
            if dark {
                blend_rgb(blend_rgb(rgb, 0xffffff, 0.08), BACKDROP.dark, 0.10)
            } else {
                blend_rgb(rgb, BACKDROP.light, 0.10)
            }
        }
        None => PRIMARY_FILL_HOVER_DEFAULT.pick(dark),
    }
}

/// Active subscription card border color blended against warm surfaces.
pub fn active_card_edge_rgb(dark: bool, custom: Option<u32>) -> u32 {
    match custom {
        Some(rgb) => {
            let rgb = rgb & 0x00ff_ffff;
            if dark {
                blend_rgb(SURFACE.dark, rgb, 0.45)
            } else {
                blend_rgb(SURFACE.light, rgb, 0.48)
            }
        }
        None => ACTIVE_CARD_EDGE_DEFAULT.pick(dark),
    }
}

/// Hover fill on an already-selected node card or list row.
pub fn selected_hover_rgb(dark: bool, custom: Option<u32>) -> u32 {
    match custom {
        Some(rgb) => {
            let rgb = rgb & 0x00ff_ffff;
            if dark {
                blend_rgb(SURFACE.dark, rgb, 0.24)
            } else {
                blend_rgb(SURFACE.light, rgb, 0.16)
            }
        }
        None => SELECTED_HOVER_DEFAULT.pick(dark),
    }
}

/// Warm-paper palette for the Home empty-state sleeping cat illustration.
pub const fn sleeping_cat_colors(
    is_dark: bool,
) -> (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
) {
    if is_dark {
        ("#b9b6ac", "#9b8c7c", "#2a2927", "#38342e", "#35332f")
    } else {
        ("#7d6b5d", "#9e8876", "#ffffff", "#efe5d9", "#e4e1d8")
    }
}

/// Engine-agnostic visual kind for the Settings → About update button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckButtonKind {
    Idle,
    Checking,
    UpToDate,
    Available,
    Downloading,
    Verifying,
    Ready,
    Error,
}

/// Resolved light/dark tones for one About update-check button state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CheckButtonTones {
    pub bg: Tone,
    pub hover_bg: Tone,
    pub border: Tone,
    pub border_alpha: u8,
    pub fg: Tone,
}

pub fn check_button_tones(kind: CheckButtonKind, custom: Option<u32>) -> CheckButtonTones {
    let fill = Tone::new(
        tokens::primary_fill_rgb(true, custom),
        tokens::primary_fill_rgb(false, custom),
    );
    let hover = Tone::new(
        primary_hover_rgb(true, custom),
        primary_hover_rgb(false, custom),
    );
    let sel_bg = Tone::new(
        tokens::selected_fill_rgb(true, custom),
        tokens::selected_fill_rgb(false, custom),
    );
    let sel_edge = Tone::new(
        tokens::selected_edge_rgb(true, custom),
        tokens::selected_edge_rgb(false, custom),
    );
    let acc = Tone::new(
        tokens::accent_rgb(true, custom),
        tokens::accent_rgb(false, custom),
    );
    match kind {
        CheckButtonKind::Idle | CheckButtonKind::Available => CheckButtonTones {
            bg: fill,
            hover_bg: hover,
            border: fill,
            border_alpha: 255,
            fg: ON_PRIMARY,
        },
        CheckButtonKind::Checking | CheckButtonKind::Verifying => CheckButtonTones {
            bg: sel_bg,
            hover_bg: sel_bg,
            border: sel_edge,
            border_alpha: 255,
            fg: acc,
        },
        CheckButtonKind::Downloading => CheckButtonTones {
            bg: sel_bg,
            hover_bg: PRESS_FILL,
            border: sel_edge,
            border_alpha: 255,
            fg: acc,
        },
        CheckButtonKind::UpToDate => CheckButtonTones {
            bg: MINT_SOFT,
            hover_bg: MINT_SOFT,
            border: MINT,
            border_alpha: 64,
            fg: MINT,
        },
        CheckButtonKind::Ready => CheckButtonTones {
            bg: MINT_SOFT,
            hover_bg: MINT_SOFT_HOVER,
            border: MINT,
            border_alpha: 64,
            fg: MINT,
        },
        CheckButtonKind::Error => CheckButtonTones {
            bg: DANGER_SOFT,
            hover_bg: DANGER_SOFT_HOVER,
            border: DANGER,
            border_alpha: 64,
            fg: DANGER,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terracotta_palette_and_radii_are_ordered() {
        assert_eq!(RAIL, Tone::new(0x171614, 0xf0eee6));
        assert_eq!(BACKDROP, Tone::new(0x1f1e1d, 0xfaf9f5));
        assert_eq!(SURFACE, Tone::new(0x2a2927, 0xffffff));
        assert_eq!(ACCENT_DEFAULT, Tone::new(0xe88c69, 0xbd5635));
        assert_eq!(PRIMARY_FILL_DEFAULT, Tone::new(0xd97757, 0xb04e2d));
        assert_eq!(ON_PRIMARY, Tone::new(0x171614, 0xffffff));
        assert_eq!(ON_FILLED_WHITE, 0xffffff);
        const {
            assert!(CHIP_RADIUS < CONTROL_RADIUS);
            assert!(CONTROL_RADIUS < SUBCARD_RADIUS);
            assert!(SUBCARD_RADIUS < CARD_RADIUS);
            assert!(CARD_RADIUS < PILL_RADIUS);
        }
    }

    #[test]
    fn custom_svgs_carry_theme_placeholders_and_warm_about_scenes() {
        for svg in [THEME_LIGHT_SVG, THEME_DARK_SVG, THEME_SYSTEM_SVG] {
            assert!(svg.contains("#589dff"));
            assert!(svg.contains("#faf9f5") || svg.contains("#1f1e1d"));
        }
        for scene in [ABOUT_SCENE_LIGHT, ABOUT_SCENE_DARK] {
            assert!(scene.contains("<svg"));
            assert!(!scene.contains("#145ccc"));
            assert!(!scene.contains("#3283ef"));
            assert!(!scene.contains("#2562a9"));
            assert!(!scene.contains("#6ab5ff"));
        }
    }

    #[test]
    fn check_button_tones_cover_every_visual_state() {
        let idle = check_button_tones(CheckButtonKind::Idle, None);
        assert_eq!(idle.bg, PRIMARY_FILL_DEFAULT);
        assert_eq!(idle.hover_bg, PRIMARY_FILL_HOVER_DEFAULT);
        assert_eq!(idle.fg, ON_PRIMARY);
        let checking = check_button_tones(CheckButtonKind::Checking, None);
        assert_eq!(checking.bg, SELECTED_FILL_DEFAULT);
        assert_eq!(checking.fg, ACCENT_DEFAULT);
        let downloading = check_button_tones(CheckButtonKind::Downloading, None);
        assert_eq!(downloading.hover_bg, PRESS_FILL);
        let ready = check_button_tones(CheckButtonKind::Ready, None);
        assert_eq!(ready.bg, MINT_SOFT);
        assert_eq!(ready.border_alpha, 64);
        let err = check_button_tones(CheckButtonKind::Error, None);
        assert_eq!(err.bg, DANGER_SOFT);
        assert_eq!(err.fg, DANGER);
    }
}
