#![windows_subsystem = "windows"]

use std::cell::RefCell;
use std::ffi::c_void;
use std::fs::{self, File};
use std::io::{self, Cursor};
use std::mem::{size_of, zeroed};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::ptr::{null, null_mut};
use std::thread;
use std::time::Duration;

use windows_sys::Win32::Foundation::{CloseHandle, HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{GetStockObject, DEFAULT_GUI_FONT};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyW, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW,
    HKEY_CURRENT_USER, KEY_SET_VALUE, REG_BINARY, REG_SZ,
};
use windows_sys::Win32::System::Threading::{OpenEventW, SetEvent};
use windows_sys::Win32::UI::Controls::{InitCommonControlsEx, INITCOMMONCONTROLSEX, ICC_PROGRESS_CLASS};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows_sys::Win32::UI::Shell::{SHBrowseForFolderW, SHGetPathFromIDListW, BROWSEINFOW};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW, GetSystemMetrics, GetWindowTextLengthW, GetWindowTextW, MessageBoxW,
    PostQuitMessage, RegisterClassExW, SendMessageW, SetWindowTextW, TranslateMessage,
    MB_ICONERROR, MB_ICONINFORMATION, MB_OK, MSG, SM_CXSCREEN, SM_CYSCREEN, WM_CLOSE,
    WM_COMMAND, WM_DESTROY, WM_SETFONT, WNDCLASSEXW, WS_BORDER, WS_CAPTION, WS_CHILD,
    WS_OVERLAPPED, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE,
};

static PAYLOAD_ZIP: &[u8] = include_bytes!("../payload.zip");

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn get_win_text(hwnd: HWND) -> String {
    unsafe {
        let len = GetWindowTextLengthW(hwnd);
        let mut buf = vec![0u16; (len as usize) + 2];
        let got = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        String::from_utf16_lossy(&buf[..got.max(0) as usize])
    }
}

struct SetupUi {
    hwnd: HWND,
    edit_dir: HWND,
    chk_desktop: HWND,
    chk_autostart: HWND,
    chk_hid: HWND,
    chk_launch: HWND,
    lbl_status: HWND,
    prog_bar: HWND,
    btn_install: HWND,
}

thread_local! {
    static UI_STATE: RefCell<Option<SetupUi>> = const { RefCell::new(None) };
}

const IDC_DIR: u16 = 101;
const IDC_BROWSE: u16 = 102;
const IDC_CHK_DESKTOP: u16 = 103;
const IDC_CHK_AUTOSTART: u16 = 104;
const IDC_CHK_HID: u16 = 105;
const IDC_CHK_LAUNCH: u16 = 106;
const IDC_BTN_INSTALL: u16 = 107;
const IDC_BTN_CANCEL: u16 = 108;

fn default_install_dir() -> String {
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        return PathBuf::from(local)
            .join("EVGA Z10 Optimizado")
            .to_string_lossy()
            .into_owned();
    }
    r"C:\EVGA Z10 Optimizado".to_string()
}

fn stop_running_instances() {
    unsafe {
        let ev = OpenEventW(0x0002, 0, to_wide(r"Local\Z10OptimizadoStopEvent").as_ptr());
        if !ev.is_null() {
            SetEvent(ev);
            CloseHandle(ev);
            thread::sleep(Duration::from_millis(800));
        }
    }
    let _ = Command::new("taskkill")
        .args(["/F", "/IM", "z10_lcd.exe"])
        .output();
    let _ = Command::new("taskkill")
        .args(["/F", "/IM", "hid.exe"])
        .output();
}

