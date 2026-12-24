use crate::{
    canvas::Canvas,
    metrics::{Sample, gib, percent},
};

pub const WIDTH: f32 = 414.;
const MINT: u32 = 0xff4be4ae;
const WHITE: u32 = 0xfff3f6f7;
const DIM: u32 = 0xff9caab5;
const TRACK: u32 = 0xff30393f;
const LABEL: u32 = 0xffc7d0d6;
const ROW: u32 = 0xff181d22;
const HEADER: f32 = 40.;
const STEP: f32 = 46.;

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    #[default]
    Drag,
    Compact,
    Menu,
    Close,
    Fps,
    Sensors,
}

pub struct Hud {
    pub sample: Sample,
    pub demo: bool,
    pub compact: bool,
    pub fps_enabled: bool,
    pub fps_error: Option<u32>,
    pub lhm: bool,
    pub hover: Hit,
    pub cpu_history: Vec<f32>,
    pub fps_history: Vec<f32>,
}
impl Hud {
    pub fn new(demo: bool, compact: bool) -> Self {
        Self {
            sample: if demo {
                Sample::demo()
            } else {
                Sample::default()
            },
            demo,
            compact,
            fps_enabled: false,
            fps_error: None,
            lhm: false,
            hover: Hit::Drag,
            cpu_history: if demo {
                vec![
                    33., 40., 35., 34., 42., 34., 30., 41., 42., 62., 50., 48., 40., 35., 43., 35.,
                    39., 34., 33., 36., 34.,
                ]
            } else {
                vec![]
            },
            fps_history: if demo {
                vec![
                    158., 165., 162., 156., 161., 170., 166., 161., 153., 165., 168., 155., 160.,
                    170., 164., 168., 157., 161., 163., 164.,
                ]
            } else {
                vec![]
            },
        }
    }
    pub fn record(&mut self, s: Sample) {
        if self.demo {
            return;
        }
        for (history, item) in [
            (&mut self.cpu_history, s.cpu),
            (&mut self.fps_history, s.frames.map(|f| f.fps)),
        ] {
            if let Some(value) = item {
                if history.len() == 24 {
                    history.remove(0);
                }
                history.push(value);
            } else {
                history.clear();
            }
        }
        self.sample = s;
    }
    fn top(&self) -> f32 {
        if self.compact { 7. } else { HEADER }
    }
    pub fn height(&self) -> f32 {
        self.top() + STEP * 4. + 3.
    }
    pub fn hit(&self, x: f32, y: f32) -> Hit {
        if self.top() == HEADER && (4.0..37.).contains(&y) {
            if x >= 377. {
                return Hit::Close;
            }
            if x >= 345. {
                return Hit::Menu;
            }
            if x >= 313. {
                return Hit::Compact;
            }
        }
        if !self.demo && x > 87. {
            let row = y - self.top();
            if (0.0..42.).contains(&row) && self.sample.frames.is_none() {
                return Hit::Fps;
            }
            if (STEP..STEP + 42.).contains(&row)
                && x > 265.
                && (self.sample.sensors.temp.is_none() || self.sample.sensors.power.is_none())
            {
                return Hit::Sensors;
            }
        }
        Hit::Drag
    }

