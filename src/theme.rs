use rune::{Color, El, Icon, TextStyle, el, oklch, oklcha, row, text};
use rune::tok::motion;
use serde::{Deserialize, Serialize};

use crate::state::AgentActivity;

/// Visual surface skins for Cove.
/// - `PureVoid`, `PrecisionStudio`, and `DotMatrix` render via Win32 CPU layering (~9 MB RAM).
/// - `LiquidGlass` uses Rune's real-time GPU `backdrop_blur`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemePreset {
    /// Option 1: Alcove-inspired Pure Void (`#000000`, cardless floating content, CPU ~9 MB).
    #[default]
    #[serde(alias = "OledBlack")]
    PureVoid,
    /// Option 4: Linear/Raycast Precision Studio (hairline top-lit depth, tabular telemetry, CPU ~9 MB).
    #[serde(alias = "MidnightSlate")]
    PrecisionStudio,
    /// Option 3: Nothing OS / TE Dot-Matrix Cyber (crisp hardware grid, #FF2E2E accent, CPU ~9 MB).
    DotMatrix,
    /// Option 2: iOS Liquid Specular Glass (smoked frosted GPU blur + double-bevel catchlight rim).
    #[serde(alias = "FrostedGlass")]
    LiquidGlass,
}

impl ThemePreset {
    #[allow(dead_code)]
    pub const ALL: [ThemePreset; 4] = [
        Self::PureVoid,
        Self::PrecisionStudio,
        Self::DotMatrix,
        Self::LiquidGlass,
    ];

    /// Compact pill/quick-menu label.
    pub fn label(self) -> &'static str {
        match self {
            Self::PureVoid => "Void",
            Self::PrecisionStudio => "Studio",
            Self::DotMatrix => "Matrix",
            Self::LiquidGlass => "Glass",
        }
    }

    /// Full marketing name shown in Settings -> Appearance.
    pub fn display_name(self) -> &'static str {
        match self {
            Self::PureVoid => "Pure Void",
            Self::PrecisionStudio => "Precision Studio",
            Self::DotMatrix => "Dot-Matrix",
            Self::LiquidGlass => "Liquid Glass",
        }
    }

    pub fn subtitle(self) -> &'static str {
        match self {
            Self::PureVoid => "Cardless #000000 void + radial bloom",
            Self::PrecisionStudio => "Top-lit hairlines + Linear slate depth",
            Self::DotMatrix => "Hardware grid + VU bars + #FF2E2E",
            Self::LiquidGlass => "Smoked frosted blur + specular catchlight",
        }
    }

    pub fn badge(self) -> &'static str {
        match self {
            Self::LiquidGlass => "GPU Blur",
            _ => "CPU ~9 MB",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::PureVoid => Self::PrecisionStudio,
            Self::PrecisionStudio => Self::DotMatrix,
            Self::DotMatrix => Self::LiquidGlass,
            Self::LiquidGlass => Self::PureVoid,
        }
    }

    #[allow(dead_code)]
    pub fn is_cardless(self) -> bool {
        matches!(self, Self::PureVoid)
    }

    pub fn is_dot_matrix(self) -> bool {
        matches!(self, Self::DotMatrix)
    }

    pub fn uses_gpu(self) -> bool {
        matches!(self, Self::LiquidGlass)
    }
}

#[derive(Clone, Copy)]
pub struct SurfaceTokens {
    pub preset: ThemePreset,
    pub fill: Color,
    pub fill_bottom: Option<Color>,
    pub card: Color,
    pub card_hover: Color,
    pub card_border: Color,
    pub chip: Color,
    pub chip_hover: Color,
    pub divider: Color,
    pub rim_top: Color,
    pub rim_bottom: Color,
    pub corner_radius_mul: f32,
    #[allow(dead_code)]
    pub blur_sigma: f32,
    pub accent_primary: Color,
    pub cardless: bool,
    pub dot_matrix_bars: bool,
}