fn set_run_entry(name: &str, cmd: &str) {
    unsafe {
        let mut hk = null_mut();
        if RegCreateKeyW(
            HKEY_CURRENT_USER,
            to_wide(r"Software\Microsoft\Windows\CurrentVersion\Run").as_ptr(),
            &mut hk,
        ) == 0
        {
            let wcmd = to_wide(cmd);
            RegSetValueExW(
                hk,
                to_wide(name).as_ptr(),
                0,
                REG_SZ,
                wcmd.as_ptr() as *const u8,
                (wcmd.len() * 2) as u32,
            );
            RegCloseKey(hk);
        }
        let mut hk2 = null_mut();
        if RegCreateKeyW(
            HKEY_CURRENT_USER,
            to_wide(r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run").as_ptr(),
            &mut hk2,
        ) == 0
        {
            let enabled: [u8; 12] = [2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
            RegSetValueExW(
                hk2,
                to_wide(name).as_ptr(),
                0,
                REG_BINARY,
                enabled.as_ptr(),
                enabled.len() as u32,
            );
            RegCloseKey(hk2);
        }
    }
}

fn del_run_entry(name: &str) {
    unsafe {
        let mut hk = null_mut();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            to_wide(r"Software\Microsoft\Windows\CurrentVersion\Run").as_ptr(),
            0,
            KEY_SET_VALUE,
            &mut hk,
        ) == 0
        {
            RegDeleteValueW(hk, to_wide(name).as_ptr());
            RegCloseKey(hk);
        }
    }
}

fn create_shortcut(lnk_path: &Path, target: &Path, args: &str, workdir: &Path, icon: &Path) {
    let ps = format!(
        "$sh=New-Object -ComObject WScript.Shell; $s=$sh.CreateShortcut('{}'); $s.TargetPath='{}'; $s.Arguments='{}'; $s.WorkingDirectory='{}'; $s.IconLocation='{},0'; $s.Save()",
        lnk_path.to_string_lossy().replace('\'', "''"),
        target.to_string_lossy().replace('\'', "''"),
        args.replace('\'', "''"),
        workdir.to_string_lossy().replace('\'', "''"),
        icon.to_string_lossy().replace('\'', "''"),
    );
    let _ = Command::new("powershell")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &ps])
        .output();
}

fn run_install(
    dest_str: &str,
    make_desktop: bool,
    autostart: bool,
    autostart_hid: bool,
    launch_after: bool,
    prog_bar: HWND,
    lbl_status: HWND,
) -> Result<(), String> {
    let dest = PathBuf::from(dest_str.trim());
    if dest.as_os_str().is_empty() {
        return Err("Selecciona una carpeta de instalación válida.".to_string());
    }

    unsafe {
        SetWindowTextW(lbl_status, to_wide("Deteniendo procesos anteriores...").as_ptr());
        SendMessageW(prog_bar, 0x0402, 10, 0); // PBM_SETPOS
    }
    stop_running_instances();

    fs::create_dir_all(&dest).map_err(|e| format!("No se pudo crear la carpeta: {}", e))?;

    // Remove legacy Python runtime if upgrading an older installation
    let old_runtime = dest.join("lcd").join("runtime");
    if old_runtime.is_dir() {
        let _ = fs::remove_dir_all(&old_runtime);
    }

    unsafe {
        SetWindowTextW(lbl_status, to_wide("Extrayendo archivos (Rust nativo)...").as_ptr());
    }

    let reader = Cursor::new(PAYLOAD_ZIP);
    let mut archive = zip::ZipArchive::new(reader)
        .map_err(|e| format!("Error leyendo paquete embebido: {}", e))?;
    let total = archive.len().max(1);

    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| format!("Error en archivo #{}: {}", i, e))?;
        let Some(rel) = entry.enclosed_name().map(|p| p.to_path_buf()) else {
            continue;
        };
        let out_path = dest.join(&rel);
        if entry.is_dir() {
            fs::create_dir_all(&out_path).map_err(|e| format!("Error creando dir: {}", e))?;
        } else {
            if let Some(parent) = out_path.parent() {
                fs::create_dir_all(parent).map_err(|e| format!("Error creando dir: {}", e))?;
            }
            // Preserve existing user z10_config.json if already configured
            if rel == Path::new("lcd/z10_config.json") && out_path.exists() {
                continue;
            }
            let mut out_file =
                File::create(&out_path).map_err(|e| format!("No se pudo escribir {:?}: {}", out_path, e))?;
            io::copy(&mut entry, &mut out_file)
                .map_err(|e| format!("Error copiando {:?}: {}", out_path, e))?;
        }
        if i % 10 == 0 || i + 1 == total {
            let pct = 15 + ((i + 1) * 70 / total);
            unsafe {
                SendMessageW(prog_bar, 0x0402, pct, 0);
            }
        }
    }

    unsafe {
        SetWindowTextW(lbl_status, to_wide("Configurando accesos e inicio...").as_ptr());
        SendMessageW(prog_bar, 0x0402, 90, 0);
    }

    if let Ok(appdata) = std::env::var("APPDATA") {
        let _ = fs::create_dir_all(PathBuf::from(appdata).join("EVGA").join("GamingKeyboard"));
    }

    let z10_exe = dest.join("lcd").join("z10_lcd.exe");
    let lcd_dir = dest.join("lcd");
    let icon_ico = dest.join("app").join("icon.ico");
    let hid_exe = dest.join("app").join("hid.exe");

    create_shortcut(
        &dest.join("EVGA Z10 Optimizado.lnk"),
        &z10_exe,
        "--open-ui",
        &lcd_dir,
        &icon_ico,
    );

    if make_desktop {
        if let Ok(userprofile) = std::env::var("USERPROFILE") {
            let desktop_lnk = PathBuf::from(userprofile)
                .join("Desktop")
                .join("EVGA Z10 Optimizado.lnk");
            create_shortcut(&desktop_lnk, &z10_exe, "--open-ui", &lcd_dir, &icon_ico);
        }
    }

    if autostart {
        let cmd = format!("\"{}\"", z10_exe.to_string_lossy());
        set_run_entry("Z10_LCD_Optimizado", &cmd);
    } else {
        del_run_entry("Z10_LCD_Optimizado");
    }

    if autostart_hid {
        let cmd = format!("\"{}\"", hid_exe.to_string_lossy());
        set_run_entry("EVGA Unleash Keyboard Tuning Utility", &cmd);
    } else {
        del_run_entry("EVGA Unleash Keyboard Tuning Utility");
    }

    unsafe {
        SendMessageW(prog_bar, 0x0402, 100, 0);
        SetWindowTextW(lbl_status, to_wide("¡Instalación completada!").as_ptr());
    }

    if launch_after && z10_exe.is_file() {
        let _ = Command::new(&z10_exe).current_dir(&lcd_dir).spawn();
    }

    Ok(())
}

