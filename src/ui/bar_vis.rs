//! las animaciones de la barra del reproductor que no son el espectro ni la onda
//!
//! todas salen de las mismas bandas del analizador (de graves a agudos y de 0 a 1)

use egui::{Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke, pos2, vec2};

use super::player_bar::swept;
use crate::settings::PlayerBarVis;

/// alto de la barra con el que se pensaron las medidas en puntos
const DESIGN_HEIGHT: f32 = 88.0;
/// cuanto pueden pasar entre dos cuadros sin que todo salte
const LONGEST_STEP: f32 = 0.1;
/// por debajo de esto una fuerza ya no se ve
const INVISIBLE: f32 = 0.01;
/// subida de los graves entre dos cuadros que cuenta como golpe
const BEAT_RISE: f32 = 0.07;
/// cuanto deben superar los graves a su promedio para ser golpe
const BEAT_OVER_AVERAGE: f32 = 1.12;
/// descanso minimo entre dos golpes en segundos
const BEAT_REST: f32 = 0.22;
/// topes para que nunca se acumulen sin fin
const MOST_BUBBLES: usize = 90;
const MOST_RINGS: usize = 10;
/// cuanto dura un anillo
const RING_SECONDS: f32 = 1.3;

/// una burbuja con la posicion en fracciones de la barra
#[derive(Clone, Copy)]
struct Bubble {
    x: f32,
    rise: f32,
    speed: f32,
    radius: f32,
    sway: f32,
}

/// un anillo del latido
#[derive(Clone, Copy)]
struct Ring {
    age: f32,
    power: f32,
}

/// lo que las animaciones recuerdan de un cuadro a otro
pub struct BarMotion {
    mode: PlayerBarVis,
    last: Option<f64>,
    /// segundos de movimiento acumulados
    phase: f32,
    /// fuerza suavizada de graves medios y agudos
    calm: [f32; 3],
    average: f32,
    previous_bass: f32,
    since_beat: f32,
    trickle: f32,
    seed: u32,
    bubbles: Vec<Bubble>,
    rings: Vec<Ring>,
}

impl Default for BarMotion {
    fn default() -> Self {
        Self {
            mode: PlayerBarVis::Off,
            last: None,
            phase: 0.0,
            calm: [0.0; 3],
            average: 0.0,
            previous_bass: 0.0,
            since_beat: BEAT_REST,
            trickle: 0.0,
            seed: 0x9e37_79b9,
            bubbles: Vec::new(),
            rings: Vec::new(),
        }
    }
}

/// con musica normal un rango rara vez pasa de la mitad asi que se realza
fn lift(force: f32) -> f32 {
    (force * 1.6).clamp(0.0, 1.0).powf(0.75)
}

/// la media de un tramo de las bandas dado en fracciones
fn average(levels: &[f32], from: f32, to: f32) -> f32 {
    let count = levels.len();
    if count == 0 {
        return 0.0;
    }
    let start = ((count as f32 * from) as usize).min(count - 1);
    let end = ((count as f32 * to).ceil() as usize).clamp(start + 1, count);
    levels[start..end].iter().sum::<f32>() / (end - start) as f32
}

impl BarMotion {
    /// avanza hasta `time` (segundos de egui) y devuelve si hubo un golpe de graves
    pub fn step(&mut self, mode: PlayerBarVis, levels: &[f32], time: f64) -> bool {
        if mode != self.mode {
            *self = Self {
                mode,
                seed: self.seed,
                ..Self::default()
            };
        }
        let elapsed = self.last.map_or(1.0 / 60.0, |last| (time - last) as f32);
        let dt = elapsed.clamp(0.0, LONGEST_STEP);
        self.last = Some(time);
        self.phase += dt;

        // los agudos llegan mas flojos asi que se compensan
        let now = [
            average(levels, 0.0, 0.26),
            average(levels, 0.26, 0.64),
            (average(levels, 0.64, 1.0) * 1.35).min(1.0),
        ];
        for (calm, target) in self.calm.iter_mut().zip(now) {
            // sube rapido y baja despacio
            let rate = if target > *calm { 18.0 } else { 7.0 };
            *calm += (target - *calm) * (1.0 - (-rate * dt).exp());
            if *calm < INVISIBLE && target <= 0.0 {
                *calm = 0.0;
            }
        }

        let bass = average(levels, 0.0, 0.16);
        self.since_beat += dt;
        let beat = self.since_beat >= BEAT_REST
            && bass - self.previous_bass >= BEAT_RISE
            && bass >= self.average * BEAT_OVER_AVERAGE;
        if beat {
            self.since_beat = 0.0;
        }
        self.average += (bass - self.average) * (1.0 - (-dt / 0.6).exp());
        self.previous_bass = bass;

        match mode {
            PlayerBarVis::Bubbles => self.step_bubbles(dt, beat.then_some(bass)),
            PlayerBarVis::Heartbeat => self.step_rings(dt, beat.then_some(bass)),
            _ => {}
        }
        beat
    }

