//! what shows behind the panels
//!
//! slanted lights in the colours of the cover (they lean as the leg of the R
//! of Riff does) or the cover itself out of focus
//! a new song crosses over to its own and nothing here asks for frames once
//! that is done

use std::sync::Arc;

use egui::{Color32, Mesh, Pos2, Rect, Shape, TextureHandle, TextureOptions, pos2};

use crate::app::App;
use crate::style::{BackgroundSource, Style, luminance};
use crate::theme::Palette;
use crate::wallpaper::Wallpaper;

/// how far a light moves sideways for each point it goes down
const LEAN: f32 = 196.0 / 180.0;
/// how long a new song takes to bring its colours
const CROSS_SECONDS: f32 = 0.9;
/// the lights drift this many radians a second while frames are drawn anyway
const DRIFT: f32 = 0.35;
/// the brightest a background gets under light words and the darkest under dark ones
const CEILING: f32 = 0.17;
const FLOOR: f32 = 0.50;
/// centre and width of each light as shares of the window and how strong it is
const LIGHTS: [(f32, f32, f32); 3] = [(0.06, 0.30, 1.0), (0.50, 0.20, 0.72), (0.92, 0.28, 0.88)];

#[derive(Clone, Default)]
struct Scene {
    lights: [Color32; 3],
    picture: Option<TextureHandle>,
}

/// what is behind the panels now and what was there before
#[derive(Default)]
pub struct Backdrop {
    shown: Scene,
    before: Scene,
    started: f64,
    last: f64,
    phase: f32,
    grain: Option<TextureHandle>,
    /// the cover the picture was made from and the theme it was toned for
    picture: Option<(String, bool)>,
    own: Option<Own>,
}

/// the picture of the person as it is on screen
struct Own {
    texture: TextureHandle,
    wallpaper: Arc<Wallpaper>,
    frame: usize,
}

#[cfg(test)]
impl Backdrop {
    /// the name `ctx` knows the grain texture by
    pub(crate) fn grain_name(&self, ctx: &egui::Context) -> Option<String> {
        let id = self.grain.as_ref()?.id();
        ctx.tex_manager()
            .read()
            .meta(id)
            .map(|meta| meta.name.clone())
    }

    /// whether a new song is still bringing its colours at `now`
    pub(crate) fn crossing(&self, now: f64) -> bool {
        now - self.started < f64::from(CROSS_SECONDS)
    }
}

/// a colour brought to where words can be read over it
fn toned(color: Color32, dark: bool) -> Color32 {
    let light = luminance(color);
    let linear = egui::Rgba::from(color);
    if dark && light > CEILING {
        let share = CEILING / light;
        return egui::Rgba::from_rgb(linear.r() * share, linear.g() * share, linear.b() * share)
            .into();
    }
    if !dark && light < FLOOR {
        let share = (FLOOR - light) / (1.0 - light);
        let up = |channel: f32| channel + (1.0 - channel) * share;
        return egui::Rgba::from_rgb(up(linear.r()), up(linear.g()), up(linear.b())).into();
    }
    color
}

/// the plain colour under everything
fn ground(palette: &Palette) -> Color32 {
    if palette.dark {
        palette.window.lerp_to_gamma(Color32::BLACK, 0.40)
    } else {
        palette.window.lerp_to_gamma(palette.text, 0.07)
    }
}

/// how much of the lights a style lets through
fn reach(style: Style, strength: f32) -> f32 {
    let strength = strength.clamp(0.0, 1.0);
    match style {
        Style::Islands => 0.75 * strength,
        Style::Glass => 0.25 + 0.75 * strength,
        _ => strength,
    }
}

/// how much of the plain colour covers the picture
fn veil(strength: f32) -> f32 {
    0.80 - 0.42 * strength.clamp(0.0, 1.0)
}

/// the plainest and the strongest background a style can draw
#[cfg(test)]
pub(crate) fn extremes(style: Style, palette: &Palette, strength: f32) -> Vec<Color32> {
    let ground = ground(palette);
    let worst = toned(
        if palette.dark {
            Color32::WHITE
        } else {
            Color32::BLACK
        },
        palette.dark,
    );
    let strongest = if style == Style::Blurred {
        worst.blend(palette.window.gamma_multiply(veil(strength)))
    } else {
        ground.blend(worst.gamma_multiply(reach(style, strength)))
    };
    vec![ground, strongest]
}