pub fn surface_tokens(preset: ThemePreset, is_notch: bool) -> SurfaceTokens {
    match preset {
        ThemePreset::PureVoid => SurfaceTokens {
            preset,
            fill: if is_notch {
                NOTCH_BG
            } else {
                Color { r: 0.008, g: 0.009, b: 0.012, a: 0.99 }
            },
            fill_bottom: None,
            card: Color::TRANSPARENT,
            card_hover: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.055 },
            card_border: Color::TRANSPARENT,
            chip: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.085 },
            chip_hover: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.16 },
            divider: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.065 },
            rim_top: if is_notch {
                Color::TRANSPARENT
            } else {
                Color { r: 1.0, g: 1.0, b: 1.0, a: 0.14 }
            },
            rim_bottom: if is_notch { RIM_NOTCH_BOTTOM } else { RIM_BOTTOM },
            corner_radius_mul: 1.0,
            blur_sigma: 0.0,
            accent_primary: accent_cyan(),
            cardless: true,
            dot_matrix_bars: false,
        },
        ThemePreset::PrecisionStudio => SurfaceTokens {
            preset,
            fill: srgb(20, 22, 29, 0.99),          // #14161D
            fill_bottom: Some(srgb(9, 10, 14, 0.995)), // #090A0E
            card: srgb(25, 28, 37, 0.96),          // #191C25
            card_hover: srgb(34, 38, 50, 0.98),
            card_border: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.095 },
            chip: srgb(36, 40, 52, 0.95),
            chip_hover: srgb(48, 53, 68, 0.98),
            divider: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.075 },
            rim_top: if is_notch {
                Color::TRANSPARENT
            } else {
                Color { r: 1.0, g: 1.0, b: 1.0, a: 0.24 }
            },
            rim_bottom: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.05 },
            corner_radius_mul: 0.82,
            blur_sigma: 0.0,
            accent_primary: accent_cyan(),
            cardless: false,
            dot_matrix_bars: false,
        },
        ThemePreset::DotMatrix => SurfaceTokens {
            preset,
            fill: srgb(10, 11, 13, 0.995),         // #0A0B0D matte jet-black
            fill_bottom: None,
            card: srgb(19, 20, 23, 0.99),          // #131417
            card_hover: srgb(30, 31, 36, 0.99),
            card_border: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.14 },
            chip: srgb(32, 34, 38, 0.96),
            chip_hover: srgb(48, 50, 56, 0.98),
            divider: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.13 },
            rim_top: if is_notch {
                Color::TRANSPARENT
            } else {
                Color { r: 1.0, g: 1.0, b: 1.0, a: 0.26 }
            },
            rim_bottom: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.14 },
            corner_radius_mul: 0.62,
            blur_sigma: 0.0,
            accent_primary: accent_vermilion(),
            cardless: false,
            dot_matrix_bars: true,
        },
        ThemePreset::LiquidGlass => SurfaceTokens {
            preset,
            fill: srgb(14, 18, 28, 0.56),
            fill_bottom: Some(srgb(8, 11, 20, 0.62)),
            card: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.085 },
            card_hover: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.145 },
            card_border: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.22 },
            chip: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.14 },
            chip_hover: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.24 },
            divider: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.12 },
            rim_top: if is_notch {
                Color::TRANSPARENT
            } else {
                Color { r: 1.0, g: 1.0, b: 1.0, a: 0.38 }
            },
            rim_bottom: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.09 },
            corner_radius_mul: 1.04,
            blur_sigma: 20.0,
            accent_primary: accent_cyan(),
            cardless: false,
            dot_matrix_bars: false,
        },
    }
}

/// Multiplies a color's existing alpha by `factor` (unlike `Color::alpha`, which replaces it).
pub fn scale_alpha(c: Color, factor: f32) -> Color {
    Color { r: c.r, g: c.g, b: c.b, a: (c.a * factor).clamp(0.0, 1.0) }
}

