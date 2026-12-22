use std::collections::{HashMap, HashSet};
use std::fs;
use std::mem::{size_of, zeroed};
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use windows_sys::core::GUID;
use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
    SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInterfaces, SetupDiGetClassDevsW,
    SetupDiGetDeviceInterfaceDetailW, DIGCF_DEVICEINTERFACE, DIGCF_PRESENT,
    SP_DEVICE_INTERFACE_DATA,
};
use windows_sys::Win32::Devices::HumanInterfaceDevice::{
    HidD_FreePreparsedData, HidD_GetAttributes, HidD_GetHidGuid, HidD_GetPreparsedData,
    HidD_SetFeature, HidP_GetCaps, HIDD_ATTRIBUTES, HIDP_CAPS,
};
use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_IO_PENDING, HANDLE, INVALID_HANDLE_VALUE, WAIT_OBJECT_0,
    WAIT_TIMEOUT,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, ReadFile, FILE_FLAG_OVERLAPPED, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows_sys::Win32::System::Threading::{CreateEventW, ResetEvent, WaitForSingleObject};
use windows_sys::Win32::System::IO::{CancelIo, GetOverlappedResult, OVERLAPPED};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    MapVirtualKeyW, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT,
    KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, MAPVK_VK_TO_VSC, MOUSEINPUT,
};

pub fn open_z10_hid(usage_page: u16, usage: u16, access: u32, flags: u32) -> Option<HANDLE> {
    unsafe {
        let mut guid: GUID = zeroed();
        HidD_GetHidGuid(&mut guid);
        let hdev = SetupDiGetClassDevsW(
            &guid,
            null(),
            null_mut(),
            DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
        );
        if hdev == -1isize || hdev == 0 {
            return None;
        }

        let mut idx = 0u32;
        let mut ifd: SP_DEVICE_INTERFACE_DATA = zeroed();
        ifd.cbSize = size_of::<SP_DEVICE_INTERFACE_DATA>() as u32;

        let mut found: Option<HANDLE> = None;
        while SetupDiEnumDeviceInterfaces(hdev, null(), &guid, idx, &mut ifd) != 0 {
            let mut req = 0u32;
            SetupDiGetDeviceInterfaceDetailW(
                hdev,
                &ifd,
                null_mut(),
                0,
                &mut req,
                null_mut(),
            );
            if req >= 8 {
                let mut buf = vec![0u8; req as usize];
                let cb_size: u32 = if size_of::<usize>() == 8 { 8 } else { 6 };
                buf[..4].copy_from_slice(&cb_size.to_le_bytes());
                if SetupDiGetDeviceInterfaceDetailW(
                    hdev,
                    &ifd,
                    buf.as_mut_ptr() as *mut _,
                    req,
                    null_mut(),
                    null_mut(),
                ) != 0
                {
                    let wide_slice = std::slice::from_raw_parts(
                        buf.as_ptr().add(4) as *const u16,
                        (req as usize - 4) / 2,
                    );
                    let len = wide_slice.iter().position(|&c| c == 0).unwrap_or(wide_slice.len());
                    let path_str = String::from_utf16_lossy(&wide_slice[..len]).to_ascii_lowercase();
                    if path_str.contains("vid_3842") && path_str.contains("pid_2601") {
                        let h = CreateFileW(
                            wide_slice.as_ptr(),
                            access,
                            FILE_SHARE_READ | FILE_SHARE_WRITE,
                            null(),
                            OPEN_EXISTING,
                            flags,
                            null_mut(),
                        );
                        if h != INVALID_HANDLE_VALUE && !h.is_null() {
                            let mut attrs: HIDD_ATTRIBUTES = zeroed();
                            attrs.Size = size_of::<HIDD_ATTRIBUTES>() as u32;
                            HidD_GetAttributes(h, &mut attrs);
                            let mut ppd = 0isize;
                            let mut ok = false;
                            if HidD_GetPreparsedData(h, &mut ppd) != 0 {
                                let mut caps: HIDP_CAPS = zeroed();
                                HidP_GetCaps(ppd, &mut caps);
                                HidD_FreePreparsedData(ppd);
                                if attrs.VendorID == 0x3842
                                    && attrs.ProductID == 0x2601
                                    && caps.UsagePage == usage_page
                                    && caps.Usage == usage
                                {
                                    ok = true;
                                }
                            }
                            if ok {
                                found = Some(h);
                                break;
                            }
                            CloseHandle(h);
                        }
                    }
                }
            }
            idx += 1;
        }
        SetupDiDestroyDeviceInfoList(hdev);
        found
    }
}

