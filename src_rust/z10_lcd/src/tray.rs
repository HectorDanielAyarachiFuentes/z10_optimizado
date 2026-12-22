use std::cell::RefCell;
use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::ptr::{null, null_mut};
use std::rc::Rc;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, HANDLE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM,
};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, ClientToScreen, EndPaint, GetStockObject, InvalidateRect, SetBrushOrgEx,
    SetStretchBltMode, StretchDIBits, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DEFAULT_GUI_FONT,
    DIB_RGB_COLORS, HALFTONE, PAINTSTRUCT, SRCCOPY,
};
use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, HKEY_CURRENT_USER, KEY_SET_VALUE,
};
use windows_sys::Win32::System::Threading::{CreateMutexW, OpenProcess, PROCESS_VM_READ};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows_sys::Win32::UI::Shell::{
    ShellExecuteW, Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE,
    NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyMenu,
    DestroyWindow, EnumChildWindows, FindWindowW, GetClientRect, GetCursorPos, GetSystemMetrics,
    GetWindow, GetWindowRect, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId,
    IsIconic, IsWindowVisible, LoadImageW, PostMessageW, PrivateExtractIconsW, RegisterClassExW,
    SendMessageW, SetForegroundWindow, SetProcessDPIAware, SetWindowPos,
    SetWindowTextW, ShowWindow, TrackPopupMenu, GW_HWNDPREV, HICON, IMAGE_ICON, LR_LOADFROMFILE,
    MF_CHECKED, MF_GRAYED, MF_POPUP, MF_SEPARATOR, MF_STRING, MF_UNCHECKED, SM_CXSCREEN,
    SM_CXSMICON, SM_CYSCREEN, SM_CYSMICON, SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_RESTORE, SW_SHOW,
    TPM_BOTTOMALIGN, TPM_RETURNCMD, WM_CLOSE, WM_COMMAND, WM_ERASEBKGND, WM_LBUTTONDBLCLK,
    WM_MBUTTONUP, WM_PAINT, WM_RBUTTONUP, WM_SETFONT, WNDCLASSEXW, WS_BORDER, WS_CAPTION,
    WS_CHILD, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT, WS_OVERLAPPED, WS_POPUP,
    WS_SYSMENU, WS_TABSTOP, WS_VISIBLE,
};

use crate::config::{
    next_style, save_config, style_name, Config, GAME_STYLE_OPTIONS, STYLE_SPECS,
};

pub const WM_TRAYICON: u32 = 0x0401;
const ID_OPEN_EVGA: u32 = 1001;
const ID_REFRESH: u32 = 1002;
const ID_EXIT: u32 = 1003;
const ID_CLOSE_EVGA: u32 = 1004;
const ID_NEXT_STYLE: u32 = 1005;
const ID_AUTO_GAME: u32 = 1006;
const ID_TOGGLE_12H: u32 = 1007;
const ID_EDIT_TEXT: u32 = 1008;
const ID_STYLE_BASE: u32 = 2000;
const ID_GAME_STYLE_BASE: u32 = 2100;

pub fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub struct AppState {
    pub running: bool,
    pub force_refresh: bool,
    pub cfg: Config,
    pub cfg_path: PathBuf,
    pub app_dir: PathBuf,
    pub hid_grace_until: Option<Instant>,
    pub hid_was_running: bool,
}

impl AppState {
    pub fn persist(&self) {
        save_config(&self.cfg_path, &self.cfg);
    }
}

pub fn remove_hid_autostart() {
    unsafe {
        for subkey in &[
            r"Software\Microsoft\Windows\CurrentVersion\Run",
            r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run",
        ] {
            let mut hkey = null_mut();
            if RegOpenKeyExW(
                HKEY_CURRENT_USER,
                to_wide(subkey).as_ptr(),
                0,
                KEY_SET_VALUE,
                &mut hkey,
            ) == 0
            {
                RegDeleteValueW(hkey, to_wide("EVGA Unleash Keyboard Tuning Utility").as_ptr());
                RegCloseKey(hkey);
            }
        }
    }
}

pub fn ensure_hid_running(app_dir: &Path) {
    unsafe {
        let hwnd_hid = FindWindowW(
            null(),
            to_wide("EVGA Unleash Keyboard Tuning Utility_Hid").as_ptr(),
        );
        if hwnd_hid.is_null() {
            let hid_exe = app_dir.join("hid.exe");
            if hid_exe.is_file() {
                ShellExecuteW(
                    null_mut(),
                    to_wide("open").as_ptr(),
                    to_wide(&hid_exe.to_string_lossy()).as_ptr(),
                    null(),
                    to_wide(&app_dir.to_string_lossy()).as_ptr(),
                    0,
                );
            }
        }
    }
}