/// Returns crisp dark ink on bright fills and light ink on dark fills (linear-light luminance).
pub fn on_fill_ink(fill: Color) -> Color {
    let lum = 0.2126 * fill.r + 0.7152 * fill.g + 0.0722 * fill.b;
    if lum >= 0.20 {
        Color { r: 0.01, g: 0.01, b: 0.015, a: 0.94 }
    } else {
        TEXT_PRIMARY
    }
}

/// Tactile Linear/Raycast-style beveled keycap pill (`Alt`, `Shift`, `Y`).
pub fn keycap(label: &'static str, accent: Option<Color>) -> El {
    let border = accent
        .map(|c| c.alpha(0.35))
        .unwrap_or(Color { r: 1.0, g: 1.0, b: 1.0, a: 0.18 });
    let fg = accent.unwrap_or(TEXT_SECONDARY);
    el().h(17.0)
        .px(5.0)
        .radius(4.5)
        .fill(Color { r: 1.0, g: 1.0, b: 1.0, a: 0.08 })
        .border_sides([1.0, 1.0, 2.0, 1.0], border)
        .center()
        .child(text(label).font(font_keycap()).color(fg))
}

/// Shared progress/level bar rendering smooth luminous bars normally and segmented VU ticks in Dot-Matrix.
pub fn metric_bar(width: f32, height: f32, ratio: f32, color: Color, tok: &SurfaceTokens) -> El {
    let clamped = ratio.clamp(0.0, 1.0);
    if tok.dot_matrix_bars {
        let segs = ((width / 7.5).floor() as usize).clamp(8, 28);
        let filled = ((clamped * segs as f32).round() as usize).min(segs);
        let seg_w = ((width - (segs.saturating_sub(1) as f32 * 2.5)) / segs as f32).max(2.0);
        let mut r = row().w(width).h(height.max(6.0)).gap(2.5).items_center();
        for i in 0..segs {
            let active = i < filled;
            r = r.child(
                el().w(seg_w)
                    .h_full()
                    .radius(1.5)
                    .fill(if active { color } else { tok.chip }),
            );
        }
        r
    } else {
        let r_corner = height * 0.5;
        el().w(width)
            .h(height)
            .radius(r_corner)
            .fill(tok.chip)
            .clip_rounded(r_corner)
            .child(
                el().w(width * clamped)
                    .h_full()
                    .radius(r_corner)
                    .fill(color),
            )
    }
}

/// Converts 8-bit sRGB channels into Rune's linear-light `Color`.
pub fn srgb(r: u8, g: u8, b: u8, a: f32) -> Color {
    let to_lin = |c: u8| {
        let u = c as f32 / 255.0;
        if u <= 0.04045 {
            u / 12.92
        } else {
            ((u + 0.055) / 1.055).powf(2.4)
        }
    };
    Color { r: to_lin(r), g: to_lin(g), b: to_lin(b), a }
}

/// Pure pitch-black `#000000` for the Docked Hardware Notch.
pub const NOTCH_BG: Color = Color { r: 0.0, g: 0.0, b: 0.0, a: 1.0 };
/// Deep obsidian cards (linear-light equivalents of `#171920` and `#232631`).
pub const CARD_BG: Color = Color { r: 0.0085, g: 0.0096, b: 0.0145, a: 0.98 };
pub const CHIP_BG: Color = Color { r: 0.0175, g: 0.0195, b: 0.0295, a: 0.95 };
pub const RIM_NOTCH_BOTTOM: Color = Color { r: 1.0, g: 1.0, b: 1.0, a: 0.085 };
pub const RIM_BOTTOM: Color = Color { r: 1.0, g: 1.0, b: 1.0, a: 0.04 };
pub const SHADOW: Color = Color { r: 0.0, g: 0.0, b: 0.0, a: 0.62 };