pub fn open_z10_lcd() -> Option<HANDLE> {
    open_z10_hid(0xff01, 0x01, 0xC000_0000, 0)
}

pub fn send_bands_to_lcd(
    handle: HANDLE,
    bands: &[[u8; 160]; 4],
    prev_bands: Option<&[[u8; 160]; 4]>,
    force: bool,
    last_send: &mut Option<Instant>,
) -> Result<[[u8; 160]; 4], u32> {
    let mut report = [0u8; 264];
    report[0] = 0x07;
    report[1] = 0x21;
    let any_changed = force || prev_bands.map_or(true, |p| p != bands);
    let band_delay = Duration::from_millis(160);

    for band in 0..4 {
        let unchanged = !force
            && prev_bands.map_or(false, |p| p[band] == bands[band])
            && !(band == 0 && any_changed);
        if unchanged {
            continue;
        }
        if let Some(prev_t) = *last_send {
            let elapsed = prev_t.elapsed();
            if elapsed < band_delay {
                thread::sleep(band_delay - elapsed);
            }
        }
        report[2] = (3 - band) as u8;
        report[8..168].copy_from_slice(&bands[band]);
        let ok = unsafe { HidD_SetFeature(handle, report.as_ptr() as *const _, 264) };
        if ok == 0 {
            return Err(unsafe { GetLastError() });
        }
        *last_send = Some(Instant::now());
    }
    Ok(*bands)
}

fn evga_to_vk(code: u8) -> Option<u16> {
    let vk = match code {
        16 => 192, 17 => 49, 18 => 81, 19 => 9, 20 => 65, 21 => 27, 22 => 90, 24 => 112,
        25 => 50, 26 => 87, 27 => 20, 28 => 83, 30 => 88, 32 => 113, 33 => 51, 34 => 69,
        35 => 114, 36 => 68, 37 => 115, 38 => 67, 40 => 53, 41 => 52, 42 => 82, 43 => 84,
        44 => 70, 45 => 71, 46 => 86, 47 => 66, 48 => 54, 49 => 55, 50 => 85, 51 => 89,
        52 => 74, 53 => 72, 54 => 77, 55 => 78, 56 => 187, 57 => 56, 58 => 73, 59 => 221,
        60 => 75, 61 => 117, 62 => 188, 64 => 119, 65 => 57, 66 => 79, 67 => 118, 68 => 76,
        70 => 190, 72 => 189, 73 => 48, 74 => 80, 75 => 219, 76 => 186, 77 => 222, 79 => 191,
        80 => 120, 81 => 121, 83 => 8, 84 => 220, 85 => 116, 86 => 13, 87 => 32, 88 => 45,
        89 => 123, 90 => 104, 91 => 101, 92 => 98, 93 => 96, 94 => 111, 95 => 39, 96 => 46,
        97 => 122, 98 => 103, 99 => 100, 100 => 97, 102 => 144, 103 => 40, 104 => 33,
        105 => 34, 106 => 105, 107 => 102, 108 => 99, 109 => 110, 110 => 106, 111 => 109,
        112 => 36, 113 => 35, 114 => 107, 116 => 108, 117 => 38, 118 => 19, 119 => 37,
        121 => 145, 122 => 44, 125 => 164, 127 => 165, 131 => 160, 134 => 161, 136 => 162,
        142 => 163, 154 => 93, 156 => 91, 160 => 92, 159 => 251,
        _ => return None,
    };
    Some(vk)
}

fn is_extended_vk(vk: u16) -> bool {
    matches!(
        vk,
        0x21..=0x28 | 0x2C..=0x2E | 0x5B..=0x5D | 0x6F | 0x90 | 0xA3 | 0xA5
    )
}

fn mouse_flags(code: u8) -> Option<(u32, u32, u32)> {
    match code {
        0xF0 => Some((0x0002, 0x0004, 0)),
        0xF1 => Some((0x0008, 0x0010, 0)),
        0xF2 => Some((0x0020, 0x0040, 0)),
        0xF6 => Some((0x0080, 0x0100, 1)),
        0xF7 => Some((0x0080, 0x0100, 2)),
        _ => None,
    }
}