pub fn sync_hid_lifecycle(state: &mut AppState) {
    unsafe {
        let hwnd_gui = FindWindowW(
            null(),
            to_wide("EVGA Unleash Keyboard Tuning Utility").as_ptr(),
        );
        let hwnd_hid = FindWindowW(
            null(),
            to_wide("EVGA Unleash Keyboard Tuning Utility_Hid").as_ptr(),
        );
        if !hwnd_gui.is_null() && hwnd_hid.is_null() {
            ensure_hid_running(&state.app_dir);
            state.hid_was_running = true;
        } else if !hwnd_hid.is_null()
            && hwnd_gui.is_null()
            && state
                .hid_grace_until
                .map_or(true, |until| Instant::now() >= until)
        {
            PostMessageW(hwnd_hid, 0x052A, 0, 0);
            remove_hid_autostart();
            state.hid_was_running = false;
        } else if !hwnd_hid.is_null() {
            state.hid_was_running = true;
        } else if state.hid_was_running {
            remove_hid_autostart();
            state.hid_was_running = false;
        }
    }
}

pub fn close_evga_gui() {
    unsafe {
        for &(title, msg) in &[
            ("EVGA Unleash Keyboard Tuning Utility", 0x0010u32),
            ("EVGA Unleash Keyboard Tuning Utility_Hid", 0x052Au32),
        ] {
            let hwnd_t = FindWindowW(null(), to_wide(title).as_ptr());
            if !hwnd_t.is_null() {
                PostMessageW(hwnd_t, msg, 0, 0);
            }
        }
    }
}

pub fn launch_evga_gui(state: &mut AppState) {
    state.hid_grace_until = Some(Instant::now() + Duration::from_secs(8));
    ensure_hid_running(&state.app_dir);
    unsafe {
        let hwnd_gui = FindWindowW(
            null(),
            to_wide("EVGA Unleash Keyboard Tuning Utility").as_ptr(),
        );
        if !hwnd_gui.is_null() {
            if IsIconic(hwnd_gui) != 0 {
                ShowWindow(hwnd_gui, SW_RESTORE);
            }
            ShowWindow(hwnd_gui, SW_SHOW);
            SetForegroundWindow(hwnd_gui);
            return;
        }
        let evga_exe = state.app_dir.join("EVGA.exe");
        if evga_exe.is_file() {
            ShellExecuteW(
                null_mut(),
                to_wide("open").as_ptr(),
                to_wide(&evga_exe.to_string_lossy()).as_ptr(),
                null(),
                to_wide(&state.app_dir.to_string_lossy()).as_ptr(),
                1,
            );
        }
    }
}

pub fn open_unified_app(app_dir: &Path, lcd_dir: &Path) {
    unsafe {
        let m = CreateMutexW(
            null(),
            0,
            to_wide(r"Local\Z10OptimizadoLcdMutex").as_ptr(),
        );
        let lcd_running = GetLastError() == 183;
        if !m.is_null() {
            CloseHandle(m);
        }
        if !lcd_running {
            if let Ok(exe) = std::env::current_exe() {
                let _ = Command::new(exe).current_dir(lcd_dir).spawn();
                std::thread::sleep(Duration::from_millis(250));
            }
        }
    }
    let mut dummy = AppState {
        running: true,
        force_refresh: false,
        cfg: Config::default(),
        cfg_path: PathBuf::new(),
        app_dir: app_dir.to_path_buf(),
        hid_grace_until: None,
        hid_was_running: false,
    };
    launch_evga_gui(&mut dummy);
}

thread_local! {
    static TRAY_STATE: RefCell<Option<Rc<RefCell<AppState>>>> = const { RefCell::new(None) };
}

