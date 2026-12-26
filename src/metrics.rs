use crate::{
    fps::Stats,
    nvidia::Nvml,
    sensors::{self, Provider, Sensors},
};
use windows_sys::Win32::{
    Foundation::FILETIME,
    System::{
        SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX},
        Threading::GetSystemTimes,
    },
};

pub const GIB: u64 = 1 << 30;
pub fn percent((used, total): (u64, u64)) -> f32 {
    100. * used as f32 / total.max(1) as f32
}
pub fn gib(bytes: u64) -> f32 {
    bytes as f32 / GIB as f32
}

#[derive(Default, Debug, Clone, Copy)]
pub struct Gpu {
    pub temp: Option<f32>,
    pub load: Option<f32>,
    pub power: Option<f32>,
    pub memory: Option<(u64, u64)>,
}

#[derive(Default, Debug, Clone, Copy)]
pub struct Sample {
    pub cpu: Option<f32>,
    pub clock: Option<sensors::pdh::Clock>,
    pub provider: Provider,
    pub pawn: sensors::PawnStatus,
    pub sensors: Sensors,
    pub gpu: Gpu,
    pub ram: Option<(u64, u64)>,
    pub frames: Option<Stats>,
}

impl Sample {
    pub fn demo() -> Self {
        Self {
            cpu: Some(34.),
            clock: Some(sensors::pdh::Clock::Reported(4380.)),
            provider: Provider::Demo,
            pawn: Default::default(),
            sensors: Sensors {
                temp: Some(48.),
                power: Some(58.),
            },
            gpu: Gpu {
                temp: Some(61.),
                load: Some(72.),
                memory: Some((43 * GIB / 10, 8 * GIB)),
                power: Some(148.),
            },
            ram: Some((166 * GIB / 10, 32 * GIB)),
            frames: Some(Stats {
                source: Default::default(),
                fps: 164.,
                low: Some(128.),
                ms: 6.1,
                recent_ms: [6.1; 32],
            }),
        }
    }
}

fn cpu_times() -> Option<(u64, u64)> {
    let mut time = [FILETIME::default(); 3];
    let [idle, kernel, user] = &mut time;
    if unsafe { GetSystemTimes(idle, kernel, user) } == 0 {
        return None;
    }
    let [idle, kernel, user] =
        time.map(|t| (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime));
    Some((idle, kernel + user))
}
fn cpu_percent(prev: (u64, u64), now: (u64, u64)) -> Option<f32> {
    // Windows includes the idle time in kernel time.
    let idle = now.0.checked_sub(prev.0)?;
    let total = now.1.checked_sub(prev.1)?;
    if total == 0 {
        return None;
    }
    Some(percent((total.saturating_sub(idle), total)))
}
fn ram() -> Option<(u64, u64)> {
    let mut mem = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    if unsafe { GlobalMemoryStatusEx(&mut mem) } == 0 || mem.ullTotalPhys == 0 {
        return None;
    }
    Some((
        mem.ullTotalPhys.saturating_sub(mem.ullAvailPhys),
        mem.ullTotalPhys,
    ))
}

pub struct Monitor {
    nv: Option<Nvml>,
    external: sensors::Chain,
    pdh: Option<sensors::pdh::Counters>,
    previous: Option<(u64, u64)>,
}
impl Monitor {
    pub fn new(port: Option<u16>) -> Self {
        Self {
            previous: cpu_times(),
            nv: Nvml::open(),
            external: sensors::Chain::new(port),
            pdh: sensors::pdh::Counters::new(),
        }
    }
    pub fn sample(&mut self) -> Sample {
        let (sensors, provider) = self.external.read();
        let (clock, pdh_load) = self
            .pdh
            .as_mut()
            .map(sensors::pdh::Counters::read)
            .unwrap_or_default();
        let now = cpu_times();
        let cpu = self.previous.zip(now).and_then(|(a, b)| cpu_percent(a, b));
        self.previous = now;
        Sample {
            cpu: pdh_load.or(cpu),
            clock,
            provider,
            pawn: self.external.pawn,
            ram: ram(),
            gpu: self.nv.as_ref().map(Nvml::sample).unwrap_or_default(),
            sensors,
            frames: None,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn load_accounts_for_idle_time() {
        assert_eq!(cpu_percent((20, 100), (95, 200)), Some(25.));
        assert_eq!(cpu_percent((0, 100), (0, 100)), None);
        assert_eq!(cpu_percent((0, 100), (0, 50)), None);
    }
    #[test]
    fn binary_memory_units() {
        assert_eq!(gib(8 * GIB), 8.);
        assert_eq!(percent((3 * GIB, 8 * GIB)), 37.5);
    }
}
