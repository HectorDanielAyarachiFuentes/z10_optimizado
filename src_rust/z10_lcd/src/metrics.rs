use std::collections::{HashMap, HashSet};
use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::path::Path;
use std::ptr::{null, null_mut};
use std::time::Instant;

use windows_sys::Win32::Foundation::{CloseHandle, FreeLibrary, FILETIME, HMODULE, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows_sys::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_ROW2};
use windows_sys::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows_sys::Win32::System::Performance::{
    PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW,
    PdhOpenQueryW, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE,
};
use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows_sys::Win32::System::Threading::{
    GetSystemTimes, OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, GetForegroundWindow, GetWindowRect, GetWindowThreadProcessId, IsIconic,
};

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn ft_to_u64(ft: FILETIME) -> u64 {
    ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64)
}

pub struct CpuRamReader {
    prev_idle: u64,
    prev_kernel: u64,
    prev_user: u64,
    pub last_ram_gb: f64,
}

impl CpuRamReader {
    pub fn new() -> Self {
        let (i, k, u) = Self::get_times();
        Self {
            prev_idle: i,
            prev_kernel: k,
            prev_user: u,
            last_ram_gb: 0.0,
        }
    }

    fn get_times() -> (u64, u64, u64) {
        unsafe {
            let (mut i, mut k, mut u): (FILETIME, FILETIME, FILETIME) = zeroed();
            GetSystemTimes(&mut i, &mut k, &mut u);
            (ft_to_u64(i), ft_to_u64(k), ft_to_u64(u))
        }
    }

    pub fn read(&mut self) -> (i32, i32) {
        let (ci, ck, cu) = Self::get_times();
        let di = ci.saturating_sub(self.prev_idle);
        let dk = ck.saturating_sub(self.prev_kernel);
        let du = cu.saturating_sub(self.prev_user);
        self.prev_idle = ci;
        self.prev_kernel = ck;
        self.prev_user = cu;
        let tot = dk + du;
        let cpu = if tot > 0 {
            (100.0 * ((tot.saturating_sub(di)) as f64) / (tot as f64)).round() as i32
        } else {
            0
        }
        .clamp(0, 100);

        unsafe {
            let mut mem: MEMORYSTATUSEX = zeroed();
            mem.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
            GlobalMemoryStatusEx(&mut mem);
            let used_bytes = mem.ullTotalPhys.saturating_sub(mem.ullAvailPhys);
            self.last_ram_gb = (used_bytes as f64) / 1_073_741_824.0;
            (cpu, mem.dwMemoryLoad as i32)
        }
    }
}

pub struct NetReader {
    prev_in: Option<u64>,
    prev_out: Option<u64>,
    prev_ts: Instant,
}

impl NetReader {
    pub fn new() -> Self {
        Self {
            prev_in: None,
            prev_out: None,
            prev_ts: Instant::now(),
        }
    }

    fn sample_totals() -> Option<(u64, u64)> {
        unsafe {
            let mut tbl = null_mut();
            if GetIfTable2(&mut tbl) != 0 || tbl.is_null() {
                return None;
            }
            let cnt = (*tbl).NumEntries as usize;
            let rows_ptr = (*tbl).Table.as_ptr();
            let rows: &[MIB_IF_ROW2] = std::slice::from_raw_parts(rows_ptr, cnt);
            let mut tin = 0u64;
            let mut tout = 0u64;
            for rw in rows {
                if (rw.InterfaceAndOperStatusFlags._bitfield & 1) != 0
                    && rw.Type != 24
                    && rw.OperStatus == IfOperStatusUp
                {
                    tin = tin.saturating_add(rw.InOctets);
                    tout = tout.saturating_add(rw.OutOctets);
                }
            }
            FreeMibTable(tbl as *const c_void);
            Some((tin, tout))
        }
    }

    pub fn read(&mut self) -> (f64, f64) {
        let now = Instant::now();
        let Some((cur_in, cur_out)) = Self::sample_totals() else {
            return (0.0, 0.0);
        };
        let (Some(pin), Some(pout)) = (self.prev_in, self.prev_out) else {
            self.prev_in = Some(cur_in);
            self.prev_out = Some(cur_out);
            self.prev_ts = now;
            return (0.0, 0.0);
        };
        let dt = now.duration_since(self.prev_ts).as_secs_f64();
        if dt <= 0.05 {
            return (0.0, 0.0);
        }
        let rx_kbps = (cur_in.saturating_sub(pin) as f64) / 1024.0 / dt;
        let tx_kbps = (cur_out.saturating_sub(pout) as f64) / 1024.0 / dt;
        self.prev_in = Some(cur_in);
        self.prev_out = Some(cur_out);
        self.prev_ts = now;
        (rx_kbps, tx_kbps)
    }
}

