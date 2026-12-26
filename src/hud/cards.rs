use super::*;
use crate::config::Metric::*;
impl Hud {
    pub(super) fn card(&self, c: &Canvas, p: Palette, m: Module, y: f32) {
        let s = self.sample;
        let label = if m == Frame { "MS" } else { m.label() };
        if m == Frame {
            c.line(
                &[(15., y), (19., y), (23., y - 6.), (27., y + 5.), (31., y)],
                1.5,
                p.dim,
            );
        } else {
            icon(c, m as usize, 23., y, p.dim);
        }
        c.text(40., y - 0.5, 13., true, mix(p.dim, p.text, 0.42), label);
        c.line(&[(81., y - 9.), (81., y + 9.)], 1., p.track);
        let ring = |x: f32, value: Option<f32>, max: f32, temp: bool, txt: String| {
            let color = p.level(value, temp, p.accent);
            c.arc(x, y, 9., 1., 2.8, p.track);
            if let Some(v) = value.filter(|&v| v > 0.) {
                c.arc(x, y, 9., v / max.max(0.1), 2.8, color);
            }
            let font = if txt.len() > 7 {
                12.
            } else if txt.contains("GiB") {
                14.
            } else {
                15.
            };
            c.text(x + 16., y - 0.5, font, true, p.text, &txt);
        };
        let end = self.size().0 - 428.;
        let show = |field| self.config.selected(m).any(|f| f == field);
        let power = |value| {
            c.line(
                &[
                    (356. + end, y - 7.),
                    (350. + end, y + 1.),
                    (355. + end, y + 1.),
                    (353. + end, y + 7.),
                    (360. + end, y - 1.),
                    (355. + end, y - 1.),
                    (356. + end, y - 7.),
                ],
                1.4,
                p.dim,
            );
            c.text(367. + end, y - 0.5, 14., true, p.text, &val(value, " W"));
        };
        match m {
            Fps | Frame if s.frames.is_none() => {
                c.line(
                    &[(100., y - 5.), (108., y), (100., y + 5.), (100., y - 5.)],
                    1.55,
                    p.accent,
                );
                c.text(119., y, 13., true, p.accent, self.fps_hint());
                c.text(375., y, 11., true, p.dim, "ETW");
            }
            Fps => {
                let mut x = 96.;
                if show(Rate) {
                    c.text(
                        x,
                        y - 1.,
                        23.,
                        true,
                        p.accent,
                        &val(s.frames.map(|f| f.fps), ""),
                    );
                    x += 65.;
                }
                if show(Low) {
                    c.text(x, y, 11., true, p.dim, "1% LOW");
                    c.text(x + 56., y, 15., true, p.text, &self.low());
                    x += 108.;
                }
                let ft = self.config.modules.frametime && self.config.selection(Frame) == 1;
                let right = end + if ft { 330. } else { 399. };
                c.chart(
                    [x, y, right - x, 22.],
                    &self.history[m as usize],
                    p.accent,
                    true,
                );
                if ft {
                    c.text(349. + end, y, 14., true, p.text, &self.ms());
                }
            }
            Frame => {
                let mut x = 98.;
                if show(Time) {
                    c.text(x, y, 17., true, p.accent, &self.ms());
                    x += 102.;
                }
                if show(Source) {
                    c.text(x, y, 14., true, p.text, &self.field_value(m, Source));
                    x += 94.;
                }
                c.chart(
                    [x, y, 395. + end - x, 26.],
                    &self.history[Frame as usize],
                    p.accent,
                    true,
                );
            }
            Cpu => {
                let mut x = 105.;
                if show(Usage) {
                    ring(x, s.cpu, 100., false, val(s.cpu, " %"));
                    x += 82.;
                }
                let auto = self.config.fields[m as usize] == 0 && !s.sensors.valid();
                if show(Temp) && !auto {
                    ring(x, s.sensors.temp, 100., true, val(s.sensors.temp, " °C"));
                    x += 78.;
                }
                if show(Clock) || (auto && self.config.cpu_clock) {
                    c.text(x - 5., y, 14., true, p.text, &self.clock());
                    x += 84.;
                }
                let watts = show(Power) && !auto;
                if watts {
                    power(s.sensors.power);
                }
                let left = x - 2.;
                let right = end + if watts { 330. } else { 399. };
                c.chart(
                    [left, y, right - left, 34.],
                    &self.history[Cpu as usize],
                    p.level(s.cpu, false, p.accent),
                    false,
                );
            }
            Gpu => {
                let g = s.gpu;
                if g.load.is_none() && g.temp.is_none() && g.power.is_none() && g.memory.is_none() {
                    c.text(
                        96.,
                        y,
                        13.,
                        false,
                        p.dim,
                        self.config
                            .language
                            .text("NVIDIA · NVML no disponible", "NVIDIA · NVML unavailable"),
                    );
                    return;
                }
                let mut x = 105.;
                if show(Usage) {
                    ring(x, g.load, 100., false, val(g.load, " %"));
                    x += 82.;
                }
                if show(Temp) {
                    ring(x, g.temp, 100., true, val(g.temp, " °C"));
                    x += 80.;
                }
                if show(Vram) {
                    ring(
                        x,
                        g.memory.map(|m| gib(m.0)),
                        g.memory.map_or(1., |m| gib(m.1)),
                        false,
                        memory(g.memory),
                    );
                }
                if show(Power) {
                    power(g.power);
                }
            }
            Ram => {
                let load = s.ram.map(percent);
                let col = p.level(load, false, p.accent);
                let mut x = 105.;
                if show(Used) {
                    ring(x, load, 100., false, memory(s.ram));
                    x += 89.;
                }
                if show(Total) {
                    if let Some((_, total)) = s.ram {
                        if show(Used) {
                            c.text(x, y, 12., false, p.dim, &format!("/ {:.0} GiB", gib(total)));
                            x += 65.;
                        } else {
                            c.text(x, y, 14., true, p.text, &self.field_value(m, Total));
                            x += 120.;
                        }
                    }
                }
                let right = end + if show(Usage) { 352. } else { 398. };
                c.bar(x, y, right - x, load.unwrap_or_default(), p.track, col);
                if show(Usage) {
                    c.text(365. + end, y, 14., true, p.text, &val(load, " %"));
                }
            }
        }
    }
}
