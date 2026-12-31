//! CPU and GPU temperature, without a driver or service of ours.
//!
//! GPU: Windows' own graphics kernel (`D3DKMTQueryAdapterInfo`, the WDDM 2.4 performance data).
//! Any vendor's driver can report it, to any user.
//!
//! CPU: Intel laptops with Intel's Dynamic Tuning driver, through its WMI data block. Windows
//! keeps that for administrators, so `share_cpu` runs once, elevated, and gives users read access.

use crate::render::Mark;
use std::ptr::{null_mut, NonNull};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::ffi::c_void;
use windows_sys::core::GUID;
use windows_sys::Wdk::Graphics::Direct3D::*;
use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{CM_Get_DevNode_PropertyW, CM_Locate_DevNodeW};
use windows_sys::Win32::Devices::Properties::DEVPKEY_Device_PowerData;
use windows_sys::Win32::Foundation::ERROR_ACCESS_DENIED;

#[derive(Clone, Copy)]
pub struct Temp {
    pub name: &'static str,
    pub mark: Mark,
    /// The widget section that shows it.
    pub section: usize,
    /// Degrees Celsius: now, and what it shouldn't pass.
    pub now: f64,
    pub limit: f64,
}

/// Ceiling for sensors that don't name one; also where Intel's laptop CPUs start to throttle.
const DEFAULT_LIMIT: f64 = 100.0;
/// D3DKMT_ADAPTERTYPE: the high-performance GPU of a hybrid (Optimus and alike) laptop.
const HYBRID_DISCRETE: u32 = 1 << 4;

/// The temperatures asked for, as far as this PC gives them to a standard user.
/// ponytail: called on the window's thread; under 1 ms measured. Move to a worker if a driver ever stalls it.
pub fn read(want_cpu: bool, want_gpu: bool) -> Vec<Temp> {
    let cpu = want_cpu.then(cpu).and_then(|r| r.ok().flatten()).map(|now| Temp { name: "CPU", mark: Mark::Cpu, section: crate::CPU_TEMP, now, limit: DEFAULT_LIMIT });
    let gpu = want_gpu.then(gpu).flatten().map(|(now, limit)| Temp { name: "GPU", mark: Mark::Gpu, section: crate::GPU_TEMP, now, limit });
    cpu.into_iter().chain(gpu).collect()
}

// ---------- CPU ----------

/// `EsifDeviceInformation` in `root\wmi`: the sensors of Intel's Dynamic Tuning driver.
const ESIF: GUID = GUID::from_u128(0xab27db29_db25_42e6_a3e7_28bd46bdb999);
const WMIGUID_QUERY: u32 = 1;
const EVENT_SECURITY_ADD_DACL: u32 = 2;
/// BUILTIN\Users (S-1-5-32-545), as a SID in memory.
const USERS: [u32; 4] = [0x0000_0201, 0x0500_0000, 32, 545];

// Not in windows-sys (the first three are from wmium.h).
#[link(name = "advapi32", kind = "raw-dylib")]
extern "system" {
    fn WmiOpenBlock(guid: *const GUID, access: u32, block: *mut *mut c_void) -> u32;
    fn WmiQueryAllDataW(block: *mut c_void, size: *mut u32, buffer: *mut c_void) -> u32;
    fn WmiCloseBlock(block: *mut c_void) -> u32;
    fn EventAccessControl(guid: *const GUID, operation: u32, sid: *const c_void, rights: u32, allow: u8) -> u32;
    fn EventAccessRemove(guid: *const GUID) -> u32;
}

/// Whether this PC has the sensor but keeps it for administrators.
pub fn cpu_locked() -> bool {
    cpu().is_err_and(|e| e == ERROR_ACCESS_DENIED)
}

/// Lets every user of this PC read that one sensor block (read only), or takes that back.
/// Needs an elevated process. Returns a Windows error code, 0 when done.
pub fn share_cpu(allow: bool) -> u32 {
    unsafe {
        if allow {
            EventAccessControl(&ESIF, EVENT_SECURITY_ADD_DACL, USERS.as_ptr().cast(), WMIGUID_QUERY, 1)
        } else {
            EventAccessRemove(&ESIF)
        }
    }
}

fn cpu() -> Result<Option<f64>, u32> {
    let mut block = null_mut();
    let e = unsafe { WmiOpenBlock(&ESIF, WMIGUID_QUERY, &mut block) };
    if e != 0 {
        return Err(e);
    }
    let mut buf = vec![0u32; 8192]; // 3 KB on the PC this was measured on
    let mut size = std::mem::size_of_val(&buf[..]) as u32;
    let e = unsafe { WmiQueryAllDataW(block, &mut size, buf.as_mut_ptr().cast()) };
    unsafe { WmiCloseBlock(block) };
    if e != 0 {
        return Err(e);
    }
    buf.truncate(size as usize / 4);
    Ok(cpu_temp(&sensors(&buf)))
}