pub const TEXT_PRIMARY: Color = Color { r: 0.96, g: 0.97, b: 0.99, a: 1.0 };
pub const TEXT_SECONDARY: Color = Color { r: 0.64, g: 0.68, b: 0.76, a: 1.0 };
pub const TEXT_MUTED: Color = Color { r: 0.44, g: 0.48, b: 0.56, a: 1.0 };

pub fn accent_cyan() -> Color { oklch(0.76, 0.14, 210.0) }
pub fn accent_violet() -> Color { oklch(0.72, 0.18, 285.0) }
pub fn accent_emerald() -> Color { oklch(0.74, 0.17, 152.0) }
pub fn accent_amber() -> Color { oklch(0.78, 0.16, 75.0) }
pub fn accent_rose() -> Color { oklch(0.66, 0.21, 18.0) }
/// Nothing OS / Teenage Engineering industrial vermilion (`#FF2E2E`).
pub fn accent_vermilion() -> Color { srgb(255, 46, 46, 1.0) }
pub fn subtle_border() -> Color { oklcha(0.95, 0.01, 250.0, 0.10) }

pub fn spring_morph() -> rune::Spring { motion::MORPH }
pub fn spring_settle() -> rune::Spring { motion::SETTLE }

pub fn activity_color(activity: AgentActivity) -> Color {
    match activity {
        AgentActivity::Idle => TEXT_MUTED,
        AgentActivity::Thinking => accent_violet(),
        AgentActivity::Reading => accent_cyan(),
        AgentActivity::Editing => accent_amber(),
        AgentActivity::Running => accent_emerald(),
        AgentActivity::WaitingApproval => accent_amber(),
        AgentActivity::Done => accent_emerald(),
        AgentActivity::Error => accent_rose(),
    }
}

pub fn font_title() -> TextStyle { TextStyle::new(13.0, 650.0) }
pub fn font_body() -> TextStyle { TextStyle::new(11.5, 500.0) }
pub fn font_caption() -> TextStyle { TextStyle::new(10.0, 550.0) }
pub fn font_keycap() -> TextStyle { TextStyle::new(9.0, 650.0).features("'tnum' 1") }
pub fn font_mono() -> TextStyle { TextStyle::new(11.0, 500.0).features("'tnum' 1") }
pub fn font_timer() -> TextStyle { TextStyle::new(22.0, 700.0).features("'tnum' 1").lh(24.0) }

/// Concave top-left ear fillet for the Docked Hardware Notch (`14×14` viewBox).
pub static ICON_NOTCH_EAR_LEFT: Icon = Icon {
    name: "notch-ear-left",
    view: 14.0,
    body: r#"<path d="M 0 0 L 14 0 L 14 14 C 14 6.268 7.732 0 0 0 Z" fill="currentColor"/>"#,
};

/// Concave top-right ear fillet for the Docked Hardware Notch (`14×14` viewBox).
pub static ICON_NOTCH_EAR_RIGHT: Icon = Icon {
    name: "notch-ear-right",
    view: 14.0,
    body: r#"<path d="M 0 0 L 14 0 C 6.268 0 0 6.268 0 14 Z" fill="currentColor"/>"#,
};

pub static ICON_ROBO: Icon = Icon {
    name: "robo",
    view: 24.0,
    body: r#"
        <rect x="4" y="6" width="16" height="13" rx="5" fill="none" stroke="currentColor" stroke-width="2"/>
        <line x1="12" y1="2.5" x2="12" y2="6" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>
        <circle cx="9.2" cy="12.5" r="1.5" fill="currentColor"/>
        <circle cx="14.8" cy="12.5" r="1.5" fill="currentColor"/>
    "#,
};

pub static ICON_MIC: Icon = Icon {
    name: "mic",
    view: 24.0,
    body: r#"<rect x="9" y="3" width="6" height="11" rx="3" fill="currentColor"/><path d="M5 11a7 7 0 0 0 14 0M12 18v3M9 21h6" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>"#,
};

