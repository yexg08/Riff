//! las escenas de la barra (fuego lluvia constelacion fuegos monitor horizonte y caratula)

use egui::{Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke, pos2, vec2};

use super::{BarMotion, INVISIBLE, Scene, average, lift, ribbon, shaded};
use crate::ui::player_bar::within_brightness;

const MOST_DROPS: usize = 170;
const MOST_SPLASHES: usize = 90;
const MOST_SPARKS: usize = 380;
const SPLASH_SECONDS: f32 = 0.4;
/// puntos que caben en el monitor y cuantos entran por segundo
const TRACE_POINTS: usize = 360;
const TRACE_RATE: f32 = 120.0;
/// la forma de un latido en el monitor
const SPIKE: [f32; 14] = [
    0.08, 0.16, 0.2, 0.14, 0.0, -0.18, 0.55, 1.0, 0.2, -0.55, -0.2, 0.0, 0.18, 0.24,
];
const STARS: u32 = 84;

#[derive(Clone, Copy)]
pub(super) struct RainDrop {
    x: f32,
    fall: f32,
    speed: f32,
}

#[derive(Clone, Copy)]
pub(super) struct Splash {
    x: f32,
    age: f32,
}

/// una chispa con su origen en fraccion del ancho y lo demas en puntos
#[derive(Clone, Copy)]
pub(super) struct Spark {
    origin: f32,
    dx: f32,
    dy: f32,
    vx: f32,
    vy: f32,
    age: f32,
    life: f32,
    tone: f32,
}

impl BarMotion {
    pub(super) fn step_rain(&mut self, dt: f32) {
        for splash in &mut self.splashes {
            splash.age += dt;
        }
        self.splashes.retain(|splash| splash.age < SPLASH_SECONDS);
        for drop in &mut self.drops {
            drop.fall += drop.speed * dt;
        }
        for drop in self.drops.iter().filter(|drop| drop.fall >= 1.0) {
            if self.splashes.len() < MOST_SPLASHES {
                self.splashes.push(Splash {
                    x: drop.x,
                    age: 0.0,
                });
            }
        }
        self.drops.retain(|drop| drop.fall < 1.0);
        // llueve mas con los agudos
        self.trickle += (self.calm[2] * 130.0 + self.calm[1] * 60.0 + self.calm[0] * 20.0) * dt;
        while self.trickle >= 1.0 {
            self.trickle -= 1.0;
            if self.drops.len() < MOST_DROPS {
                let drop = RainDrop {
                    x: self.random(),
                    fall: 0.0,
                    speed: 1.0 + self.random() * 0.7 + self.punch * 0.6,
                };
                self.drops.push(drop);
            }
        }
    }

    fn step_sparks(&mut self, dt: f32, gravity: f32) {
        for spark in &mut self.sparks {
            spark.age += dt;
            spark.vy += gravity * dt;
            spark.dx += spark.vx * dt;
            spark.dy += spark.vy * dt;
        }
        self.sparks.retain(|spark| spark.age < spark.life);
    }

    fn spark(&mut self, spark: Spark) {
        if self.sparks.len() < MOST_SPARKS {
            self.sparks.push(spark);
        }
    }

    pub(super) fn step_fire(&mut self, dt: f32, beat: Option<f32>) {
        self.step_sparks(dt, 14.0);
        self.trickle += self.calm[0] * 16.0 * dt;
        let mut born = beat.map_or(0, |bass| (3.0 + bass * 8.0) as usize);
        while self.trickle >= 1.0 {
            self.trickle -= 1.0;
            born += 1;
        }
        for _ in 0..born {
            let spark = Spark {
                origin: self.random(),
                dx: 0.0,
                dy: 84.0,
                vx: (self.random() - 0.5) * 26.0,
                vy: -(40.0 + self.random() * 60.0 + self.punch * 40.0),
                age: 0.0,
                life: 0.5 + self.random() * 0.7,
                tone: self.random(),
            };
            self.spark(spark);
        }
    }

