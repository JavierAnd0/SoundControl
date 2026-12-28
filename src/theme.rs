use egui::Color32;

/// Color tokens for the light and dark themes.
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub is_dark: bool,
    pub outer_bg: Color32,
    pub card_bg: Color32,
    pub card_border: Color32,
    pub control_bg: Color32,
    pub control_border: Color32,
    pub control_hover: Color32,
    pub track_bg: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,
    pub accent: Color32,
    /// Accent for icons and text on light surfaces: the fill green is 2.3:1 there, this is 4:1.
    pub accent_ink: Color32,
    pub accent_soft: Color32,
    pub accent_card_bg: Color32,
    pub accent_row_bg: Color32,
    pub mute_pink: Color32,
    pub meter_bg: Color32,
    pub meter_hatch: Color32,
    pub knob_fill: Color32,
    pub knob_border: Color32,
    pub eq_grid: Color32,
}

impl Palette {
    pub fn light() -> Self {
        Self {
            is_dark: false,
            outer_bg: Color32::from_rgb(240, 240, 240),
            card_bg: Color32::from_rgb(255, 255, 255),
            card_border: Color32::from_rgb(218, 218, 218),
            control_bg: Color32::from_rgb(232, 232, 232),
            control_border: Color32::from_rgb(214, 214, 214),
            control_hover: Color32::from_rgb(220, 220, 220),
            track_bg: Color32::from_rgb(222, 222, 222),
            text_primary: Color32::from_rgb(38, 38, 38),
            text_secondary: Color32::from_rgb(98, 98, 98),
            text_muted: Color32::from_rgb(108, 108, 108),
            accent: Color32::from_rgb(0, 181, 120),
            accent_ink: Color32::from_rgb(0, 135, 90),
            accent_soft: Color32::from_rgb(154, 224, 195),
            accent_card_bg: Color32::from_rgb(226, 247, 237),
            accent_row_bg: Color32::from_rgb(183, 233, 210),
            mute_pink: Color32::from_rgb(246, 0, 99),
            meter_bg: Color32::from_rgb(228, 228, 228),
            meter_hatch: Color32::from_rgb(196, 196, 196),
            knob_fill: Color32::from_rgb(255, 255, 255),
            knob_border: Color32::from_rgb(200, 200, 200),
            eq_grid: Color32::from_rgb(236, 236, 236),
        }
    }

    pub fn dark() -> Self {
        // Sampled from the user's reference screenshot of the dark compact panel.
        Self {
            is_dark: true,
            outer_bg: Color32::from_rgb(36, 36, 36),
            card_bg: Color32::from_rgb(44, 44, 44),
            card_border: Color32::from_rgb(58, 58, 58),
            control_bg: Color32::from_rgb(62, 62, 62),
            control_border: Color32::from_rgb(62, 62, 62), // pills have no visible outline
            control_hover: Color32::from_rgb(76, 76, 76),
            track_bg: Color32::from_rgb(62, 62, 62),
            text_primary: Color32::from_rgb(255, 255, 255),
            text_secondary: Color32::from_rgb(178, 178, 178),
            text_muted: Color32::from_rgb(150, 150, 150),
            accent: Color32::from_rgb(84, 185, 129),
            accent_ink: Color32::from_rgb(84, 185, 129),
            accent_soft: Color32::from_rgb(56, 122, 92),
            // Effect capsules and controls inside the green rack
            accent_card_bg: Color32::from_rgb(50, 63, 54),
            // Forest-green expanded channel rack
            accent_row_bg: Color32::from_rgb(64, 97, 76),
            mute_pink: Color32::from_rgb(208, 66, 102),
            meter_bg: Color32::from_rgb(62, 62, 62),
            meter_hatch: Color32::from_rgb(84, 84, 84),
            knob_fill: Color32::from_rgb(255, 255, 255),
            knob_border: Color32::from_rgb(255, 255, 255),
            eq_grid: Color32::from_rgb(64, 64, 64),
        }
    }

    /// Pills inside an effect capsule sit one step lighter than the capsule (dark mode only).
    pub fn in_capsule(self) -> Self {
        if !self.is_dark {
            return self;
        }
        Self {
            control_bg: mix(self.accent_card_bg, Color32::WHITE, 0.10),
            control_border: mix(self.accent_card_bg, Color32::WHITE, 0.10),
            control_hover: mix(self.accent_card_bg, Color32::WHITE, 0.17),
            ..self
        }
    }

    /// Controls drawn on the accent-tinted rack sit on its darker capsule tone instead of gray (dark mode only).
    pub fn in_rack(self) -> Self {
        if !self.is_dark {
            return self;
        }
        Self {
            control_bg: self.accent_card_bg,
            control_border: self.accent_card_bg,
            control_hover: mix(self.accent_card_bg, Color32::WHITE, 0.07),
            track_bg: self.accent_card_bg,
            meter_bg: self.accent_card_bg,
            // The usual grays are too faint on the tint.
            text_secondary: Color32::from_rgb(228, 228, 228),
            text_muted: Color32::from_rgb(220, 220, 220),
            ..self
        }
    }

