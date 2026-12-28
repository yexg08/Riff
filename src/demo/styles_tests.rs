//! every page in every window style (and pictures of them without a window)

use std::collections::HashMap;
use std::sync::Arc;

use egui::TextureId;
use egui::epaint::{ImageDelta, Primitive};

use crate::app::App;
use crate::model::Page;
use crate::settings::ThemeChoice;
use crate::style::Style;

const SIZE: egui::Vec2 = egui::vec2(1280.0, 800.0);

fn draw(
    ctx: &egui::Context,
    app: &mut App,
    time: f64,
    pointer: Option<egui::Pos2>,
) -> egui::FullOutput {
    let input = egui::RawInput {
        time: Some(time),
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, SIZE)),
        events: pointer.map(egui::Event::PointerMoved).into_iter().collect(),
        ..Default::default()
    };
    ctx.run_ui(input, |ui| app.frame_ui(ui))
}

/// colours and a soft picture for the song playing as if its cover had been read
fn give_cover(app: &mut App) {
    let now = app.now_playing().expect("a song plays in the demo");
    let url = now
        .art_small
        .clone()
        .or(now.art_url.clone())
        .expect("a cover");
    let colours = vec![[196, 92, 58], [44, 96, 150], [212, 168, 90]];
    app.art_palettes.insert(url.clone(), colours);
    app.accents
        .insert(url.clone(), app.palette.tint_from_art([196, 92, 58]));
    let cover = image::RgbImage::from_fn(200, 200, |x, y| {
        if y > 120 {
            image::Rgb([38, 60, 92])
        } else if x > 110 {
            image::Rgb([230, 150, 84])
        } else {
            image::Rgb([150, 50, 70])
        }
    });
    let soft = crate::images::soften(&image::DynamicImage::ImageRgb8(cover));
    app.soft_covers.push((url, Some(Arc::new(soft))));
}

fn pages() -> Vec<Page> {
    vec![
        Page::Home,
        Page::Search,
        Page::LikedSongs,
        Page::Albums,
        Page::Queue,
        Page::Settings,
    ]
}

#[test]
fn every_page_draws_in_every_style() {
    for style in Style::ALL {
        for theme in [ThemeChoice::Dark, ThemeChoice::Light] {
            let (ctx, mut app) =
                super::tests::accessible_app(&format!("style-{style:?}-{theme:?}"));
            app.backend.set_offline(true);
            app.settings.theme = theme;
            app.settings.style = style;
            app.settings.sidebar_visible = true;
            crate::style::pretend_acrylic(true);
            ctx.set_theme(if theme == ThemeChoice::Dark {
                egui::Theme::Dark
            } else {
                egui::Theme::Light
            });
            give_cover(&mut app);
            let mut time = 1.0;
            for page in pages() {
                app.apply(crate::model::Action::Open(page.clone()), &ctx);
                app.show_queue_panel = page == Page::LikedSongs;
                app.show_lyrics_panel = page == Page::Albums;
                for step in 0..3 {
                    time += 0.05 + 0.2 * f64::from(step);
                    let mut output = draw(&ctx, &mut app, time, None);
                    assert!(!output.shapes.is_empty(), "{style:?} {page:?}");
                    output.textures_delta.clear();
                }
            }
            assert_eq!(app.palette.dark, theme == ThemeChoice::Dark);
            app.backend.shutdown();
        }
    }
    crate::style::pretend_acrylic(false);
}

/// once a page has settled and the song is the same nothing asks for frames
#[test]
fn a_settled_window_does_not_keep_drawing() {
    let (ctx, mut app) = super::tests::accessible_app("style-idle");
    app.backend.set_offline(true);
    app.settings.style = Style::Glass;
    give_cover(&mut app);
    for step in 0..40 {
        draw(&ctx, &mut app, 1.0 + f64::from(step) * 0.1, None)
            .textures_delta
            .clear();
    }
    let (page, crossing) = (
        crate::ui::entrance(&ctx, "page", &app.page().encode()),
        app.backdrop.crossing(5.0),
    );
    assert_eq!((page, crossing), (1.0, false));
    app.backend.shutdown();
}