    fn burst(&mut self, power: f32) {
        let origin = 0.06 + self.random() * 0.88;
        let height = 18.0 + self.random() * 36.0;
        let tone = self.random();
        let count = 26 + (power * 20.0) as usize;
        for index in 0..count {
            let angle = index as f32 / count as f32 * std::f32::consts::TAU;
            let speed = 45.0 + self.random() * 70.0 + power * 45.0;
            let spark = Spark {
                origin,
                dx: 0.0,
                dy: height,
                vx: angle.cos() * speed,
                vy: angle.sin() * speed,
                age: 0.0,
                life: 0.9 + self.random() * 0.6,
                tone,
            };
            self.spark(spark);
        }
    }

    pub(super) fn step_fireworks(&mut self, dt: f32, beat: Option<f32>) {
        self.step_sparks(dt, 46.0);
        // sin golpes igual estalla alguno de vez en cuando
        self.trickle += self.calm[1] * 3.6 * dt;
        if let Some(bass) = beat {
            self.trickle = 0.0;
            self.burst(bass);
        } else if self.trickle >= 1.0 {
            self.trickle = 0.0;
            self.burst(0.2);
        }
    }

    pub(super) fn step_trace(&mut self, dt: f32, beat: Option<f32>) {
        if let Some(bass) = beat {
            let size = (0.45 + bass).min(1.0);
            self.spikes.clear();
            // cada punto dos veces para que el pico tenga cuerpo
            self.spikes
                .extend(SPIKE.iter().flat_map(|value| [value * size; 2]));
        }
        self.trace_clock += dt * TRACE_RATE;
        while self.trace_clock >= 1.0 {
            self.trace_clock -= 1.0;
            let noise = (self.random() - 0.5) * self.calm[1] * 0.16;
            let value = self.spikes.pop_front().unwrap_or(noise);
            self.trace.push_back(value);
            if self.trace.len() > TRACE_POINTS {
                self.trace.pop_front();
            }
        }
    }

    /// si las escenas ya no tienen nada en movimiento
    pub(super) fn scenes_settled(&self) -> bool {
        self.drops.is_empty()
            && self.splashes.is_empty()
            && self.sparks.is_empty()
            && self.spikes.is_empty()
            && self.trace.iter().all(|value| value.abs() < INVISIBLE)
    }
}

/// cuanta fuerza hay en total (para apagar lo quieto)
fn energy(scene: &Scene<'_>) -> f32 {
    lift(scene.motion.calm.iter().copied().fold(0.0, f32::max))
}

/// llamas que suben desde abajo y sueltan chispas
pub(super) fn fire(painter: &Painter, scene: &Scene<'_>) {
    const POINTS: usize = 150;
    // cada capa lleva (alto) (color) (opacidad) y (ritmo)
    const LAYERS: [(f32, [u8; 3], f32, f32); 3] = [
        (1.0, [230, 62, 28], 0.37, 5.0),
        (0.72, [255, 128, 24], 0.38, 7.0),
        (0.46, [255, 196, 70], 0.36, 9.5),
    ];
    let rect = scene.rect;
    let flow = scene.motion.flow;
    let punch = scene.motion.punch;
    let force = lift(scene.motion.calm[0] * 0.6 + scene.motion.calm[1] * 0.4);
    let warm =
        |rgb: [u8; 3]| within_brightness(Color32::from_rgb(rgb[0], rgb[1], rgb[2]), scene.dark);
    let alpha_of =
        |colour: Color32, alpha: f32| colour.gamma_multiply((alpha * scene.strength).min(1.0));
    if force >= INVISIBLE {
        for (layer, (tall, rgb, alpha, speed)) in LAYERS.into_iter().enumerate() {
            let colour = warm(rgb);
            let mut top = Vec::with_capacity(POINTS + 1);
            let mut middle = Vec::with_capacity(POINTS + 1);
            let mut foot = Vec::with_capacity(POINTS + 1);
            for index in 0..=POINTS {
                let at = index as f32 / POINTS as f32;
                let shift = layer as f32 * 2.3;
                let flicker = 0.5
                    + 0.3 * (at * 71.0 + flow * speed + shift).sin()
                    + 0.2 * (at * 167.0 - flow * speed * 1.6 + shift).sin();
                let local = lift(average(&scene.motion.surface, at - 0.03, at + 0.03));
                let share = local * 0.5 + flicker * (force * 0.72 + punch * 0.34);
                let height = (rect.height() * tall * share).min(rect.height() - 2.0);
                let x = rect.left() + at * rect.width();
                top.push((pos2(x, rect.bottom() - height), Color32::TRANSPARENT));
                middle.push((
                    pos2(x, rect.bottom() - height * 0.55),
                    alpha_of(colour, alpha * force),
                ));
                foot.push((
                    pos2(x, rect.bottom()),
                    alpha_of(colour, alpha * 0.7 * force),
                ));
            }
            let mut mesh = Mesh::default();
            ribbon(&mut mesh, &top, &middle);
            ribbon(&mut mesh, &middle, &foot);
            painter.add(Shape::mesh(mesh));
        }
    }
    let unit = scene.unit();
    for spark in &scene.motion.sparks {
        let fade = 1.0 - spark.age / spark.life;
        let centre = pos2(
            rect.left() + spark.origin * rect.width() + spark.dx * unit,
            rect.top() + spark.dy * unit,
        );
        let colour = warm(if spark.tone < 0.5 {
            [255, 150, 40]
        } else {
            [255, 200, 90]
        });
        painter.circle_filled(centre, 1.5 * unit.max(0.6), alpha_of(colour, 0.8 * fade));
    }
}

