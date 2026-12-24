//! English PDH names work on localized editions of Windows.
use std::ptr::{null, null_mut};
use windows_sys::{
    Win32::System::{
        Performance::*,
        Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RegGetValueW},
    },
    core::{PCWSTR, w},
};

// pdh.h defines this flag, but windows-sys 0.60 only exports the base formats.
// Without it Windows clips boost performance to 100% of nominal.
const PDH_FMT_NOCAP100: PDH_FMT = 0x8000;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Clock {
    Estimated(f32),
    Reported(f32),
}
impl Clock {
    pub fn mhz(self) -> f32 {
        match self {
            Self::Estimated(n) | Self::Reported(n) => n,
        }
    }
}

fn nominal_mhz() -> Option<f32> {
    // Read the boot-time reference once. The sampled frequency may already
    // reflect scaling, so it must never be multiplied by the performance ratio.
    let mut mhz = 0u32;
    let mut bytes = size_of::<u32>() as u32;
    let rc = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            w!("HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0"),
            w!("~MHz"),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&mut mhz as *mut u32).cast(),
            &mut bytes,
        )
    };
    (rc == 0 && mhz > 0).then_some(mhz as f32)
}

fn frequency(base: Option<f32>, performance: Option<f32>, reported: Option<f32>) -> Option<Clock> {
    let valid = |v: &f32| v.is_finite() && *v > 0. && *v <= 15000.;
    base.zip(performance)
        .map(|(mhz, pct)| mhz * pct / 100.)
        .filter(valid)
        .map(Clock::Estimated)
        .or_else(|| reported.filter(valid).map(Clock::Reported))
}

pub struct Counters {
    query: PDH_HQUERY,
    base: Option<f32>,
    performance: PDH_HCOUNTER,
    clock: PDH_HCOUNTER,
    load: PDH_HCOUNTER,
}
impl Counters {
    pub fn new() -> Option<Self> {
        let mut query = null_mut();
        if unsafe { PdhOpenQueryW(null(), 0, &mut query) } != 0 {
            return None;
        }
        let add = |path: PCWSTR| {
            let mut c = null_mut();
            if unsafe { PdhAddEnglishCounterW(query, path, 0, &mut c) } == 0 {
                c
            } else {
                null_mut()
            }
        };
        let clock = add(w!("\\Processor Information(_Total)\\Processor Frequency"));
        let performance = add(w!(
            "\\Processor Information(_Total)\\% Processor Performance"
        ));
        let load = add(w!("\\Processor(_Total)\\% Processor Time"));
        unsafe {
            PdhCollectQueryData(query);
        }
        Some(Self {
            query,
            clock,
            load,
            performance,
            base: nominal_mhz(),
        })
    }
    pub fn read(&mut self) -> (Option<Clock>, Option<f32>) {
        if unsafe { PdhCollectQueryData(self.query) } != 0 {
            return (None, None);
        }
        let value = |c: PDH_HCOUNTER, format: PDH_FMT| {
            if c.is_null() {
                return None;
            }
            let mut val = PDH_FMT_COUNTERVALUE::default();
            if unsafe { PdhGetFormattedCounterValue(c, format, null_mut(), &mut val) } != 0
                || val.CStatus > 1
            {
                return None;
            }
            let n = unsafe { val.Anonymous.doubleValue } as f32;
            n.is_finite().then_some(n)
        };
        (
            frequency(
                self.base,
                value(self.performance, PDH_FMT_DOUBLE | PDH_FMT_NOCAP100),
                value(self.clock, PDH_FMT_DOUBLE),
            ),
            value(self.load, PDH_FMT_DOUBLE).map(|v| v.clamp(0., 100.)),
        )
    }
}
impl Drop for Counters {
    fn drop(&mut self) {
        unsafe {
            PdhCloseQuery(self.query);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn boost_and_downclock_with_constant_reported_frequency() {
        let sample = |pct| frequency(Some(3400.), Some(pct), Some(3401.));
        assert_eq!(sample(134.), Some(Clock::Estimated(4556.)));
        assert_eq!(sample(75.), Some(Clock::Estimated(2550.)));
        assert_eq!(
            frequency(Some(3400.), Some(125.), Some(4250.)),
            Some(Clock::Estimated(4250.))
        );
    }
    #[test]
    fn missing_or_invalid_samples_use_reported_frequency_only() {
        for pct in [
            None,
            Some(0.),
            Some(f32::NAN),
            Some(-1.),
            Some(f32::INFINITY),
        ] {
            assert_eq!(
                frequency(Some(3400.), pct, Some(3401.)),
                Some(Clock::Reported(3401.))
            );
        }
        assert_eq!(
            frequency(None, Some(134.), Some(3800.)),
            Some(Clock::Reported(3800.))
        );
        assert_eq!(frequency(None, None, None), None);
    }
}
