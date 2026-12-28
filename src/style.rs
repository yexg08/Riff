//! the material of the window (how panels are cut and what shows behind them)
//!
//! a style never picks colours of its own and derives everything from the
//! palette in use so every theme works with every style

use std::borrow::Cow;
use std::sync::atomic::{AtomicBool, Ordering};

use egui::{Color32, CornerRadius, Frame, Margin, Rect, Stroke, pos2};
use serde::{Deserialize, Serialize};

use crate::i18n::{Locale, pgettext};
use crate::theme::Palette;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Style {
    /// solid panels that float over a faint light
    Islands,
    /// see through panels with a bright edge
    Glass,
    /// no panels at all over the cover of the song out of focus
    Blurred,
    /// the desktop out of focus behind the window
    Acrylic,
    /// one flat surface from edge to edge
    Classic,
}

impl Default for Style {
    /// the tests written for the flat window keep looking at it
    fn default() -> Self {
        if cfg!(test) {
            Self::Classic
        } else {
            Self::Islands
        }
    }
}

/// what the background is made from
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BackgroundSource {
    /// the cover of the song
    #[default]
    Song,
    /// three colours of the person
    Colours,
    /// a picture or a GIF of the person
    Picture,
}

/// the background of a song kept while other songs play
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HeldBackground {
    pub cover: Option<String>,
    pub colours: Vec<[u8; 3]>,
}

/// the colours a new installation offers as its own
pub const COLOURS: [[u8; 3]; 3] = [[255, 92, 77], [122, 63, 196], [38, 110, 190]];

/// whether Windows accepted the acrylic material for the window on screen
static ACRYLIC: AtomicBool = AtomicBool::new(false);

/// the background strength a new installation starts with
pub const STRENGTH: f32 = 0.6;

impl Style {
    pub const ALL: [Self; 5] = [
        Self::Islands,
        Self::Glass,
        Self::Blurred,
        Self::Acrylic,
        Self::Classic,
    ];

    pub fn label(self, locale: Locale) -> Cow<'static, str> {
        match self {
            Self::Islands => pgettext(locale, "window style", "Islands"),
            Self::Glass => pgettext(locale, "window style", "Glass"),
            Self::Blurred => pgettext(locale, "window style", "Blurred"),
            Self::Acrylic => pgettext(locale, "window style", "Acrylic"),
            Self::Classic => pgettext(locale, "window style", "Classic"),
        }
    }

    /// what can be drawn right now (solid islands when Windows has no acrylic)
    pub fn effective(self) -> Self {
        if self == Self::Acrylic && !ACRYLIC.load(Ordering::Relaxed) {
            Self::Islands
        } else {
            self
        }
    }

    pub fn see_through(self) -> bool {
        matches!(self, Self::Glass | Self::Blurred | Self::Acrylic)
    }

    /// the palette with its controls made of the same material as the panels
    pub fn dress(self, palette: Palette) -> Palette {
        if !self.see_through() {
            return palette;
        }
        let ink = |alpha: u8| {
            let [r, g, b, _] = palette.text.to_array();
            Color32::from_rgba_unmultiplied(r, g, b, alpha)
        };
        let lift = |color: Color32, amount: f32| color.lerp_to_gamma(palette.text, amount);
        let step = if palette.dark {
            [20, 34, 48, 30]
        } else {
            [16, 28, 42, 34]
        };
        Palette {
            surface: ink(step[0]),
            surface_hover: ink(step[1]),
            surface_active: ink(step[2]),
            outline: ink(step[3]),
            // greys need more light over a background that moves
            secondary: lift(palette.secondary, 0.45),
            dim: lift(palette.dim, 0.45),
            ..palette
        }
    }

    pub fn skin(self, palette: &Palette) -> Skin {
        let style = self.effective();
        let edge = |alpha: u8| {
            if palette.dark {
                Color32::from_white_alpha(alpha)
            } else {
                Color32::from_white_alpha(alpha.saturating_mul(3))
            }
        };
        let (gap, radius, panel, page, bar, edge) = match style {
            Self::Classic => (0, 0, 1.0, 1.0, 1.0, Color32::TRANSPARENT),
            Self::Islands => (8, 16, 0.93, 0.93, 0.93, palette.outline),
            Self::Glass => (10, 20, 0.44, 0.50, 0.44, edge(38)),
            Self::Blurred => (0, 0, 0.18, 0.0, 0.26, Color32::TRANSPARENT),
            Self::Acrylic => (8, 16, 0.42, 0.48, 0.42, edge(24)),
        };
        Skin {
            style,
            gap,
            radius,
            panel,
            page,
            bar,
            edge,
        }
    }
}

/// the measures and opacities one style draws the window with
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Skin {
    pub style: Style,
    /// space around each panel
    pub gap: i8,
    pub radius: u8,
    panel: f32,
    page: f32,
    bar: f32,
    edge: Color32,
}