/// gotas que caen y salpican abajo
pub(super) fn rain(painter: &Painter, scene: &Scene<'_>) {
    const SIDES: usize = 14;
    let rect = scene.rect;
    let unit = scene.unit();
    let water = scene.motion.calm[1];
    if water >= INVISIBLE {
        let mut mesh = Mesh::default();
        shaded(
            &mut mesh,
            Rect::from_min_max(
                pos2(rect.left(), rect.bottom() - rect.height() * 0.3),
                rect.right_bottom(),
            ),
            Color32::TRANSPARENT,
            scene.colour(0.5, 0.22 * water),
        );
        painter.add(Shape::mesh(mesh));
    }
    for drop in &scene.motion.drops {
        let end = pos2(
            rect.left() + drop.x * rect.width(),
            rect.top() + drop.fall * rect.height(),
        );
        // un poco inclinada por el viento
        let start = end - vec2(2.5, 15.0) * unit;
        painter.line_segment(
            [start, end],
            Stroke::new(1.5 * unit.max(0.7), scene.colour(drop.x, 0.68)),
        );
    }
    for splash in &scene.motion.splashes {
        let done = splash.age / SPLASH_SECONDS;
        let reach = (3.0 + done * 14.0) * unit;
        let centre = pos2(
            rect.left() + splash.x * rect.width(),
            rect.bottom() - 2.0 * unit,
        );
        let points = (0..SIDES)
            .map(|side| {
                let angle = side as f32 / SIDES as f32 * std::f32::consts::TAU;
                centre + vec2(angle.cos() * reach, angle.sin() * reach * 0.3)
            })
            .collect();
        painter.add(Shape::closed_line(
            points,
            Stroke::new(1.0, scene.colour(splash.x, 0.6 * (1.0 - done))),
        ));
    }
}

/// un numero entre 0 y 1 que siempre es el mismo para la misma semilla
fn scatter(seed: u32) -> f32 {
    let mut value = seed.wrapping_mul(0x9e37_79b9) ^ 0x5bd1_e995;
    value ^= value >> 15;
    value = value.wrapping_mul(0x2c1b_3c6d);
    value ^= value >> 12;
    (value % 10_000) as f32 / 10_000.0
}