    /// si ya no queda nada moviendose
    pub fn settled(&self) -> bool {
        self.bubbles.is_empty() && self.rings.is_empty() && self.calm.iter().all(|c| *c == 0.0)
    }

    /// un numero entre 0 y 1 (xorshift para no traer otra libreria)
    fn random(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        (self.seed % 10_000) as f32 / 10_000.0
    }

    fn bubble(&mut self, strength: f32) {
        if self.bubbles.len() >= MOST_BUBBLES {
            return;
        }
        let bubble = Bubble {
            x: self.random(),
            rise: 0.0,
            speed: 0.35 + self.random() * 0.45 + strength * 0.35,
            radius: 2.0 + self.random() * 3.0 + strength * 3.5,
            sway: self.random() * std::f32::consts::TAU,
        };
        self.bubbles.push(bubble);
    }

    fn step_bubbles(&mut self, dt: f32, beat: Option<f32>) {
        for bubble in &mut self.bubbles {
            bubble.rise += bubble.speed * dt;
        }
        self.bubbles.retain(|bubble| bubble.rise < 1.05);
        // un goteo con los medios y un estallido en cada golpe
        self.trickle += (self.calm[0] + self.calm[1]) * 9.0 * dt;
        while self.trickle >= 1.0 {
            self.trickle -= 1.0;
            let strength = self.calm[1] * 0.4;
            self.bubble(strength);
        }
        if let Some(bass) = beat {
            for _ in 0..(4.0 + bass * 9.0) as usize {
                self.bubble(bass);
            }
        }
    }

    fn step_rings(&mut self, dt: f32, beat: Option<f32>) {
        for ring in &mut self.rings {
            ring.age += dt;
        }
        self.rings.retain(|ring| ring.age < RING_SECONDS);
        if let Some(bass) = beat
            && self.rings.len() < MOST_RINGS
        {
            self.rings.push(Ring {
                age: 0.0,
                power: (0.45 + bass).min(1.0),
            });
        }
    }
}

/// lo que necesita cada animacion para pintarse
pub struct Scene<'a> {
    pub rect: Rect,
    pub levels: &'a [f32],
    pub peaks: &'a [f32],
    pub motion: &'a BarMotion,
    pub colours: &'a [Color32],
    pub strength: f32,
}

impl Scene<'_> {
    /// cuanto escalar las medidas en puntos en barras mas bajas
    fn unit(&self) -> f32 {
        self.rect.height() / DESIGN_HEIGHT
    }

    fn colour(&self, at: f32, alpha: f32) -> Color32 {
        swept(self.colours, at).gamma_multiply((alpha * self.strength).min(1.0))
    }

    /// la banda en una fraccion del ancho (mezclando las dos vecinas)
    fn level_at(&self, at: f32) -> f32 {
        let Some(last) = self.levels.len().checked_sub(1) else {
            return 0.0;
        };
        let place = at.clamp(0.0, 1.0) * last as f32;
        let index = place as usize;
        let next = (index + 1).min(last);
        let share = place - index as f32;
        self.levels[index] * (1.0 - share) + self.levels[next] * share
    }
}

/// pinta `mode` (el espectro y la onda se pintan aparte)
pub fn paint(mode: PlayerBarVis, painter: &Painter, scene: &Scene<'_>) {
    match mode {
        PlayerBarVis::Liquid => liquid(painter, scene),
        PlayerBarVis::Aurora => aurora(painter, scene),
        PlayerBarVis::Bubbles => bubbles(painter, scene),
        PlayerBarVis::Led => led(painter, scene),
        PlayerBarVis::Strings => strings(painter, scene),
        PlayerBarVis::Heartbeat => heartbeat(painter, scene),
        PlayerBarVis::Mirror => mirror(painter, scene),
        PlayerBarVis::Off | PlayerBarVis::Spectrum | PlayerBarVis::Waveform => {}
    }
}