/// which sides of a panel keep the gap
#[derive(Clone, Copy)]
pub enum Place {
    Left,
    Right,
    Page,
    Bar,
}

impl Skin {
    fn frame(&self, fill: Color32, place: Place) -> Frame {
        let gap = self.gap;
        let (left, right, bottom) = match place {
            Place::Left => (gap, 0, 0),
            Place::Right => (0, gap, 0),
            Place::Page => (gap, gap, 0),
            Place::Bar => (gap, gap, gap),
        };
        let frame = Frame::new().fill(fill);
        if gap == 0 {
            return frame;
        }
        frame
            .outer_margin(Margin {
                left,
                right,
                top: gap,
                bottom,
            })
            .corner_radius(CornerRadius::same(self.radius))
    }

    pub fn side(&self, palette: &Palette, place: Place) -> Frame {
        self.frame(palette.panel.gamma_multiply(self.panel), place)
    }

    pub fn page(&self, palette: &Palette) -> Frame {
        self.frame(palette.window.gamma_multiply(self.page), Place::Page)
    }

    pub fn bar(&self, fill: Color32) -> Frame {
        self.frame(fill.gamma_multiply(self.bar), Place::Bar)
    }

    /// what the gaps add to the height of the player bar
    pub fn bar_extra(&self) -> f32 {
        f32::from(self.gap) * 2.0
    }

    pub fn classic(&self) -> bool {
        self.style == Style::Classic
    }

    /// the light on the rim of a panel (drawn over its fill and under its content)
    pub fn rim(&self, ui: &egui::Ui, panel: Rect) {
        if self.gap == 0 {
            return;
        }
        let radius = CornerRadius::same(self.radius);
        if self.style == Style::Glass {
            let shine = Color32::from_white_alpha(if ui.visuals().dark_mode { 20 } else { 70 });
            let lit = Rect::from_min_size(panel.min, egui::vec2(panel.width(), 120.0));
            rounded_gradient(
                ui,
                panel,
                f32::from(self.radius),
                lit,
                shine,
                Color32::TRANSPARENT,
            );
        }
        ui.painter().rect_stroke(
            panel,
            radius,
            Stroke::new(1.0, self.edge),
            egui::StrokeKind::Inside,
        );
    }

    /// keeps this skin where the widgets can read it
    pub fn remember(self, ctx: &egui::Context) {
        ctx.data_mut(|data| data.insert_temp(skin_id(), self));
    }
}

fn skin_id() -> egui::Id {
    egui::Id::unique("riff-skin")
}

/// the skin of the frame being drawn
pub fn current(ctx: &egui::Context) -> Skin {
    ctx.data(|data| data.get_temp(skin_id()))
        .unwrap_or_else(|| Style::Classic.skin(&Palette::dark()))
}

/// whether controls ease between their states instead of jumping
pub fn eased(ctx: &egui::Context) -> bool {
    !current(ctx).classic()
}

/// how far a control is into a state from 0 to 1 (at once in the flat window)
pub fn ease(ctx: &egui::Context, id: egui::Id, on: bool, seconds: f32) -> f32 {
    if !eased(ctx) {
        return f32::from(u8::from(on));
    }
    let time = crate::motion::seconds(ctx, seconds);
    let raw = ctx.animate_bool_with_time(id.with("riff-ease"), on, time);
    egui::emath::easing::cubic_out(raw)
}

/// a vertical gradient over the part of `area` inside a panel with round corners
pub fn rounded_gradient(
    ui: &egui::Ui,
    panel: Rect,
    radius: f32,
    area: Rect,
    top: Color32,
    bottom: Color32,
) {
    let first = area.top().max(panel.top());
    let last = area.bottom().min(panel.bottom());
    if last <= first || area.height() <= 0.0 {
        return;
    }
    // the curve needs a line for each point and the straight part only two
    let mut lines = vec![first, last];
    let mut step = 0.0;
    while step <= radius {
        lines.push(panel.top() + step);
        lines.push(panel.bottom() - step);
        step += 1.0;
    }
    lines.retain(|y| (first..=last).contains(y));
    lines.sort_by(f32::total_cmp);
    lines.dedup();
    let mut mesh = egui::Mesh::default();
    for (index, y) in lines.iter().copied().enumerate() {
        let depth = (y - panel.top()).min(panel.bottom() - y);
        let inset = if depth < radius {
            radius - (radius * radius - (radius - depth).powi(2)).max(0.0).sqrt()
        } else {
            0.0
        };
        let color = top.lerp_to_gamma(bottom, (y - area.top()) / area.height());
        mesh.colored_vertex(pos2(panel.left() + inset, y), color);
        mesh.colored_vertex(pos2(panel.right() - inset, y), color);
        if index > 0 {
            let at = index as u32 * 2;
            mesh.add_triangle(at - 2, at - 1, at);
            mesh.add_triangle(at - 1, at + 1, at);
        }
    }
    ui.painter().add(egui::Shape::mesh(mesh));
}