    pub fn paint(&self, c: &Canvas) {
        c.clear();
        let h = self.height();
        c.rect(0., 0., WIDTH - 1., h - 1., 16., 0xff384249);
        c.rect(1., 1., WIDTH - 3., h - 3., 15., 0xff0e1216);
        if self.top() == HEADER {
            self.header(c);
        }
        let s = self.sample;
        for (i, label) in ["FPS", "CPU", "GPU", "RAM"].iter().enumerate() {
            let y = self.top() + i as f32 * STEP + 21.;
            c.rect(7., y - 21., WIDTH - 15., 42., 10., ROW);
            icon(c, i, 23., y);
            c.text(40., y - 0.5, 13., true, LABEL, label);
            c.line(&[(81., y - 9.), (81., y + 9.)], 1., 0xff2a3238);
            match i {
                0 => self.fps(c, y),
                1 => {
                    gauge(c, 105., y, s.cpu, 100., "%", false);
                    let sensor = s.sensors;
                    if sensor.temp.is_none() && sensor.power.is_none() {
                        chart(c, 175., y, 94., &self.cpu_history, false);
                        if self.hover == Hit::Sensors {
                            c.rect(280., y - 13., 116., 26., 7., 0xff213b35);
                        }
                        c.text(
                            288.,
                            y,
                            12.,
                            true,
                            if self.lhm { DIM } else { MINT },
                            if self.lhm {
                                "Sin señal · °C / W"
                            } else {
                                "+  Sensores CPU"
                            },
                        );
                    } else {
                        gauge(c, 184., y, sensor.temp, 100., "°C", false);
                        chart(c, 257., y, 68., &self.cpu_history, false);
                        power(c, y, sensor.power);
                    }
                }
                2 => {
                    let gpu = s.gpu;
                    if gpu.load.is_none()
                        && gpu.temp.is_none()
                        && gpu.memory.is_none()
                        && gpu.power.is_none()
                    {
                        c.text(96., y, 13., false, DIM, "NVIDIA · NVML no disponible");
                    } else {
                        gauge(c, 105., y, gpu.load, 100., "%", false);
                        gauge(c, 184., y, gpu.temp, 100., "°C", false);
                        gauge(
                            c,
                            264.,
                            y,
                            gpu.memory.map(|m| gib(m.0)),
                            gpu.memory.map_or(1., |m| gib(m.1)),
                            "GiB",
                            true,
                        );
                        power(c, y, gpu.power);
                    }
                }
                _ => {
                    if let Some(mem) = s.ram {
                        let p = percent(mem);
                        gauge(c, 105., y, Some(gib(mem.0)), gib(mem.1), "GiB", true);
                        if self.compact && self.demo {
                            c.text(192., y, 11., true, 0xffffcc83, "DEMO");
                        } else {
                            c.text(
                                191.,
                                y,
                                12.,
                                false,
                                DIM,
                                &format!("/ {:.0} GiB", gib(mem.1)),
                            );
                        }
                        c.rect(254., y - 3., 89., 6., 3., TRACK);
                        if p > 0. {
                            c.rect(
                                254.,
                                y - 3.,
                                (89. * p / 100.).clamp(2., 89.),
                                6.,
                                3.,
                                tint(p),
                            );
                        }
                        c.text(355., y, 14., true, WHITE, &format!("{p:.0} %"));
                    } else {
                        c.text(96., y, 14., true, DIM, "—");
                    }
                }
            }
        }
    }

    fn header(&self, c: &Canvas) {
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
            MINT,
        );
        c.text(48., 19., 16., true, WHITE, "Ferrite");
        c.text(105., 20., 11., true, MINT, "HUD");
        if self.demo {
            c.rect(145., 10., 53., 20., 6., 0xff413527);
            c.text(154., 19.5, 10., true, 0xffffcc83, "DEMO");
        }
        for (x, id) in [(329., Hit::Compact), (361., Hit::Menu), (393., Hit::Close)] {
            if self.hover == id {
                c.rect(
                    x - 13.,
                    7.,
                    26.,
                    26.,
                    6.,
                    if id == Hit::Close { 0xff64343a } else { TRACK },
                );
            }
        }
        c.line(&[(322., 18.), (327., 18.), (327., 13.)], 1.5, LABEL);
        c.line(&[(321., 12.), (327., 18.)], 1.5, LABEL);
        c.line(&[(336., 22.), (331., 22.), (331., 27.)], 1.5, LABEL);
        c.line(&[(337., 28.), (331., 22.)], 1.5, LABEL);
        for x in [355., 361., 367.] {
            c.dot(x, 20., 1.45, LABEL);
        }
        c.line(&[(388., 15.), (398., 25.)], 1.5, LABEL);
        c.line(&[(398., 15.), (388., 25.)], 1.5, LABEL);
    }
    fn fps(&self, c: &Canvas, y: f32) {
        if let Some(f) = self.sample.frames {
            c.text(96., y - 1., 23., true, MINT, &format!("{:.0}", f.fps));
            c.text(161., y, 11., true, DIM, "1% LOW");
            c.text(
                215.,
                y,
                15.,
                true,
                WHITE,
                &f.low.map_or_else(|| "—".into(), |v| format!("{v:.0}")),
            );
            chart(c, 268., y, 58., &self.fps_history, true);
            c.text(342., y, 14., true, WHITE, &format!("{:.1} ms", f.ms));
        } else {
            if self.hover == Hit::Fps {
                c.rect(91., y - 14., 219., 28., 7., 0xff203933);
            }
            let label = match self.fps_error {
                Some(5) => "FPS sin permisos · Ver ayuda",
                Some(_) => "Error de captura · Ver ayuda",
                None if self.fps_enabled => "Esperando ventana DXGI…",
                _ => "Activar captura de FPS",
            };
            c.line(
                &[(100., y - 5.), (108., y), (100., y + 5.), (100., y - 5.)],
                1.55,
                MINT,
            );
            c.text(119., y, 13., true, MINT, label);
            c.text(358., y, 11., true, DIM, "DXGI");
        }
    }
}