/// three colours for the lights from those of the cover or from the accent
fn lights(art: Option<&[[u8; 3]]>, palette: &Palette) -> [Color32; 3] {
    use egui::ecolor::Hsva;
    let turned = |color: Color32, by: f32| {
        let mut hue = Hsva::from(color);
        hue.h = (hue.h + by).rem_euclid(1.0);
        Color32::from(hue)
    };
    let found: Vec<Color32> = art
        .unwrap_or_default()
        .iter()
        .map(|[r, g, b]| Color32::from_rgb(*r, *g, *b))
        .collect();
    let picked = match found[..] {
        [] => [
            palette.accent,
            turned(palette.accent, 0.82),
            turned(palette.accent, 0.08),
        ],
        [one] => [one, turned(one, 0.07), turned(one, -0.07)],
        [one, two] => [one, two, turned(one, 0.06)],
        [one, two, three, ..] => [one, two, three],
    };
    picked.map(|color| toned(color, palette.dark))
}

/// a soft light from the top to the foot of `area` around `centre`
fn beam(mesh: &mut Mesh, area: Rect, centre: f32, width: f32, color: Color32) {
    const COLUMNS: u32 = 20;
    let base = mesh.vertices.len() as u32;
    let shift = LEAN * area.height() / 2.0;
    for column in 0..=COLUMNS {
        let at = column as f32 / COLUMNS as f32 * 2.0 - 1.0;
        // a bell that ends in nothing at both sides
        let strength = (1.0 - at * at).powi(3);
        let x = centre + at * width * 1.6;
        let color = color.gamma_multiply(strength);
        mesh.colored_vertex(pos2(x - shift, area.top()), color);
        mesh.colored_vertex(pos2(x + shift, area.bottom()), color);
        if column > 0 {
            let at = base + column * 2;
            mesh.add_triangle(at - 2, at - 1, at);
            mesh.add_triangle(at - 1, at + 1, at);
        }
    }
}

/// the three slanted lights
fn beams(area: Rect, colours: [Color32; 3], sway: [f32; 3], through: f32, wide: f32) -> Shape {
    let mut mesh = Mesh::default();
    for (((centre, width, share), color), sway) in LIGHTS.into_iter().zip(colours).zip(sway) {
        let place: Pos2 = area.lerp_inside(egui::vec2(centre + sway * 0.05, 0.5));
        beam(
            &mut mesh,
            area,
            place.x,
            width * wide * area.width(),
            color.gamma_multiply(through * share),
        );
    }
    Shape::mesh(mesh)
}

/// a picture that fills `area` without being stretched
fn picture(texture: &TextureHandle, area: Rect, alpha: f32) -> Shape {
    // the soft edge of the shape stays outside the window
    let area = area.expand(2.0);
    let [across, down] = texture.resolution().map(|side| side.max(1) as f32);
    // the share of the picture the window sees
    let window = area.width().max(1.0) / area.height().max(1.0);
    let shape = across / down;
    let (u, v) = if window > shape {
        (0.5, shape / window / 2.0)
    } else {
        (window / shape / 2.0, 0.5)
    };
    let uv = Rect::from_min_max(pos2(0.5 - u, 0.5 - v), pos2(0.5 + u, 0.5 + v));
    Shape::image(texture.id(), area, uv, Color32::WHITE.gamma_multiply(alpha))
}

/// a faint grain so wide gradients show no steps
fn grain() -> egui::ColorImage {
    const SIDE: usize = 128;
    let mut seed = 0x2545_f491_u32;
    let pixels = (0..SIDE * SIDE)
        .map(|_| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            let alpha = (seed >> 8 & 7) as u8;
            if seed & 1 == 0 {
                Color32::from_white_alpha(alpha)
            } else {
                Color32::from_black_alpha(alpha)
            }
        })
        .collect();
    egui::ColorImage::new([SIDE, SIDE], pixels)
}

