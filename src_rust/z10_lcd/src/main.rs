#![windows_subsystem = "windows"]

mod canvas;
mod config;
mod hid;
mod metrics;
mod tray;

use std::cell::RefCell;
use std::collections::VecDeque;
use std::mem::zeroed;
use std::ptr::{null, null_mut};
use std::rc::Rc;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, HANDLE, SYSTEMTIME, WAIT_OBJECT_0,
};
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::System::Threading::{
    CreateEventW, CreateMutexW, OpenEventW, ResetEvent, SetEvent, WaitForSingleObject,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, MsgWaitForMultipleObjects, PeekMessageW, TranslateMessage, MSG, PM_REMOVE,
    QS_ALLINPUT,
};

use canvas::{render_frame_bands, Z10Canvas};
use config::{app_dir, config_path, is_valid_style, lcd_dir, load_config};
use hid::{open_z10_lcd, send_bands_to_lcd, Z10MacroRunner};
use metrics::{is_fullscreen_game, CpuRamReader, GpuReader, NetReader};
use tray::{
    create_window_and_tray, open_unified_app, remove_hid_autostart, sync_hid_lifecycle, to_wide,
    AppState, EvgaLcdPreview,
};

fn pump_messages() {
    unsafe {
        let mut msg: MSG = zeroed();
        while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

fn local_systemtime() -> SYSTEMTIME {
    unsafe {
        let mut st: SYSTEMTIME = zeroed();
        GetLocalTime(&mut st);
        st
    }
}

fn run_once(style_override: Option<String>) {
    let lcd = lcd_dir();
    let cfg = load_config(&config_path(&lcd));
    let st = style_override.unwrap_or(cfg.style);
    let mut canvas = Z10Canvas::new();
    let mut cr = CpuRamReader::new();
    let mut gpu = GpuReader::new();
    let mut net = NetReader::new();
    net.read();
    thread::sleep(Duration::from_millis(250));
    let (cpu, ram) = cr.read();
    let (gpu_u, gpu_t) = gpu.read();
    let (rx, tx) = net.read();
    let Some(h) = open_z10_lcd() else {
        std::process::exit(1);
    };
    let cpu_hist = [12.0, 18.0, 15.0, 22.0, 34.0, 28.0, cpu as f64];
    let gpu_hist = [5.0, 8.0, 12.0, 10.0, 16.0, gpu_u as f64];
    let net_hist = [120.0, 480.0, 950.0, 620.0, 310.0, rx + tx];
    let now = local_systemtime();
    let bands = render_frame_bands(
        &mut canvas,
        cpu,
        ram,
        gpu_u,
        gpu_t,
        &now,
        &st,
        cfg.use_12h,
        &cfg.custom_text,
        &cfg.custom_text_mode,
        &cpu_hist,
        &gpu_hist,
        &net_hist,
        cr.last_ram_gb,
        rx,
        tx,
    );
    let mut last_send = None;
    let _ = send_bands_to_lcd(h, &bands, None, true, &mut last_send);
    unsafe { CloseHandle(h) };
}

fn run_daemon() {
    let lcd = lcd_dir();
    let app = app_dir(&lcd);
    let cfg_p = config_path(&lcd);

    let mutex: HANDLE;
    unsafe {
        let stop_name = to_wide(r"Local\Z10OptimizadoStopEvent");
        let mutex_name = to_wide(r"Local\Z10OptimizadoLcdMutex");
        let prev_ev = OpenEventW(0x0002, 0, stop_name.as_ptr());
        if !prev_ev.is_null() {
            SetEvent(prev_ev);
            CloseHandle(prev_ev);
            let mut acquired: HANDLE = null_mut();
            for _ in 0..40 {
                thread::sleep(Duration::from_millis(100));
                let m_test = CreateMutexW(null(), 0, mutex_name.as_ptr());
                if GetLastError() != 183 {
                    acquired = m_test;
                    break;
                }
                if !m_test.is_null() {
                    CloseHandle(m_test);
                }
            }
            if acquired.is_null() {
                return;
            }
            mutex = acquired;
        } else {
            let m = CreateMutexW(null(), 0, mutex_name.as_ptr());
            if GetLastError() == 183 {
                return;
            }
            mutex = m;
        }
    }

    let stop_event = unsafe {
        let ev = CreateEventW(
            null(),
            1,
            0,
            to_wide(r"Local\Z10OptimizadoStopEvent").as_ptr(),
        );
        if !ev.is_null() {
            ResetEvent(ev);
        }
        ev
    };

    let cfg = load_config(&cfg_p);
    let init_style = cfg.style.clone();
    let st_rc = Rc::new(RefCell::new(AppState {
        running: true,
        force_refresh: false,
        cfg,
        cfg_path: cfg_p,
        app_dir: app,
        hid_grace_until: None,
        hid_was_running: false,
    }));

    let _tray = create_window_and_tray(Rc::clone(&st_rc));
    let mut preview = EvgaLcdPreview::new();
    let mut canvas = Z10Canvas::new();
    let mut cpu_ram = CpuRamReader::new();
    let mut gpu = GpuReader::new();
    let mut net = NetReader::new();
    let mut macro_runner = Z10MacroRunner::start(stop_event);

    let mut handle = open_z10_lcd();
    let mut prev_bands: Option<[[u8; 160]; 4]> = None;
    let mut last_lcd_send: Option<Instant> = None;
    let mut last_tick = Instant::now();
    let mut last_gpu_read = Instant::now() - Duration::from_secs(2);

    let (mut gpu_u, mut gpu_t) = gpu.read();
    let (mut rx_kbps, mut tx_kbps) = net.read();
    let mut cpu_hist: VecDeque<f64> = VecDeque::from(vec![0.0; 40]);
    let mut gpu_hist: VecDeque<f64> = VecDeque::from(vec![gpu_u as f64; 40]);
    let mut net_hist: VecDeque<f64> = VecDeque::from(vec![0.0; 52]);
    let mut last_eff_style = init_style;

    remove_hid_autostart();
    thread::sleep(Duration::from_millis(200));

    loop {
        pump_messages();
        let (running, auto_game, style, game_style, use_12h, custom_text, custom_mode) = {
            let s = st_rc.borrow();
            (
                s.running,
                s.cfg.auto_game,
                s.cfg.style.clone(),
                s.cfg.game_style.clone(),
                s.cfg.use_12h,
                s.cfg.custom_text.clone(),
                s.cfg.custom_text_mode.clone(),
            )
        };
        if !running
            || (!stop_event.is_null()
                && unsafe { WaitForSingleObject(stop_event, 0) } == WAIT_OBJECT_0)
        {
            break;
        }

        let woke_up = last_tick.elapsed() > Duration::from_secs(5);
        last_tick = Instant::now();
        {
            let mut s = st_rc.borrow_mut();
            sync_hid_lifecycle(&mut s);
        }

        let in_game = auto_game && is_fullscreen_game();
        let eff_style = if in_game { game_style } else { style };
        let style_changed = eff_style != last_eff_style;
        last_eff_style = eff_style.clone();

        if handle.is_none() {
            handle = open_z10_lcd();
            prev_bands = None;
            if handle.is_none() {
                let now = local_systemtime();
                let ch: Vec<f64> = cpu_hist.iter().copied().collect();
                let gh: Vec<f64> = gpu_hist.iter().copied().collect();
                let nh: Vec<f64> = net_hist.iter().copied().collect();
                let bands_p = render_frame_bands(
                    &mut canvas,
                    0,
                    0,
                    gpu_u,
                    gpu_t,
                    &now,
                    &eff_style,
                    use_12h,
                    &custom_text,
                    &custom_mode,
                    &ch,
                    &gh,
                    &nh,
                    cpu_ram.last_ram_gb,
                    rx_kbps,
                    tx_kbps,
                );
                preview.sync(&bands_p);
                unsafe {
                    let wait_handles = [stop_event];
                    let cnt = if !stop_event.is_null() { 1 } else { 0 };
                    MsgWaitForMultipleObjects(cnt, wait_handles.as_ptr(), 0, 1000, QS_ALLINPUT);
                }
                continue;
            }
        }

        let (cpu, ram) = cpu_ram.read();
        if last_gpu_read.elapsed() >= Duration::from_millis(900) || prev_bands.is_none() {
            let (u, t) = gpu.read();
            gpu_u = u;
            gpu_t = t;
            last_gpu_read = Instant::now();
        }
        let (rx, tx) = net.read();
        rx_kbps = rx;
        tx_kbps = tx;

        if cpu_hist.len() >= 40 {
            cpu_hist.pop_front();
        }
        cpu_hist.push_back(cpu as f64);
        if gpu_hist.len() >= 40 {
            gpu_hist.pop_front();
        }
        gpu_hist.push_back(gpu_u as f64);
        if net_hist.len() >= 52 {
            net_hist.pop_front();
        }
        net_hist.push_back(rx_kbps + tx_kbps);

        let now = local_systemtime();
        let ch: Vec<f64> = cpu_hist.iter().copied().collect();
        let gh: Vec<f64> = gpu_hist.iter().copied().collect();
        let nh: Vec<f64> = net_hist.iter().copied().collect();
        let bands = render_frame_bands(
            &mut canvas,
            cpu,
            ram,
            gpu_u,
            gpu_t,
            &now,
            &eff_style,
            use_12h,
            &custom_text,
            &custom_mode,
            &ch,
            &gh,
            &nh,
            cpu_ram.last_ram_gb,
            rx_kbps,
            tx_kbps,
        );
        preview.sync(&bands);

        let force_flag = {
            let mut s = st_rc.borrow_mut();
            let f = s.force_refresh;
            s.force_refresh = false;
            f
        };
        let force = prev_bands.is_none() || woke_up || force_flag || style_changed;

        let h = handle.unwrap();
        match send_bands_to_lcd(h, &bands, prev_bands.as_ref(), force, &mut last_lcd_send) {
            Ok(nb) => {
                prev_bands = Some(nb);
            }
            Err(_) => {
                unsafe { CloseHandle(h) };
                handle = None;
                prev_bands = None;
                thread::sleep(Duration::from_millis(1500));
                continue;
            }
        }

        let subsec_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.subsec_millis() as u64)
            .unwrap_or(0);
        let rem_ms = (1000 - subsec_ms + 50).max(200);
        let end_sleep = Instant::now() + Duration::from_millis(rem_ms);

        while st_rc.borrow().running && Instant::now() < end_sleep {
            if !stop_event.is_null()
                && unsafe { WaitForSingleObject(stop_event, 0) } == WAIT_OBJECT_0
            {
                st_rc.borrow_mut().running = false;
                break;
            }
            let evga_open = preview.sync(&bands);
            pump_messages();
            if st_rc.borrow().force_refresh || !st_rc.borrow().running {
                break;
            }
            let left_ms = end_sleep
                .saturating_duration_since(Instant::now())
                .as_millis() as u32;
            if left_ms == 0 {
                break;
            }
            let step_ms = if preview.visible || evga_open {
                30.min(left_ms)
            } else {
                left_ms
            };
            unsafe {
                let wait_handles = [stop_event];
                let cnt = if !stop_event.is_null() { 1 } else { 0 };
                MsgWaitForMultipleObjects(cnt, wait_handles.as_ptr(), 0, step_ms, QS_ALLINPUT);
            }
        }
    }

    macro_runner.stop();
    if let Some(h) = handle {
        unsafe { CloseHandle(h) };
    }
    unsafe {
        if !stop_event.is_null() {
            CloseHandle(stop_event);
        }
        if !mutex.is_null() {
            CloseHandle(mutex);
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--open-ui") {
        let lcd = lcd_dir();
        let app = app_dir(&lcd);
        open_unified_app(&app, &lcd);
    } else if args.iter().any(|a| a == "--once") {
        let style_ov = args
            .iter()
            .find_map(|a| a.strip_prefix("--style="))
            .filter(|s| is_valid_style(s))
            .map(|s| s.to_string());
        run_once(style_ov);
    } else {
        run_daemon();
    }
}