fn matrix_to_key(row: u8, col: u8) -> Option<usize> {
    let idx = match (row, col) {
        (1, 3) => 0, (2, 6) => 1, (3, 6) => 2, (3, 1) => 3, (3, 3) => 4, (0, 7) => 5,
        (6, 3) => 6, (7, 1) => 7, (7, 6) => 8, (10, 6) => 9, (10, 7) => 10, (10, 3) => 11,
        (10, 5) => 12, (9, 7) => 13, (9, 0) => 14, (0, 0) => 15, (1, 6) => 16, (1, 7) => 17,
        (2, 7) => 18, (3, 7) => 19, (4, 7) => 20, (4, 6) => 21, (5, 6) => 22, (5, 7) => 23,
        (6, 7) => 24, (7, 7) => 25, (8, 7) => 26, (8, 6) => 27, (6, 6) => 28, (10, 1) => 29,
        (12, 6) => 30, (14, 6) => 31, (13, 6) => 32, (11, 4) => 33, (12, 4) => 34, (13, 4) => 35,
        (13, 5) => 36, (1, 1) => 37, (1, 0) => 38, (2, 0) => 39, (3, 0) => 40, (4, 0) => 41,
        (4, 1) => 42, (5, 1) => 43, (5, 0) => 44, (6, 0) => 45, (7, 0) => 46, (8, 0) => 47,
        (8, 1) => 48, (6, 1) => 49, (10, 2) => 50, (11, 6) => 51, (14, 7) => 52, (13, 7) => 53,
        (11, 0) => 54, (12, 0) => 55, (13, 0) => 56, (14, 0) => 57, (2, 1) => 58, (1, 2) => 59,
        (2, 2) => 60, (3, 2) => 61, (4, 2) => 62, (4, 3) => 63, (5, 3) => 64, (5, 2) => 65,
        (6, 2) => 66, (7, 2) => 67, (8, 2) => 68, (8, 3) => 69, (10, 4) => 70, (11, 1) => 71,
        (12, 1) => 72, (13, 1) => 73, (15, 1) => 74, (1, 4) => 75, (2, 4) => 76, (3, 4) => 77,
        (4, 4) => 78, (4, 5) => 79, (5, 5) => 80, (5, 4) => 81, (6, 4) => 82, (7, 4) => 83,
        (8, 5) => 84, (15, 2) => 85, (14, 3) => 86, (11, 2) => 87, (12, 2) => 88, (13, 2) => 89,
        (14, 2) => 90, (0, 6) => 91, (15, 4) => 92, (9, 3) => 93, (11, 3) => 94, (9, 5) => 95,
        (15, 0) => 96, (7, 5) => 97, (0, 4) => 98, (14, 5) => 99, (11, 5) => 100, (12, 5) => 101,
        (12, 3) => 102, (13, 3) => 103, (9, 1) => 104, (9, 2) => 105, (9, 4) => 106,
        (9, 6) => 107, (10, 0) => 108, (15, 5) => 109, (15, 7) => 110,
        _ => return None,
    };
    Some(idx)
}

#[derive(Clone)]
enum MacroStep {
    Delay(u32),
    Key(u16, bool),
    Mouse(u8, bool),
}

struct MacroBinding {
    steps: Vec<MacroStep>,
    repeat_set: u8,
    loop_times: u32,
}

fn decode_hex(s: &str) -> Option<Vec<u8>> {
    let s = s.trim();
    if s.len() % 2 != 0 {
        return None;
    }
    let mut out = Vec::with_capacity(s.len() / 2);
    for i in (0..s.len()).step_by(2) {
        let b = u8::from_str_radix(&s[i..i + 2], 16).ok()?;
        out.push(b);
    }
    Some(out)
}