pub fn is_fullscreen_game() -> bool {
    const SKIP_CLASSES: &[&str] = &[
        "Progman",
        "WorkerW",
        "Shell_TrayWnd",
        "Shell_SecondaryTrayWnd",
        "NotifyIconOverflowWindow",
        "Windows.UI.Core.CoreWindow",
        "TopLevelWindowForOverflowXamlIsland",
    ];
    const SKIP_EXES: &[&str] = &[
        "explorer.exe",
        "chrome.exe",
        "msedge.exe",
        "firefox.exe",
        "brave.exe",
        "opera.exe",
        "code.exe",
        "antigravity.exe",
        "windowsterminal.exe",
        "vlc.exe",
        "mpv.exe",
        "evga.exe",
        "pythonw.exe",
        "python.exe",
        "z10_lcd.exe",
        "applicationframehost.exe",
        "shellexperiencehost.exe",
        "searchhost.exe",
    ];

    unsafe {
        let fg = GetForegroundWindow();
        if fg.is_null() || IsIconic(fg) != 0 {
            return false;
        }
        let mut cls = [0u16; 128];
        let clen = GetClassNameW(fg, cls.as_mut_ptr(), 128);
        if clen > 0 {
            let cname = String::from_utf16_lossy(&cls[..clen as usize]);
            if SKIP_CLASSES.contains(&cname.as_str()) {
                return false;
            }
        }
        let hm = MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST);
        if hm.is_null() {
            return false;
        }
        let mut mi: MONITORINFO = zeroed();
        mi.cbSize = size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(hm, &mut mi) == 0 {
            return false;
        }
        let mut wr: RECT = zeroed();
        if GetWindowRect(fg, &mut wr) == 0 {
            return false;
        }
        let mr = mi.rcMonitor;
        if !(wr.left <= mr.left + 2
            && wr.top <= mr.top + 2
            && wr.right >= mr.right - 2
            && wr.bottom >= mr.bottom - 2)
        {
            return false;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(fg, &mut pid);
        if pid != 0 {
            let hp = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if !hp.is_null() {
                let mut pbuf = [0u16; 260];
                let mut plen = 260u32;
                let ok = QueryFullProcessImageNameW(hp, 0, pbuf.as_mut_ptr(), &mut plen);
                CloseHandle(hp);
                if ok != 0 && plen > 0 {
                    let full = String::from_utf16_lossy(&pbuf[..plen as usize]);
                    if let Some(base) = Path::new(&full).file_name().and_then(|s| s.to_str()) {
                        if SKIP_EXES.contains(&base.to_ascii_lowercase().as_str()) {
                            return false;
                        }
                    }
                }
            }
        }
        true
    }
}

#[repr(C)]
#[derive(Copy, Clone)]
struct NvmlUtil {
    gpu: u32,
    memory: u32,
}

#[repr(C)]
#[derive(Copy, Clone)]
struct D3dkmtLuid {
    low_part: u32,
    high_part: i32,
}

#[repr(C)]
#[derive(Copy, Clone)]
struct D3dkmtAdapterInfo {
    h_adapter: u32,
    adapter_luid: D3dkmtLuid,
    num_of_sources: u32,
    b_present_move_regions_preferred: i32,
}

#[repr(C)]
struct D3dkmtEnumAdapters2 {
    num_adapters: u32,
    p_adapters: *mut D3dkmtAdapterInfo,
}

#[repr(C)]
struct D3dkmtQueryAdapterInfo {
    h_adapter: u32,
    typ: u32,
    p_private_driver_data: *mut c_void,
    private_driver_data_size: u32,
}

#[repr(C)]
struct D3dkmtAdapterPerfData {
    physical_adapter_index: u32,
    memory_frequency: u64,
    max_memory_frequency: u64,
    max_memory_frequency_oc: u64,
    memory_bandwidth: u64,
    pcie_bandwidth: u64,
    fan_rpm: u32,
    power: u32,
    temperature: u32,
    power_state_override: u8,
}