fn show_tray_menu(hwnd: HWND, st_rc: &Rc<RefCell<AppState>>) {
    unsafe {
        let hmenu = CreatePopupMenu();
        if hmenu.is_null() {
            return;
        }
        let style_sub = CreatePopupMenu();
        let game_sub = CreatePopupMenu();

        let (cur_style, auto_game, game_style, use_12h) = {
            let s = st_rc.borrow();
            (
                s.cfg.style.clone(),
                s.cfg.auto_game,
                s.cfg.game_style.clone(),
                s.cfg.use_12h,
            )
        };

        let evga_running = !FindWindowW(
            null(),
            to_wide("EVGA Unleash Keyboard Tuning Utility").as_ptr(),
        )
        .is_null()
            || !FindWindowW(
                null(),
                to_wide("EVGA Unleash Keyboard Tuning Utility_Hid").as_ptr(),
            )
            .is_null();

        let title = format!("Z10 LCD: {}", style_name(&cur_style));
        AppendMenuW(hmenu, MF_GRAYED, 0, to_wide(&title).as_ptr());
        AppendMenuW(hmenu, MF_SEPARATOR, 0, null());

        if !style_sub.is_null() {
            for (i, (key, label)) in STYLE_SPECS.iter().enumerate() {
                let fl = if cur_style == *key { MF_CHECKED } else { MF_UNCHECKED };
                let item_txt = format!("{}. {}", i + 1, label);
                AppendMenuW(
                    style_sub,
                    fl,
                    (ID_STYLE_BASE as usize) + i,
                    to_wide(&item_txt).as_ptr(),
                );
            }
            AppendMenuW(
                hmenu,
                MF_POPUP,
                style_sub as usize,
                to_wide("Estilo del LCD").as_ptr(),
            );
        }

        AppendMenuW(
            hmenu,
            MF_STRING,
            ID_NEXT_STYLE as usize,
            to_wide("Siguiente estilo  (Clic central)").as_ptr(),
        );
        AppendMenuW(
            hmenu,
            MF_STRING,
            ID_EDIT_TEXT as usize,
            to_wide("Editar texto personalizado (Retro 50s)...").as_ptr(),
        );
        AppendMenuW(
            hmenu,
            if use_12h { MF_CHECKED } else { MF_UNCHECKED },
            ID_TOGGLE_12H as usize,
            to_wide("Reloj formato 12h (AM/PM)").as_ptr(),
        );
        AppendMenuW(
            hmenu,
            if auto_game { MF_CHECKED } else { MF_UNCHECKED },
            ID_AUTO_GAME as usize,
            to_wide("Auto-cambiar al abrir juegos").as_ptr(),
        );

        if !game_sub.is_null() {
            for (i, &gk) in GAME_STYLE_OPTIONS.iter().enumerate() {
                let gfl = if game_style == gk { MF_CHECKED } else { MF_UNCHECKED };
                AppendMenuW(
                    game_sub,
                    gfl,
                    (ID_GAME_STYLE_BASE as usize) + i,
                    to_wide(style_name(gk)).as_ptr(),
                );
            }
            AppendMenuW(
                hmenu,
                MF_POPUP,
                game_sub as usize,
                to_wide("Estilo al jugar").as_ptr(),
            );
        }

        AppendMenuW(hmenu, MF_SEPARATOR, 0, null());
        AppendMenuW(
            hmenu,
            MF_STRING,
            ID_OPEN_EVGA as usize,
            to_wide("Abrir EVGA Unleash (Configurar)").as_ptr(),
        );
        if evga_running {
            AppendMenuW(
                hmenu,
                MF_STRING,
                ID_CLOSE_EVGA as usize,
                to_wide("Cerrar EVGA Unleash").as_ptr(),
            );
        }
        AppendMenuW(
            hmenu,
            MF_STRING,
            ID_REFRESH as usize,
            to_wide("Refrescar LCD ahora").as_ptr(),
        );
        AppendMenuW(hmenu, MF_SEPARATOR, 0, null());
        AppendMenuW(
            hmenu,
            MF_STRING,
            ID_EXIT as usize,
            to_wide("Salir").as_ptr(),
        );

        let mut pt: POINT = zeroed();
        GetCursorPos(&mut pt);
        SetForegroundWindow(hwnd);
        let cmd = TrackPopupMenu(
            hmenu,
            TPM_RETURNCMD | TPM_BOTTOMALIGN,
            pt.x,
            pt.y,
            0,
            hwnd,
            null(),
        ) as u32;
        PostMessageW(hwnd, 0, 0, 0);
        DestroyMenu(hmenu);

        let mut s = st_rc.borrow_mut();
        if cmd == ID_EDIT_TEXT {
            drop(s);
            open_text_editor_dialog(st_rc);
            return;
        }
        if cmd >= ID_STYLE_BASE && cmd < ID_STYLE_BASE + STYLE_SPECS.len() as u32 {
            let new_key = STYLE_SPECS[(cmd - ID_STYLE_BASE) as usize].0;
            if new_key != s.cfg.style {
                s.cfg.style = new_key.to_string();
                s.persist();
                s.force_refresh = true;
            }
        } else if cmd >= ID_GAME_STYLE_BASE
            && cmd < ID_GAME_STYLE_BASE + GAME_STYLE_OPTIONS.len() as u32
        {
            let new_key = GAME_STYLE_OPTIONS[(cmd - ID_GAME_STYLE_BASE) as usize];
            if new_key != s.cfg.game_style {
                s.cfg.game_style = new_key.to_string();
                s.persist();
                s.force_refresh = true;
            }
        } else if cmd == ID_NEXT_STYLE {
            let nxt = next_style(&s.cfg.style);
            s.cfg.style = nxt.to_string();
            s.persist();
            s.force_refresh = true;
        } else if cmd == ID_TOGGLE_12H {
            s.cfg.use_12h = !s.cfg.use_12h;
            s.persist();
            s.force_refresh = true;
        } else if cmd == ID_AUTO_GAME {
            s.cfg.auto_game = !s.cfg.auto_game;
            s.persist();
            s.force_refresh = true;
        } else if cmd == ID_OPEN_EVGA {
            launch_evga_gui(&mut s);
        } else if cmd == ID_CLOSE_EVGA {
            close_evga_gui();
        } else if cmd == ID_REFRESH {
            s.force_refresh = true;
        } else if cmd == ID_EXIT {
            s.running = false;
        }
    }
}