/// a picture brought to where words can be read over it
pub(crate) fn toned_image(picture: &image::RgbImage, dark: bool) -> egui::ColorImage {
    let pixels = picture
        .pixels()
        .map(|pixel| toned(Color32::from_rgb(pixel[0], pixel[1], pixel[2]), dark))
        .collect();
    let size = [picture.width() as usize, picture.height() as usize];
    egui::ColorImage::new(size, pixels)
}

/// puts the frame of the person's picture that is due on the screen and asks
/// for the next one
fn play(app: &mut App, ctx: &egui::Context, soft: bool) -> Option<TextureHandle> {
    let wallpaper = app.wallpaper(soft, app.palette.dark);
    let seen = app.visualiser_fps().is_some();
    let state = &mut app.backdrop;
    let Some(wallpaper) = wallpaper else {
        // the last one stays while the next is being read
        return (app.settings.background_picture.is_some())
            .then(|| state.own.as_ref().map(|own| own.texture.clone()))
            .flatten();
    };
    let still = crate::motion::reduced(ctx) || !seen;
    let (frame, left) = if still {
        (0, std::time::Duration::ZERO)
    } else {
        let time = ctx.input(|input| input.time);
        wallpaper.frame_at(std::time::Duration::from_secs_f64(time.max(0.0)))
    };
    let same = state
        .own
        .as_ref()
        .is_some_and(|own| Arc::ptr_eq(&own.wallpaper, &wallpaper));
    match &mut state.own {
        Some(own) if same => {
            if own.frame != frame {
                own.texture
                    .set(wallpaper.frame(frame), TextureOptions::LINEAR);
                own.frame = frame;
            }
        }
        own => {
            let texture = ctx.load_texture(
                "riff-wallpaper",
                wallpaper.frame(frame),
                TextureOptions::LINEAR,
            );
            *own = Some(Own {
                texture,
                wallpaper: Arc::clone(&wallpaper),
                frame,
            });
        }
    }
    if !still && wallpaper.moves() {
        ctx.request_repaint_after(left);
    }
    state.own.as_ref().map(|own| own.texture.clone())
}

/// the cover out of focus and toned for the theme
fn soft_picture(ctx: &egui::Context, soft: &image::RgbImage, dark: bool) -> TextureHandle {
    ctx.load_texture(
        "riff-backdrop",
        toned_image(soft, dark),
        TextureOptions::LINEAR,
    )
}