type FnNvmlInit = unsafe extern "C" fn() -> i32;
type FnNvmlShutdown = unsafe extern "C" fn() -> i32;
type FnNvmlGetHandle = unsafe extern "C" fn(u32, *mut *mut c_void) -> i32;
type FnNvmlGetTemp = unsafe extern "C" fn(*mut c_void, i32, *mut u32) -> i32;
type FnNvmlGetUtil = unsafe extern "C" fn(*mut c_void, *mut NvmlUtil) -> i32;

type FnD3dEnum = unsafe extern "system" fn(*mut D3dkmtEnumAdapters2) -> i32;
type FnD3dQuery = unsafe extern "system" fn(*mut D3dkmtQueryAdapterInfo) -> i32;
type FnD3dClose = unsafe extern "system" fn(*const u32) -> i32;

pub struct GpuReader {
    nvml_lib: HMODULE,
    nvml_dev: *mut c_void,
    nvml_shutdown: Option<FnNvmlShutdown>,
    nvml_temp: Option<FnNvmlGetTemp>,
    nvml_util: Option<FnNvmlGetUtil>,

    pdh_q: isize,
    pdh_c: isize,
    pdh_q_next: isize,
    pdh_c_next: isize,
    pdh_refresh_ts: Instant,
    pdh_buf: Vec<u8>,
    hw_luids: HashSet<String>,

    d3d_enum: Option<FnD3dEnum>,
    d3d_query: Option<FnD3dQuery>,
    d3d_close: Option<FnD3dClose>,
}

impl GpuReader {
    pub fn new() -> Self {
        let mut r = Self {
            nvml_lib: null_mut(),
            nvml_dev: null_mut(),
            nvml_shutdown: None,
            nvml_temp: None,
            nvml_util: None,
            pdh_q: 0,
            pdh_c: 0,
            pdh_q_next: 0,
            pdh_c_next: 0,
            pdh_refresh_ts: Instant::now(),
            pdh_buf: Vec::new(),
            hw_luids: HashSet::new(),
            d3d_enum: None,
            d3d_query: None,
            d3d_close: None,
        };
        r.init_nvml();
        r.init_d3dkmt();
        r.refresh_hw_luids();
        r.init_pdh();
        r
    }

    fn init_nvml(&mut self) {
        for p in &[
            r"C:\Windows\System32\nvml.dll",
            r"C:\Program Files\NVIDIA Corporation\NVSMI\nvml.dll",
            "nvml.dll",
        ] {
            unsafe {
                let lib = LoadLibraryW(to_wide(p).as_ptr());
                if lib.is_null() {
                    continue;
                }
                let init = GetProcAddress(lib, b"nvmlInit_v2\0".as_ptr());
                let get_h = GetProcAddress(lib, b"nvmlDeviceGetHandleByIndex_v2\0".as_ptr());
                let shut = GetProcAddress(lib, b"nvmlShutdown\0".as_ptr());
                let temp = GetProcAddress(lib, b"nvmlDeviceGetTemperature\0".as_ptr());
                let util = GetProcAddress(lib, b"nvmlDeviceGetUtilizationRates\0".as_ptr());
                if let (Some(init), Some(get_h), Some(shut), Some(temp), Some(util)) =
                    (init, get_h, shut, temp, util)
                {
                    let f_init: FnNvmlInit = std::mem::transmute(init);
                    let f_get_h: FnNvmlGetHandle = std::mem::transmute(get_h);
                    let f_shut: FnNvmlShutdown = std::mem::transmute(shut);
                    if f_init() == 0 {
                        let mut dev = null_mut();
                        if f_get_h(0, &mut dev) == 0 {
                            self.nvml_lib = lib;
                            self.nvml_dev = dev;
                            self.nvml_shutdown = Some(f_shut);
                            self.nvml_temp = Some(std::mem::transmute(temp));
                            self.nvml_util = Some(std::mem::transmute(util));
                            return;
                        }
                        f_shut();
                    }
                }
                FreeLibrary(lib);
            }
        }
    }

    fn init_d3dkmt(&mut self) {
        unsafe {
            let lib = LoadLibraryW(to_wide("gdi32.dll").as_ptr());
            if !lib.is_null() {
                if let (Some(e), Some(q), Some(c)) = (
                    GetProcAddress(lib, b"D3DKMTEnumAdapters2\0".as_ptr()),
                    GetProcAddress(lib, b"D3DKMTQueryAdapterInfo\0".as_ptr()),
                    GetProcAddress(lib, b"D3DKMTCloseAdapter\0".as_ptr()),
                ) {
                    self.d3d_enum = Some(std::mem::transmute(e));
                    self.d3d_query = Some(std::mem::transmute(q));
                    self.d3d_close = Some(std::mem::transmute(c));
                }
            }
        }
    }