unsafe extern "system" fn tray_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_TRAYICON {
        let ev = (lparam as u32) & 0xFFFF;
        TRAY_STATE.with(|cell| {
            if let Some(ref st_rc) = *cell.borrow() {
                if ev == WM_LBUTTONDBLCLK {
                    let mut s = st_rc.borrow_mut();
                    launch_evga_gui(&mut s);
                } else if ev == WM_RBUTTONUP {
                    show_tray_menu(hwnd, st_rc);
                } else if ev == WM_MBUTTONUP {
                    let mut s = st_rc.borrow_mut();
                    let nxt = next_style(&s.cfg.style);
                    s.cfg.style = nxt.to_string();
                    s.persist();
                    s.force_refresh = true;
                }
            }
        });
        return 0;
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

pub struct TrayHandle {
    pub hwnd: HWND,
    pub hicon: HICON,
    pub nid: Option<NOTIFYICONDATAW>,
}

impl Drop for TrayHandle {
    fn drop(&mut self) {
        unsafe {
            if let Some(ref nid) = self.nid {
                Shell_NotifyIconW(NIM_DELETE, nid);
            }
            if !self.hicon.is_null() {
                DestroyIcon(self.hicon);
            }
            if !self.hwnd.is_null() {
                DestroyWindow(self.hwnd);
            }
        }
    }
}

pub fn create_window_and_tray(st_rc: Rc<RefCell<AppState>>) -> TrayHandle {
    TRAY_STATE.with(|cell| {
        *cell.borrow_mut() = Some(Rc::clone(&st_rc));
    });

    unsafe {
        SetProcessDPIAware();
        let hinst = GetModuleHandleW(null());
        let cls_name = to_wide("Z10LcdHiddenCls");
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: Some(tray_wndproc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: null_mut(),
            hCursor: null_mut(),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: cls_name.as_ptr(),
            hIconSm: null_mut(),
        };
        RegisterClassExW(&wc);
        let hwnd = CreateWindowExW(
            0,
            cls_name.as_ptr(),
            to_wide("EVGA PrecisionX ").as_ptr(),
            0,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            hinst,
            null(),
        );

        let cx = GetSystemMetrics(SM_CXSMICON).max(16);
        let cy = GetSystemMetrics(SM_CYSMICON).max(16);
        let app_dir = st_rc.borrow().app_dir.clone();
        let mut hicon: HICON = null_mut();

        for exe_name in &["hid.exe", "EVGA.exe"] {
            let exe_p = app_dir.join(exe_name);
            if exe_p.is_file() {
                let mut hi: HICON = null_mut();
                let mut iid = 0u32;
                if PrivateExtractIconsW(
                    to_wide(&exe_p.to_string_lossy()).as_ptr(),
                    0,
                    cx,
                    cy,
                    &mut hi,
                    &mut iid,
                    1,
                    0,
                ) != 0
                    && !hi.is_null()
                {
                    hicon = hi;
                    break;
                }
            }
        }
        if hicon.is_null() {
            let ico_path = app_dir.join("icon.ico");
            if ico_path.is_file() {
                hicon = LoadImageW(
                    null_mut(),
                    to_wide(&ico_path.to_string_lossy()).as_ptr(),
                    IMAGE_ICON,
                    cx,
                    cy,
                    LR_LOADFROMFILE,
                ) as HICON;
            }
        }

        let mut nid_opt = None;
        if !hwnd.is_null() && !hicon.is_null() {
            let mut nid: NOTIFYICONDATAW = zeroed();
            nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = hwnd;
            nid.uID = 1;
            nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
            nid.uCallbackMessage = WM_TRAYICON;
            nid.hIcon = hicon;
            let tip = to_wide("EVGA Z10 Optimizado - LCD Activo (Rust)");
            let n = tip.len().min(nid.szTip.len());
            nid.szTip[..n].copy_from_slice(&tip[..n]);
            if Shell_NotifyIconW(NIM_ADD, &nid) != 0 {
                nid_opt = Some(nid);
            }
        }

        TrayHandle {
            hwnd,
            hicon,
            nid: nid_opt,
        }
    }
}

struct PreviewPixels {
    bmi: BITMAPINFO,
    pixels: Vec<u32>,
}

thread_local! {
    static PREVIEW_BUF: RefCell<Option<Rc<RefCell<PreviewPixels>>>> = const { RefCell::new(None) };
}

unsafe extern "system" fn preview_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_PAINT {
        let mut ps: PAINTSTRUCT = zeroed();
        let hdc = BeginPaint(hwnd, &mut ps);
        if !hdc.is_null() {
            let mut rc: RECT = zeroed();
            GetClientRect(hwnd, &mut rc);
            PREVIEW_BUF.with(|cell| {
                if let Some(ref p_rc) = *cell.borrow() {
                    let p = p_rc.borrow();
                    SetStretchBltMode(hdc, HALFTONE as i32);
                    SetBrushOrgEx(hdc, 0, 0, null_mut());
                    StretchDIBits(
                        hdc,
                        0,
                        0,
                        rc.right,
                        rc.bottom,
                        0,
                        0,
                        480,
                        96,
                        p.pixels.as_ptr() as *const c_void,
                        &p.bmi,
                        DIB_RGB_COLORS,
                        SRCCOPY,
                    );
                }
            });
        }
        EndPaint(hwnd, &ps);
        return 0;
    } else if msg == WM_ERASEBKGND {
        return 1;
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

pub struct EvgaLcdPreview {
    hwnd: HWND,
    buf: Rc<RefCell<PreviewPixels>>,
    bg_main: Vec<u32>,
    bg_sub: Vec<u32>,
    bands_key: Option<[[u8; 160]; 4]>,
    evga_hwnd: HWND,
    evga_proc: HANDLE,
    e6_hwnd: HWND,
    prec_hwnd: HWND,
    screen_hwnds: Vec<HWND>,
    last_rect: Option<(i32, i32, i32, i32)>,
    pub visible: bool,
}

impl EvgaLcdPreview {
    pub fn new() -> Self {
        let mut bmi: BITMAPINFO = unsafe { zeroed() };
        bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = 480;
        bmi.bmiHeader.biHeight = -96;
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = BI_RGB;

        let buf = Rc::new(RefCell::new(PreviewPixels {
            bmi,
            pixels: vec![0u32; 480 * 96],
        }));
        PREVIEW_BUF.with(|cell| {
            *cell.borrow_mut() = Some(Rc::clone(&buf));
        });

        let mut bg_main = vec![0u32; 160 * 32];
        let mut bg_sub = vec![0u32; 160 * 32];
        for y in 0..32 {
            for x in 0..160 {
                let d = 145.0 - (x as f64) * 0.9 - (y as f64) * 2.4;
                let gloss = if d > 0.0 {
                    ((d * 0.20) as i32).clamp(0, 28) as u32
                } else {
                    0
                };
                let r = 0x09 + gloss;
                let g = 0x0C + gloss;
                let b = 0x0F + gloss;
                bg_main[y * 160 + x] = (r << 16) | (g << 8) | b;
                let sr = r.saturating_sub(2).max(6);
                let sg = g.saturating_sub(2).max(8);
                let sb = b.saturating_sub(2).max(10);
                bg_sub[y * 160 + x] = (sr << 16) | (sg << 8) | sb;
            }
        }

        let hwnd = unsafe {
            let hinst = GetModuleHandleW(null());
            let cls = to_wide("Z10LcdPreviewCls");
            let wc = WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                style: 0,
                lpfnWndProc: Some(preview_wndproc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinst,
                hIcon: null_mut(),
                hCursor: null_mut(),
                hbrBackground: null_mut(),
                lpszMenuName: null(),
                lpszClassName: cls.as_ptr(),
                hIconSm: null_mut(),
            };
            RegisterClassExW(&wc);
            CreateWindowExW(
                WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT,
                cls.as_ptr(),
                to_wide("").as_ptr(),
                WS_POPUP,
                0,
                0,
                10,
                10,
                null_mut(),
                null_mut(),
                hinst,
                null(),
            )
        };

        Self {
            hwnd,
            buf,
            bg_main,
            bg_sub,
            bands_key: None,
            evga_hwnd: null_mut(),
            evga_proc: null_mut(),
            e6_hwnd: null_mut(),
            prec_hwnd: null_mut(),
            screen_hwnds: Vec::new(),
            last_rect: None,
            visible: false,
        }
    }

    fn close_proc(&mut self) {
        if !self.evga_proc.is_null() {
            unsafe { CloseHandle(self.evga_proc) };
            self.evga_proc = null_mut();
        }
    }

    fn cache_evga_children(&mut self, hwnd_evga: HWND) {
        self.close_proc();
        self.evga_hwnd = hwnd_evga;
        self.e6_hwnd = null_mut();
        self.prec_hwnd = null_mut();
        self.screen_hwnds.clear();

        unsafe {
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd_evga, &mut pid);
            if pid != 0 {
                self.evga_proc = OpenProcess(PROCESS_VM_READ, 0, pid);
            }
            let mut cr: RECT = zeroed();
            GetClientRect(hwnd_evga, &mut cr);
            let mut pt: POINT = zeroed();
            ClientToScreen(hwnd_evga, &mut pt);
            let sx = if cr.right > 0 { cr.right as f64 / 940.0 } else { 1.0 };
            let sy = if cr.bottom > 0 { cr.bottom as f64 / 521.0 } else { 1.0 };

            struct EnumCtx<'a> {
                preview: &'a mut EvgaLcdPreview,
                pt_x: i32,
                pt_y: i32,
                sx: f64,
                sy: f64,
            }
            unsafe extern "system" fn enum_cb(ch: HWND, lp: LPARAM) -> i32 {
                let ctx = &mut *(lp as *mut EnumCtx);
                let mut r: RECT = zeroed();
                GetWindowRect(ch, &mut r);
                let lx = (r.left - ctx.pt_x) as f64 / ctx.sx;
                let ly = (r.top - ctx.pt_y) as f64 / ctx.sy;
                if (485.0..=515.0).contains(&lx) && (412.0..=435.0).contains(&ly) {
                    ctx.preview.e6_hwnd = ch;
                } else if (208.0..=235.0).contains(&lx) && (224.0..=240.0).contains(&ly) {
                    ctx.preview.prec_hwnd = ch;
                } else if (305.0..=660.0).contains(&lx) && (330.0..=410.0).contains(&ly) {
                    ctx.preview.screen_hwnds.push(ch);
                }
                1
            }
            let mut ctx = EnumCtx {
                preview: self,
                pt_x: pt.x,
                pt_y: pt.y,
                sx,
                sy,
            };
            EnumChildWindows(hwnd_evga, Some(enum_cb), &mut ctx as *mut EnumCtx as isize);
        }
    }

    fn read_evga_precision_active(&self) -> Option<bool> {
        if self.evga_proc.is_null() {
            return None;
        }
        unsafe {
            let mut prof = 0u32;
            let mut rd = 0usize;
            if ReadProcessMemory(
                self.evga_proc,
                0x0069_F3A0 as *const c_void,
                &mut prof as *mut u32 as *mut c_void,
                4,
                &mut rd,
            ) == 0
                || prof >= 5
            {
                return None;
            }
            let addr = 0x0069_F6BCusize + (prof as usize) * 0x1_F474;
            let mut flag = 0u32;
            if ReadProcessMemory(
                self.evga_proc,
                addr as *const c_void,
                &mut flag as *mut u32 as *mut c_void,
                4,
                &mut rd,
            ) == 0
            {
                return None;
            }
            Some(flag != 0)
        }
    }

    fn update_pixels(&mut self, bands: &[[u8; 160]; 4]) -> bool {
        if self.bands_key.as_ref() == Some(bands) {
            return false;
        }
        self.bands_key = Some(*bands);
        let mut b = self.buf.borrow_mut();
        let px = &mut b.pixels;
        const FG_MAIN: u32 = 0x0042_EAFF;
        const FG_SUB: u32 = 0x0030_C2D6;

        for y in 0..32 {
            let band = &bands[y >> 3];
            let bit_mask = 1u8 << (7 - (y & 7));
            let row0 = (y * 3) * 480;
            let row1 = row0 + 480;
            let row2 = row1 + 480;
            let src_row = y * 160;
            for x in 0..160 {
                let idx = src_row + x;
                let dx = x * 3;
                if (band[x] & bit_mask) != 0 {
                    px[row0 + dx] = FG_MAIN;
                    px[row0 + dx + 1] = FG_MAIN;
                    px[row0 + dx + 2] = FG_SUB;
                    px[row1 + dx] = FG_MAIN;
                    px[row1 + dx + 1] = FG_MAIN;
                    px[row1 + dx + 2] = FG_SUB;
                    px[row2 + dx] = FG_SUB;
                    px[row2 + dx + 1] = FG_SUB;
                    px[row2 + dx + 2] = FG_SUB;
                } else {
                    let bm = self.bg_main[idx];
                    let bs = self.bg_sub[idx];
                    px[row0 + dx] = bm;
                    px[row0 + dx + 1] = bm;
                    px[row0 + dx + 2] = bm;
                    px[row1 + dx] = bm;
                    px[row1 + dx + 1] = bm;
                    px[row1 + dx + 2] = bs;
                    px[row2 + dx] = bs;
                    px[row2 + dx + 1] = bs;
                    px[row2 + dx + 2] = bs;
                }
            }
        }
        true
    }

    pub fn hide(&mut self) {
        if self.visible && !self.hwnd.is_null() {
            unsafe { ShowWindow(self.hwnd, 0) };
            self.visible = false;
            self.last_rect = None;
        }
    }

    pub fn sync(&mut self, bands: &[[u8; 160]; 4]) -> bool {
        if self.hwnd.is_null() {
            return false;
        }
        unsafe {
            let hwnd_evga = FindWindowW(
                to_wide("#32770").as_ptr(),
                to_wide("EVGA Unleash Keyboard Tuning Utility").as_ptr(),
            );
            if hwnd_evga.is_null() || IsWindowVisible(hwnd_evga) == 0 || IsIconic(hwnd_evga) != 0 {
                if hwnd_evga != self.evga_hwnd {
                    self.evga_hwnd = null_mut();
                    self.close_proc();
                }
                self.hide();
                return !hwnd_evga.is_null();
            }

            if hwnd_evga != self.evga_hwnd
                || (self.e6_hwnd.is_null() && self.prec_hwnd.is_null())
            {
                self.cache_evga_children(hwnd_evga);
            }

            let tab_vis = (!self.e6_hwnd.is_null() && IsWindowVisible(self.e6_hwnd) != 0)
                || (!self.prec_hwnd.is_null() && IsWindowVisible(self.prec_hwnd) != 0);
            if !tab_vis {
                self.hide();
                return true;
            }

            let prec = self.read_evga_precision_active().unwrap_or_else(|| {
                !self.screen_hwnds.iter().any(|&ch| IsWindowVisible(ch) != 0)
            });
            if !prec {
                self.hide();
                return true;
            }

            let mut cr: RECT = zeroed();
            GetClientRect(hwnd_evga, &mut cr);
            if cr.right <= 0 || cr.bottom <= 0 {
                self.hide();
                return true;
            }
            let mut pt: POINT = zeroed();
            ClientToScreen(hwnd_evga, &mut pt);
            let sx = cr.right as f64 / 940.0;
            let sy = cr.bottom as f64 / 521.0;
            let x = pt.x + (315.0 * sx).round() as i32;
            let y = pt.y + (337.0 * sy).round() as i32;
            let w = ((376.0 * sx).round() as i32).max(80);
            let h = ((72.0 * sy).round() as i32).max(16);
            let rect_t = (x, y, w, h);

            let mut dirty = self.update_pixels(bands);
            let prev_win = GetWindow(hwnd_evga, GW_HWNDPREV);
            let need_pos =
                !self.visible || self.last_rect != Some(rect_t) || prev_win != self.hwnd;
            if need_pos {
                let insert_after = if !prev_win.is_null() && prev_win != self.hwnd {
                    prev_win
                } else {
                    null_mut()
                };
                SetWindowPos(
                    self.hwnd,
                    insert_after,
                    x,
                    y,
                    w,
                    h,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
                self.visible = true;
                self.last_rect = Some(rect_t);
                dirty = true;
            }
            if dirty {
                InvalidateRect(self.hwnd, null(), 0);
            }
            true
        }
    }
}

impl Drop for EvgaLcdPreview {
    fn drop(&mut self) {
        self.hide();
        self.close_proc();
        if !self.hwnd.is_null() {
            unsafe { DestroyWindow(self.hwnd) };
            self.hwnd = null_mut();
        }
    }
}

struct TextEditorCtx {
    hwnd: HWND,
    edit_hwnd: HWND,
    radio_retro: HWND,
    radio_static: HWND,
    st_rc: Rc<RefCell<AppState>>,
}

thread_local! {
    static TEXT_EDITOR: RefCell<Option<TextEditorCtx>> = const { RefCell::new(None) };
    static TEXT_EDITOR_REG: RefCell<bool> = const { RefCell::new(false) };
}

const IDC_EDIT_BOX: u16 = 3001;
const IDC_RADIO_RETRO: u16 = 3002;
const IDC_RADIO_STATIC: u16 = 3003;
const IDC_BTN_SAVE: u16 = 3004;
const IDC_BTN_CANCEL: u16 = 3005;
const IDC_EMO_BASE: u16 = 3010;
const EMOTICON_BTNS: &[&str] = &["★", "♥", "☺", "❄", "♪", "☀", "♦", "¡!"];

unsafe extern "system" fn text_editor_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_COMMAND {
        let ctrl_id = (wparam as usize & 0xFFFF) as u16;
        let notif = ((wparam as usize >> 16) & 0xFFFF) as u16;
        if notif == 0 {
            if ctrl_id == IDC_BTN_CANCEL {
                DestroyWindow(hwnd);
                return 0;
            }
            if ctrl_id == IDC_BTN_SAVE {
                TEXT_EDITOR.with(|cell| {
                    if let Some(ref ctx) = *cell.borrow() {
                        let len = GetWindowTextLengthW(ctx.edit_hwnd);
                        let mut buf = vec![0u16; (len as usize) + 2];
                        let got = GetWindowTextW(ctx.edit_hwnd, buf.as_mut_ptr(), buf.len() as i32);
                        let raw = String::from_utf16_lossy(&buf[..got.max(0) as usize])
                            .replace("\r\n", "\n");
                        let bm_getcheck = 0x00F0u32;
                        let is_retro = SendMessageW(ctx.radio_retro, bm_getcheck, 0, 0) == 1;
                        let mut s = ctx.st_rc.borrow_mut();
                        s.cfg.custom_text = if raw.trim().is_empty() {
                            "¡FELIZ NAVIDAD! ★".to_string()
                        } else {
                            raw
                        };
                        s.cfg.custom_text_mode = if is_retro {
                            "retro50".to_string()
                        } else {
                            "static".to_string()
                        };
                        s.cfg.style = "custom_text".to_string();
                        s.persist();
                        s.force_refresh = true;
                    }
                });
                DestroyWindow(hwnd);
                return 0;
            }
            if ctrl_id >= IDC_EMO_BASE && ctrl_id < IDC_EMO_BASE + (EMOTICON_BTNS.len() as u16) {
                let sym = EMOTICON_BTNS[(ctrl_id - IDC_EMO_BASE) as usize];
                TEXT_EDITOR.with(|cell| {
                    if let Some(ref ctx) = *cell.borrow() {
                        let len = GetWindowTextLengthW(ctx.edit_hwnd);
                        let mut buf = vec![0u16; (len as usize) + 2];
                        let got = GetWindowTextW(ctx.edit_hwnd, buf.as_mut_ptr(), buf.len() as i32);
                        let mut cur = String::from_utf16_lossy(&buf[..got.max(0) as usize]);
                        cur.push_str(sym);
                        SetWindowTextW(ctx.edit_hwnd, to_wide(&cur).as_ptr());
                        SetFocus(ctx.edit_hwnd);
                    }
                });
                return 0;
            }
        }
    } else if msg == WM_CLOSE {
        DestroyWindow(hwnd);
        return 0;
    } else if msg == 0x0002 {
        // WM_DESTROY
        TEXT_EDITOR.with(|cell| {
            *cell.borrow_mut() = None;
        });
        return 0;
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

pub fn open_text_editor_dialog(st_rc: &Rc<RefCell<AppState>>) {
    unsafe {
        let existing = TEXT_EDITOR.with(|cell| cell.borrow().as_ref().map(|c| c.hwnd));
        if let Some(hwnd) = existing {
            if IsWindowVisible(hwnd) != 0 {
                SetForegroundWindow(hwnd);
                return;
            }
        }

        let hinst = GetModuleHandleW(null());
        let cls = to_wide("Z10TextEditorCls");
        TEXT_EDITOR_REG.with(|reg| {
            if !*reg.borrow() {
                let wc = WNDCLASSEXW {
                    cbSize: size_of::<WNDCLASSEXW>() as u32,
                    style: 0,
                    lpfnWndProc: Some(text_editor_wndproc),
                    cbClsExtra: 0,
                    cbWndExtra: 0,
                    hInstance: hinst,
                    hIcon: null_mut(),
                    hCursor: null_mut(),
                    hbrBackground: 16isize as *mut c_void, // COLOR_BTNFACE + 1
                    lpszMenuName: null(),
                    lpszClassName: cls.as_ptr(),
                    hIconSm: null_mut(),
                };
                RegisterClassExW(&wc);
                *reg.borrow_mut() = true;
            }
        });

        let w = 420;
        let h = 250;
        let sx = GetSystemMetrics(SM_CXSCREEN);
        let sy = GetSystemMetrics(SM_CYSCREEN);
        let x = (sx - w) / 2;
        let y = (sy - h) / 2;

        let hwnd = CreateWindowExW(
            0,
            cls.as_ptr(),
            to_wide("EVGA Z10 - Texto Personalizado (Retro 50s)").as_ptr(),
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_VISIBLE,
            x,
            y,
            w,
            h,
            null_mut(),
            null_mut(),
            hinst,
            null(),
        );
        if hwnd.is_null() {
            return;
        }

        let hfont = GetStockObject(DEFAULT_GUI_FONT as i32) as usize;
        let (cur_text, is_retro) = {
            let s = st_rc.borrow();
            (
                s.cfg.custom_text.replace('\n', "\r\n"),
                s.cfg.custom_text_mode != "static",
            )
        };

        let mk_ctrl = |class: &str, text: &str, style: u32, cx: i32, cy: i32, cw: i32, ch: i32, id: usize| -> HWND {
            let c = CreateWindowExW(
                0,
                to_wide(class).as_ptr(),
                to_wide(text).as_ptr(),
                WS_CHILD | WS_VISIBLE | style,
                cx,
                cy,
                cw,
                ch,
                hwnd,
                id as *mut c_void,
                hinst,
                null(),
            );
            if !c.is_null() && hfont != 0 {
                SendMessageW(c, WM_SETFONT, hfont, 1);
            }
            c
        };

        mk_ctrl(
            "STATIC",
            "Escribe tu nombre, mensaje o emoticones (:), <3, ★, ♥):",
            0,
            14,
            12,
            380,
            18,
            0,
        );

        // ES_MULTILINE (0x0004) | ES_AUTOVSCROLL (0x0040) | ES_AUTOHSCROLL (0x0080)
        let edit_hwnd = mk_ctrl(
            "EDIT",
            &cur_text,
            WS_BORDER | WS_TABSTOP | 0x0004 | 0x0040 | 0x0080,
            14,
            34,
            378,
            52,
            IDC_EDIT_BOX as usize,
        );

        mk_ctrl("STATIC", "Insertar emoticón:", 0, 14, 94, 110, 18, 0);
        for (i, &sym) in EMOTICON_BTNS.iter().enumerate() {
            mk_ctrl(
                "BUTTON",
                sym,
                WS_TABSTOP,
                126 + (i as i32) * 33,
                91,
                30,
                24,
                (IDC_EMO_BASE as usize) + i,
            );
        }

        // BS_AUTORADIOBUTTON = 0x0009, WS_GROUP = 0x00020000
        let radio_retro = mk_ctrl(
            "BUTTON",
            "Estética Retro años 50 (Marquesina con luces)",
            WS_TABSTOP | 0x0009 | 0x0002_0000,
            14,
            126,
            360,
            20,
            IDC_RADIO_RETRO as usize,
        );
        let radio_static = mk_ctrl(
            "BUTTON",
            "Texto Estático (Limpio y fijo)",
            WS_TABSTOP | 0x0009,
            14,
            148,
            360,
            20,
            IDC_RADIO_STATIC as usize,
        );
        let bm_setcheck = 0x00F1u32;
        SendMessageW(radio_retro, bm_setcheck, if is_retro { 1 } else { 0 }, 0);
        SendMessageW(radio_static, bm_setcheck, if !is_retro { 1 } else { 0 }, 0);

        // BS_DEFPUSHBUTTON = 0x0001
        mk_ctrl(
            "BUTTON",
            "Guardar y Mostrar",
            WS_TABSTOP | 0x0001,
            174,
            178,
            124,
            28,
            IDC_BTN_SAVE as usize,
        );
        mk_ctrl(
            "BUTTON",
            "Cancelar",
            WS_TABSTOP,
            306,
            178,
            86,
            28,
            IDC_BTN_CANCEL as usize,
        );

        TEXT_EDITOR.with(|cell| {
            *cell.borrow_mut() = Some(TextEditorCtx {
                hwnd,
                edit_hwnd,
                radio_retro,
                radio_static,
                st_rc: Rc::clone(st_rc),
            });
        });
        SetForegroundWindow(hwnd);
        SetFocus(edit_hwnd);
    }
}