/// draws the background of the whole window
pub fn paint(app: &mut App, ui: &egui::Ui) {
    let style = app.settings.style.effective();
    if style == Style::Classic {
        return;
    }
    let ctx = ui.ctx().clone();
    let palette = app.palette;
    let area = ctx.content_rect();
    let strength = app.settings.style_strength;
    let painter = ui.painter().with_clip_rect(area);
    let source = app.settings.background_source;
    let own = (source == BackgroundSource::Picture)
        .then(|| play(app, &ctx, style == Style::Blurred))
        .flatten();
    if style == Style::Acrylic {
        // the desktop shows through what this leaves out
        let cover = 0.85 - 0.55 * strength.clamp(0.0, 1.0);
        painter.rect_filled(area, 0.0, ground(&palette).gamma_multiply(cover));
        match source {
            BackgroundSource::Song => {}
            BackgroundSource::Colours => {
                let lights = lights(Some(&app.settings.background_colours), &palette);
                let through = 0.55 * strength.clamp(0.0, 1.0);
                painter.add(beams(area, lights, [0.0; 3], through, 1.0));
            }
            BackgroundSource::Picture => {
                if let Some(texture) = own {
                    painter.add(picture(
                        &texture,
                        area,
                        0.25 + 0.5 * strength.clamp(0.0, 1.0),
                    ));
                }
            }
        }
        return;
    }
    if let Some(texture) = own {
        painter.add(picture(&texture, area, 1.0));
        painter.rect_filled(area, 0.0, palette.window.gamma_multiply(veil(strength)));
        return;
    }

    let now = ctx.input(|input| input.time);
    let held = app.settings.background_held.clone();
    let (cover, art): (Option<String>, Option<Vec<[u8; 3]>>) = match source {
        BackgroundSource::Song => match held {
            Some(held) => (held.cover, Some(held.colours)),
            None => (
                app.now_playing()
                    .and_then(|now| now.art_small.or(now.art_url)),
                app.now_playing_palette().map(<[_]>::to_vec),
            ),
        },
        BackgroundSource::Colours => (None, Some(app.settings.background_colours.to_vec())),
        BackgroundSource::Picture => (None, None),
    };
    // the colours of a new cover take a moment and the old ones wait for them
    let waiting = art.is_none() && cover.is_some() && app.backdrop.last != 0.0;
    let soft: Option<(String, Arc<image::RgbImage>)> = (style == Style::Blurred)
        .then(|| cover.and_then(|url| app.soft_cover(&url).map(|soft| (url, soft))))
        .flatten();
    let wanted = if waiting {
        app.backdrop.shown.lights
    } else {
        lights(art.as_deref(), &palette)
    };

    let state = &mut app.backdrop;
    let fresh = state.last == 0.0;
    let elapsed = (now - state.last).clamp(0.0, 0.05) as f32;
    state.last = now;
    if !crate::motion::reduced(&ctx) {
        state.phase = (state.phase + elapsed * DRIFT) % (std::f32::consts::TAU * 100.0);
    }
    let key = soft.as_ref().map(|(url, _)| (url.clone(), palette.dark));
    // a song whose cover is still on its way keeps the picture of the last one
    let new_picture = key.is_some() && key != state.picture;
    if wanted != state.shown.lights || new_picture {
        state.before = state.shown.clone();
        state.shown.lights = wanted;
        if let Some((_, soft)) = soft.filter(|_| new_picture) {
            state.shown.picture = Some(soft_picture(&ctx, &soft, palette.dark));
            state.picture = key;
        }
        state.started = if fresh { f64::MIN } else { now };
    }
    let time = f64::from(crate::motion::seconds(&ctx, CROSS_SECONDS));
    let raw = if time <= 0.0 {
        1.0
    } else {
        ((now - state.started) / time).clamp(0.0, 1.0) as f32
    };
    let crossed = egui::emath::easing::cubic_in_out(raw);
    let crossing = raw < 1.0;
    if !crossing {
        state.before = Scene::default();
    }

    let base = ground(&palette);
    painter.rect_filled(area, 0.0, base);
    let through = reach(style, strength);
    let blurred = style == Style::Blurred;
    let shown = state
        .shown
        .picture
        .as_ref()
        .filter(|_| blurred && source == BackgroundSource::Song);
    if let Some(texture) = shown {
        if let Some(before) = &state.before.picture {
            painter.add(picture(before, area, 1.0));
        }
        let alpha = if state.before.picture.is_some() || crossing {
            crossed
        } else {
            1.0
        };
        painter.add(picture(texture, area, alpha));
        painter.rect_filled(area, 0.0, palette.window.gamma_multiply(veil(strength)));
    } else {
        let mut colours = state.shown.lights;
        if crossing {
            for (color, from) in colours.iter_mut().zip(state.before.lights) {
                *color = from.lerp_to_gamma(*color, crossed);
            }
        }
        let sway = std::array::from_fn(|index| {
            (state.phase * (0.7 + 0.23 * index as f32) + index as f32 * 2.1).sin()
        });
        // out of focus the lights are so wide that they run into each other
        let wide = if blurred { 1.8 } else { 1.0 };
        painter.add(beams(area, colours, sway, through, wide));
    }
    let grain = state.grain.get_or_insert_with(|| {
        let options = TextureOptions {
            wrap_mode: egui::TextureWrapMode::Repeat,
            ..TextureOptions::NEAREST
        };
        ctx.load_texture("riff-grain", grain(), options)
    });
    painter.add(Shape::image(
        grain.id(),
        area,
        Rect::from_min_size(Pos2::ZERO, area.size() / 128.0),
        Color32::WHITE,
    ));
    if crossing {
        crate::theme::visualiser_frame(&ctx, app.visualiser_fps());
    }
}