/// un rectangulo que pasa de `top` a `bottom`
fn shaded(mesh: &mut Mesh, rect: Rect, top: Color32, bottom: Color32) {
    let base = mesh.vertices.len() as u32;
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.add_triangle(base, base + 1, base + 2);
    mesh.add_triangle(base, base + 2, base + 3);
}

/// une dos hileras de puntos con sus colores (mismo largo)
fn ribbon(mesh: &mut Mesh, upper: &[(Pos2, Color32)], lower: &[(Pos2, Color32)]) {
    for (up, low) in upper.windows(2).zip(lower.windows(2)) {
        let base = mesh.vertices.len() as u32;
        mesh.colored_vertex(up[0].0, up[0].1);
        mesh.colored_vertex(up[1].0, up[1].1);
        mesh.colored_vertex(low[1].0, low[1].1);
        mesh.colored_vertex(low[0].0, low[0].1);
        mesh.add_triangle(base, base + 1, base + 2);
        mesh.add_triangle(base, base + 2, base + 3);
    }
}

/// una linea cuyo color recorre la paleta por tramos
fn swept_line(painter: &Painter, scene: &Scene<'_>, points: &[Pos2], width: f32, alpha: f32) {
    const RUN: usize = 8;
    let last = points.len().saturating_sub(1);
    let mut start = 0;
    while start < last {
        let end = (start + RUN).min(last);
        let at = (start + end) as f32 / 2.0 / last as f32;
        painter.add(Shape::line(
            points[start..=end].to_vec(),
            Stroke::new(width, scene.colour(at, alpha)),
        ));
        start = end;
    }
}

/// tres olas rellenas donde cada una sigue un rango
fn liquid(painter: &Painter, scene: &Scene<'_>) {
    const POINTS: usize = 72;
    // alto maximo, ondas a lo ancho, velocidad y color de cada ola
    const WAVES: [(f32, f32, f32, f32); 3] = [
        (0.84, 1.3, 1.7, 0.0),
        (0.66, 2.6, -2.4, 0.5),
        (0.46, 4.7, 3.5, 1.0),
    ];
    let rect = scene.rect;
    for (range, (tallest, ripples, speed, hue)) in WAVES.into_iter().enumerate() {
        let force = lift(scene.motion.calm[range]);
        if force < INVISIBLE {
            continue;
        }
        let mut crest = Vec::with_capacity(POINTS + 1);
        let mut upper = Vec::with_capacity(POINTS + 1);
        let mut lower = Vec::with_capacity(POINTS + 1);
        for index in 0..=POINTS {
            let at = index as f32 / POINTS as f32;
            let angle = at * ripples * std::f32::consts::TAU + scene.motion.phase * speed;
            let wave = 0.72 + 0.2 * angle.sin() + 0.08 * (angle * 2.3 + 1.7).sin();
            let local = scene.level_at(at);
            let height = rect.height() * tallest * force * (wave + local * 0.3);
            let point = pos2(
                rect.left() + at * rect.width(),
                rect.bottom() - height.min(rect.height() - 2.0),
            );
            let tone = (hue + (at - 0.5) * 0.5).clamp(0.0, 1.0);
            crest.push(point);
            upper.push((point, scene.colour(tone, 0.15)));
            lower.push((pos2(point.x, rect.bottom()), scene.colour(tone, 0.05)));
        }
        let mut mesh = Mesh::default();
        ribbon(&mut mesh, &upper, &lower);
        painter.add(Shape::mesh(mesh));
        swept_line(painter, scene, &crest, 1.4 * scene.unit().max(0.6), 0.45);
    }
}