/// puts the acrylic material on the window or takes it off and remembers
/// whether Windows gave it
///
/// # Safety
///
/// `window` must be a live window of the calling thread
#[cfg(windows)]
pub unsafe fn wear_acrylic(window: isize, wanted: bool, dark: bool) {
    use windows_sys::Win32::Graphics::Dwm::{
        DWMSBT_AUTO, DWMSBT_TRANSIENTWINDOW, DWMWA_SYSTEMBACKDROP_TYPE,
        DWMWA_USE_IMMERSIVE_DARK_MODE, DwmExtendFrameIntoClientArea, DwmSetWindowAttribute,
    };
    use windows_sys::Win32::UI::Controls::MARGINS;
    let set = |attribute: i32, value: i32| unsafe {
        DwmSetWindowAttribute(
            window as _,
            attribute as u32,
            (&raw const value).cast(),
            size_of::<i32>() as u32,
        ) >= 0
    };
    // the material is drawn behind the frame and has to reach the inside
    let reach = |width: i32| unsafe {
        let margins = MARGINS {
            cxLeftWidth: width,
            cxRightWidth: width,
            cyTopHeight: width,
            cyBottomHeight: width,
        };
        DwmExtendFrameIntoClientArea(window as _, &raw const margins) >= 0
    };
    let given = wanted
        && set(DWMWA_USE_IMMERSIVE_DARK_MODE, i32::from(dark))
        && set(DWMWA_SYSTEMBACKDROP_TYPE, DWMSBT_TRANSIENTWINDOW)
        && reach(-1);
    if wanted && !given {
        log::warn!("this Windows has no acrylic material and the window stays solid");
    }
    if !wanted && ACRYLIC.load(Ordering::Relaxed) {
        set(DWMWA_SYSTEMBACKDROP_TYPE, DWMSBT_AUTO);
        reach(0);
    }
    ACRYLIC.store(given, Ordering::Relaxed);
}

#[cfg(test)]
pub(crate) fn pretend_acrylic(given: bool) {
    ACRYLIC.store(given, Ordering::Relaxed);
}

/// relative luminance as the contrast rules measure it
pub fn luminance(color: Color32) -> f32 {
    let linear = egui::Rgba::from(color);
    0.2126 * linear.r() + 0.7152 * linear.g() + 0.0722 * linear.b()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_settings_file_from_before_the_styles_gets_the_default_one() {
        let old: crate::settings::Settings = serde_json::from_str(r#"{"volume":37}"#).unwrap();
        assert_eq!(old.style, Style::default());
        for style in Style::ALL {
            let text = serde_json::to_string(&style).unwrap();
            assert_eq!(serde_json::from_str::<Style>(&text).unwrap(), style);
        }
    }

    #[test]
    fn the_flat_window_keeps_its_palette_and_its_measures() {
        for palette in [Palette::dark(), Palette::light()] {
            assert_eq!(Style::Classic.dress(palette), palette);
            let skin = Style::Classic.skin(&palette);
            assert_eq!((skin.gap, skin.bar_extra()), (0, 0.0));
            assert_eq!(skin.page(&palette), Frame::new().fill(palette.window));
            assert_eq!(
                skin.side(&palette, Place::Left),
                Frame::new().fill(palette.panel)
            );
        }
    }

    /// words stay readable over the brightest and the darkest background a
    /// style can put behind them
    #[test]
    fn words_stand_out_over_every_background() {
        let contrast = |a: Color32, b: Color32| {
            let (a, b) = (luminance(a) + 0.05, luminance(b) + 0.05);
            a.max(b) / a.min(b)
        };
        for base in [Palette::dark(), Palette::light()] {
            for style in [Style::Islands, Style::Glass, Style::Blurred] {
                let palette = style.dress(base);
                let skin = style.skin(&palette);
                for strength in [0.0, 1.0] {
                    for behind in crate::ui::backdrop::extremes(style, &palette, strength) {
                        for (part, fill) in [
                            ("panel", palette.panel.gamma_multiply(skin.panel)),
                            ("page", palette.window.gamma_multiply(skin.page)),
                            ("bar", palette.panel.gamma_multiply(skin.bar)),
                        ] {
                            let ground = behind.blend(fill);
                            for (name, ink) in
                                [("text", palette.text), ("secondary", palette.secondary)]
                            {
                                let found = contrast(ink, ground);
                                assert!(
                                    found >= 4.5,
                                    "{style:?} {part} {name} dark {} at {strength}: {found:.2}",
                                    base.dark
                                );
                            }
                        }
                    }
                }
            }
        }
    }
}