    fn refresh_hw_luids(&mut self) {
        let (Some(f_enum), Some(f_query), Some(f_close)) = (self.d3d_enum, self.d3d_query, self.d3d_close) else {
            return;
        };
        unsafe {
            let mut ea = D3dkmtEnumAdapters2 {
                num_adapters: 0,
                p_adapters: null_mut(),
            };
            if f_enum(&mut ea) != 0 || ea.num_adapters == 0 {
                return;
            }
            let mut arr = vec![zeroed::<D3dkmtAdapterInfo>(); ea.num_adapters as usize];
            ea.p_adapters = arr.as_mut_ptr();
            if f_enum(&mut ea) != 0 {
                return;
            }
            for a in arr {
                let mut atype = 0u32;
                let mut qai = D3dkmtQueryAdapterInfo {
                    h_adapter: a.h_adapter,
                    typ: 15,
                    p_private_driver_data: &mut atype as *mut u32 as *mut c_void,
                    private_driver_data_size: 4,
                };
                if f_query(&mut qai) == 0 && (atype & 0x4) == 0 {
                    self.hw_luids.insert(format!(
                        "luid_0x{:08x}_0x{:08x}",
                        a.adapter_luid.high_part as u32, a.adapter_luid.low_part
                    ));
                }
                f_close(&a.h_adapter);
            }
        }
    }

    fn open_pdh_query() -> Option<(isize, isize)> {
        unsafe {
            let mut q = 0isize;
            let mut c = 0isize;
            if PdhOpenQueryW(null(), 0, &mut q) != 0 {
                return None;
            }
            let path = to_wide(r"\GPU Engine(*)\Utilization Percentage");
            if PdhAddEnglishCounterW(q, path.as_ptr(), 0, &mut c) != 0 {
                PdhCloseQuery(q);
                return None;
            }
            PdhCollectQueryData(q);
            Some((q, c))
        }
    }

    fn init_pdh(&mut self) {
        if let Some((q, c)) = Self::open_pdh_query() {
            self.pdh_q = q;
            self.pdh_c = c;
            self.pdh_refresh_ts = Instant::now();
        }
    }

    fn read_pdh_util(&mut self) -> i32 {
        if self.pdh_q == 0 {
            return 0;
        }
        unsafe {
            if self.pdh_q_next != 0 {
                PdhCollectQueryData(self.pdh_q_next);
                PdhCloseQuery(self.pdh_q);
                self.pdh_q = self.pdh_q_next;
                self.pdh_c = self.pdh_c_next;
                self.pdh_q_next = 0;
                self.pdh_c_next = 0;
                self.pdh_refresh_ts = Instant::now();
            } else {
                if PdhCollectQueryData(self.pdh_q) != 0 {
                    return 0;
                }
                if self.pdh_refresh_ts.elapsed().as_secs_f64() >= 10.0 {
                    if let Some((qn, cn)) = Self::open_pdh_query() {
                        self.pdh_q_next = qn;
                        self.pdh_c_next = cn;
                    }
                }
            }

            let mut sz = self.pdh_buf.len() as u32;
            let mut cnt = 0u32;
            let mut rc = PdhGetFormattedCounterArrayW(
                self.pdh_c,
                PDH_FMT_DOUBLE,
                &mut sz,
                &mut cnt,
                if self.pdh_buf.is_empty() {
                    null_mut()
                } else {
                    self.pdh_buf.as_mut_ptr() as *mut _
                },
            );
            if rc as u32 == 0x8000_07D2 || (sz as usize) > self.pdh_buf.len() {
                let new_sz = (sz as usize + 4096).max(32768);
                self.pdh_buf.resize(new_sz, 0);
                sz = new_sz as u32;
                rc = PdhGetFormattedCounterArrayW(
                    self.pdh_c,
                    PDH_FMT_DOUBLE,
                    &mut sz,
                    &mut cnt,
                    self.pdh_buf.as_mut_ptr() as *mut _,
                );
            }
            if rc != 0 || cnt == 0 {
                return 0;
            }
            let items = std::slice::from_raw_parts(
                self.pdh_buf.as_ptr() as *const PDH_FMT_COUNTERVALUE_ITEM_W,
                cnt as usize,
            );
            let mut eng_totals: HashMap<String, f64> = HashMap::new();
            for it in items {
                if it.FmtValue.CStatus != 0 || it.szName.is_null() {
                    continue;
                }
                let val = it.FmtValue.Anonymous.doubleValue;
                if val <= 0.0 {
                    continue;
                }
                let mut len = 0usize;
                while *it.szName.add(len) != 0 {
                    len += 1;
                }
                let name = String::from_utf16_lossy(std::slice::from_raw_parts(it.szName, len))
                    .to_ascii_lowercase();
                let Some(luid_pos) = name.find("luid_") else {
                    continue;
                };
                let Some(phys_rel) = name[luid_pos..].find("_phys_") else {
                    continue;
                };
                let luid_key = &name[luid_pos..luid_pos + phys_rel];
                if !self.hw_luids.is_empty() && !self.hw_luids.contains(luid_key) {
                    continue;
                }
                let eng_key = name[luid_pos..].to_string();
                *eng_totals.entry(eng_key).or_insert(0.0) += val;
            }
            let best = eng_totals.values().copied().fold(0.0f64, f64::max);
            (best.round() as i32).clamp(0, 100)
        }
    }