/// cortinas de luz suaves que suben y brillan con su rango
fn aurora(painter: &Painter, scene: &Scene<'_>) {
    const POINTS: usize = 96;
    const CURTAINS: [(f32, f32, f32); 3] = [(1.1, 0.55, 0.0), (1.9, -0.8, 0.5), (3.1, 1.15, 1.0)];
    let rect = scene.rect;
    let phase = scene.motion.phase;
    for (range, (folds, speed, hue)) in CURTAINS.into_iter().enumerate() {
        let force = lift(scene.motion.calm[range]);
        if force < INVISIBLE {
            continue;
        }
        let mut top = Vec::with_capacity(POINTS + 1);
        let mut middle = Vec::with_capacity(POINTS + 1);
        let mut foot = Vec::with_capacity(POINTS + 1);
        for index in 0..=POINTS {
            let at = index as f32 / POINTS as f32;
            let fold = (at * folds * std::f32::consts::TAU + phase * speed + range as f32 * 2.1)
                .sin()
                .mul_add(0.5, 0.5);
            // los rayos finos que tiene una aurora
            let ray = (at * 37.0 + range as f32 * 4.0 + phase * 1.6 * speed)
                .sin()
                .mul_add(0.18, 0.82);
            let glow = force * (0.08 + 0.92 * fold * fold * fold) * ray;
            let height =
                rect.height() * (0.35 + 0.65 * (glow + scene.level_at(at) * 0.35).min(1.0));
            let x = rect.left() + at * rect.width();
            let tone = (hue + (fold - 0.5) * 0.4).clamp(0.0, 1.0);
            top.push((pos2(x, rect.bottom() - height), Color32::TRANSPARENT));
            middle.push((
                pos2(x, rect.bottom() - height * 0.45),
                scene.colour(tone, 0.4 * glow),
            ));
            foot.push((pos2(x, rect.bottom()), scene.colour(tone, 0.12 * glow)));
        }
        let mut mesh = Mesh::default();
        ribbon(&mut mesh, &top, &middle);
        ribbon(&mut mesh, &middle, &foot);
        painter.add(Shape::mesh(mesh));
    }
}

/// burbujas que suben desde abajo
fn bubbles(painter: &Painter, scene: &Scene<'_>) {
    let rect = scene.rect;
    let unit = scene.unit();
    let bass = scene.motion.calm[0];
    if bass >= INVISIBLE {
        let mut mesh = Mesh::default();
        shaded(
            &mut mesh,
            Rect::from_min_max(pos2(rect.left(), rect.center().y), rect.right_bottom()),
            Color32::TRANSPARENT,
            scene.colour(0.0, 0.2 * bass),
        );
        painter.add(Shape::mesh(mesh));
    }
    for bubble in &scene.motion.bubbles {
        let sway = (scene.motion.phase * 2.2 + bubble.sway).sin() * 5.0 * unit;
        let centre = pos2(
            rect.left() + bubble.x * rect.width() + sway,
            rect.bottom() - bubble.rise * rect.height(),
        );
        // se desvanecen al llegar arriba
        let fade = (1.0 - bubble.rise).clamp(0.0, 1.0).sqrt();
        let radius = bubble.radius * unit;
        painter.circle(
            centre,
            radius,
            scene.colour(bubble.x, 0.26 * fade),
            Stroke::new(1.2, scene.colour(bubble.x, 0.75 * fade)),
        );
    }
}

/// las barras hechas de cuadritos como un equipo de sonido antiguo
fn led(painter: &Painter, scene: &Scene<'_>) {
    let rect = scene.rect;
    let unit = scene.unit();
    let gap = (2.0 * unit).max(1.0);
    let cell = (5.0 * unit).max(2.0);
    let columns = ((rect.width() / (14.0 * unit).max(7.0)) as usize).clamp(12, 110);
    let rows = ((rect.height() - 2.0) / (cell + gap)).floor().max(1.0);
    let width = (rect.width() - gap * (columns - 1) as f32) / columns as f32;
    let mut mesh = Mesh::default();
    for column in 0..columns {
        let from = column as f32 / columns as f32;
        let to = (column + 1) as f32 / columns as f32;
        let level = average(scene.levels, from, to);
        let peak = average(scene.peaks, from, to);
        let tone = column as f32 / (columns - 1) as f32;
        let left = rect.left() + column as f32 * (width + gap);
        let cell_at = |row: f32| {
            let bottom = rect.bottom() - row * (cell + gap);
            Rect::from_min_max(pos2(left, bottom - cell), pos2(left + width, bottom))
        };
        let lit = (level * rows).round() as usize;
        for row in 0..lit {
            // el de arriba brilla mas
            let alpha = if row + 1 == lit { 0.45 } else { 0.22 };
            let colour = scene.colour(tone, alpha);
            shaded(&mut mesh, cell_at(row as f32), colour, colour);
        }
        let top = (peak * rows).round();
        if top >= 1.0 && top as usize > lit {
            let colour = scene.colour(tone, 0.55);
            shaded(&mut mesh, cell_at(top - 1.0), colour, colour);
        }
    }
    painter.add(Shape::mesh(mesh));
}