/// the window is made again when it comes back from the tray or the mini
/// player and nothing of the old one may be used in the new one
#[test]
fn a_new_window_draws_its_own_background() {
    let (first, mut app) = super::tests::accessible_app("style-window");
    app.backend.set_offline(true);
    app.settings.style = Style::Glass;
    give_cover(&mut app);
    for step in 0..5 {
        draw(&first, &mut app, 100.0 + f64::from(step), None)
            .textures_delta
            .clear();
    }
    let second = egui::Context::default();
    app.attach(&second);
    for step in 0..5 {
        draw(&second, &mut app, 0.1 + 0.3 * f64::from(step), None)
            .textures_delta
            .clear();
    }
    assert_eq!(
        app.backdrop.grain_name(&second).as_deref(),
        Some("riff-grain")
    );
    assert!(!app.backdrop.crossing(1.5));
    app.backend.shutdown();
}

/// the background of one song stays while the others play when asked to
#[test]
fn a_held_background_does_not_change_with_the_song() {
    let (ctx, mut app) = super::tests::accessible_app("style-held");
    app.backend.set_offline(true);
    app.settings.style = Style::Glass;
    give_cover(&mut app);
    app.apply(crate::model::Action::SetBackgroundFollows(false), &ctx);
    let held = app
        .settings
        .background_held
        .clone()
        .expect("a background kept");
    assert_eq!(held.colours.len(), 3);
    assert!(held.cover.is_some() && app.background_fixed());
    app.art_palettes.clear();
    for step in 0..3 {
        draw(&ctx, &mut app, 1.0 + f64::from(step), None)
            .textures_delta
            .clear();
    }
    assert_eq!(app.settings.background_held, Some(held));
    app.apply(crate::model::Action::SetBackgroundFollows(true), &ctx);
    assert!(app.settings.background_held.is_none() && !app.background_fixed());
    app.backend.shutdown();
}

/// a picture of the person draws in every style and stays through a new window
#[test]
fn a_picture_of_the_person_draws_as_the_background() {
    let (ctx, mut app) = super::tests::accessible_app("style-picture");
    app.backend.set_offline(true);
    app.settings.background_source = crate::style::BackgroundSource::Picture;
    app.settings.background_picture = Some("unused.gif".into());
    for style in Style::ALL {
        app.settings.style = style;
        let soft = style == Style::Blurred;
        let pictures = read_picture(soft);
        app.wallpaper = Some((
            ("unused.gif".into(), soft, app.palette.dark),
            Some(pictures),
        ));
        for step in 0..3 {
            let mut output = draw(&ctx, &mut app, 1.0 + 0.15 * f64::from(step), None);
            assert!(!output.shapes.is_empty(), "{style:?}");
            output.textures_delta.clear();
        }
    }
    app.backend.shutdown();
}

/// a small GIF of two colours read as the app reads it
fn read_picture(soft: bool) -> Arc<crate::wallpaper::Wallpaper> {
    let path = std::env::temp_dir().join(format!(
        "riff-style-picture-{soft}-{}.gif",
        std::process::id()
    ));
    {
        let file = std::fs::File::create(&path).unwrap();
        let mut encoder = image::codecs::gif::GifEncoder::new(file);
        for colour in [[220, 40, 40, 255], [40, 60, 220, 255]] {
            let picture = image::RgbaImage::from_pixel(32, 18, image::Rgba(colour));
            let delay = image::Delay::from_numer_denom_ms(100, 1);
            encoder
                .encode_frame(image::Frame::from_parts(picture, 0, 0, delay))
                .unwrap();
        }
    }
    let wallpaper = crate::wallpaper::read(&path, soft, true).unwrap();
    let _ = std::fs::remove_file(path);
    Arc::new(wallpaper)
}

type Pictures = HashMap<TextureId, egui::ColorImage>;

fn keep(pictures: &mut Pictures, output: &mut egui::FullOutput) {
    for (id, deltas) in &output.textures_delta.set {
        for ImageDelta { image, pos, .. } in deltas {
            let egui::ImageData::Color(image) = image;
            match pos {
                None => {
                    pictures.insert(*id, (**image).clone());
                }
                Some([left, top]) => {
                    let whole = pictures.get_mut(id).expect("a texture to change");
                    for y in 0..image.height() {
                        for x in 0..image.width() {
                            whole[(left + x, top + y)] = image[(x, y)];
                        }
                    }
                }
            }
        }
    }
    output.textures_delta.clear();
}