/// a small piece of a style for its card in Settings
pub fn swatch(ui: &egui::Ui, area: Rect, style: Style, palette: &Palette, art: Option<&[[u8; 3]]>) {
    let palette = &style.dress(*palette);
    let painter = ui.painter().with_clip_rect(area.intersect(ui.clip_rect()));
    let round = 8.0;
    let base = if style == Style::Classic {
        palette.window
    } else {
        ground(palette)
    };
    painter.rect_filled(area, round, base);
    if style != Style::Classic {
        let mut mesh = Mesh::default();
        let share = match style {
            Style::Islands => 0.35,
            Style::Acrylic => 0.45,
            _ => 0.95,
        };
        let inside = area.shrink(1.0);
        for ((centre, width, _), color) in LIGHTS.into_iter().zip(lights(art, palette)) {
            let width = if style == Style::Blurred {
                width * 1.8
            } else {
                width
            };
            beam(
                &mut mesh,
                inside,
                inside.left() + centre * inside.width(),
                width * inside.width(),
                color.gamma_multiply(share),
            );
        }
        painter.add(Shape::mesh(mesh));
    }
    let gap = match style {
        Style::Classic | Style::Blurred => 0.0,
        _ => 5.0,
    };
    let ink = |alpha: f32| palette.text.gamma_multiply(alpha);
    let fill = match style {
        Style::Classic => palette.panel,
        Style::Islands => palette.panel.gamma_multiply(0.93),
        Style::Blurred => palette.window.gamma_multiply(0.25),
        Style::Glass => Color32::from_white_alpha(if palette.dark { 34 } else { 150 }),
        Style::Acrylic => palette.window.gamma_multiply(0.45),
    };
    let radius = if gap > 0.0 { 5.0 } else { 0.0 };
    let bar = 16.0;
    let side = area.width() * 0.28;
    let top = area.top() + gap;
    let floor = area.bottom() - gap - bar;
    let parts = [
        Rect::from_min_max(
            pos2(area.left() + gap, top),
            pos2(area.left() + side, floor - gap),
        ),
        Rect::from_min_max(
            pos2(area.left() + side + gap, top),
            pos2(area.right() - gap, floor - gap),
        ),
        Rect::from_min_max(
            pos2(area.left() + gap, floor),
            pos2(area.right() - gap, area.bottom() - gap),
        ),
    ];
    for (index, part) in parts.into_iter().enumerate() {
        // the page of the flat styles is the background itself
        if index != 1 || gap > 0.0 {
            painter.rect_filled(part, radius, fill);
        }
        if style == Style::Glass {
            painter.rect_stroke(
                part,
                radius,
                egui::Stroke::new(1.0, Color32::from_white_alpha(70)),
                egui::StrokeKind::Inside,
            );
        }
    }
    let line = |x: f32, y: f32, width: f32, color: Color32| {
        painter.rect_filled(
            Rect::from_min_size(pos2(x, y), egui::vec2(width, 3.0)),
            1.5,
            color,
        );
    };
    let [nav, page, player] = parts;
    for row in 0..3 {
        line(
            nav.left() + 5.0,
            nav.top() + 7.0 + row as f32 * 8.0,
            nav.width() - 12.0,
            ink(if row == 0 { 0.8 } else { 0.35 }),
        );
    }
    line(
        page.left() + 7.0,
        page.top() + 9.0,
        page.width() * 0.5,
        ink(0.85),
    );
    line(
        page.left() + 7.0,
        page.top() + 18.0,
        page.width() * 0.7,
        ink(0.35),
    );
    line(
        player.left() + 8.0,
        player.center().y - 1.5,
        player.width() * 0.4,
        palette.accent,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_are_brought_to_where_words_can_be_read() {
        for color in [
            Color32::WHITE,
            Color32::YELLOW,
            Color32::RED,
            Color32::BLACK,
        ] {
            assert!(luminance(toned(color, true)) <= CEILING + 0.01, "{color:?}");
            assert!(luminance(toned(color, false)) >= FLOOR - 0.01, "{color:?}");
        }
        let dark = Color32::from_rgb(20, 30, 60);
        assert_eq!(toned(dark, true), dark);
    }

    #[test]
    fn a_cover_of_any_number_of_colours_gives_three_lights() {
        let palette = Palette::dark();
        let art = [[200, 40, 40], [40, 40, 200], [40, 160, 60], [90, 90, 90]];
        for count in 0..=art.len() {
            let found = lights(Some(&art[..count]), &palette);
            assert!(found.iter().all(|color| color.a() == 255), "{count}");
        }
        assert_ne!(lights(Some(&art), &palette), lights(None, &palette));
    }
}