    fn read_d3dkmt_temp(&self) -> i32 {
        let (Some(f_enum), Some(f_query), Some(f_close)) = (self.d3d_enum, self.d3d_query, self.d3d_close) else {
            return 0;
        };
        unsafe {
            let mut ea = D3dkmtEnumAdapters2 {
                num_adapters: 0,
                p_adapters: null_mut(),
            };
            if f_enum(&mut ea) != 0 || ea.num_adapters == 0 {
                return 0;
            }
            let mut arr = vec![zeroed::<D3dkmtAdapterInfo>(); ea.num_adapters as usize];
            ea.p_adapters = arr.as_mut_ptr();
            if f_enum(&mut ea) != 0 {
                return 0;
            }
            let mut best_t = 0i32;
            for a in arr {
                let mut atype = 0u32;
                let mut qt = D3dkmtQueryAdapterInfo {
                    h_adapter: a.h_adapter,
                    typ: 15,
                    p_private_driver_data: &mut atype as *mut u32 as *mut c_void,
                    private_driver_data_size: 4,
                };
                if f_query(&mut qt) == 0 && (atype & 0x4) == 0 {
                    let mut perf: D3dkmtAdapterPerfData = zeroed();
                    let mut qp = D3dkmtQueryAdapterInfo {
                        h_adapter: a.h_adapter,
                        typ: 62,
                        p_private_driver_data: &mut perf as *mut D3dkmtAdapterPerfData as *mut c_void,
                        private_driver_data_size: size_of::<D3dkmtAdapterPerfData>() as u32,
                    };
                    if f_query(&mut qp) == 0 && perf.temperature > 0 && perf.temperature < 1500 {
                        let tc = ((perf.temperature as f64) / 10.0).round() as i32;
                        if tc > best_t {
                            best_t = tc;
                        }
                    }
                }
                f_close(&a.h_adapter);
            }
            best_t
        }
    }

    pub fn read(&mut self) -> (i32, i32) {
        let mut gpu_pct = 0i32;
        let mut gpu_temp = 0i32;
        if let (Some(f_t), Some(f_u)) = (self.nvml_temp, self.nvml_util) {
            unsafe {
                let mut temp = 0u32;
                let mut util = NvmlUtil { gpu: 0, memory: 0 };
                if f_t(self.nvml_dev, 0, &mut temp) == 0 {
                    gpu_temp = temp as i32;
                }
                if f_u(self.nvml_dev, &mut util) == 0 {
                    gpu_pct = util.gpu as i32;
                }
            }
        }
        if self.nvml_lib.is_null() || gpu_pct <= 0 {
            let pdh_pct = self.read_pdh_util();
            if pdh_pct > gpu_pct {
                gpu_pct = pdh_pct;
            }
        }
        if gpu_temp <= 0 {
            gpu_temp = self.read_d3dkmt_temp();
        }
        (gpu_pct.clamp(0, 100), gpu_temp.clamp(0, 150))
    }
}

impl Drop for GpuReader {
    fn drop(&mut self) {
        unsafe {
            if let Some(shut) = self.nvml_shutdown {
                shut();
            }
            if !self.nvml_lib.is_null() {
                FreeLibrary(self.nvml_lib);
            }
            if self.pdh_q != 0 {
                PdhCloseQuery(self.pdh_q);
            }
            if self.pdh_q_next != 0 {
                PdhCloseQuery(self.pdh_q_next);
            }
        }
    }
}