/// tres cuerdas que vibran cada una con su rango
fn strings(painter: &Painter, scene: &Scene<'_>) {
    const POINTS: usize = 180;
    // altura de reposo, amplitud, vueltas, velocidad y color
    const STRINGS: [(f32, f32, f32, f32, f32); 3] = [
        (22.0, 19.0, 2.5, 9.0, 0.0),
        (0.0, 16.0, 6.0, 14.0, 0.5),
        (-22.0, 12.0, 13.0, 21.0, 1.0),
    ];
    let rect = scene.rect;
    let unit = scene.unit();
    for (range, (rest, swing, turns, speed, hue)) in STRINGS.into_iter().enumerate() {
        let force = lift(scene.motion.calm[range]);
        if force < INVISIBLE {
            continue;
        }
        let points: Vec<Pos2> = (0..=POINTS)
            .map(|index| {
                let at = index as f32 / POINTS as f32;
                // atadas en las dos puntas
                let tied = (at * std::f32::consts::PI).sin();
                let angle = at * turns * std::f32::consts::TAU - scene.motion.phase * speed;
                let offset = angle.sin() * swing * force * tied * (0.6 + 0.4 * scene.level_at(at));
                pos2(
                    rect.left() + at * rect.width(),
                    rect.center().y + (rest + offset) * unit,
                )
            })
            .collect();
        let colour = |alpha: f32| scene.colour(hue, alpha * (force * 3.0).min(1.0));
        painter.add(Shape::line(
            points.clone(),
            Stroke::new(7.0 * unit, colour(0.07)),
        ));
        painter.add(Shape::line(
            points,
            Stroke::new(1.5 * unit.max(0.6), colour(0.55)),
        ));
    }
}

/// anillos que salen del boton de play en cada golpe de graves
fn heartbeat(painter: &Painter, scene: &Scene<'_>) {
    const SIDES: usize = 64;
    let rect = scene.rect;
    let unit = scene.unit();
    // el boton de play esta en el centro y un poco arriba
    let centre = pos2(rect.center().x, rect.center().y - 8.0 * unit);
    let around = |across: f32, down: f32| {
        move |side: usize| {
            let angle = side as f32 / SIDES as f32 * std::f32::consts::TAU;
            centre + vec2(angle.cos() * across, angle.sin() * down)
        }
    };

    let bass = scene.motion.calm[0];
    if bass >= INVISIBLE {
        // un halo que respira con los graves
        let edge = around((60.0 + 150.0 * bass) * unit, (30.0 + 30.0 * bass) * unit);
        let mut mesh = Mesh::default();
        mesh.colored_vertex(centre, scene.colour(0.0, 0.3 * bass));
        for side in 0..=SIDES {
            mesh.colored_vertex(edge(side), Color32::TRANSPARENT);
        }
        for side in 1..=SIDES as u32 {
            mesh.add_triangle(0, side, side + 1);
        }
        painter.add(Shape::mesh(mesh));
    }
    for ring in &scene.motion.rings {
        let done = ring.age / RING_SECONDS;
        let reach = 20.0 * unit + done * rect.width() * 0.5;
        let fade = (1.0 - done) * (1.0 - done) * ring.power;
        let point = around(reach, 20.0 * unit + reach * 0.3);
        let points: Vec<Pos2> = (0..SIDES).map(point).collect();
        painter.add(Shape::closed_line(
            points.clone(),
            Stroke::new(8.0 * unit, scene.colour(done, 0.1 * fade)),
        ));
        painter.add(Shape::closed_line(
            points,
            Stroke::new(1.8 * unit.max(0.6), scene.colour(done, 0.7 * fade)),
        ));
    }
}

/// barras que crecen desde el centro hacia arriba y hacia abajo
fn mirror(painter: &Painter, scene: &Scene<'_>) {
    let rect = scene.rect;
    let bands = scene.levels.len();
    if bands < 2 {
        return;
    }
    let gap = (2.0 * scene.unit()).max(1.0);
    let width = (rect.width() - gap * (bands - 1) as f32) / bands as f32;
    let middle = rect.center().y;
    let reach = rect.height() / 2.0 - 4.0 * scene.unit();
    let mut mesh = Mesh::default();
    for (index, (level, peak)) in scene.levels.iter().zip(scene.peaks).enumerate() {
        let left = rect.left() + index as f32 * (width + gap);
        let tone = index as f32 / (bands - 1) as f32;
        let height = level * reach;
        if height >= 0.5 {
            let inner = scene.colour(tone, 0.28);
            let outer = scene.colour(tone, 0.08);
            let upper = Rect::from_min_max(pos2(left, middle - height), pos2(left + width, middle));
            let lower = Rect::from_min_max(pos2(left, middle), pos2(left + width, middle + height));
            shaded(&mut mesh, upper, outer, inner);
            shaded(&mut mesh, lower, inner, outer);
        }
        let cap = peak * reach;
        if cap >= 2.0 {
            let colour = scene.colour(tone, 0.45);
            for side in [-1.0, 1.0] {
                let y = middle + side * (cap + 2.0);
                let mark = Rect::from_center_size(
                    pos2(left + width / 2.0, y),
                    vec2(width, 1.5 * scene.unit().max(0.6)),
                );
                shaded(&mut mesh, mark, colour, colour);
            }
        }
    }
    painter.add(Shape::mesh(mesh));
}

