// MIT License - Copyright (c) 2026 eripum9
use slint::{
    Window,
    winit_030::{
        WinitWindowAccessor,
        winit::{
            platform::windows::WindowExtWindows,
            window::{Icon, Theme},
        },
    },
};
use tray_icon::{MouseButtonState, TrayIconBuilder, TrayIconEvent};
use windows::Win32::{
    Foundation::POINT,
    Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint},
    UI::{
        HiDpi::{GetDpiForMonitor, GetDpiForSystem, GetSystemMetricsForDpi, MDT_EFFECTIVE_DPI},
        WindowsAndMessaging::{GetCursorPos, SM_CXSMICON},
    },
};

fn small_size() -> u32 {
    unsafe { GetSystemMetricsForDpi(SM_CXSMICON, GetDpiForSystem()).clamp(16, 96) as u32 }
}

fn raster(size: u32) -> image::RgbaImage {
    static LOGO: std::sync::LazyLock<image::RgbaImage> = std::sync::LazyLock::new(|| {
        image::load_from_memory(include_bytes!(concat!(env!("OUT_DIR"), "/echo.ico")))
            .expect("embedded Echo icon")
            .into_rgba8()
    });
    image::imageops::resize(&*LOGO, size, size, image::imageops::FilterType::Lanczos3)
}
pub fn brand(logical: u32) -> slint::Image {
    let size = (logical * unsafe { GetDpiForSystem() }.max(96) + 48) / 96;
    let art = raster(size);
    slint::Image::from_rgba8(slint::SharedPixelBuffer::clone_from_slice(
        art.as_raw(),
        size,
        size,
    ))
}

pub fn tray() -> Result<tray_icon::TrayIcon, Box<dyn std::error::Error>> {
    let size = small_size();
    let icon = tray_icon::Icon::from_rgba(raster(size).into_raw(), size, size)?;
    TrayIconEvent::set_event_handler(Some(|event| {
        if matches!(
            event,
            TrayIconEvent::Click {
                button_state: MouseButtonState::Up,
                ..
            }
        ) {
            super::toggle_drawer()
        }
    }));
    Ok(TrayIconBuilder::new()
        .with_tooltip("Amazon Music RPC v6")
        .with_icon(icon)
        .build()?)
}
pub fn focus(w: &Window, drawer: bool) {
    w.with_winit_window(|native| {
        native.set_theme(Some(Theme::Dark));
        if drawer {
            native.set_skip_taskbar(true);
        } else {
            thread_local! {
                static SMALL:Option<Icon>={
                    let size=small_size();
                    Icon::from_rgba(raster(size).into_raw(),size,size).ok()
                };
                static LARGE:Option<Icon>=Icon::from_rgba(raster(48).into_raw(),48,48).ok();
            }
            SMALL.with(|icon| native.set_window_icon(icon.clone()));
            LARGE.with(|icon| native.set_taskbar_icon(icon.clone()));
        }
        native.set_minimized(false);
        native.focus_window();
    });
}

fn axis(at: i32, min: i32, max: i32, extent: f32, scale: f32) -> i32 {
    let pixels = (extent * scale).ceil() as i32;
    (at - pixels - 8).clamp(min, (max - pixels).max(min))
}
pub fn position(w: &Window) {
    let mut cursor = POINT::default();
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let (mut x, mut y) = (96, 96);
    unsafe {
        if GetCursorPos(&mut cursor).is_err() {
            return;
        }
        let monitor = MonitorFromPoint(cursor, MONITOR_DEFAULTTONEAREST);
        if !GetMonitorInfoW(monitor, &mut info).as_bool() {
            return;
        }
        let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut x, &mut y);
    }
    let area = info.rcWork;
    w.set_position(slint::PhysicalPosition::new(
        axis(cursor.x, area.left, area.right, 336., x as f32 / 96.),
        axis(cursor.y, area.top, area.bottom, 464., y as f32 / 96.),
    ));
}
#[test]
fn tray_mark_preserves_contrast_at_windows_sizes() {
    for size in [16, 20, 24, 32] {
        let icon = raster(size);
        assert!(icon.get_pixel(0, 0)[3] < 128);
        let count = |dark| {
            icon.pixels()
                .filter(|p| p[3] > 200 && (p[1] < 110) == dark)
                .count()
        };
        assert!(count(true) >= (size * size / 8) as usize);
        assert!(count(false) >= (size * size / 5) as usize);
    }
}
#[test]
fn drawer_fits_scaled_and_negative_monitors() {
    assert_eq!(axis(0, -1920, 0, 336., 1.5), -512);
    assert_eq!(axis(-1920, -1920, 0, 336., 1.25), -1920);
    assert_eq!(axis(1080, 0, 1040, 464., 2.), 112);
    assert_eq!(axis(100, 0, 320, 336., 1.), 0);
}