fn tint(p: f32) -> u32 {
    if p >= 95. {
        0xffff9977
    } else if p >= 85. {
        0xffffca75
    } else {
        MINT
    }
}
fn gauge(c: &Canvas, x: f32, y: f32, value: Option<f32>, max: f32, unit: &str, decimal: bool) {
    c.arc(x, y, 9., 1., 2.8, TRACK);
    if let Some(v) = value {
        let p = (v / max.max(0.1)).clamp(0., 1.);
        if p > 0. {
            c.arc(x, y, 9., p, 2.8, if unit == "°C" { tint(v) } else { MINT });
        }
        let n = if decimal && v < 100. {
            format!("{v:.1}")
        } else {
            format!("{v:.0}")
        };
        let size = if unit == "GiB" && x > 250. && n.len() >= 4 {
            12.
        } else if unit == "GiB" {
            14.
        } else {
            15.
        };
        c.text(x + 16., y - 0.5, size, true, WHITE, &format!("{n} {unit}"));
    } else {
        c.text(x + 16., y, 14., true, DIM, "—");
    }
}
fn power(c: &Canvas, y: f32, value: Option<f32>) {
    c.line(
        &[
            (345., y - 7.),
            (339., y + 1.),
            (344., y + 1.),
            (342., y + 7.),
            (349., y - 1.),
            (344., y - 1.),
            (345., y - 7.),
        ],
        1.4,
        DIM,
    );
    c.text(
        354.,
        y - 0.5,
        if value.is_some_and(|v| v >= 1000.) {
            12.
        } else {
            14.
        },
        true,
        WHITE,
        &value.map_or_else(|| "—".into(), |x| format!("{x:.0} W")),
    );
}
fn chart(c: &Canvas, x: f32, y: f32, width: f32, data: &[f32], relative: bool) {
    if data.len() < 2 {
        c.line(&[(x, y), (x + width, y)], 1.5, TRACK);
        return;
    }
    let (a, b) = if relative {
        let min = data.iter().copied().fold(f32::INFINITY, f32::min);
        let max = data.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        (min - 3., max + 3.)
    } else {
        (0., 100.)
    };
    let pts: Vec<_> = data
        .iter()
        .enumerate()
        .map(|(i, v)| {
            (
                x + width * i as f32 / (data.len() - 1) as f32,
                y + 10. - (v - a) / (b - a) * 22.,
            )
        })
        .collect();
    c.line(&pts, 1.65, MINT);
    if let Some(&(x, y)) = pts.last() {
        c.dot(x, y, 2.25, MINT);
    }
}
fn icon(c: &Canvas, index: usize, x: f32, y: f32) {
    let draw = |points: &[(f32, f32)]| {
        let p: Vec<_> = points.iter().map(|&(a, b)| (x + a, y + b)).collect();
        c.line(&p, 1.45, DIM);
    };
    match index {
        0 => {
            draw(&[(-8., -6.), (8., -6.), (8., 4.), (-8., 4.), (-8., -6.)]);
            draw(&[(0., 4.), (0., 7.)]);
            draw(&[(-4., 7.), (4., 7.)]);
        }
        1 => {
            draw(&[(-5., -5.), (5., -5.), (5., 5.), (-5., 5.), (-5., -5.)]);
            c.rect(x - 2., y - 2., 4., 4., 1., DIM);
            for v in [-3., 0., 3.] {
                for sign in [-1., 1.] {
                    draw(&[(v, sign * 5.), (v, sign * 7.5)]);
                    draw(&[(sign * 5., v), (sign * 7.5, v)]);
                }
            }
        }
        2 => {
            draw(&[(-8., -6.), (-8., 5.), (8., 5.), (8., -5.), (-8., -5.)]);
            c.arc(x - 2., y, 2.6, 1., 1.3, DIM);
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
    fn compact_mode_moves_input_targets() {
        let mut hud = Hud::new(false, false);
        assert_eq!(hud.hit(393., 20.), Hit::Close);
        assert_eq!(hud.hit(160., 60.), Hit::Fps);
        assert_eq!(hud.hit(326., 110.), Hit::Sensors);
        hud.compact = true;
        assert_eq!(hud.hit(393., 20.), Hit::Fps);
        assert_eq!(hud.hit(326., 65.), Hit::Sensors);
        assert_eq!(hud.hit(40., 65.), Hit::Drag);
    }
    #[test]
    fn history_expires_and_demo_is_isolated() {
        let mut live = Hud::new(false, false);
        let mut demo = Hud::new(true, false);
        for n in 0..50 {
            live.record(Sample {
                cpu: Some(n as f32),
                ..Default::default()
            });
        }
        assert_eq!(live.cpu_history.len(), 24);
        assert_eq!(live.cpu_history[0], 26.);
        live.record(Sample::default());
        assert!(live.cpu_history.is_empty());
        demo.record(Sample::default());
        assert!(demo.sample.frames.is_some());
    }
}