/// (degrees, power in 0.1 W) of each sensor in a WNODE_ALL_DATA, read as u32s.
fn sensors(b: &[u32]) -> Vec<(u32, u32)> {
    const FIXED_INSTANCE_SIZE: u32 = 0x10;
    let at = |i: usize| b.get(i).copied().unwrap_or(0) as usize;
    let fixed = at(11) as u32 & FIXED_INSTANCE_SIZE != 0; // WNODE_HEADER.Flags
    let (data, count) = (at(12), at(13).min(256));
    (0..count)
        .map(|i| if fixed { data + i * at(15) } else { at(15 + 2 * i) } / 4)
        .map_while(|o| Some((*b.get(o)?, *b.get(o + 1)?)))
        .collect()
}

/// The CPU package among unnamed sensors (others are the board, the charger, memory...).
/// The processor's own come first as a pair, package then cores: the same temperature, and
/// both with a power reading. Power reads 0 at first and may when idle, so the place is kept.
fn cpu_temp(all: &[(u32, u32)]) -> Option<f64> {
    static AT: AtomicUsize = AtomicUsize::new(usize::MAX);
    if let Some(i) = all.windows(2).position(|w| w[0].0 == w[1].0 && w[0].0 > 0 && w[0].1 > 0 && w[1].1 > 0) {
        AT.store(i, Ordering::Relaxed);
    }
    // Whole degrees, though the class says tenths of a kelvin: anything else isn't understood.
    all.get(AT.load(Ordering::Relaxed)).map(|s| s.0).filter(|t| (1..=130).contains(t)).map(f64::from)
}

// ---------- GPU ----------

/// The GPU nearest its limit.
fn gpu() -> Option<(f64, f64)> {
    let mut adapters: [D3DKMT_ADAPTERINFO; MAX_ENUM_ADAPTERS as usize] = unsafe { std::mem::zeroed() };
    let mut list = D3DKMT_ENUMADAPTERS2 { NumAdapters: MAX_ENUM_ADAPTERS, pAdapters: adapters.as_mut_ptr() };
    if unsafe { D3DKMTEnumAdapters2(&mut list) } != 0 {
        return None;
    }
    let read = |a: &D3DKMT_ADAPTERINFO| {
        let t = adapter_temp(a.hAdapter);
        // Listing the adapters opened a handle to each one.
        unsafe { D3DKMTCloseAdapter(&D3DKMT_CLOSEADAPTER { hAdapter: a.hAdapter }) };
        t
    };
    adapters.iter().take(list.NumAdapters as usize).filter_map(read).max_by(|a, b| (a.0 / a.1).total_cmp(&(b.0 / b.1)))
}

fn adapter_temp(h: u32) -> Option<(f64, f64)> {
    let mut kind = 0u32;
    // A laptop's second GPU sleeps when unused. Don't ask it anything then: that could wake it.
    if query(h, KMTQAITYPE_ADAPTERTYPE, &mut kind) && kind & HYBRID_DISCRETE != 0 && asleep(h) {
        return None;
    }
    let mut perf: D3DKMT_ADAPTER_PERFDATA = unsafe { std::mem::zeroed() };
    if !query(h, KMTQAITYPE_ADAPTERPERFDATA, &mut perf) {
        return None;
    }
    let mut caps: D3DKMT_ADAPTER_PERFDATACAPS = unsafe { std::mem::zeroed() };
    query(h, KMTQAITYPE_ADAPTERPERFDATA_CAPS, &mut caps);
    degrees(perf.Temperature, caps.TemperatureMax)
}

/// Tenths of a degree, as drivers report them, to (degrees, limit).
/// 0 means "no sensor" (Intel's integrated graphics); past 150 °C is a broken reading.
fn degrees(tenths: u32, max_tenths: u32) -> Option<(f64, f64)> {
    let ok = |t: u32| (1..=1500).contains(&t).then_some(t as f64 / 10.0);
    Some((ok(tenths)?, ok(max_tenths).unwrap_or(DEFAULT_LIMIT)))
}

fn query<T>(h: u32, what: KMTQUERYADAPTERINFOTYPE, out: &mut T) -> bool {
    let mut q = D3DKMT_QUERYADAPTERINFO {
        hAdapter: h,
        Type: what,
        pPrivateDriverData: NonNull::from(out).as_ptr().cast(),
        PrivateDriverDataSize: std::mem::size_of::<T>() as u32,
    };
    unsafe { D3DKMTQueryAdapterInfo(&mut q) == 0 }
}

