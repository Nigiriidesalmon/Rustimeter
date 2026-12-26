use super::*;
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
        let power = |value| {
            c.line(
                &[
                    (356., y - 7.),
                    (350., y + 1.),
                    (355., y + 1.),
                    (353., y + 7.),
                    (360., y - 1.),
                    (355., y - 1.),
                    (356., y - 7.),
                ],
                1.4,
                p.dim,
            );
            c.text(367., y - 0.5, 14., true, p.text, &val(value, " W"));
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
                c.text(
                    96.,
                    y - 1.,
                    23.,
                    true,
                    p.accent,
                    &val(s.frames.map(|f| f.fps), ""),
                );
                c.text(161., y, 11., true, p.dim, "1% LOW");
                c.text(217., y, 15., true, p.text, &self.low());
                let ft = self.config.modules.frametime;
                c.chart(
                    [269., y, if ft { 61. } else { 130. }, 22.],
                    &self.history[m as usize],
                    p.accent,
                    true,
                );
                if ft {
                    c.text(349., y, 14., true, p.text, &self.ms());
                }
            }
            Frame => {
                c.text(98., y, 17., true, p.accent, &self.ms());
                c.chart(
                    [200., y, 195., 26.],
                    &self.history[Frame as usize],
                    p.accent,
                    true,
                );
            }
            Cpu => {
                let color = p.level(s.cpu, false, p.accent);
                ring(105., s.cpu, 100., false, val(s.cpu, " %"));
                if s.sensors.valid() {
                    ring(187., s.sensors.temp, 100., true, val(s.sensors.temp, " °C"));
                    c.chart(
                        [263., y, 67., 34.],
                        &self.history[Cpu as usize],
                        color,
                        false,
                    );
                    power(s.sensors.power);
                } else if self.config.cpu_clock {
                    c.chart(
                        [185., y, 114., 34.],
                        &self.history[Cpu as usize],
                        color,
                        false,
                    );
                    c.text(326., y, 14., true, p.text, &self.clock());
                } else {
                    c.chart(
                        [185., y, 205., 34.],
                        &self.history[Cpu as usize],
                        color,
                        false,
                    );
                }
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
                ring(105., g.load, 100., false, val(g.load, " %"));
                ring(187., g.temp, 100., true, val(g.temp, " °C"));
                ring(
                    267.,
                    g.memory.map(|m| gib(m.0)),
                    g.memory.map_or(1., |m| gib(m.1)),
                    false,
                    memory(g.memory),
                );
                power(g.power);
            }
            Ram => {
                let load = s.ram.map(percent);
                let col = p.level(load, false, p.accent);
                ring(105., load, 100., false, memory(s.ram));
                if let Some((_, total)) = s.ram {
                    c.text(
                        194.,
                        y,
                        12.,
                        false,
                        p.dim,
                        &format!("/ {:.0} GiB", gib(total)),
                    );
                }
                c.bar(259., y, 93., load.unwrap_or_default(), p.track, col);
                c.text(365., y, 14., true, p.text, &val(load, " %"));
            }
        }
    }
}