/// estrellas que titilan y se unen en cada golpe
pub(super) fn constellation(painter: &Painter, scene: &Scene<'_>) {
    let rect = scene.rect;
    let unit = scene.unit();
    let alive = (energy(scene) * 2.5).min(1.0);
    if alive < INVISIBLE {
        return;
    }
    let punch = scene.motion.punch;
    let mut stars: Vec<(Pos2, f32, f32)> = (0..STARS)
        .map(|star| {
            let drift = (scene.motion.flow * 0.5 + star as f32).sin() * 6.0 * unit;
            let at = (star as f32 + scatter(star * 3)) / STARS as f32;
            let down = 0.08 + scatter(star * 3 + 1) * 0.84;
            let bright = lift(average(&scene.motion.surface, at - 0.03, at + 0.03));
            let twinkle = (scene.motion.flow * 3.0 + scatter(star * 3 + 2) * 20.0).sin();
            let point = pos2(
                rect.left() + at * rect.width() + drift,
                rect.top() + down * rect.height(),
            );
            (point, (bright * (0.8 + 0.2 * twinkle)).clamp(0.0, 1.0), at)
        })
        .collect();
    stars.sort_by(|a, b| a.0.x.total_cmp(&b.0.x));
    for (index, &(point, bright, at)) in stars.iter().enumerate() {
        for &(other, _, _) in stars.iter().skip(index + 1).take(3) {
            let apart = point.distance(other);
            if apart < 62.0 * unit {
                let alpha = (0.07 + 0.45 * punch + 0.12 * bright) * alive;
                painter.line_segment([point, other], Stroke::new(1.0, scene.colour(at, alpha)));
            }
        }
    }
    for (point, bright, at) in stars {
        let radius = (0.9 + 2.0 * bright + 0.8 * punch) * unit.max(0.6);
        painter.circle_filled(point, radius * 2.4, scene.colour(at, 0.12 * bright * alive));
        painter.circle_filled(
            point,
            radius,
            scene.colour(at, (0.3 + 0.5 * bright) * alive),
        );
    }
}

/// explosiones de colores en los golpes
pub(super) fn fireworks(painter: &Painter, scene: &Scene<'_>) {
    let rect = scene.rect;
    let unit = scene.unit();
    for spark in &scene.motion.sparks {
        let fade = 1.0 - spark.age / spark.life;
        let centre = pos2(
            rect.left() + spark.origin * rect.width() + spark.dx * unit,
            rect.top() + spark.dy * unit,
        );
        let tail = centre - vec2(spark.vx, spark.vy) * 0.11 * unit;
        painter.line_segment(
            [tail, centre],
            Stroke::new(1.2 * unit.max(0.6), scene.colour(spark.tone, 0.45 * fade)),
        );
        painter.circle_filled(
            centre,
            2.1 * unit.max(0.6),
            scene.colour(spark.tone, 0.85 * fade),
        );
    }
}

/// una linea que avanza como un monitor y marca un pico en cada bombo
pub(super) fn monitor(painter: &Painter, scene: &Scene<'_>) {
    const RUN: usize = 12;
    let rect = scene.rect;
    let unit = scene.unit();
    let trace = &scene.motion.trace;
    if trace.len() < 2 || (energy(scene) < INVISIBLE && scene.motion.scenes_settled()) {
        return;
    }
    let step = rect.width() / (TRACE_POINTS - 1) as f32;
    // lo mas nuevo va pegado a la derecha
    let points: Vec<Pos2> = trace
        .iter()
        .enumerate()
        .map(|(index, value)| {
            pos2(
                rect.right() - (trace.len() - 1 - index) as f32 * step,
                rect.center().y + 6.0 * unit - value * rect.height() * 0.42,
            )
        })
        .collect();
    let last = points.len() - 1;
    let mut start = 0;
    while start < last {
        let end = (start + RUN).min(last);
        // lo viejo se va apagando
        let at = ((points[start].x - rect.left()) / rect.width()).clamp(0.0, 1.0);
        let fade = 0.15 + 0.85 * at;
        let run = points[start..=end].to_vec();
        painter.add(Shape::line(
            run.clone(),
            Stroke::new(6.0 * unit, scene.colour(at, 0.1 * fade)),
        ));
        painter.add(Shape::line(
            run,
            Stroke::new(1.6 * unit.max(0.6), scene.colour(at, 0.7 * fade)),
        ));
        start = end;
    }
    painter.circle_filled(points[last], 3.0 * unit, scene.colour(1.0, 0.8));
}