/// Whether the adapter's device is powered down, from Plug and Play's own record.
/// Unknown counts as awake.
fn asleep(h: u32) -> bool {
    // "\Registry\Machine\System\CurrentControlSet\Enum\PCI\VEN_…\4&…\Device Parameters"
    let mut path = [0u16; 512];
    let mut len = path.len() as u32;
    let mut key = D3DKMT_QUERY_PHYSICAL_ADAPTER_PNP_KEY {
        PhysicalAdapterIndex: 0,
        PnPKeyType: D3DKMT_PNP_KEY_HARDWARE,
        pDest: path.as_mut_ptr(),
        pCchDest: &mut len,
    };
    if !query(h, KMTQAITYPE_PHYSICALADAPTERPNPKEY, &mut key) {
        return false;
    }
    let path = String::from_utf16_lossy(&path[..path.iter().position(|c| *c == 0).unwrap_or(path.len())]);
    let Some(id) = device_id(&path) else { return false };
    let (mut node, mut ty) = (0u32, 0u32);
    let mut data = [0u32; 16]; // CM_POWER_DATA: its size, then the current D-state (1 = D0, on)
    let mut size = std::mem::size_of_val(&data) as u32;
    unsafe {
        CM_Locate_DevNodeW(&mut node, crate::http::wide(&id).as_ptr(), 0) == 0
            && CM_Get_DevNode_PropertyW(node, &DEVPKEY_Device_PowerData, &mut ty, data.as_mut_ptr().cast(), &mut size, 0) == 0
            && data[1] > 1
    }
}

/// `PCI\VEN_…\4&…` out of the registry path of a device's hardware key.
fn device_id(path: &str) -> Option<String> {
    let at = path.to_ascii_lowercase().find("\\enum\\")? + 6;
    let parts: Vec<&str> = path[at..].split('\\').take(3).collect();
    (parts.len() == 3).then(|| parts.join("\\"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn degrees_rejects_missing_and_broken_readings() {
        assert_eq!(degrees(513, 1050), Some((51.3, 105.0)));
        assert_eq!(degrees(513, 0), Some((51.3, DEFAULT_LIMIT)));
        assert_eq!(degrees(0, 1050), None);
        assert_eq!(degrees(u32::MAX, 1050), None);
    }

    #[test]
    fn device_id_from_registry_path() {
        let p = r"\Registry\Machine\System\CurrentControlSet\Enum\PCI\VEN_10DE&DEV_2860\4&D0&0&0008\Device Parameters";
        assert_eq!(device_id(p).as_deref(), Some(r"PCI\VEN_10DE&DEV_2860\4&D0&0&0008"));
        assert_eq!(device_id(r"\Registry\Machine\System"), None);
    }

    #[test]
    fn cpu_is_the_pair_with_power() {
        // As measured: idle before the power readings start, under load, then idle at 0 W.
        assert_eq!(cpu_temp(&[(54, 0), (67, 0), (0, 0), (0, 0), (69, 0), (69, 0), (69, 0), (41, 1)]), None);
        assert_eq!(cpu_temp(&[(57, 0), (97, 0), (0, 0), (0, 0), (95, 1107), (95, 991), (95, 0), (41, 1)]), Some(95.0));
        assert_eq!(cpu_temp(&[(57, 0), (60, 0), (0, 0), (0, 0), (52, 9), (52, 0), (52, 0), (41, 1)]), Some(52.0));
        assert_eq!(cpu_temp(&[(3282, 5), (3282, 5)]), None);
    }

    #[test]
    fn sensors_from_wnode() {
        let mut b = vec![0u32; 28];
        (b[20], b[21], b[24], b[25]) = (69, 722, 41, 1); // two instances of 16 bytes, at byte 80
        // As measured: an (offset, length) for each instance.
        (b[11], b[13]) = (0x10081, 2);
        (b[15], b[16], b[17], b[18]) = (80, 16, 96, 16);
        assert_eq!(sensors(&b), [(69, 722), (41, 1)]);
        // The other layout WMI allows: one start, one size.
        (b[11], b[12], b[15]) = (0x10091, 80, 16);
        assert_eq!(sensors(&b), [(69, 722), (41, 1)]);
        b[13] = 200; // claims more than it holds
        assert_eq!(sensors(&b), [(69, 722), (41, 1)]);
        assert!(sensors(&[]).is_empty());
    }

    /// What this PC gives: `cargo test live -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn live() {
        let t = std::time::Instant::now();
        (0..1000).for_each(|_| drop(read(true, true)));
        println!("read() {:?} avg, cpu locked {}", t.elapsed() / 1000, cpu_locked());
        for _ in 0..3 {
            read(true, true).iter().for_each(|t| println!("read {} {} of {}", t.name, t.now, t.limit));
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
    }
}