pub static ICON_MIC_OFF: Icon = Icon {
    name: "mic-off",
    view: 24.0,
    body: r#"<rect x="9" y="3" width="6" height="11" rx="3" fill="none" stroke="currentColor" stroke-width="2"/><path d="M5 11a7 7 0 0 0 14 0M12 18v3M4 4l16 16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>"#,
};

pub static ICON_BOLT: Icon = Icon {
    name: "bolt",
    view: 24.0,
    body: r#"<path d="M13 2L4.5 13.5h6.5L9.5 22l9-12h-6.5z" fill="currentColor"/>"#,
};

pub static ICON_FOLDER: Icon = Icon {
    name: "folder",
    view: 24.0,
    body: r#"<path d="M3 7.5A2.5 2.5 0 0 1 5.5 5H10l2 2.5h6.5A2.5 2.5 0 0 1 21 10v7.5a2.5 2.5 0 0 1-2.5 2.5h-13A2.5 2.5 0 0 1 3 17.5z" fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round"/>"#,
};

pub static ICON_PIN: Icon = Icon {
    name: "pin",
    view: 24.0,
    body: r#"<path d="M12 17v5M8 4h8l-1.5 6 2.5 2.5V14H7v-1.5L9.5 10z" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

pub static ICON_PLAY: Icon = Icon {
    name: "play",
    view: 24.0,
    body: r#"<path d="M8 5.5v13l11-6.5z" fill="currentColor"/>"#,
};

pub static ICON_PAUSE: Icon = Icon {
    name: "pause",
    view: 24.0,
    body: r#"<rect x="6.5" y="5" width="3.8" height="14" rx="1.2" fill="currentColor"/><rect x="13.7" y="5" width="3.8" height="14" rx="1.2" fill="currentColor"/>"#,
};

pub static ICON_PREV: Icon = Icon {
    name: "prev",
    view: 24.0,
    body: r#"<rect x="5" y="6" width="2.2" height="12" rx="1" fill="currentColor"/><path d="M18 6.5v11L9 12z" fill="currentColor"/>"#,
};

pub static ICON_NEXT: Icon = Icon {
    name: "next",
    view: 24.0,
    body: r#"<rect x="16.8" y="6" width="2.2" height="12" rx="1" fill="currentColor"/><path d="M6 6.5v11L15 12z" fill="currentColor"/>"#,
};

pub static ICON_MUSIC: Icon = Icon {
    name: "music",
    view: 24.0,
    body: r#"<path d="M9 18V6l11-2v12" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><circle cx="6.5" cy="18" r="2.5" fill="currentColor"/><circle cx="17.5" cy="16" r="2.5" fill="currentColor"/>"#,
};

pub static ICON_TIMER: Icon = Icon {
    name: "timer",
    view: 24.0,
    body: r#"<circle cx="12" cy="13" r="7.5" fill="none" stroke="currentColor" stroke-width="2"/><line x1="12" y1="13" x2="12" y2="9" stroke="currentColor" stroke-width="2" stroke-linecap="round"/><line x1="9.5" y1="3" x2="14.5" y2="3" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>"#,
};

pub static ICON_VOLUME: Icon = Icon {
    name: "volume",
    view: 24.0,
    body: r#"<path d="M4 9.5h4l5-4v13l-5-4H4z" fill="currentColor"/><path d="M16.5 9a4.5 4.5 0 0 1 0 6" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>"#,
};

pub static ICON_VOLUME_OFF: Icon = Icon {
    name: "volume-off",
    view: 24.0,
    body: r#"<path d="M4 9.5h4l5-4v13l-5-4H4z" fill="currentColor"/><path d="M16.5 9.5l4.5 5M21 9.5l-4.5 5" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>"#,
};

pub static ICON_CHECK: Icon = Icon {
    name: "check",
    view: 24.0,
    body: r#"<path d="M5 12.5l4.5 4.5L19 7.5" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

pub static ICON_CLOSE: Icon = Icon {
    name: "close",
    view: 24.0,
    body: r#"<path d="M6.5 6.5l11 11M17.5 6.5l-11 11" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"/>"#,
};

pub static ICON_SUN: Icon = Icon {
    name: "sun",
    view: 24.0,
    body: r#"<circle cx="12" cy="12" r="4.2" fill="currentColor"/><path d="M12 2.5v2.3M12 19.2v2.3M2.5 12h2.3M19.2 12h2.3M5.3 5.3l1.6 1.6M17.1 17.1l1.6 1.6M18.7 5.3l-1.6 1.6M6.9 17.1l-1.6 1.6" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>"#,
};

pub static ICON_MOON: Icon = Icon {
    name: "moon",
    view: 24.0,
    body: r#"<path d="M19.5 14.5A7.5 7.5 0 0 1 9.5 4.5a7.5 7.5 0 1 0 10 10z" fill="currentColor"/>"#,
};

pub static ICON_CAMERA: Icon = Icon {
    name: "camera",
    view: 24.0,
    body: r#"<rect x="3.5" y="6.5" width="17" height="12" rx="3" fill="none" stroke="currentColor" stroke-width="2"/><circle cx="12" cy="12.5" r="3" fill="none" stroke="currentColor" stroke-width="2"/><path d="M8.5 6.5l1.2-2h4.6l1.2 2" fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round"/>"#,
};

pub static ICON_WIFI: Icon = Icon {
    name: "wifi",
    view: 24.0,
    body: r#"<path d="M3.5 9.5a12.5 12.5 0 0 1 17 0M6.8 13a8 8 0 0 1 10.4 0M10.2 16.5a3.5 3.5 0 0 1 3.6 0" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"/><circle cx="12" cy="19.5" r="1.4" fill="currentColor"/>"#,
};

pub static ICON_BLUETOOTH: Icon = Icon {
    name: "bluetooth",
    view: 24.0,
    body: r#"<path d="M7 7.5l9.5 9-4.5 4V3.5l4.5 4-9.5 9" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

pub static ICON_HEADPHONES: Icon = Icon {
    name: "headphones",
    view: 24.0,
    body: r#"<path d="M4.5 14v-2a7.5 7.5 0 0 1 15 0v2" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"/><rect x="3.5" y="13" width="3.5" height="6" rx="1.6" fill="currentColor"/><rect x="17" y="13" width="3.5" height="6" rx="1.6" fill="currentColor"/>"#,
};

pub static ICON_CAPSLOCK: Icon = Icon {
    name: "capslock",
    view: 24.0,
    body: r#"<path d="M12 4.5l6.5 6.5h-4v5h-5v-5h-4z" fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round"/><line x1="7" y1="19.5" x2="17" y2="19.5" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>"#,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scale_alpha_multiplies_existing_alpha() {
        let c = Color { r: 1.0, g: 1.0, b: 1.0, a: 0.08 };
        let scaled = scale_alpha(c, 0.5);
        assert!((scaled.a - 0.04).abs() < 1e-6);
        assert_eq!(scale_alpha(c, 20.0).a, 1.0);
        assert_eq!(scale_alpha(c, -1.0).a, 0.0);
    }

    #[test]
    fn on_fill_ink_picks_high_contrast_across_all_slider_fills() {
        let dark_ink_expected = [
            Color::WHITE.alpha(0.92),
            accent_amber(),
            accent_cyan(),
            accent_vermilion(),
        ];
        for fill in dark_ink_expected {
            let ink = on_fill_ink(fill);
            assert!(ink.r < 0.05 && ink.g < 0.05 && ink.b < 0.05, "expected dark ink for {fill:?}, got {ink:?}");
        }
        let empty_track = srgb(25, 28, 37, 0.96);
        let ink = on_fill_ink(empty_track);
        assert!(ink.r > 0.9 && ink.g > 0.9 && ink.b > 0.9, "expected light ink on dark track, got {ink:?}");
    }
}