/// un sol y una rejilla en perspectiva como en los anos 80
pub(super) fn horizon(painter: &Painter, scene: &Scene<'_>) {
    const POINTS: usize = 120;
    let rect = scene.rect;
    let unit = scene.unit();
    let alive = (energy(scene) * 2.0).min(1.0);
    if alive < INVISIBLE {
        return;
    }
    let bass = scene.motion.calm[0];
    let line = rect.top() + rect.height() * 0.6;
    // a un lado porque en el centro lo tapan los controles
    let middle = rect.left() + rect.width() * 0.71;

    // el sol en franjas
    let radius = (28.0 + 20.0 * bass + 7.0 * scene.motion.punch) * unit;
    let slice = 6.0 * unit;
    let mut mesh = Mesh::default();
    let mut low = 0.0;
    while low < radius {
        let high = (low + slice * 0.68).min(radius);
        let half = |rise: f32| (radius * radius - rise * rise).max(0.0).sqrt();
        let colour = scene.colour(low / radius, 0.34 * alive);
        let base = mesh.vertices.len() as u32;
        mesh.colored_vertex(pos2(middle - half(high), line - high), colour);
        mesh.colored_vertex(pos2(middle + half(high), line - high), colour);
        mesh.colored_vertex(pos2(middle + half(low), line - low), colour);
        mesh.colored_vertex(pos2(middle - half(low), line - low), colour);
        mesh.add_triangle(base, base + 1, base + 2);
        mesh.add_triangle(base, base + 2, base + 3);
        low += slice;
    }
    painter.add(Shape::mesh(mesh));

    // la silueta de la musica sobre el horizonte
    let skyline = (0..=POINTS)
        .map(|index| {
            let at = index as f32 / POINTS as f32;
            // los graves en el centro
            let band = (2.0 * at - 1.0).abs();
            let level = average(&scene.motion.surface, band - 0.02, band + 0.02);
            pos2(
                rect.left() + at * rect.width(),
                line - level * rect.height() * 0.45,
            )
        })
        .collect();
    painter.add(Shape::line(
        skyline,
        Stroke::new(1.4 * unit.max(0.6), scene.colour(0.5, 0.5 * alive)),
    ));

    // la rejilla que viene hacia uno
    let floor = rect.bottom() - line;
    for index in -44..=14 {
        let far = pos2(middle + index as f32 * 22.0 * unit, line);
        let near = pos2(middle + index as f32 * 96.0 * unit, rect.bottom());
        painter.line_segment(
            [far, near],
            Stroke::new(1.0, scene.colour(1.0, (0.12 + 0.2 * bass) * alive)),
        );
    }
    let travel = (scene.motion.flow * 0.9).fract();
    for index in 0..5 {
        let depth = (index as f32 + travel) / 5.0;
        let y = line + floor * depth * depth;
        painter.hline(
            rect.x_range(),
            y,
            Stroke::new(1.0, scene.colour(0.0, (0.1 + 0.34 * depth) * alive)),
        );
    }
}

/// rayos alrededor de la portada que siguen todas las frecuencias
pub(super) fn cover_glow(painter: &Painter, scene: &Scene<'_>) {
    const RAYS: usize = 60;
    const SIDES: usize = 40;
    let unit = scene.unit();
    let alive = (energy(scene) * 2.5).min(1.0);
    if alive < INVISIBLE {
        return;
    }
    let centre = scene.cover;
    let bass = scene.motion.calm[0];

    // un halo detras que respira con los graves
    let mut mesh = Mesh::default();
    mesh.colored_vertex(centre, scene.colour(0.0, (0.16 + 0.2 * bass) * alive));
    let reach = (52.0 + 40.0 * bass + 16.0 * scene.motion.punch) * unit;
    for side in 0..=SIDES {
        let angle = side as f32 / SIDES as f32 * std::f32::consts::TAU;
        mesh.colored_vertex(
            centre + vec2(angle.cos(), angle.sin()) * reach,
            Color32::TRANSPARENT,
        );
    }
    for side in 1..=SIDES as u32 {
        mesh.add_triangle(0, side, side + 1);
    }
    painter.add(Shape::mesh(mesh));

    let half = 30.0 * unit;
    for ray in 0..RAYS {
        let around = ray as f32 / RAYS as f32;
        // un punto del borde de un cuadrado un poco mayor que la portada
        let angle = around * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
        let direction = vec2(angle.cos(), angle.sin());
        let edge = half / direction.x.abs().max(direction.y.abs()).max(0.001);
        let start = centre + direction * edge.min(half * 1.25);
        // los graves arriba y los agudos abajo en los dos lados
        let band = 1.0 - (2.0 * around - 1.0).abs();
        let level = lift(average(&scene.motion.surface, band - 0.02, band + 0.02));
        let length = (1.5 + level * 13.0) * unit;
        painter.line_segment(
            [start, start + direction * length],
            Stroke::new(2.2 * unit.max(0.6), scene.colour(band, 0.66 * alive)),
        );
    }
}
