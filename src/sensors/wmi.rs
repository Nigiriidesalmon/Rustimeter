//! COM objects are created, used and released on the sensor worker only.
use super::{Candidates, Provider, Reading, Sensors};
use std::time::{Duration, Instant};
use windows::{
    Win32::System::{
        Com::*,
        Rpc::{RPC_C_AUTHN_WINNT, RPC_C_AUTHZ_NONE},
        Variant::VARIANT,
        Wmi::*,
    },
    core::{BSTR, PCWSTR, w},
};

struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe {
            CoUninitialize();
        }
    }
}
pub(super) struct Reader {
    locator: IWbemLocator,
    services: [Option<IWbemServices>; 2],
    retry: [Instant; 2],
    acpi: Option<IWbemServices>,
    acpi_retry: Instant,
    // Dropped after the proxies.
    _apartment: Apartment,
}
fn prop(o: &IWbemClassObject, key: PCWSTR) -> Option<VARIANT> {
    let mut value = VARIANT::default();
    unsafe { o.Get(key, 0, &mut value, None, None) }.ok()?;
    Some(value)
}
fn query(s: &IWbemServices) -> Option<Sensors> {
    let text = BSTR::from(
        "SELECT Identifier, Name, SensorType, Value FROM Sensor WHERE SensorType='Temperature' OR SensorType='Power'",
    );
    let rows = unsafe {
        s.ExecQuery(
            &BSTR::from("WQL"),
            &text,
            WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY,
            None,
        )
    }
    .ok()?;
    let mut ranked = Candidates::default();
    for _ in 0..1024 {
        let mut row = [None];
        let mut n = 0;
        let rc = unsafe { rows.Next(200, &mut row, &mut n) };
        if rc.is_err() {
            return None;
        }
        if n == 0 {
            break;
        }
        let Some(obj) = &row[0] else {
            break;
        };
        let string = |key| {
            prop(obj, key)
                .and_then(|v| BSTR::try_from(&v).ok())
                .map(|b| b.to_string())
                .unwrap_or_default()
        };
        let id = string(w!("Identifier")).to_ascii_lowercase();
        if !["/amdcpu/0/", "/intelcpu/0/", "/cpu/0/"]
            .iter()
            .any(|prefix| id.starts_with(prefix))
        {
            continue;
        }
        let Some(v) = prop(obj, w!("Value")) else {
            continue;
        };
        // VariantToDouble accepts VT_EMPTY as zero. A missing measurement must stay absent.
        if unsafe { v.Anonymous.Anonymous.vt.0 } <= 1 {
            continue;
        }
        let Ok(value) = f64::try_from(&v) else {
            continue;
        };
        let ty = string(w!("SensorType"));
        ranked.add(
            ty.eq_ignore_ascii_case("temperature"),
            &string(w!("Name")),
            value as f32,
        );
    }
    ranked.values.valid().then_some(ranked.values)
}
impl Reader {
    pub(super) fn new() -> Option<Self> {
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }
            .ok()
            .ok()?;
        let apartment = Apartment;
        let locator = unsafe { CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER) }.ok()?;
        Some(Self {
            locator,
            services: [None, None],
            retry: [Instant::now(); 2],
            acpi: None,
            acpi_retry: Instant::now(),
            _apartment: apartment,
        })
    }
    fn connect(&self, namespace: &str) -> Option<IWbemServices> {
        let empty = BSTR::new();
        let service = unsafe {
            self.locator.ConnectServer(
                &BSTR::from(namespace),
                &empty,
                &empty,
                &empty,
                WBEM_FLAG_CONNECT_USE_MAX_WAIT.0,
                &empty,
                None,
            )
        }
        .ok()?;
        unsafe {
            CoSetProxyBlanket(
                &service,
                RPC_C_AUTHN_WINNT,
                RPC_C_AUTHZ_NONE,
                PCWSTR::null(),
                RPC_C_AUTHN_LEVEL_CALL,
                RPC_C_IMP_LEVEL_IMPERSONATE,
                None,
                EOAC_NONE,
            )
        }
        .ok()?;
        Some(service)
    }
    pub(super) fn sample(&mut self) -> Option<Reading> {
        for (i, (namespace, kind)) in [
            (r"ROOT\LibreHardwareMonitor", Provider::Libre),
            (r"ROOT\OpenHardwareMonitor", Provider::Open),
        ]
        .into_iter()
        .enumerate()
        {
            if self.retry[i] > Instant::now() {
                continue;
            }
            if self.services[i].is_none() {
                self.services[i] = self.connect(namespace);
            }
            if let Some(s) = self.services[i].as_ref().and_then(query) {
                return Some((s, kind));
            }
            self.services[i] = None;
            self.retry[i] = Instant::now() + Duration::from_secs(4);
        }
        None
    }
    pub(super) fn sample_acpi(&mut self) -> Option<Reading> {
        if self.acpi_retry > Instant::now() {
            return None;
        }
        if self.acpi.is_none() {
            self.acpi = self.connect(r"ROOT\WMI");
        }
        if let Some(s) = self.acpi.as_ref().and_then(query_acpi) {
            return Some((s, Provider::Acpi));
        }
        self.acpi = None;
        self.acpi_retry = Instant::now() + Duration::from_secs(10);
        None
    }
}
fn query_acpi(s: &IWbemServices) -> Option<Sensors> {
    let text =
        BSTR::from("SELECT InstanceName, CurrentTemperature FROM MSAcpi_ThermalZoneTemperature");
    // SAFETY: the proxy and enumerator stay on the initialized COM worker.
    let rows = unsafe {
        s.ExecQuery(
            &BSTR::from("WQL"),
            &text,
            WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY,
            None,
        )
    }
    .ok()?;
    let mut best: Option<f32> = None;
    for _ in 0..32 {
        let mut row = [None];
        let mut n = 0;
        // SAFETY: the output slice and count remain valid throughout Next.
        let rc = unsafe { rows.Next(200, &mut row, &mut n) };
        if rc.is_err() {
            return None;
        }
        if n == 0 {
            break;
        }
        let Some(obj) = &row[0] else {
            break;
        };
        let Some(name) = prop(obj, w!("InstanceName")).and_then(|v| BSTR::try_from(&v).ok()) else {
            continue;
        };
        let Some(raw) = prop(obj, w!("CurrentTemperature")).and_then(|v| f64::try_from(&v).ok())
        else {
            continue;
        };
        if let Some(celsius) = cpu_zone_temperature(&name.to_string(), raw) {
            best = Some(best.map_or(celsius, |b| b.max(celsius)));
        }
    }
    best.map(|temp| Sensors {
        temp: Some(temp),
        power: None,
    })
}