fn read_evga_ini(path: &PathBuf) -> HashMap<String, HashMap<String, String>> {
    let mut sections: HashMap<String, HashMap<String, String>> = HashMap::new();
    let Ok(raw) = fs::read(path) else {
        return sections;
    };
    let text = if raw.iter().take(40).any(|&b| b == 0) {
        let u16s: Vec<u16> = raw
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        String::from_utf16_lossy(&u16s)
    } else {
        raw.iter().map(|&b| b as char).collect()
    };
    let mut cur: Option<String> = None;
    for line in text.lines() {
        let s = line.trim();
        if s.is_empty() {
            continue;
        }
        if s.starts_with('[') && s.ends_with(']') && s.len() >= 2 {
            let name = s[1..s.len() - 1].to_string();
            sections.entry(name.clone()).or_default();
            cur = Some(name);
        } else if let (Some((k, v)), Some(ref sec)) = (s.split_once('='), &cur) {
            if let Some(map) = sections.get_mut(sec) {
                map.insert(k.trim().to_string(), v.trim().to_string());
            }
        }
    }
    sections
}

fn load_evga_macro_binding(key_idx: usize) -> Option<MacroBinding> {
    let appdata = std::env::var_os("APPDATA")?;
    let base = PathBuf::from(appdata).join("EVGA").join("GamingKeyboard");
    let gk = read_evga_ini(&base.join("GamingKeyboard"));
    let ms = read_evga_ini(&base.join("MacroSetting"));
    if gk.is_empty() || ms.is_empty() {
        return None;
    }
    let prof: usize = gk
        .get("Setting")
        .and_then(|s| s.get("CurrentProfile"))
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let psec = gk.get(&format!("Profile{}Setting", prof))?;
    let assign_hex = psec.get(&format!("KeyAssign_{}", key_idx))?;
    if assign_hex.len() < 10 {
        return None;
    }
    let assign = decode_hex(&assign_hex[..16.min(assign_hex.len())])?;
    if assign.len() < 5 || assign[1] != 0xA5 {
        return None;
    }
    let macro_idx = assign[4];
    let macro_hex = ms
        .get(&format!("MacroProfile{}", macro_idx))
        .and_then(|m| m.get("Macro"))?;
    let raw = decode_hex(macro_hex)?;
    let mut steps = Vec::new();
    for chunk in raw.chunks_exact(4) {
        let (b0, _b1, b2, b3) = (chunk[0], chunk[1], chunk[2], chunk[3]);
        if b0 == 0 && _b1 == 0 && b2 == 0 && b3 == 0 {
            break;
        }
        if b0 == 0xFF {
            let ms_val = (b2 as u32) | ((b3 as u32) << 8);
            if ms_val > 0 {
                steps.push(MacroStep::Delay(ms_val));
            }
        } else if mouse_flags(b0).is_some() {
            steps.push(MacroStep::Mouse(b0, b2 == 1));
        } else if let Some(vk) = evga_to_vk(b0) {
            steps.push(MacroStep::Key(vk, b2 == 1));
        }
    }
    if steps.is_empty() {
        return None;
    }
    let repeat_set = psec
        .get("RepeatSet")
        .and_then(|s| decode_hex(s))
        .and_then(|v| v.get(key_idx).copied())
        .unwrap_or(0);
    let loop_times = psec
        .get("LoopTimes")
        .and_then(|s| decode_hex(s))
        .and_then(|v| v.get(key_idx).copied())
        .filter(|&v| v > 0)
        .unwrap_or(1) as u32;
    Some(MacroBinding {
        steps,
        repeat_set,
        loop_times,
    })
}

fn send_key_input(vk: u16, is_down: bool) {
    unsafe {
        let mut flags = if is_extended_vk(vk) { KEYEVENTF_EXTENDEDKEY } else { 0 };
        if !is_down {
            flags |= KEYEVENTF_KEYUP;
        }
        let inp = INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    wScan: MapVirtualKeyW(vk as u32, MAPVK_VK_TO_VSC) as u16,
                    dwFlags: flags,
                    time: 0,
                    dwExtraInfo: 0x5A10,
                },
            },
        };
        SendInput(1, &inp, size_of::<INPUT>() as i32);
    }
}

fn send_mouse_input(code: u8, is_down: bool) {
    if let Some((down_f, up_f, xdata)) = mouse_flags(code) {
        unsafe {
            let inp = INPUT {
                r#type: INPUT_MOUSE,
                Anonymous: INPUT_0 {
                    mi: MOUSEINPUT {
                        dx: 0,
                        dy: 0,
                        mouseData: xdata,
                        dwFlags: if is_down { down_f } else { up_f },
                        time: 0,
                        dwExtraInfo: 0x5A10,
                    },
                },
            };
            SendInput(1, &inp, size_of::<INPUT>() as i32);
        }
    }
}