/// a plain rasterizer with the blending of the real window
fn picture(
    ctx: &egui::Context,
    pictures: &Pictures,
    output: egui::FullOutput,
    scale: f32,
) -> image::RgbImage {
    let (width, height) = ((SIZE.x * scale) as usize, (SIZE.y * scale) as usize);
    let mut canvas = vec![[12.0_f32, 12.0, 12.0]; width * height];
    for clipped in ctx.tessellate(output.shapes, scale) {
        let Primitive::Mesh(mesh) = clipped.primitive else {
            continue;
        };
        let Some(texture) = pictures.get(&mesh.texture_id) else {
            continue;
        };
        let clip = clipped.clip_rect * scale;
        let (tw, th) = (texture.width() as f32, texture.height() as f32);
        for corners in mesh.indices.chunks_exact(3) {
            let [a, b, c] = [0, 1, 2].map(|at| mesh.vertices[corners[at] as usize]);
            let [pa, pb, pc] = [a, b, c].map(|vertex| vertex.pos * scale);
            let area = (pb - pa).x * (pc - pa).y - (pb - pa).y * (pc - pa).x;
            if area.abs() < 1e-6 {
                continue;
            }
            let bounds = egui::Rect::from_points(&[pa, pb, pc]).intersect(clip);
            let left = bounds.left().floor().max(0.0) as usize;
            let top = bounds.top().floor().max(0.0) as usize;
            for y in top..(bounds.bottom().ceil().max(0.0) as usize).min(height) {
                for x in left..(bounds.right().ceil().max(0.0) as usize).min(width) {
                    let at = egui::pos2(x as f32 + 0.5, y as f32 + 0.5);
                    if !clip.contains(at) {
                        continue;
                    }
                    let side = |from: egui::Pos2, to: egui::Pos2| {
                        ((to - from).x * (at - from).y - (to - from).y * (at - from).x) / area
                    };
                    let (wa, wb, wc) = (side(pb, pc), side(pc, pa), side(pa, pb));
                    if wa < 0.0 || wb < 0.0 || wc < 0.0 {
                        continue;
                    }
                    let uv = a.uv.to_vec2() * wa + b.uv.to_vec2() * wb + c.uv.to_vec2() * wc;
                    let (u, v) = (uv.x * tw - 0.5, uv.y * th - 0.5);
                    let wrapped =
                        mesh.texture_id != TextureId::default() && tw == 128.0 && th == 128.0;
                    let texel = |x: f32, y: f32| {
                        let place = |value: f32, size: f32| {
                            if wrapped {
                                value.rem_euclid(size) as usize
                            } else {
                                value.clamp(0.0, size - 1.0) as usize
                            }
                        };
                        texture[(place(x, tw), place(y, th))]
                    };
                    let (fx, fy) = (u - u.floor(), v - v.floor());
                    let channel = |index: usize| {
                        let near = |dx: f32, dy: f32| {
                            f32::from(texel(u.floor() + dx, v.floor() + dy)[index])
                        };
                        let upper = near(0.0, 0.0) * (1.0 - fx) + near(1.0, 0.0) * fx;
                        let lower = near(0.0, 1.0) * (1.0 - fx) + near(1.0, 1.0) * fx;
                        let tint = f32::from(a.color[index]) * wa
                            + f32::from(b.color[index]) * wb
                            + f32::from(c.color[index]) * wc;
                        (upper * (1.0 - fy) + lower * fy) * tint / 255.0
                    };
                    let through = 1.0 - channel(3) / 255.0;
                    let pixel = &mut canvas[y * width + x];
                    for (index, value) in pixel.iter_mut().enumerate() {
                        *value = channel(index) + *value * through;
                    }
                }
            }
        }
    }
    image::RgbImage::from_fn(width as u32, height as u32, |x, y| {
        image::Rgb(
            canvas[y as usize * width + x as usize]
                .map(|value| value.round().clamp(0.0, 255.0) as u8),
        )
    })
}

