//! Value formatting and thermal colors. Each layout owns its typography and geometry.
use super::*;
use crate::config::Metric::{self, *};

impl Metric {
    pub(super) fn width(self) -> f32 {
        match self {
            Usage => 51.,
            Rate => 50.,
            Temp => 55.,
            Power => 55.,
            Low => 61.,
            Clock => 85.,
            Time => 72.,
            Vram | Used => 82.,
            Total => 116.,
            Source => 100.,
        }
    }
}
impl Hud {
    pub(super) fn level_value(&self, m: Module, f: Metric) -> Option<f32> {
        let s = self.sample;
        match (m, f) {
            (Cpu, Usage) => s.cpu,
            (Cpu, Temp) => s.sensors.temp,
            (Gpu, Usage) => s.gpu.load,
            (Gpu, Temp) => s.gpu.temp,
            (Ram, Usage) => s.ram.map(percent),
            _ => None,
        }
    }
    pub(super) fn field_color(&self, m: Module, f: Metric, p: Palette, base: u32) -> u32 {
        match f {
            Usage | Temp => p.level(
                self.level_value(m, f),
                f == Temp,
                if f == Usage { p.accent } else { base },
            ),
            Used => p.level(self.sample.ram.map(percent), false, p.accent),
            Vram => p.level(self.sample.gpu.memory.map(percent), false, p.accent),
            Rate => p.accent,
            _ => base,
        }
    }
    pub(super) fn field_value(&self, m: Module, f: Metric) -> String {
        let s = self.sample;
        match f {
            Usage => val(self.level_value(m, f), "%"),
            Temp => val(self.level_value(m, f), "°C"),
            Power => val(
                if m == Cpu {
                    s.sensors.power
                } else {
                    s.gpu.power
                },
                "W",
            ),
            Clock => self.clock(),
            Vram => memory(s.gpu.memory),
            Used => memory(s.ram),
            Total => s.ram.map_or_else(
                || "—".into(),
                |(_, total)| format!("{:.0} GiB total", gib(total)),
            ),
            Rate => val(s.frames.map(|v| v.fps), ""),
            Low => format!("1%  {}", self.low()),
            Time => self.ms(),
            Source => s
                .frames
                .map_or("—", |v| {
                    v.source.label().split_whitespace().next().unwrap_or("ETW")
                })
                .into(),
        }
    }
}
