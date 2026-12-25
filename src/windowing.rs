//! Monitor work-area aware startup geometry shared by both native applications.
use eframe::egui;
use windows_sys::Win32::{
    Foundation::POINT,
    Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST},
    UI::{
        HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI},
        WindowsAndMessaging::GetCursorPos,
    },
};

#[derive(Debug)]
struct Geometry {
    size: [f32; 2],
    minimum: [f32; 2],
    position: [f32; 2],
}

fn fit(work: [i32; 4], dpi: u32, preferred: [f32; 2]) -> Geometry {
    let scale = dpi.max(96) as f32 / 96.0;
    let usable = [
        ((work[2] - work[0]) as f32 / scale - 32.0).max(100.0),
        ((work[3] - work[1]) as f32 / scale - 64.0).max(100.0),
    ];
    let size = [preferred[0].min(usable[0]), preferred[1].min(usable[1])];
    let minimum = [680.0_f32.min(size[0]), 500.0_f32.min(size[1])];
    let position = [
        work[0] as f32 / scale + ((work[2] - work[0]) as f32 / scale - size[0]) / 2.0,
        work[1] as f32 / scale + ((work[3] - work[1]) as f32 / scale - size[1] - 32.0) / 2.0,
    ];
    Geometry {
        size,
        minimum,
        position,
    }
}

pub fn viewport(preferred: [f32; 2]) -> egui::ViewportBuilder {
    let mut work = [0, 0, 1920, 1040];
    let mut dpi = 96;
    unsafe {
        let mut point = POINT::default();
        GetCursorPos(&mut point);
        let monitor = MonitorFromPoint(point, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(monitor, &mut info) != 0 {
            work = [info.rcWork.left, info.rcWork.top, info.rcWork.right, info.rcWork.bottom];
        }
        let mut y = 96;
        if GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut y) < 0 {
            dpi = 96;
        }
    }
    let geometry = fit(work, dpi, preferred);
    egui::ViewportBuilder::default()
        .with_inner_size(geometry.size)
        .with_min_inner_size(geometry.minimum)
        .with_position(geometry.position)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn startup_fits_landscape_portrait_and_scaled_work_areas() {
        for work in [
            [0, 0, 1920, 1040],
            [-900, 15, 0, 1575],
            [1920, -353, 3000, 1527],
            [0, 0, 1366, 728],
        ] {
            for dpi in [96, 120, 144, 192] {
                let g = fit(work, dpi, [1040.0, 720.0]);
                let scale = dpi as f32 / 96.0;
                assert!(g.size[0] + 32.0 <= (work[2] - work[0]) as f32 / scale + 0.1);
                assert!(g.size[1] + 64.0 <= (work[3] - work[1]) as f32 / scale + 0.1);
                assert!(g.minimum[0] <= g.size[0] && g.minimum[1] <= g.size[1]);
                assert!(g.position[0] >= work[0] as f32 / scale);
                assert!(g.position[1] >= work[1] as f32 / scale);
            }
        }
    }
}