unsafe extern "system" fn setup_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_COMMAND {
        let id = (wparam as usize & 0xFFFF) as u16;
        let notif = ((wparam as usize >> 16) & 0xFFFF) as u16;
        if notif == 0 {
            if id == IDC_BTN_CANCEL {
                DestroyWindow(hwnd);
                return 0;
            }
            if id == IDC_BROWSE {
                let mut bi: BROWSEINFOW = zeroed();
                bi.hwndOwner = hwnd;
                let title = to_wide("Selecciona la carpeta de instalación:");
                bi.lpszTitle = title.as_ptr();
                bi.ulFlags = 0x0041; // BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE
                let pidl = SHBrowseForFolderW(&bi);
                if !pidl.is_null() {
                    let mut path = [0u16; 260];
                    if SHGetPathFromIDListW(pidl, path.as_mut_ptr()) != 0 {
                        let s = String::from_utf16_lossy(
                            &path[..path.iter().position(|&c| c == 0).unwrap_or(0)],
                        );
                        let full = PathBuf::from(s).join("EVGA Z10 Optimizado");
                        UI_STATE.with(|cell| {
                            if let Some(ref ui) = *cell.borrow() {
                                SetWindowTextW(
                                    ui.edit_dir,
                                    to_wide(&full.to_string_lossy()).as_ptr(),
                                );
                            }
                        });
                    }
                }
                return 0;
            }
            if id == IDC_BTN_INSTALL {
                UI_STATE.with(|cell| {
                    if let Some(ref ui) = *cell.borrow() {
                        EnableWindow(ui.btn_install, 0);
                        let dest = get_win_text(ui.edit_dir);
                        let bm_get = 0x00F0u32;
                        let mk_desk = SendMessageW(ui.chk_desktop, bm_get, 0, 0) == 1;
                        let auto_s = SendMessageW(ui.chk_autostart, bm_get, 0, 0) == 1;
                        let auto_h = SendMessageW(ui.chk_hid, bm_get, 0, 0) == 1;
                        let launch = SendMessageW(ui.chk_launch, bm_get, 0, 0) == 1;
                        match run_install(
                            &dest,
                            mk_desk,
                            auto_s,
                            auto_h,
                            launch,
                            ui.prog_bar,
                            ui.lbl_status,
                        ) {
                            Ok(()) => {
                                MessageBoxW(
                                    hwnd,
                                    to_wide("EVGA Z10 Optimizado (Rust) se instaló correctamente.\n\nYa puedes usar el icono Z10 en la bandeja del sistema.").as_ptr(),
                                    to_wide("Instalación completada").as_ptr(),
                                    MB_OK | MB_ICONINFORMATION,
                                );
                                DestroyWindow(hwnd);
                            }
                            Err(err) => {
                                EnableWindow(ui.btn_install, 1);
                                SetWindowTextW(ui.lbl_status, to_wide(&format!("Error: {}", err)).as_ptr());
                                MessageBoxW(
                                    hwnd,
                                    to_wide(&err).as_ptr(),
                                    to_wide("Error de instalación").as_ptr(),
                                    MB_OK | MB_ICONERROR,
                                );
                            }
                        }
                    }
                });
                return 0;
            }
        }
    } else if msg == WM_CLOSE {
        DestroyWindow(hwnd);
        return 0;
    } else if msg == WM_DESTROY {
        PostQuitMessage(0);
        return 0;
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "/silent" || a == "--silent") {
        let dest = default_install_dir();
        let _ = run_install(&dest, true, true, false, true, null_mut(), null_mut());
        return;
    }

    unsafe {
        let icc = INITCOMMONCONTROLSEX {
            dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_PROGRESS_CLASS,
        };
        InitCommonControlsEx(&icc);

        let hinst = GetModuleHandleW(null());
        let cls = to_wide("Z10RustSetupCls");
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: Some(setup_wndproc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: null_mut(),
            hCursor: null_mut(),
            hbrBackground: 16isize as *mut c_void,
            lpszMenuName: null(),
            lpszClassName: cls.as_ptr(),
            hIconSm: null_mut(),
        };
        RegisterClassExW(&wc);

        let (w, h) = (500, 310);
        let x = (GetSystemMetrics(SM_CXSCREEN) - w) / 2;
        let y = (GetSystemMetrics(SM_CYSCREEN) - h) / 2;

        let hwnd = CreateWindowExW(
            0,
            cls.as_ptr(),
            to_wide("EVGA Z10 Optimizado (Rust) - Instalador").as_ptr(),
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

        let hfont = GetStockObject(DEFAULT_GUI_FONT as i32) as usize;
        let mk = |class: &str, text: &str, style: u32, cx: i32, cy: i32, cw: i32, ch: i32, id: usize| -> HWND {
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

        mk("STATIC", "Carpeta de instalación:", 0, 16, 14, 300, 18, 0);
        let edit_dir = mk("EDIT", &default_install_dir(), WS_BORDER | WS_TABSTOP | 0x0080, 16, 36, 368, 24, IDC_DIR as usize);
        mk("BUTTON", "Examinar...", WS_TABSTOP, 392, 35, 84, 26, IDC_BROWSE as usize);

        // BS_AUTOCHECKBOX = 0x0003
        let chk_desktop = mk("BUTTON", "Crear acceso directo en el escritorio", WS_TABSTOP | 0x0003, 16, 74, 450, 20, IDC_CHK_DESKTOP as usize);
        let chk_autostart = mk("BUTTON", "Iniciar automáticamente con Windows (LCD Optimizado)", WS_TABSTOP | 0x0003, 16, 98, 450, 20, IDC_CHK_AUTOSTART as usize);
        let chk_hid = mk("BUTTON", "Iniciar hid.exe al inicio (solo si usas macros E1-E7 de EVGA)", WS_TABSTOP | 0x0003, 16, 122, 450, 20, IDC_CHK_HID as usize);
        let chk_launch = mk("BUTTON", "Iniciar controlador LCD al finalizar", WS_TABSTOP | 0x0003, 16, 146, 450, 20, IDC_CHK_LAUNCH as usize);

        let bm_set = 0x00F1u32;
        SendMessageW(chk_desktop, bm_set, 1, 0);
        SendMessageW(chk_autostart, bm_set, 1, 0);
        SendMessageW(chk_hid, bm_set, 0, 0);
        SendMessageW(chk_launch, bm_set, 1, 0);

        let prog_bar = mk("msctls_progress32", "", 0, 16, 182, 460, 18, 0);
        let lbl_status = mk("STATIC", "Listo para instalar (sin dependencias externas).", 0, 16, 208, 460, 18, 0);

        let btn_install = mk("BUTTON", "Instalar", WS_TABSTOP | 0x0001, 286, 236, 94, 28, IDC_BTN_INSTALL as usize);
        mk("BUTTON", "Cancelar", WS_TABSTOP, 386, 236, 90, 28, IDC_BTN_CANCEL as usize);

        UI_STATE.with(|cell| {
            *cell.borrow_mut() = Some(SetupUi {
                hwnd,
                edit_dir,
                chk_desktop,
                chk_autostart,
                chk_hid,
                chk_launch,
                lbl_status,
                prog_bar,
                btn_install,
            });
        });

        let mut msg: MSG = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
