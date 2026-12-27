use crate::config::{Module, Theme};
#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: u32,
    pub panel: u32,
    pub track: u32,
    pub text: u32,
    pub dim: u32,
    pub accent: u32,
    cool: u32,
    secondary: u32,
    third: u32,
    thermal: bool,
}
impl Theme {
    pub fn palette(self) -> Palette {
        self.palette_with(None)
    }
    pub fn palette_with(self, custom_accent: Option<u32>) -> Palette {
        let (bg, panel, track, dim, accent, secondary, third) = match self {
            Theme::Mint => (
                0x0e1216, 0x181d22, 0x323d43, 0xacbac4, 0x4be4ae, 0x6acfff, 0xc0adff,
            ),
            Theme::Amethyst => (
                0x14111e, 0x211c30, 0x403451, 0xc4b9d8, 0xc795ff, 0xfb9ed0, 0x98baff,
            ),
            Theme::Amber => (
                0x17130e, 0x251f18, 0x463929, 0xc9bbab, 0xffae45, 0xffdb77, 0xff8664,
            ),
            Theme::Cyan => (
                0x06121c, 0x0d202f, 0x253e4c, 0xabc8d9, 0x3deaff, 0x80aaff, 0x65ffd1,
            ),
            Theme::Monochrome => (
                0x101010, 0x1d1d1d, 0x3c3c3c, 0xbdbdbd, 0xffffff, 0xdedede, 0xaaaaaa,
            ),
            Theme::Thermal => (
                0x0f1416, 0x192022, 0x313e41, 0xb4c2c3, 0x63e5a0, 0xffd25c, 0xff6564,
            ),
        };
        let opaque = |v: u32| 0xff000000 | v;
        Palette {
            bg: opaque(bg),
            panel: opaque(panel),
            track: opaque(track),
            text: if self == Theme::Monochrome {
                0xfff6f6f6
            } else {
                0xfff4f7fa
            },
            dim: opaque(dim),
            accent: opaque(custom_accent.unwrap_or(accent)),
            cool: opaque(accent),
            secondary: opaque(secondary),
            third: opaque(third),
            thermal: self == Theme::Thermal,
        }
    }
}
pub fn mix(a: u32, b: u32, f: f32) -> u32 {
    let t = f.clamp(0., 1.);
    let part = |shift: u32| {
        let x = ((a >> shift) & 255) as f32;
        let y = ((b >> shift) & 255) as f32;
        ((x + (y - x) * t).round() as u32) << shift
    };
    0xff000000 | part(16) | part(8) | part(0)
}
impl Palette {
    pub fn module(self, m: Module) -> u32 {
        if self.thermal {
            return self.accent;
        }
        match m {
            Module::Fps | Module::Ram => self.accent,
            Module::Cpu | Module::Frame => self.secondary,
            Module::Gpu => self.third,
        }
    }
    pub fn level(self, val: Option<f32>, temp: bool, base: u32) -> u32 {
        let Some(v) = val else {
            return self.dim;
        };
        if !self.thermal {
            return base;
        }
        let (start, mid, end) = if temp {
            (45., 72., 90.)
        } else {
            (35., 70., 95.)
        };
        if v < mid {
            mix(self.cool, self.secondary, (v - start) / (mid - start))
        } else {
            mix(self.secondary, self.third, (v - mid) / (end - mid))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn custom_accent_preserves_thermal_scale() {
        let p = Theme::Thermal.palette_with(Some(0xc795ff));
        assert_eq!(p.accent, 0xffc795ff);
        for temp in [30., 54., 82., 95.] {
            assert_eq!(
                p.level(Some(temp), true, 0),
                Theme::Thermal.palette().level(Some(temp), true, 0)
            );
        }
    }
    #[test]
    fn thermal_transitions_and_gray() {
        let p = Theme::Thermal.palette();
        assert_eq!(p.level(Some(30.), true, 0), p.accent);
        assert_eq!(p.level(Some(72.), true, 0), p.secondary);
        assert_eq!(p.level(Some(96.), false, 0), p.third);
        for m in Module::ALL {
            let c = Theme::Monochrome.palette().module(m);
            assert_eq!(c & 255, (c >> 8) & 255);
            assert_eq!(c & 255, (c >> 16) & 255);
        }
    }
}