// Firmware names are hints only. An anonymous zone may cover unrelated devices.
fn cpu_zone_temperature(instance: &str, tenths_kelvin: f64) -> Option<f32> {
    let zone = instance.rsplit('\\').next()?;
    let label = match zone.rsplit_once('_') {
        Some((label, index)) if index.parse::<u32>().is_ok() => label,
        _ => zone,
    };
    if !["CPU", "CPU0", "CPU1", "CPUZ", "CPUT", "TCPU"]
        .iter()
        .any(|id| label.eq_ignore_ascii_case(id))
    {
        return None;
    }
    let celsius = (tenths_kelvin / 10.0 - 273.15) as f32;
    (1.0..=125.0).contains(&celsius).then_some(celsius)
}

#[cfg(test)]
mod tests {
    use super::cpu_zone_temperature;

    #[test]
    fn acpi_requires_a_cpu_label_and_plausible_temperature() {
        let cpu = r"ACPI\ThermalZone\CpuZ_0";
        assert_eq!(cpu_zone_temperature(cpu, 3232.), Some(50.05));
        for raw in [0., 2731., 3982., f64::NAN] {
            assert_eq!(cpu_zone_temperature(cpu, raw), None);
        }
        for name in [r"ACPI\ThermalZone\TZ00_0", "GPU_0", "CPU_FAN_0", ""] {
            assert_eq!(cpu_zone_temperature(name, 3400.), None);
        }
    }
}