    /// Recolor the green tokens with another accent (macOS's own colors), keeping text readable.
    pub fn with_accent(self, accent: crate::model::AccentChoice) -> Self {
        use crate::model::AccentChoice as A;
        let (light, dark) = match accent {
            // SoundControl's own color: the window takes it as a tint (`window_gradient`).
            A::Marigold | A::MatchSystem => ((232, 150, 20), (245, 172, 52)),
            A::Green => ((0, 181, 120), (84, 185, 129)),
            A::Blue => ((0, 122, 255), (10, 132, 255)),
            A::Purple => ((175, 82, 222), (191, 90, 242)),
            A::Pink => ((255, 45, 85), (255, 55, 95)),
            A::Red => ((255, 59, 48), (255, 69, 58)),
            A::Orange => ((255, 149, 0), (255, 159, 10)),
            A::Yellow => ((255, 204, 0), (255, 214, 10)),
            A::Graphite => ((142, 142, 147), (152, 152, 157)),
        };
        let (r, g, b) = if self.is_dark { dark } else { light };
        let c = Color32::from_rgb(r, g, b);
        let base = self.card_bg;
        let ink = self.readable(c);
        Self {
            accent: c,
            accent_ink: ink,
            accent_soft: mix(c, base, 0.5),
            accent_card_bg: mix(c, base, if self.is_dark { 0.86 } else { 0.88 }),
            accent_row_bg: mix(c, base, if self.is_dark { 0.68 } else { 0.70 }),
            ..self
        }
    }

    /// Icons and text in the accent: darken (light) or lighten (dark) until 4.5:1 on the cards and the window.
    fn readable(&self, mut ink: Color32) -> Color32 {
        for _ in 0..20 {
            if contrast(ink, self.card_bg).min(contrast(ink, self.outer_bg)) >= 4.5 {
                break;
            }
            ink = if self.is_dark { mix(ink, Color32::WHITE, 0.12) } else { mix(ink, Color32::BLACK, 0.12) };
        }
        ink
    }

    /// The window's background, top and bottom: the accent fades into the plain window color,
    /// so every accent tints the whole panel.
    pub fn window_gradient(&self) -> (Color32, Color32) {
        (mix(self.accent, self.outer_bg, if self.is_dark { 0.70 } else { 0.72 }), self.outer_bg)
    }

    pub fn for_mode(dark: bool) -> Self {
        if dark {
            Self::dark()
        } else {
            Self::light()
        }
    }
}

/// `t` of the way from `a` to `b`.
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()))
}

/// WCAG contrast ratio.
pub fn contrast(a: Color32, b: Color32) -> f32 {
    let lum = |c: Color32| {
        let ch = |v: u8| {
            let v = v as f32 / 255.0;
            if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * ch(c.r()) + 0.7152 * ch(c.g()) + 0.0722 * ch(c.b())
    };
    let (x, y) = (lum(a), lum(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

pub fn apply_egui_style(ctx: &egui::Context, pal: &Palette) {
    let pal = *pal;
    let dark = pal.is_dark;
    let mut visuals = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    visuals.window_fill = pal.card_bg;
    visuals.panel_fill = pal.outer_bg;
    visuals.override_text_color = Some(pal.text_primary);
    visuals.widgets.noninteractive.bg_fill = pal.control_bg;
    visuals.widgets.noninteractive.fg_stroke.color = pal.text_primary;
    visuals.widgets.inactive.bg_fill = pal.control_bg;
    visuals.widgets.inactive.weak_bg_fill = pal.control_bg;
    visuals.widgets.inactive.bg_stroke = egui::Stroke::NONE;
    visuals.widgets.inactive.fg_stroke.color = pal.text_primary;
    visuals.widgets.hovered.bg_fill = pal.control_hover;
    visuals.widgets.hovered.weak_bg_fill = pal.control_hover;
    visuals.widgets.hovered.bg_stroke = egui::Stroke::NONE;
    visuals.widgets.active.bg_fill = pal.accent;
    visuals.widgets.active.fg_stroke.color = Color32::WHITE;
    visuals.selection.bg_fill = pal.accent;
    visuals.selection.stroke = egui::Stroke::new(1.0_f32, pal.accent);
    visuals.popup_shadow = egui::Shadow {
        offset: [0, 4],
        blur: 14,
        spread: 0,
        color: Color32::from_black_alpha(if dark { 140 } else { 38 }),
    };

    let mut style = (*ctx.style()).clone();
    style.visuals = visuals;
    style.spacing.item_spacing = egui::vec2(6.0, 5.0);
    style.spacing.button_padding = egui::vec2(8.0, 4.0);
    ctx.set_style(style);
}

static BOLD_READY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Bold title font when `install_fonts` found one, else the regular font (tests, other systems).
pub fn bold(size: f32) -> egui::FontId {
    if BOLD_READY.load(std::sync::atomic::Ordering::Relaxed) {
        egui::FontId::new(size, egui::FontFamily::Name("bold".into()))
    } else {
        egui::FontId::proportional(size)
    }
}

/// macOS system type: SF for text, Helvetica Neue Bold for titles. egui's own fonts stay as fallbacks.
pub fn install_fonts(ctx: &egui::Context) {
    use egui::{FontData, FontFamily};
    use std::sync::Arc;
    let mut fonts = egui::FontDefinitions::default();
    let fallbacks = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    if let Ok(sf) = std::fs::read("/System/Library/Fonts/SFNS.ttf") {
        fonts.font_data.insert("sf".into(), Arc::new(FontData::from_owned(sf)));
        fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "sf".into());
    }
    if let Ok(hn) = std::fs::read("/System/Library/Fonts/HelveticaNeue.ttc") {
        let mut fd = FontData::from_owned(hn);
        fd.index = 1; // Helvetica Neue Bold in the collection
        fonts.font_data.insert("bold".into(), Arc::new(fd));
        let mut fam = vec!["bold".to_string()];
        fam.extend(fallbacks);
        fonts.families.insert(FontFamily::Name("bold".into()), fam);
        ctx.set_fonts(fonts);
        BOLD_READY.store(true, std::sync::atomic::Ordering::Relaxed);
    } else {
        ctx.set_fonts(fonts);
    }
}
