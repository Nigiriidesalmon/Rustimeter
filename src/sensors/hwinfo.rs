//! HWiNFO SM2, packed little endian. Treat all offsets as untrusted.
//! No handles survive a poll, so closing the source releases its mapping.
use super::{Candidates, Sensors};
use std::time::{SystemTime, UNIX_EPOCH};
use windows_sys::{
    Win32::{Foundation::CloseHandle, System::Memory::*},
    core::w,
};

const LIMIT: usize = 16 * 1024 * 1024;
fn word(buf: &[u8], off: usize) -> Option<usize> {
    Some(u32::from_le_bytes(buf.get(off..off + 4)?.try_into().ok()?) as usize)
}
fn label(buf: &[u8]) -> String {
    String::from_utf8_lossy(buf.split(|&v| v == 0).next().unwrap_or_default())
        .trim()
        .to_ascii_lowercase()
}
fn table(data: &[u8], off: usize, min_stride: usize) -> Option<(&[u8], usize)> {
    let (start, stride, n) = (word(data, off)?, word(data, off + 4)?, word(data, off + 8)?);
    if start < 44 || stride < min_stride || n > 50000 {
        return None;
    }
    Some((
        data.get(start..start.checked_add(n.checked_mul(stride)?)?)?,
        stride,
    ))
}
fn parse(bytes: &[u8], now: i64) -> Option<Sensors> {
    if bytes.get(..4)? != b"HWiS" || word(bytes, 4)? == 0 {
        return None;
    }
    let time = i64::from_le_bytes(bytes.get(12..20)?.try_into().ok()?);
    if !(-5..=30).contains(&now.checked_sub(time)?) {
        return None;
    }
    let (sensors, ss) = table(bytes, 20, 136)?;
    let (items, rs) = table(bytes, 32, 292)?;
    let cpus: Vec<bool> = sensors
        .chunks_exact(ss)
        .map(|s| {
            let name = label(&s[8..136]);
            (name.starts_with("cpu") || name.contains("ryzen") || name.starts_with("intel core"))
                && !name.contains("gpu")
                && !name.contains("cpu [#1]")
        })
        .collect();
    let mut ranked = Candidates::default();
    for row in items.chunks_exact(rs) {
        let kind = word(row, 0)?;
        if !matches!(kind, 1 | 5) || cpus.get(word(row, 4)?) != Some(&true) {
            continue;
        }
        let mut v = f64::from_le_bytes(row[284..292].try_into().ok()?) as f32;
        let unit = label(&row[268..284]);
        if kind == 1 && unit.ends_with('f') {
            v = (v - 32.) / 1.8;
        }
        if kind == 5 && unit != "w" {
            continue;
        }
        ranked.add(kind == 1, &label(&row[12..140]), v);
    }
    ranked.values.valid().then_some(ranked.values)
}
pub(super) fn read() -> Option<Sensors> {
    // SAFETY: the name is a static, null-terminated wide string.
    unsafe { read_mapping(w!("Global\\HWiNFO_SENS_SM2")) }
}
unsafe fn read_mapping(name: *const u16) -> Option<Sensors> {
    // Copy first, then parse only the local copy. No references into another process's
    // mutable mapping escape this block. Only the readable committed region is used.
    let bytes = unsafe {
        let file = OpenFileMappingW(FILE_MAP_READ, 0, name);
        if file.is_null() {
            return None;
        }
        let view = MapViewOfFile(file, FILE_MAP_READ, 0, 0, 0);
        CloseHandle(file);
        if view.Value.is_null() {
            return None;
        }
        let mut info = MEMORY_BASIC_INFORMATION::default();
        let size = VirtualQuery(view.Value, &mut info, size_of::<MEMORY_BASIC_INFORMATION>());
        let len = info.RegionSize;
        let mut data = Vec::new();
        if size != 0
            && info.State == MEM_COMMIT
            && (44..=LIMIT).contains(&len)
            && info.Protect & (PAGE_NOACCESS | PAGE_GUARD) == 0
        {
            data.resize(len, 0u8);
            std::ptr::copy_nonoverlapping(view.Value.cast::<u8>(), data.as_mut_ptr(), len);
            // Reject a sample if the header changed during the copy.
            for (i, &byte) in data[..44].iter().enumerate() {
                if view.Value.cast::<u8>().add(i).read_volatile() != byte {
                    data.clear();
                    break;
                }
            }
        }
        UnmapViewOfFile(view);
        data
    };
    let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs() as i64;
    parse(&bytes, now)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> Vec<u8> {
        let mut b = vec![0u8; 64 + 264 + 2 * 320];
        b[0..4].copy_from_slice(b"HWiS");
        for (off, n) in [
            (4, 2u32),
            (12, 100),
            (20, 64),
            (24, 264),
            (28, 1),
            (32, 328),
            (36, 320),
            (40, 2),
        ] {
            b[off..off + 4].copy_from_slice(&n.to_le_bytes());
        }
        b[72..80].copy_from_slice(b"CPU [#0]");
        for (i, (kind, s, v)) in [
            (1, "CPU (Tctl/Tdie)", 51.5f64),
            (5, "CPU Package Power", 44.5),
        ]
        .into_iter()
        .enumerate()
        {
            let at = 328 + i * 320;
            b[at] = kind;
            b[at + 12..at + 12 + s.len()].copy_from_slice(s.as_bytes());
            b[at + 268] = if kind == 1 { b'C' } else { b'W' };
            b[at + 284..at + 292].copy_from_slice(&v.to_le_bytes());
        }
        b
    }
    #[test]
    fn reads_named_mapping_without_touching_a_real_sensor() {
        use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
        let name: Vec<u16> = format!("Local\\FerriteHudTest-{}", std::process::id())
            .encode_utf16()
            .chain([0])
            .collect();
        let mut data = sample();
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        data[12..20].copy_from_slice(&now.to_le_bytes());
        unsafe {
            let file = CreateFileMappingW(
                INVALID_HANDLE_VALUE,
                std::ptr::null(),
                PAGE_READWRITE,
                0,
                4096,
                name.as_ptr(),
            );
            assert!(!file.is_null());
            let view = MapViewOfFile(file, FILE_MAP_WRITE, 0, 0, 4096);
            assert!(!view.Value.is_null());
            std::ptr::copy_nonoverlapping(data.as_ptr(), view.Value.cast::<u8>(), data.len());
            let observed = read_mapping(name.as_ptr());
            UnmapViewOfFile(view);
            CloseHandle(file);
            assert_eq!(
                observed,
                Some(Sensors {
                    temp: Some(51.5),
                    power: Some(44.5)
                })
            );
            assert_eq!(read_mapping(name.as_ptr()), None);
        }
    }
    #[test]
    fn packed_sm2_and_larger_record_stride() {
        let b = sample();
        assert_eq!(
            parse(&b, 105),
            Some(Sensors {
                temp: Some(51.5),
                power: Some(44.5)
            })
        );
        assert!(parse(&b, 140).is_none());
    }
    #[test]
    fn rejects_dead_truncated_or_oversized_sections() {
        let mut b = sample();
        for n in 0..b.len() {
            assert!(parse(&b[..n], 101).is_none());
        }
        b[40..44].fill(255);
        assert!(parse(&b, 101).is_none());
        b[..4].copy_from_slice(b"DEAD");
        assert!(parse(&b, 101).is_none());
    }
}
