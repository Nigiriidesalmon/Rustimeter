//! Prioritized CPU telemetry. Slow COM queries never block the sampler.
mod http;
mod hwinfo;
pub mod pdh;
mod wmi;

use std::{
    sync::mpsc::{self, Receiver, SyncSender},
    thread,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Sensors {
    pub temp: Option<f32>,
    pub power: Option<f32>,
}
impl Sensors {
    pub fn valid(self) -> bool {
        self.temp.is_some() || self.power.is_some()
    }
}
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub enum Provider {
    HwInfo,
    Libre,
    Open,
    Http,
    Acpi,
    #[default]
    Windows,
    Demo,
}
impl Provider {
    pub fn name(self, lang: crate::config::Language) -> &'static str {
        match self {
            Self::HwInfo => "HWiNFO · Shared Memory",
            Self::Libre => "LibreHardwareMonitor · WMI",
            Self::Open => "OpenHardwareMonitor · WMI",
            Self::Http => lang.text(
                "LibreHardwareMonitor · HTTP local",
                "LibreHardwareMonitor · local HTTP",
            ),
            Self::Acpi => lang.text("Windows · Zona ACPI", "Windows · ACPI zone"),
            Self::Windows => "Windows",
            Self::Demo => "Demo",
        }
    }
}
#[derive(Default)]
struct Candidates {
    values: Sensors,
    thermal_rank: u8,
    power_rank: u8,
}
impl Candidates {
    fn add(&mut self, temperature: bool, name: &str, v: f32) {
        let s = name.to_ascii_lowercase();
        if s.contains("gpu")
            || s.contains("limit")
            || s.contains("distance")
            || s.contains("offset")
        {
            return;
        }
        if temperature && (0.0..=150.).contains(&v) {
            let rank = if s.contains("tctl/tdie") {
                6
            } else if s.contains("package") {
                5
            } else if s.contains("tdie") || s.contains("tctl") {
                4
            } else if s == "cpu"
                || s == "cpu core"
                || s.contains("core average")
                || s.contains("core max")
            {
                3
            } else if s.contains("core #") || s.contains("cpu core #") {
                1
            } else {
                0
            };
            if rank > self.thermal_rank
                || (rank == 1 && self.thermal_rank == 1 && self.values.temp.is_some_and(|t| t < v))
            {
                self.thermal_rank = rank;
                self.values.temp = Some(v);
            }
        } else if !temperature && (0.0..=2000.).contains(&v) {
            let rank = if s.contains("package") {
                4
            } else if s.contains("ppt") {
                3
            } else if s == "cpu power" || s == "cpu total" {
                2
            } else {
                0
            };
            if rank > self.power_rank {
                self.values.power = Some(v);
                self.power_rank = rank;
            }
        }
    }
}

type Reading = (Sensors, Provider);
pub struct Chain {
    request: SyncSender<()>,
    results: Receiver<(Instant, Reading)>,
    last: Option<(Instant, Reading)>,
    next: Instant,
}
impl Chain {
    pub fn new(legacy_port: Option<u16>) -> Self {
        let (request, rx) = mpsc::sync_channel(1);
        let (tx, results) = mpsc::channel();
        thread::spawn(move || {
            let mut reader = wmi::Reader::new();
            while rx.recv().is_ok() {
                let reading = reader
                    .as_mut()
                    .and_then(wmi::Reader::sample)
                    .or_else(|| {
                        legacy_port
                            .and_then(http::fetch)
                            .filter(|s| s.valid())
                            .map(|s| (s, Provider::Http))
                    })
                    .or_else(|| reader.as_mut().and_then(wmi::Reader::sample_acpi))
                    .unwrap_or_default();
                if tx.send((Instant::now(), reading)).is_err() {
                    break;
                }
            }
        });
        Self {
            request,
            results,
            last: None,
            next: Instant::now(),
        }
    }
    pub fn read(&mut self) -> Reading {
        if let Some(data) = hwinfo::read() {
            self.last = None;
            return (data, Provider::HwInfo);
        }
        while let Ok((when, s)) = self.results.try_recv() {
            self.last = Some((when, s));
            if !s.0.valid() {
                self.next = when + Duration::from_secs(4);
            }
        }
        if Instant::now() >= self.next {
            let _ = self.request.try_send(());
            self.next = Instant::now() + Duration::from_millis(220);
        }
        self.last
            .filter(|(when, _)| when.elapsed() < Duration::from_secs(3))
            .map(|(_, data)| data)
            .unwrap_or_default()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ignore_limits_and_prefer_package() {
        let mut c = Candidates::default();
        for (sensor, v) in [
            ("Core #1", 60.),
            ("Core #2", 70.),
            ("CPU Package", 57.),
            ("GPU Package", 90.),
            ("CPU (Tctl/Tdie)", 55.),
        ] {
            c.add(true, sensor, v);
        }
        c.add(false, "CPU Package Power", 65.);
        c.add(false, "CPU PPT Limit", 100.);
        c.add(false, "CPU Package Power", f32::NAN);
        assert_eq!(
            c.values,
            Sensors {
                temp: Some(55.),
                power: Some(65.)
            }
        );
    }
}
