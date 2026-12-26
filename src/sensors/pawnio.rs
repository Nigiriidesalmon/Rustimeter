//! CPU telemetry via the public PawnIO device ABI (pawnio_um.h).
//! Only embedded, signed PawnIO.Modules 0.2.12 and fixed sensor reads.
use super::Sensors;
use crate::config::Language;
use std::{
    fs::OpenOptions,
    io,
    os::windows::{
        fs::OpenOptionsExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    ptr::{null, null_mut},
    time::{Duration, Instant},
};
use windows_sys::{
    Win32::{
        Foundation::{WAIT_ABANDONED, WAIT_OBJECT_0},
        System::{
            IO::DeviceIoControl,
            Threading::{CreateMutexW, ReleaseMutex, WaitForSingleObject},
        },
    },
    core::w,
};

const LOAD: u32 = (41394 << 16) | (0x821 << 2);
const EXECUTE: u32 = (41394 << 16) | (0x841 << 2);
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Status {
    #[default]
    Pending,
    Unsupported,
    Open(i32),
    Module(i32),
    Read(i32),
    Partial,
    Active,
}
impl Status {
    pub fn label(self, l: Language) -> String {
        match self {
            Self::Pending => String::new(),
            Self::Unsupported => l.text("CPU no compatible", "Unsupported CPU").into(),
            Self::Open(2 | 3) => l
                .text("Controlador no disponible", "Driver unavailable")
                .into(),
            Self::Open(5) => l
                .text(
                    "Acceso denegado · Prueba como Admin",
                    "Access denied · Try as admin",
                )
                .into(),
            Self::Open(e) => format!("{} ({e})", l.text("Apertura", "Open")),
            Self::Module(e) => format!("{} ({e})", l.text("Módulo", "Module")),
            Self::Read(e) => format!("{} ({e})", l.text("Lectura", "Read")),
            Self::Partial => l.text("Lectura parcial", "Partial reading").into(),
            Self::Active => l.text("Conectado", "Connected").into(),
        }
    }
}

#[derive(Clone, Copy)]
enum Cpu {
    Zen,
    Intel,
}
fn detect() -> Option<Cpu> {
    // SAFETY: CPUID is mandatory on x86-64; query only supported leaves.
    #[allow(unused_unsafe)]
    unsafe {
        use std::arch::x86_64::__cpuid;
        let id = __cpuid(0);
        if id.eax < 1 {
            return None;
        }
        let mut vendor = [0; 12];
        for (out, value) in vendor.chunks_exact_mut(4).zip([id.ebx, id.edx, id.ecx]) {
            out.copy_from_slice(&value.to_le_bytes());
        }
        let signature = __cpuid(1).eax;
        let base = (signature >> 8) & 15;
        let family = if base == 15 {
            base + ((signature >> 20) & 255)
        } else {
            base
        };
        match (&vendor, family) {
            (b"AuthenticAMD", 0x17 | 0x19 | 0x1a) => Some(Cpu::Zen),
            (b"GenuineIntel", 6) if id.eax >= 6 && __cpuid(6).eax & (1 << 6) != 0 => {
                Some(Cpu::Intel)
            }
            _ => None,
        }
    }
}
enum Sensor {
    ZenTemp,
    ZenUnit,
    ZenEnergy,
    IntelTarget,
    IntelTemp,
    IntelUnit,
    IntelEnergy,
}

struct Device(std::fs::File);
impl Device {
    fn open(cpu: Cpu) -> Result<Self, Status> {
        let module: &[u8] = match cpu {
            Cpu::Zen => include_bytes!("../../assets/pawnio/AMDFamily17.bin"),
            Cpu::Intel => include_bytes!("../../assets/pawnio/IntelMSR.bin"),
        };
        let file = OpenOptions::new()
            .access_mode(3)
            .share_mode(3)
            .open(r"\\?\GLOBALROOT\Device\PawnIO")
            .map_err(|e| Status::Open(e.raw_os_error().unwrap_or_default()))?;
        let device = Self(file);
        device
            .control(LOAD, module, &mut [])
            .map_err(Status::Module)?;
        Ok(device)
    }
    fn control(&self, code: u32, input: &[u8], output: &mut [u8]) -> Result<(), i32> {
        let mut n = 0;
        let dest = if output.is_empty() {
            null_mut()
        } else {
            output.as_mut_ptr().cast()
        };
        // SAFETY: synchronous handle; fixed module/request buffers fit DWORD.
        // No pointers escape the call. Require a complete result before decoding.
        if unsafe {
            DeviceIoControl(
                self.0.as_raw_handle(),
                code,
                input.as_ptr().cast(),
                input.len() as u32,
                dest,
                output.len() as u32,
                &mut n,
                null_mut(),
            )
        } == 0
        {
            return Err(io::Error::last_os_error()
                .raw_os_error()
                .unwrap_or_default());
        }
        if n as usize != output.len() {
            return Err(13);
        }
        Ok(())
    }
    fn read(&self, sensor: Sensor) -> Result<u32, i32> {
        let address: u64 = match sensor {
            Sensor::ZenTemp => 0x59800,
            Sensor::ZenUnit => 0xc0010299,
            Sensor::ZenEnergy => 0xc001029b,
            Sensor::IntelTarget => 0x1a2,
            Sensor::IntelTemp => 0x1b1,
            Sensor::IntelUnit => 0x606,
            Sensor::IntelEnergy => 0x611,
        };
        let name = if matches!(sensor, Sensor::ZenTemp) {
            b"ioctl_read_smn"
        } else {
            b"ioctl_read_msr"
        };
        let mut request = [0; 40];
        request[..name.len()].copy_from_slice(name);
        request[32..].copy_from_slice(&address.to_le_bytes());
        let mut result = [0; 8];
        self.control(EXECUTE, &request, &mut result)?;
        Ok(u64::from_le_bytes(result) as u32)
    }
}
fn zen_temp(raw: u32) -> Option<f32> {
    let value = (raw >> 21) as f32 * 0.125 - if raw & 0x80000 != 0 { 49.0 } else { 0.0 };
    (1.0..=125.0).contains(&value).then_some(value)
}
fn intel_temp(target: u32, status: u32) -> Option<f32> {
    let tj = ((target >> 16) & 255) as i32;
    let temp = tj - ((status >> 16) & 127) as i32;
    ((60..=125).contains(&tj) && status & (1 << 31) != 0 && temp > 0).then_some(temp as f32)
}
#[derive(Default)]
struct Energy(Option<(Instant, u32)>);
impl Energy {
    fn sample(&mut self, now: Instant, count: u32, unit: u32) -> Option<f32> {
        let exponent = (unit >> 8) & 31;
        let (start, old) = self.0.replace((now, count))?;
        let dt = now.duration_since(start).as_secs_f64();
        if !(0.05..=5.).contains(&dt) || exponent == 0 {
            return None;
        }
        let watts = (f64::from(count.wrapping_sub(old)) / (1u64 << exponent) as f64 / dt) as f32;
        (0.01..=1000.).contains(&watts).then_some(watts)
    }
}
struct Session {
    cpu: Cpu,
    device: Device,
    pci: Option<OwnedHandle>,
    energy: Energy,
}
impl Session {
    fn new() -> Result<Self, Status> {
        let cpu = detect().ok_or(Status::Unsupported)?;
        let device = Device::open(cpu)?;
        let pci = if matches!(cpu, Cpu::Zen) {
            // SAFETY: static name and default security. Own only non-null handles.
            let handle = unsafe { CreateMutexW(null(), 0, w!("Global\\Access_PCI")) };
            if handle.is_null() {
                return Err(Status::Open(
                    io::Error::last_os_error()
                        .raw_os_error()
                        .unwrap_or_default(),
                ));
            }
            Some(unsafe { OwnedHandle::from_raw_handle(handle) })
        } else {
            None
        };
        Ok(Self {
            cpu,
            device,
            pci,
            energy: Energy::default(),
        })
    }
    fn temperature(&self) -> Result<f32, i32> {
        let value = match &self.pci {
            Some(mutex) => {
                // Coordinate the SMN index/data operation with other monitoring tools.
                let h = mutex.as_raw_handle();
                // SAFETY: live mutex; release on this thread even if the read failed.
                if !matches!(
                    unsafe { WaitForSingleObject(h, 20) },
                    WAIT_OBJECT_0 | WAIT_ABANDONED
                ) {
                    return Err(258);
                }
                let raw = self.device.read(Sensor::ZenTemp);
                unsafe {
                    ReleaseMutex(h);
                }
                zen_temp(raw?)
            }
            None => intel_temp(
                self.device.read(Sensor::IntelTarget)?,
                self.device.read(Sensor::IntelTemp)?,
            ),
        };
        value.ok_or(13)
    }
    fn power(&mut self) -> Result<Option<f32>, i32> {
        let (unit, count) = match self.cpu {
            Cpu::Zen => (Sensor::ZenUnit, Sensor::ZenEnergy),
            Cpu::Intel => (Sensor::IntelUnit, Sensor::IntelEnergy),
        };
        let unit = self.device.read(unit)?;
        let count = self.device.read(count)?;
        Ok(self.energy.sample(Instant::now(), count, unit))
    }
}
pub struct Reader {
    session: Option<Session>,
    retry: Instant,
    pub status: Status,
}
impl Reader {
    pub fn new() -> Self {
        Self {
            session: None,
            retry: Instant::now(),
            status: Status::Pending,
        }
    }
    pub fn sample(&mut self) -> Option<Sensors> {
        if self.retry > Instant::now() {
            return None;
        }
        if self.session.is_none() {
            match Session::new() {
                Ok(session) => self.session = Some(session),
                Err(status) => {
                    self.status = status;
                    self.retry = Instant::now() + Duration::from_secs(10);
                    return None;
                }
            }
        }
        let session = self.session.as_mut()?;
        let temp = session.temperature();
        let power = session.power();
        let sensors = Sensors {
            temp: temp.ok(),
            power: power.ok().flatten(),
        };
        self.status = match (temp, power) {
            (Err(e), _) | (_, Err(e)) => Status::Read(e),
            (Ok(_), Ok(Some(_))) => Status::Active,
            _ => Status::Partial,
        };
        if !sensors.valid() && power.is_err() {
            self.session = None;
            self.retry = Instant::now() + Duration::from_secs(5);
        }
        sensors.valid().then_some(sensors)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ryzen_temperature_range_bit() {
        assert_eq!(zen_temp(400 << 21), Some(50.));
        assert_eq!(zen_temp((792 << 21) | 0x80000), Some(50.));
        assert_eq!(zen_temp(0), None);
        assert_eq!(zen_temp(u32::MAX), None);
    }
    #[test]
    fn intel_package_uses_valid_digital_sensor() {
        assert_eq!(intel_temp(100 << 16, (1 << 31) | (42 << 16)), Some(58.));
        assert_eq!(intel_temp(100 << 16, 42 << 16), None);
        assert_eq!(intel_temp(0, 1 << 31), None);
    }
    #[test]
    fn package_energy_needs_two_samples_and_handles_wrap() {
        let mut energy = Energy::default();
        let t = Instant::now();
        let unit = 16 << 8;
        assert_eq!(energy.sample(t, u32::MAX - 32767, unit), None);
        assert_eq!(
            energy.sample(t + Duration::from_millis(500), 32768, unit),
            Some(2.)
        );
        assert_eq!(energy.sample(t + Duration::from_secs(1), 32768, unit), None);
        assert_eq!(
            energy.sample(t + Duration::from_secs(10), 65536, unit),
            None
        );
        assert_eq!(energy.sample(t + Duration::from_secs(11), 1, unit), None);
    }
}
