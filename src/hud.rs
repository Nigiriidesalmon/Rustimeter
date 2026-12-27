//! Shared HUD model. Each layout consumes the same sample and the same palette.
mod cards;
mod fields;
mod minimal;
mod vibrant;
use crate::{
    canvas::Canvas,
    config::{Config, Layout, Module},
    metrics::{Sample, gib, percent},
    palette::{Palette, mix},
};
use Module::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Hit {
    #[default]
    Drag,
    Compact,
    Menu,
    Close,
}
pub struct Hud {
    pub config: Config,
    pub demo: bool,
    pub editing_fields: bool,
    pub settings_tab: crate::settings::Tab,
    pub update: crate::updater::State,
    pub startup: crate::startup::State,
    pub sample: Sample,
    pub hover: Hit,
    pub fps_error: Option<u32>,
    pub providers: [bool; 3],
    history: [Vec<f32>; 5],
}
fn val(v: Option<f32>, unit: &str) -> String {
    v.map_or_else(|| "—".into(), |v| format!("{v:.0}{unit}"))
}
fn memory(m: Option<(u64, u64)>) -> String {
    m.map_or_else(|| "—".into(), |(used, _)| format!("{:.1} GiB", gib(used)))
}
impl Hud {
    pub fn new(config: Config, demo: bool) -> Self {
        let mut h = Self {
            config,
            demo,
            editing_fields: false,
            settings_tab: crate::settings::Tab::default(),
            update: Default::default(),
            startup: Default::default(),
            sample: Sample::default(),
            hover: Hit::Drag,
            fps_error: None,
            providers: [false; 3],
            history: Default::default(),
        };
        if demo {
            h.sample = Sample::demo();
            for (i, &v) in [
                5., 7., 6., 8., 12., 6., 8., 4., 5., 8., 9., 5., 6., 10., 11., 6., 9., 8., 10., 7.,
                9., 4., 3., 5., 6., 8., 9., 6., 10., 8., 7., 6.,
            ]
            .iter()
            .enumerate()
            {
                h.history[Fps as usize].push(152. + 2. * v);
                h.history[Cpu as usize].push(10. + 4. * v + if i == 17 { 35. } else { 0. });
                h.history[Gpu as usize].push(54. + 3. * v + if i % 3 == 0 { 7. } else { 0. });
                h.history[Frame as usize]
                    .push(1000. / (152. + 2. * v) + if i == 7 || i == 20 { 0.8 } else { 0. });
            }
        }
        h
    }
    pub fn record(&mut self, s: Sample) {
        if self.demo {
            return;
        }
        for (m, v) in [
            (Cpu, s.cpu),
            (Gpu, s.gpu.load),
            (Fps, s.frames.map(|f| f.fps)),
        ] {
            let history = &mut self.history[m as usize];
            if let Some(v) = v {
                if history.len() == 48 {
                    history.remove(0);
                }
                history.push(v);
            } else {
                history.clear();
            }
        }
        // Use the last individual frame intervals to make short spikes visible.
        let pacing = &mut self.history[Frame as usize];
        pacing.clear();
        if let Some(stats) = s.frames {
            pacing.extend(stats.recent_ms.into_iter().filter(|&v| v > 0.));
        }
        self.sample = s;
    }
    pub fn clear_frames(&mut self) {
        self.sample.frames = None;
        self.history[Fps as usize].clear();
        self.history[Frame as usize].clear();
        self.providers = [false; 3];
        self.fps_error = None;
    }
    pub fn fps_status(&self) -> String {
        if self.demo {
            return self
                .config
                .language
                .text("Datos de demostración", "Demo data")
                .into();
        }
        if !self.config.capture {
            return self
                .config
                .language
                .text("Captura desactivada", "Capture disabled")
                .into();
        }
        if !self.config.wants_fps() {
            return self
                .config
                .language
                .text("FPS y frametime ocultos", "FPS and frame time hidden")
                .into();
        }
        if let Some(e) = self.fps_error {
            return match e {
                5 => self
                    .config
                    .language
                    .text(
                        "Se necesitan permisos de registro",
                        "Tracing permissions required",
                    )
                    .into(),
                183 => self
                    .config
                    .language
                    .text(
                        "Ya hay una sesión de Rustimeter activa",
                        "A Rustimeter session is already running",
                    )
                    .into(),
                _ => format!(
                    "ETW {e} · {}",
                    self.config
                        .language
                        .text("Pulsa para reintentar", "Click to retry")
                ),
            };
        }
        self.sample
            .frames
            .map(|f| {
                format!(
                    "{} · {}",
                    self.config.language.text("En directo", "Live"),
                    f.source.label()
                )
            })
            .unwrap_or_else(|| {
                self.config
                    .language
                    .text(
                        "Esperando una presentación del juego",
                        "Waiting for the game to present a frame",
                    )
                    .into()
            })
    }
    fn fps_hint(&self) -> &'static str {
        match self.fps_error {
            Some(5) => self.config.language.text(
                "Activar con permisos · Ajustes",
                "Enable as admin · Settings",
            ),
            Some(_) => self
                .config
                .language
                .text("Revisar captura · Ajustes", "Check capture · Settings"),
            None if !self.config.capture => self
                .config
                .language
                .text("Activar captura · Ajustes", "Enable capture · Settings"),
            _ => self
                .config
                .language
                .text("Esperando juego…", "Waiting for game…"),
        }
    }
    fn clock(&self) -> String {
        self.sample
            .clock
            .map(crate::sensors::pdh::Clock::mhz)
            .map_or_else(|| "—".into(), |v| format!("{:.2} GHz", v / 1000.))
    }
    fn low(&self) -> String {
        val(self.sample.frames.and_then(|f| f.low), "")
    }
    fn ms(&self) -> String {
        self.sample
            .frames
            .map_or_else(|| "—".to_string(), |f| format!("{:.1} ms", f.ms))
    }
    fn compact(&self) -> bool {
        self.config.compact && !self.demo
    }
    fn top(&self) -> f32 {
        if self.compact() { 7. } else { 40. }
    }
    // Keep the compact default, but respect an explicit move of Frametime.
    fn inline_time(&self) -> bool {
        let c = self.config;
        c.layout == Layout::Cards
            && c.modules.fps
            && c.modules.frametime
            && c.order.last() == Some(&Frame)
            && c.selection(Frame) == 1
    }
    fn rows(&self) -> impl Iterator<Item = Module> {
        let inline = self.inline_time();
        self.config
            .ordered_visible()
            .filter(move |&m| m != Frame || !inline)
    }
    fn step(&self) -> f32 {
        if self.config.layout == Layout::Vibrant {
            67.
        } else {
            46.
        }
    }
    pub fn size(&self) -> (f32, f32) {
        if self.config.layout == Layout::Minimal {
            return (self.bar_width(), 36.);
        }
        let w = if self.config.layout == Layout::Cards {
            if self.config.modules.cpu && self.config.selection(Cpu) == 15 {
                512.
            } else {
                428.
            }
        } else {
            464.
        };
        (
            w,
            self.top() + self.step() * self.rows().count().max(1) as f32 + 3.,
        )
    }
    pub fn hit(&self, x: f32, y: f32) -> Hit {
        let w = self.size().0;
        if self.config.layout == Layout::Minimal {
            return if x > w - 36. { Hit::Menu } else { Hit::Drag };
        }
        if !self.compact() && (4.0..37.).contains(&y) {
            if x >= w - 37. {
                return Hit::Close;
            }
            if x >= w - 69. {
                return Hit::Menu;
            }
            if x >= w - 101. && !self.demo {
                return Hit::Compact;
            }
        }
        if y >= self.top() && x > 87. {
            let row = self.rows().nth(((y - self.top()) / self.step()) as usize);
            if (matches!(row, Some(Fps | Frame)) && self.sample.frames.is_none()) || row.is_none() {
                return Hit::Menu;
            }
        }
        Hit::Drag
    }
    pub fn paint(&self, c: &Canvas) {
        c.clear();
        let p = self.config.theme.palette_with(self.config.accent);
        let (w, h) = self.size();
        let opacity = self.config.opacity;
        let text_only = self.config.text_only;
        let bar = self.config.layout == Layout::Minimal;
        let radius = if bar { 10. } else { 16. };
        // Fully transparent pixels pass mouse input through layered windows.
        if (text_only || opacity == 0) && !self.config.click_through {
            c.rect(0., 0., w - 1., h - 1., radius, 0x01000000);
        }
        if !text_only {
            c.background([0., 0., w - 1., h - 1.], radius, p.track, opacity);
            c.background([1., 1., w - 3., h - 3.], radius - 1., p.bg, opacity);
        }
        c.set_shadow(text_only);
        if bar {
            self.minimal(c, p);
            c.set_shadow(false);
            return;
        }
        if !self.compact() {
            self.header(c, p, w);
        }
        if self.rows().next().is_none() {
            c.text(
                20.,
                self.top() + 21.,
                14.,
                true,
                p.accent,
                self.config.language.text(
                    "Selecciona módulos en Ajustes",
                    "Select modules in Settings",
                ),
            );
        }
        for (i, m) in self.rows().enumerate() {
            let y = self.top() + i as f32 * self.step();
            if !text_only {
                c.background([7., y, w - 15., self.step() - 4.], 10., p.panel, opacity);
            }
            if self.config.layout == Layout::Cards {
                self.card(c, p, m, y + 21.);
            } else {
                self.vibrant(c, p, m, y + 31.);
            }
        }
        c.set_shadow(false);
    }
    fn header(&self, c: &Canvas, p: Palette, w: f32) {
        c.line(
            &[
                (16., 21.),
                (21., 21.),
                (25., 12.),
                (30., 28.),
                (34., 18.),
                (39., 18.),
            ],
            2.6,
            p.accent,
        );
        c.text(48., 19., 16., true, p.text, "Rustimeter");
        if self.demo {
            c.text(150., 20., 11., true, p.dim, "DEMO");
        }
        for (x, id) in [
            (w - 85., Hit::Compact),
            (w - 53., Hit::Menu),
            (w - 21., Hit::Close),
        ] {
            if self.hover == id {
                c.rect(x - 13., 7., 26., 26., 6., p.track);
            }
        }
        let x = w - 85.;
        if !self.demo {
            c.line(&[(x - 7., 18.), (x - 2., 18.), (x - 2., 13.)], 1.5, p.dim);
            c.line(&[(x - 8., 12.), (x - 2., 18.)], 1.5, p.dim);
            c.line(&[(x + 7., 22.), (x + 2., 22.), (x + 2., 27.)], 1.5, p.dim);
            c.line(&[(x + 8., 28.), (x + 2., 22.)], 1.5, p.dim);
        }
        for x in [w - 59., w - 53., w - 47.] {
            c.dot(x, 20., 1.5, p.text);
        }
        c.line(&[(w - 26., 15.), (w - 16., 25.)], 1.5, p.dim);
        c.line(&[(w - 26., 25.), (w - 16., 15.)], 1.5, p.dim);
    }
}
fn icon(c: &Canvas, index: usize, x: f32, y: f32, dim: u32) {
    let draw = |points: &[(f32, f32)]| {
        let p: Vec<_> = points.iter().map(|&(a, b)| (x + a, y + b)).collect();
        c.line(&p, 1.45, dim);
    };
    match index {
        0 => {
            draw(&[(-8., -6.), (8., -6.), (8., 4.), (-8., 4.), (-8., -6.)]);
            draw(&[(0., 4.), (0., 7.)]);
            draw(&[(-4., 7.), (4., 7.)]);
        }
        1 => {
            draw(&[(-5., -5.), (5., -5.), (5., 5.), (-5., 5.), (-5., -5.)]);
            c.rect(x - 2., y - 2., 4., 4., 1., dim);
            for v in [-3., 0., 3.] {
                for sign in [-1., 1.] {
                    draw(&[(v, sign * 5.), (v, sign * 7.5)]);
                    draw(&[(sign * 5., v), (sign * 7.5, v)]);
                }
            }
        }
        2 => {
            draw(&[(-8., -6.), (-8., 5.), (8., 5.), (8., -5.), (-8., -5.)]);
            c.arc(x - 2., y, 2.6, 1., 1.3, dim);
            draw(&[(4., -2.), (4., 2.)]);
            draw(&[(-5., 7.), (3., 7.)]);
        }
        _ => {
            draw(&[(-8., -5.), (8., -5.), (8., 4.), (-8., 4.), (-8., -5.)]);
            for v in [-5., -1.6, 1.6, 5.] {
                draw(&[(v, -2.), (v, 1.)]);
                draw(&[(v, 4.), (v, 6.)]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moving_frametime_out_of_the_last_slot_creates_a_card() {
        let mut h = Hud::new(
            Config {
                layout: Layout::Cards,
                ..Default::default()
            },
            true,
        );
        let height = h.size().1;
        assert!(h.inline_time());
        h.config.move_module(Frame, -1);
        assert_eq!(h.rows().collect::<Vec<_>>(), [Fps, Cpu, Gpu, Frame, Ram]);
        assert!(h.size().1 > height);
        h.config.move_module(Frame, 1);
        assert_eq!(h.size().1, height);
    }
    #[test]
    fn restoring_metrics_preserves_rendering() {
        use crate::{
            canvas::Runtime,
            config::{Language, Theme},
        };
        let lang = Language::Es;
        let _runtime = Runtime::start(lang).unwrap();
        let path =
            std::env::temp_dir().join(format!("rustimeter-render-{}.png", std::process::id()));
        let render = |hud: &Hud| {
            let (w, h) = hud.size();
            let canvas = Canvas::new(w, h, 1., lang).unwrap();
            hud.paint(&canvas);
            canvas.save(&path, lang).unwrap();
            let bytes = std::fs::read(&path).unwrap();
            std::fs::remove_file(&path).unwrap();
            bytes
        };
        for layout in Layout::ALL {
            let mut hud = Hud::new(
                Config {
                    layout,
                    theme: Theme::Thermal,
                    ..Default::default()
                },
                true,
            );
            let before = render(&hud);
            for (m, i) in [(Cpu, 0), (Cpu, 2), (Gpu, 1), (Fps, 1), (Ram, 1), (Frame, 1)] {
                hud.config.toggle_metric(m, i);
                assert!(render(&hud) != before, "{layout:?} {m:?} did not change");
                hud.config.toggle_metric(m, i);
                assert!(render(&hud) == before, "{layout:?} {m:?} not restored");
            }
            if layout != Layout::Minimal {
                hud.config.fields[Cpu as usize] = 6;
                let with_chart = render(&hud);
                hud.history[Cpu as usize].clear();
                assert!(render(&hud) != with_chart, "{layout:?} missing CPU chart");
            }
        }
    }
    #[test]
    fn compact_preserves_drag_and_settings_targets() {
        let mut h = Hud::new(Config::default(), false);
        assert_eq!(h.hit(405., 20.), Hit::Close);
        assert_eq!(h.hit(374., 20.), Hit::Menu);
        h.config.compact = true;
        assert_eq!(h.hit(40., 20.), Hit::Drag);
        assert_eq!(h.hit(300., 20.), Hit::Menu);
        h.config.layout = Layout::Minimal;
        assert_eq!(h.hit(h.size().0 - 18., 14.), Hit::Menu);
    }
    #[test]
    fn independent_frame_and_bounded_history() {
        let mut h = Hud::new(Config::default(), false);
        for _ in 0..80 {
            h.record(Sample::demo());
        }
        assert_eq!(h.history[Gpu as usize].len(), 48);
        assert_eq!(h.rows().count(), 4);
        h.config.modules.flip(Fps);
        assert!(h.rows().any(|m| m == Frame));
        h.record(Sample::default());
        assert!(h.history[Frame as usize].is_empty());
    }
}