struct MacroState {
    held: HashMap<(u8, u8), bool>,
    toggle_active: Option<(u8, u8)>,
    play_thread: Option<thread::JoinHandle<()>>,
}

pub struct Z10MacroRunner {
    local_stop: Arc<AtomicBool>,
    abort_play: Arc<AtomicBool>,
    #[allow(dead_code)]
    state: Arc<Mutex<MacroState>>,
    thread: Option<thread::JoinHandle<()>>,
}

impl Z10MacroRunner {
    pub fn start(stop_event: HANDLE) -> Self {
        let local_stop = Arc::new(AtomicBool::new(false));
        let abort_play = Arc::new(AtomicBool::new(false));
        let state = Arc::new(Mutex::new(MacroState {
            held: HashMap::new(),
            toggle_active: None,
            play_thread: None,
        }));

        let ls = Arc::clone(&local_stop);
        let ap = Arc::clone(&abort_play);
        let st = Arc::clone(&state);
        let stop_raw = stop_event as usize;

        let handle = thread::spawn(move || {
            Self::run_loop(stop_raw as HANDLE, ls, ap, st);
        });

        Self {
            local_stop,
            abort_play,
            state,
            thread: Some(handle),
        }
    }

    pub fn stop(&mut self) {
        self.local_stop.store(true, Ordering::SeqCst);
        self.abort_play.store(true, Ordering::SeqCst);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }

    fn should_stop(local_stop: &AtomicBool, stop_event: HANDLE) -> bool {
        if local_stop.load(Ordering::SeqCst) {
            return true;
        }
        !stop_event.is_null() && unsafe { WaitForSingleObject(stop_event, 0) } == WAIT_OBJECT_0
    }

    fn interruptible_sleep(
        ms: u32,
        local_stop: &AtomicBool,
        abort_play: &AtomicBool,
        stop_event: HANDLE,
    ) -> bool {
        let end = Instant::now() + Duration::from_millis(ms as u64);
        while Instant::now() < end {
            if Self::should_stop(local_stop, stop_event) || abort_play.load(Ordering::SeqCst) {
                return false;
            }
            let rem = end.saturating_duration_since(Instant::now());
            thread::sleep(rem.min(Duration::from_millis(15)));
        }
        true
    }

    fn on_key_event(
        row: u8,
        col: u8,
        is_down: bool,
        stop_event: HANDLE,
        local_stop: &Arc<AtomicBool>,
        abort_play: &Arc<AtomicBool>,
        state: &Arc<Mutex<MacroState>>,
    ) {
        let rc = (row, col);
        let Some(key_idx) = matrix_to_key(row, col) else {
            return;
        };
        if !is_down {
            if let Ok(mut s) = state.lock() {
                s.held.insert(rc, false);
            }
            return;
        }

        let old_handle = {
            let Ok(mut s) = state.lock() else { return };
            s.held.insert(rc, true);
            if let Some(prev) = s.toggle_active.take() {
                abort_play.store(true, Ordering::SeqCst);
                if prev == rc {
                    return;
                }
            }
            abort_play.store(true, Ordering::SeqCst);
            s.play_thread.take()
        };

        if let Some(h) = old_handle {
            let _ = h.join();
        }

        let Some(binding) = load_evga_macro_binding(key_idx) else {
            return;
        };

        abort_play.store(false, Ordering::SeqCst);
        let ls = Arc::clone(local_stop);
        let ap = Arc::clone(abort_play);
        let st = Arc::clone(state);
        let stop_raw = stop_event as usize;

        if let Ok(mut s) = state.lock() {
            if binding.repeat_set == 1 {
                s.toggle_active = Some(rc);
            }
            let jh = thread::spawn(move || {
                let se = stop_raw as HANDLE;
                let mut held_vks: HashSet<u16> = HashSet::new();
                let loop_times = binding.loop_times.max(1);
                let mut count = 0u32;
                while !Self::should_stop(&ls, se) && !ap.load(Ordering::SeqCst) {
                    if binding.repeat_set == 0 && count >= loop_times {
                        break;
                    }
                    if binding.repeat_set == 2 {
                        let is_held = st
                            .lock()
                            .ok()
                            .and_then(|g| g.held.get(&rc).copied())
                            .unwrap_or(false);
                        if !is_held {
                            break;
                        }
                    }
                    for step in &binding.steps {
                        if Self::should_stop(&ls, se) || ap.load(Ordering::SeqCst) {
                            break;
                        }
                        if binding.repeat_set == 2 {
                            let is_held = st
                                .lock()
                                .ok()
                                .and_then(|g| g.held.get(&rc).copied())
                                .unwrap_or(false);
                            if !is_held {
                                break;
                            }
                        }
                        match *step {
                            MacroStep::Delay(ms) => {
                                if !Self::interruptible_sleep(ms, &ls, &ap, se) {
                                    break;
                                }
                            }
                            MacroStep::Key(vk, down) => {
                                send_key_input(vk, down);
                                if down {
                                    held_vks.insert(vk);
                                } else {
                                    held_vks.remove(&vk);
                                }
                            }
                            MacroStep::Mouse(btn, down) => {
                                send_mouse_input(btn, down);
                            }
                        }
                    }
                    count += 1;
                    if binding.repeat_set == 1 || binding.repeat_set == 2 {
                        if !Self::interruptible_sleep(10, &ls, &ap, se) {
                            break;
                        }
                    }
                }
                for vk in held_vks {
                    send_key_input(vk, false);
                }
                if let Ok(mut g) = st.lock() {
                    if g.toggle_active == Some(rc) {
                        g.toggle_active = None;
                    }
                }
            });
            s.play_thread = Some(jh);
        }
    }

