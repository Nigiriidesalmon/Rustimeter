use super::*;
fn span(m: Module) -> f32 {
    match m {
        Fps => 158.,
        Cpu | Gpu => 144.,
        Ram => 136.,
        Frame => 116.,
    }
}
impl Hud {
    pub(super) fn bar_width(&self) -> f32 {
        self.rows().map(span).sum::<f32>().max(139.) + if self.demo { 100. } else { 40. }
    }
    pub(super) fn minimal(&self, c: &Canvas, p: Palette) {
        let s = self.sample;
        let mut x = 15.;
        if self.demo {
            c.text(x, 17., 11., true, p.dim, "DEMO");
            x += 60.;
        }
        if self.rows().next().is_none() {
            c.text(
                x,
                17.,
                12.,
                true,
                p.accent,
                self.config.language.text("Abrir ajustes", "Open settings"),
            );
        }
        for m in self.rows() {
            c.text(
                x,
                17.5,
                11.,
                true,
                p.dim,
                if m == Frame { "FT" } else { m.label() },
            );
            match m {
                Fps => {
                    c.text(
                        x + 29.,
                        17.,
                        16.,
                        true,
                        p.accent,
                        &val(s.frames.map(|a| a.fps), ""),
                    );
                    c.text(x + 79., 17., 11., true, p.dim, "1%");
                    c.text(x + 100., 17., 14., true, p.text, &self.low());
                }
                Cpu | Gpu => {
                    let (load, t) = if m == Cpu {
                        (s.cpu, s.sensors.temp)
                    } else {
                        (s.gpu.load, s.gpu.temp)
                    };
                    c.text(
                        x + 31.,
                        17.,
                        14.,
                        true,
                        p.level(load, false, p.accent),
                        &val(load, "%"),
                    );
                    if m == Cpu && t.is_none() {
                        if self.config.cpu_clock {
                            c.text(
                                x + 79.,
                                17.5,
                                11.,
                                true,
                                p.text,
                                &self.clock().replace(' ', ""),
                            );
                        } else {
                            c.text(x + 82., 17., 13., true, p.dim, "—");
                        }
                    } else {
                        c.text(
                            x + 82.,
                            17.,
                            13.,
                            true,
                            p.level(t, true, p.text),
                            &val(t, "°C"),
                        );
                    }
                }
                Ram => c.text(
                    x + 36.,
                    17.,
                    14.,
                    true,
                    p.level(s.ram.map(percent), false, p.accent),
                    &memory(s.ram),
                ),
                Frame => c.text(x + 26., 17., 14., true, p.text, &self.ms()),
            }
            x += span(m);
            c.line(&[(x - 13., 10.), (x - 13., 26.)], 1., p.track);
        }
        let center = self.bar_width() - 20.;
        if self.hover == Hit::Menu {
            c.rect(center - 13., 5., 26., 26., 6., p.track);
        }
        for i in [-6., 0., 6.] {
            c.dot(center + i, 18., 1.5, p.text);
        }
    }
}
