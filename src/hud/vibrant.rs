use super::*;
impl Hud {
    pub(super) fn vibrant(&self, c: &Canvas, p: Palette, m: Module, y: f32) {
        let lang = self.config.language;
        let s = self.sample;
        let load = match m {
            Cpu => s.cpu,
            Gpu => s.gpu.load,
            Ram => s.ram.map(percent),
            _ => None,
        };
        let tone = if matches!(m, Cpu | Gpu | Ram) {
            p.level(load, false, p.module(m))
        } else {
            p.module(m)
        };
        c.rect(16., y - 18., 3., 36., 1.5, tone);
        c.text(
            30.,
            y - 10.,
            12.,
            true,
            tone,
            if m == Frame {
                lang.text("TIEMPO", "TIME")
            } else {
                m.label()
            },
        );
        let vram = format!("{} VRAM", memory(s.gpu.memory));
        let detail = match m {
            Cpu => lang.text("Procesador", "Processor"),
            Gpu if s.gpu.memory.is_some() => &vram,
            Gpu => lang.text("Gráfica", "Graphics"),
            Ram => lang.text("Memoria", "Memory"),
            Fps => lang.text("Fotogramas", "Frames"),
            Frame => lang.text("Por frame", "Per frame"),
        };
        c.text(30., y + 10., 11., false, p.dim, detail);
        if matches!(m, Fps | Frame) && s.frames.is_none() {
            c.text(126., y, 14., true, p.accent, self.fps_hint());
            return;
        }
        let main = match m {
            Fps => val(s.frames.map(|f| f.fps), ""),
            Frame => self.ms(),
            _ => val(load, " %"),
        };
        c.text(
            121.,
            y - 6.,
            if m == Frame { 18. } else { 22. },
            true,
            p.text,
            &main,
        );
        if let Some(load) = load {
            c.bar(122., y + 14., 82., load, p.track, tone);
        } else {
            c.text(
                122.,
                y + 15.,
                10.,
                true,
                p.dim,
                if m == Fps {
                    lang.text("EN 1 SEGUNDO", "LAST SECOND")
                } else {
                    lang.text("MEDIA · 1 S", "AVG · 1 S")
                },
            );
        }
        match m {
            Fps => {
                c.text(223., y - 10., 11., true, p.dim, "1% LOW");
                c.text(223., y + 9., 16., true, tone, &self.low());
            }
            Frame => {
                let src = s
                    .frames
                    .map(|f| f.source.label().split(' ').next().unwrap_or("ETW"))
                    .unwrap_or("ETW");
                c.text(
                    223.,
                    y - 10.,
                    11.,
                    true,
                    p.dim,
                    lang.text("ORIGEN", "SOURCE"),
                );
                c.text(223., y + 9., 13., true, tone, src);
            }
            Cpu | Gpu => {
                let (t, w) = if m == Cpu {
                    (s.sensors.temp, s.sensors.power)
                } else {
                    (s.gpu.temp, s.gpu.power)
                };
                let temp = if t.is_none() && m == Cpu && self.config.cpu_clock {
                    self.clock()
                } else {
                    val(t, " °C")
                };
                c.text(223., y - 10., 14., true, p.level(t, true, tone), &temp);
                let watts = if m == Cpu && w.is_none() {
                    "Windows".to_string()
                } else {
                    val(w, " W")
                };
                c.text(223., y + 10., 12., true, p.dim, &watts);
            }
            Ram => {
                c.text(223., y - 10., 14., true, p.text, &memory(s.ram));
                if let Some((_, total)) = s.ram {
                    c.text(
                        223.,
                        y + 10.,
                        12.,
                        false,
                        p.dim,
                        &format!("{} {:.1} GiB", lang.text("de", "of"), gib(total)),
                    );
                }
                for i in 0..24 {
                    let color = if (i as f32 + 0.5) / 24. < load.unwrap_or_default() / 100. {
                        tone
                    } else {
                        p.track
                    };
                    c.rect(315. + i as f32 * 5.4, y - 11., 3.3, 22., 1.5, color);
                }
                return;
            }
        }
        for dy in [-17., 0., 17.] {
            c.line(
                &[(316., y + dy), (443., y + dy)],
                1.,
                mix(p.panel, p.track, 0.63),
            );
        }
        c.chart(
            [316., y, 125., 38.],
            &self.history[m as usize],
            tone,
            matches!(m, Frame | Fps),
        );
    }
}