/// writes a picture of each style into the folder `RIFF_STYLE_PICTURES`
#[test]
#[ignore = "only writes pictures to look at"]
fn pictures_of_every_style() {
    let folder = std::path::PathBuf::from(std::env::var("RIFF_STYLE_PICTURES").unwrap());
    let wanted = std::env::var("RIFF_STYLE_ONLY").unwrap_or_default();
    std::fs::create_dir_all(&folder).unwrap();
    let spanish = serde_json::from_str::<crate::settings::LanguageChoice>("\"es\"").unwrap();
    std::thread::scope(|threads| {
        for style in Style::ALL {
            for theme in [ThemeChoice::Dark, ThemeChoice::Light] {
                let name = format!("{style:?}-{theme:?}").to_lowercase();
                if !name.contains(&wanted) {
                    continue;
                }
                let folder = &folder;
                threads.spawn(move || {
                    let (ctx, mut app) = super::tests::accessible_app(&format!("shot-{name}"));
                    app.backend.set_offline(true);
                    app.settings.theme = theme;
                    app.settings.style = style;
                    app.settings.player_bar_vis = crate::settings::PlayerBarVis::Spectrum;
                    app.settings.language = crate::settings::LanguageChoice::System;
                    ctx.set_theme(if theme == ThemeChoice::Dark {
                        egui::Theme::Dark
                    } else {
                        egui::Theme::Light
                    });
                    give_cover(&mut app);
                    let mut pictures = Pictures::new();
                    let mut time = 1.0;
                    for (label, page) in [
                        ("home", Page::Home),
                        ("songs", Page::LikedSongs),
                        ("settings", Page::Settings),
                    ] {
                        if label == "settings" {
                            app.winamp.demo_settings_filter = Some("fondo".into());
                            app.settings.background_source =
                                crate::style::BackgroundSource::Colours;
                            app.apply(crate::model::Action::SetLanguage(spanish), &ctx);
                        }
                        app.apply(crate::model::Action::Open(page), &ctx);
                        app.show_queue_panel = label == "songs";
                        for _ in 0..6 {
                            time += 0.3;
                            let mut output =
                                draw(&ctx, &mut app, time, Some(egui::pos2(520.0, 330.0)));
                            keep(&mut pictures, &mut output);
                        }
                        let mut output = draw(&ctx, &mut app, time + 0.3, None);
                        keep(&mut pictures, &mut output);
                        picture(&ctx, &pictures, output, 1.0)
                            .save(folder.join(format!("{name}-{label}.png")))
                            .unwrap();
                    }
                    // a picture of the person with a ring that must stay round
                    let path = folder.join(format!("{name}-picture.png"));
                    let own = image::RgbImage::from_fn(900, 900, |x, y| {
                        let ring = f64::from(x as i32 - 450).hypot(f64::from(y as i32 - 450));
                        if (200.0..240.0).contains(&ring) {
                            image::Rgb([250, 230, 80])
                        } else {
                            image::Rgb([(x / 4) as u8, 40, (y / 4) as u8])
                        }
                    });
                    own.save(&path).unwrap();
                    let soft = style == Style::Blurred;
                    let dark = app.palette.dark;
                    let read = crate::wallpaper::read(&path, soft, dark).unwrap();
                    app.settings.background_source = crate::style::BackgroundSource::Picture;
                    app.settings.background_picture = Some(path.clone());
                    app.wallpaper = Some(((path.clone(), soft, dark), Some(Arc::new(read))));
                    app.apply(crate::model::Action::Open(Page::Home), &ctx);
                    for _ in 0..4 {
                        time += 0.3;
                        let mut output = draw(&ctx, &mut app, time, None);
                        keep(&mut pictures, &mut output);
                    }
                    let output = draw(&ctx, &mut app, time + 0.3, None);
                    let mut output = output;
                    let shapes = std::mem::take(&mut output.shapes);
                    keep(&mut pictures, &mut output);
                    output.shapes = shapes;
                    picture(&ctx, &pictures, output, 1.0)
                        .save(folder.join(format!("{name}-own.png")))
                        .unwrap();
                    let _ = std::fs::remove_file(path);
                    app.backend.shutdown();
                });
            }
        }
    });
}

/// musica inventada con un golpe de bombo cada medio segundo (estereo entrelazado)
fn beat_sound(from: f64, seconds: f64) -> Vec<f64> {
    let rate = 44_100.0;
    let first = (from * rate) as usize;
    let count = (seconds * rate) as usize;
    (first..first + count)
        .flat_map(|sample| {
            let time = sample as f64 / rate;
            let tone = |hertz: f64| (std::f64::consts::TAU * hertz * time).sin();
            let kick = (-(time % 0.5) * 14.0).exp() * 0.5 * tone(70.0);
            // muchos tonos repartidos de graves a agudos como en una cancion
            let song: f64 = (0..48)
                .map(|step| {
                    let step = f64::from(step);
                    let hertz = 90.0 * 1.108_f64.powf(step);
                    let swell = 0.6 + 0.4 * (time * (1.3 + step * 0.17) + step).sin();
                    0.022 * swell * tone(hertz)
                })
                .sum();
            let value = kick + song;
            [value, value]
        })
        .collect()
}

