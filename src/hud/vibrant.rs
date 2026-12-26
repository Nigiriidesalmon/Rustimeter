use super::*;
use crate::config::Metric::*;
impl Hud {
    pub(super) fn vibrant(&self, c: &Canvas, p: Palette, m: Module, y: f32) {
        let show = |field| self.config.selected(m).any(|f| f == field);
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
        let clock = self.clock();
        let detail = match m {
            Cpu if show(Clock) && (show(Usage) || show(Temp) || show(Power)) => &clock,
            Cpu => lang.text("Procesador", "Processor"),
            Gpu if show(Vram)
                && s.gpu.memory.is_some()
                && self.config.selection(m).count_ones() > 1 =>
            {
                &vram
            }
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
        let primary = if m == Ram && show(Usage) {
            Usage
        } else {
            self.config.selected(m).next().unwrap_or(Usage)
        };
        let main = match primary {
            Usage => val(load, " %"),
            Low => self.low(),
            Temp => val(self.level_value(m, Temp), " °C"),
            Power => val(
                if m == Cpu {
                    s.sensors.power
                } else {
                    s.gpu.power
                },
                " W",
            ),
            _ => self.field_value(m, primary),
        };
        let main_color = if primary == Temp {
            p.level(self.level_value(m, Temp), true, tone)
        } else {
            p.text
        };
        let large = matches!(primary, Rate | Low | Usage | Temp | Power);
        c.text(
            121.,
            y - 6.,
            if large {
                22.
            } else if matches!(primary, Used | Total | Vram | Clock | Source) {
                15.
            } else {
                18.
            },
            true,
            main_color,
            &main,
        );
        if let (Usage, Some(v)) = (primary, load) {
            c.bar(122., y + 14., 82., v, p.track, tone);
        } else {
            let label = match primary {
                Rate => lang.text("EN 1 SEGUNDO", "LAST SECOND"),
                Time => lang.text("MEDIA · 1 S", "AVG · 1 S"),
                _ => primary.label(lang),
            };
            c.text(122., y + 15., 10., true, p.dim, label);
        }
        match m {
            Fps if show(Low) && primary != Low => {
                c.text(223., y - 10., 11., true, p.dim, "1% LOW");
                c.text(223., y + 9., 16., true, tone, &self.low());
            }
            Frame if show(Source) && primary != Source => {
                c.text(
                    223.,
                    y - 10.,
                    11.,
                    true,
                    p.dim,
                    lang.text("ORIGEN", "SOURCE"),
                );
                c.text(223., y + 9., 13., true, tone, &self.field_value(m, Source));
            }
            Fps | Frame => {}
            Cpu | Gpu => {
                let (t, w) = if m == Cpu {
                    (s.sensors.temp, s.sensors.power)
                } else {
                    (s.gpu.temp, s.gpu.power)
                };
                let automatic = m == Cpu && self.config.fields[Cpu as usize] == 0;
                if show(Temp) && primary != Temp {
                    let temp = if t.is_none() && automatic && self.config.cpu_clock {
                        clock
                    } else {
                        val(t, " °C")
                    };
                    c.text(223., y - 10., 14., true, p.level(t, true, tone), &temp);
                }
                if show(Power) && primary != Power {
                    let watts = if automatic && w.is_none() {
                        "Windows".to_string()
                    } else {
                        val(w, " W")
                    };
                    c.text(223., y + 10., 12., true, p.dim, &watts);
                }
            }
            Ram => {
                if show(Used) && primary != Used {
                    c.text(223., y - 10., 14., true, p.text, &memory(s.ram));
                }
                if show(Total) && primary != Total {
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