    fn run_loop(
        stop_event: HANDLE,
        local_stop: Arc<AtomicBool>,
        abort_play: Arc<AtomicBool>,
        state: Arc<Mutex<MacroState>>,
    ) {
        unsafe {
            let ev = CreateEventW(null(), 1, 0, null());
            let mut buf = [0u8; 9];
            let mut h: Option<HANDLE> = None;

            while !Self::should_stop(&local_stop, stop_event) {
                if h.is_none() {
                    h = open_z10_hid(0xff00, 0xff00, 0x8000_0000, FILE_FLAG_OVERLAPPED);
                    if h.is_none() {
                        thread::sleep(Duration::from_secs(1));
                        continue;
                    }
                }
                let handle = h.unwrap();
                let mut ov: OVERLAPPED = zeroed();
                ov.hEvent = ev;
                ResetEvent(ev);
                let mut got = 0u32;
                let ok = ReadFile(handle, buf.as_mut_ptr() as *mut _, 9, &mut got, &mut ov);
                if ok == 0 {
                    let err = GetLastError();
                    if err != ERROR_IO_PENDING {
                        CloseHandle(handle);
                        h = None;
                        thread::sleep(Duration::from_secs(1));
                        continue;
                    }
                    while !Self::should_stop(&local_stop, stop_event) {
                        let w = WaitForSingleObject(ev, 150);
                        if w == WAIT_OBJECT_0 {
                            if GetOverlappedResult(handle, &ov, &mut got, 0) != 0 {
                                if got >= 6 && buf[0] == 0x09 && buf[1] == 0xE2 {
                                    Self::on_key_event(
                                        buf[2],
                                        buf[3],
                                        buf[5] == 1,
                                        stop_event,
                                        &local_stop,
                                        &abort_play,
                                        &state,
                                    );
                                }
                            }
                            break;
                        }
                        if w != WAIT_TIMEOUT {
                            CancelIo(handle);
                            CloseHandle(handle);
                            h = None;
                            break;
                        }
                    }
                    if Self::should_stop(&local_stop, stop_event) {
                        if let Some(ch) = h {
                            CancelIo(ch);
                        }
                    }
                } else if got >= 6 && buf[0] == 0x09 && buf[1] == 0xE2 {
                    Self::on_key_event(
                        buf[2],
                        buf[3],
                        buf[5] == 1,
                        stop_event,
                        &local_stop,
                        &abort_play,
                        &state,
                    );
                }
            }
            if let Some(ch) = h {
                CloseHandle(ch);
            }
            if !ev.is_null() {
                CloseHandle(ev);
            }
        }
    }
}