/// bandas inventadas para la vista previa (con un golpe de graves cada medio segundo)
pub fn sample_levels<const N: usize>(time: f32) -> [f32; N] {
    let beat = (1.0 - (time % 0.5) * 3.2).max(0.0);
    std::array::from_fn(|index| {
        let at = index as f32 / N.max(2).saturating_sub(1) as f32;
        let tune = (at * 9.0 + time * 2.1).sin() * 0.16 + (at * 23.0 - time * 3.7).sin() * 0.12;
        let kick = if at < 0.2 { beat * 0.6 } else { 0.0 };
        let tilt = 0.62 - at * 0.28;
        let floor = if at < 0.2 { -0.25 } else { 0.0 };
        (tilt + tune + kick + floor).clamp(0.04, 1.0)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// corre `seconds` a 60 cuadros con las bandas que da `levels`
    fn run(
        motion: &mut BarMotion,
        mode: PlayerBarVis,
        from: f64,
        seconds: f64,
        levels: impl Fn(f64) -> [f32; 75],
    ) -> usize {
        let frames = (seconds * 60.0) as usize;
        (0..frames)
            .filter(|frame| {
                let time = from + *frame as f64 / 60.0;
                motion.step(mode, &levels(time), time)
            })
            .count()
    }

    fn kicks(time: f64) -> [f32; 75] {
        let hit = (1.0 - (time % 0.5) * 4.0).max(0.0) as f32;
        std::array::from_fn(|band| if band < 12 { 0.2 + 0.7 * hit } else { 0.3 })
    }

    #[test]
    fn each_kick_is_one_beat_and_a_steady_bass_is_none() {
        let mut motion = BarMotion::default();
        // dos golpes por segundo durante cuatro segundos
        let beats = run(&mut motion, PlayerBarVis::Heartbeat, 0.0, 4.0, kicks);
        assert!((7..=9).contains(&beats), "{beats} beats");

        let mut motion = BarMotion::default();
        run(&mut motion, PlayerBarVis::Heartbeat, 0.0, 1.0, |_| {
            [0.6; 75]
        });
        let beats = run(&mut motion, PlayerBarVis::Heartbeat, 1.0, 3.0, |_| {
            [0.6; 75]
        });
        assert_eq!(beats, 0);

        let mut motion = BarMotion::default();
        let beats = run(&mut motion, PlayerBarVis::Heartbeat, 0.0, 2.0, |_| {
            [0.0; 75]
        });
        assert_eq!(beats, 0);
        assert!(motion.settled());
    }

    #[test]
    fn every_mode_comes_to_rest_in_silence() {
        for mode in PlayerBarVis::ALL {
            let mut motion = BarMotion::default();
            run(&mut motion, mode, 0.0, 3.0, kicks);
            assert!(!motion.settled(), "{mode:?} moves with sound");
            run(&mut motion, mode, 3.0, 5.0, |_| [0.0; 75]);
            assert!(motion.settled(), "{mode:?} rests");
        }
    }

    #[test]
    fn particles_stay_capped_and_go_when_the_mode_changes() {
        let mut motion = BarMotion::default();
        run(&mut motion, PlayerBarVis::Bubbles, 0.0, 20.0, kicks);
        assert!(!motion.bubbles.is_empty() && motion.bubbles.len() <= MOST_BUBBLES);
        run(&mut motion, PlayerBarVis::Heartbeat, 20.0, 1.0, kicks);
        assert!(motion.bubbles.is_empty() && !motion.rings.is_empty());
        assert!(motion.rings.len() <= MOST_RINGS);
    }
}