/// writes a picture of the player bar with each animation into the folder
/// `RIFF_STYLE_PICTURES` (and of the settings cards)
#[test]
#[ignore = "only writes pictures to look at"]
fn pictures_of_every_bar_animation() {
    use crate::settings::PlayerBarVis;
    const BAR: u32 = 88;
    const FRAME: f64 = 1.0 / 60.0;
    let folder = std::path::PathBuf::from(std::env::var("RIFF_STYLE_PICTURES").unwrap());
    std::fs::create_dir_all(&folder).unwrap();
    for theme in [ThemeChoice::Dark, ThemeChoice::Light] {
        let name = format!("{theme:?}").to_lowercase();
        let modes = &PlayerBarVis::ALL[1..];
        let mut sheet = image::RgbImage::new(SIZE.x as u32, BAR * modes.len() as u32);
        for (row, &mode) in modes.iter().enumerate() {
            let (ctx, mut app) = super::tests::accessible_app(&format!("bar-{name}-{mode:?}"));
            app.backend.set_offline(true);
            app.settings.theme = theme;
            app.settings.player_bar_vis = mode;
            ctx.set_theme(if theme == ThemeChoice::Dark {
                egui::Theme::Dark
            } else {
                egui::Theme::Light
            });
            super::play_here(&mut app);
            app.local.playback = crate::player::Playback::Playing;
            give_cover(&mut app);
            let mut pictures = Pictures::new();
            let frames = 108;
            let mut last = None;
            let moving = matches!(
                mode,
                PlayerBarVis::Liquid | PlayerBarVis::Aurora | PlayerBarVis::Monitor
            );
            let mut film = image::RgbImage::new(SIZE.x as u32, BAR * 6);
            for frame in 0..frames {
                let time = frame as f64 * FRAME;
                app.winamp.tap.push(&beat_sound(time, FRAME), 1.0);
                std::thread::sleep(std::time::Duration::from_secs_f64(FRAME));
                let mut output = draw(&ctx, &mut app, 1.0 + time, None);
                let shapes = std::mem::take(&mut output.shapes);
                keep(&mut pictures, &mut output);
                output.shapes = shapes;
                if frame == frames - 1 {
                    last = Some(output);
                } else if moving && theme == ThemeChoice::Dark && frame >= 47 && frame % 12 == 11 {
                    let whole = picture(&ctx, &pictures, output, 1.0);
                    let bar = image::imageops::crop_imm(
                        &whole,
                        0,
                        SIZE.y as u32 - BAR,
                        SIZE.x as u32,
                        BAR,
                    )
                    .to_image();
                    let place = i64::from(BAR) * i64::from((frame - 47) / 12);
                    image::imageops::replace(&mut film, &bar, 0, place);
                }
            }
            let whole = picture(&ctx, &pictures, last.unwrap(), 1.0);
            let bar = image::imageops::crop_imm(&whole, 0, SIZE.y as u32 - BAR, SIZE.x as u32, BAR)
                .to_image();
            image::imageops::replace(&mut sheet, &bar, 0, i64::from(BAR) * row as i64);
            if moving && theme == ThemeChoice::Dark {
                film.save(folder.join(format!("film-{mode:?}.png")))
                    .unwrap();
            }
            app.backend.shutdown();
        }
        sheet.save(folder.join(format!("bar-{name}.png"))).unwrap();

        let (ctx, mut app) = super::tests::accessible_app(&format!("bar-cards-{name}"));
        app.backend.set_offline(true);
        app.settings.theme = theme;
        app.settings.player_bar_vis = PlayerBarVis::Aurora;
        ctx.set_theme(if theme == ThemeChoice::Dark {
            egui::Theme::Dark
        } else {
            egui::Theme::Light
        });
        give_cover(&mut app);
        app.winamp.demo_settings_filter = Some("visualizer".into());
        app.apply(crate::model::Action::Open(Page::Settings), &ctx);
        let mut pictures = Pictures::new();
        for frame in 0..6 {
            let mut output = draw(&ctx, &mut app, 1.0 + f64::from(frame) * 0.3, None);
            keep(&mut pictures, &mut output);
        }
        let output = draw(&ctx, &mut app, 3.0, None);
        picture(&ctx, &pictures, output, 1.0)
            .save(folder.join(format!("cards-{name}.png")))
            .unwrap();
        app.backend.shutdown();
    }
}

