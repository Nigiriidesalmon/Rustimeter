use super::*;
use crate::config::Metric::*;
fn start(m: Module) -> f32 {
    match m {
        Fps => 29.,
        Cpu | Gpu => 31.,
        Ram => 36.,
        Frame => 26.,
    }
}
fn span(h: &Hud, m: Module) -> f32 {
    start(m) + h.config.selected(m).map(|field| field.width()).sum::<f32>() + 18.
}
impl Hud {
    pub(super) fn bar_width(&self) -> f32 {
        self.rows().map(|m| span(self, m)).sum::<f32>().max(139.)
            + if self.demo { 100. } else { 40. }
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
            let mut pos = x + start(m);
            for field in self.config.selected(m) {
                let color = self.field_color(m, field, p, p.text);
                match field {
                    Low => {
                        c.text(pos, 17., 11., true, p.dim, "1%");
                        c.text(pos + 21., 17., 14., true, p.text, &self.low());
                    }
                    Temp if m == Cpu
                        && s.sensors.temp.is_none()
                        && self.config.fields[m as usize] == 0
                        && self.config.cpu_clock =>
                    {
                        c.text(
                            pos - 3.,
                            17.5,
                            11.,
                            true,
                            p.text,
                            &self.clock().replace(' ', ""),
                        );
                    }
                    _ => {
                        let size = match field {
                            Rate => 16.,
                            Temp | Power => 13.,
                            _ => 14.,
                        };
                        c.text(pos, 17., size, true, color, &self.field_value(m, field));
                    }
                }
                pos += field.width();
            }
            x += span(self, m);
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