/// el contraste de dos colores segun WCAG
fn contrast(a: [u8; 3], b: [u8; 3]) -> f32 {
    let luminance = |colour: [u8; 3]| {
        let linear = egui::Rgba::from(egui::Color32::from_rgb(colour[0], colour[1], colour[2]));
        0.2126 * linear.r() + 0.7152 * linear.g() + 0.0722 * linear.b()
    };
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// con la musica al maximo las letras de la barra se siguen leyendo (AA)
#[test]
fn bar_animations_keep_the_words_readable() {
    use crate::settings::PlayerBarVis;
    use crate::ui::bar_vis::{BarMotion, Scene};
    const BAR: egui::Vec2 = egui::vec2(SIZE.x, 88.0);
    // los colores mas claros que puede traer una caratula
    let art = [[255, 240, 0], [0, 255, 220], [255, 255, 255]];
    for theme in [ThemeChoice::Dark, ThemeChoice::Light] {
        let dark = theme == ThemeChoice::Dark;
        let palette = if dark {
            crate::theme::Palette::dark()
        } else {
            crate::theme::Palette::light()
        };
        let colours = crate::ui::player_bar::vis_colours(Some(&art), palette.accent, dark);
        let strength = if dark { 1.0 } else { 1.5 };
        let mut words_over_spectrum = 0.0;
        let mut titles_over_spectrum = 0.0;
        let mut too_faint = Vec::new();
        for mode in &PlayerBarVis::ALL[1..] {
            let mode = *mode;
            if mode == PlayerBarVis::Waveform {
                continue;
            }
            let mut motion = BarMotion::default();
            for frame in 0..150 {
                let time = f64::from(frame) / 60.0;
                let level = if time % 0.5 < 0.1 { 1.0 } else { 0.8 };
                motion.step(mode, &[level; 75], time);
            }
            let ctx = egui::Context::default();
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, SIZE)),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, BAR);
                let painter = ui.painter().with_clip_rect(rect);
                painter.rect_filled(rect, 0.0, palette.panel);
                let full = [1.0; 75];
                if mode == PlayerBarVis::Spectrum {
                    crate::ui::player_bar::spectrum(
                        &painter, rect, &full, &full, &colours, strength,
                    );
                } else {
                    crate::ui::bar_vis::paint(
                        mode,
                        &painter,
                        &Scene {
                            rect,
                            levels: &full,
                            peaks: &full,
                            motion: &motion,
                            colours: &colours,
                            strength,
                            dark,
                            cover: egui::pos2(48.0, 44.0),
                        },
                    );
                }
            });
            let mut pictures = Pictures::new();
            let shapes = std::mem::take(&mut output.shapes);
            keep(&mut pictures, &mut output);
            output.shapes = shapes;
            let drawn = picture(&ctx, &pictures, output, 1.0);
            // el contraste que superan 99 de cada 100 puntos de la barra
            let worst = |words: egui::Color32| {
                let words = [words.r(), words.g(), words.b()];
                let mut ratios: Vec<f32> = (0..BAR.y as u32)
                    .flat_map(|y| (0..BAR.x as u32).map(move |x| (x, y)))
                    .map(|(x, y)| contrast(drawn.get_pixel(x, y).0, words))
                    .collect();
                ratios.sort_by(f32::total_cmp);
                ratios[ratios.len() / 100]
            };
            let (title, detail) = (worst(palette.text), worst(palette.secondary));
            eprintln!("{theme:?} {mode:?}: text {title:.2} secondary {detail:.2}");
            // el espectro ya existia y sirve de vara para las nuevas
            if mode == PlayerBarVis::Spectrum {
                words_over_spectrum = detail;
                titles_over_spectrum = title;
            } else if title < f32::min(titles_over_spectrum, 4.5) - 0.15
                || detail < words_over_spectrum.min(4.5) - 0.15
            {
                too_faint.push(format!("{mode:?} {title:.2} {detail:.2}"));
            }
        }
        assert!(too_faint.is_empty(), "{theme:?} {too_faint:?}");
    }
}
