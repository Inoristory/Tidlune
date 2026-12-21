use super::*;
use crate::{
    app::{self, Item},
    domain::Config,
};
use std::path::PathBuf;

fn tick_for(h: HWND, ms: f64) {
    view(h, |v| {
        if v.tick.is_some() {
            v.tick = Some(now_ms() - ms);
        }
    });
    anim::tick(h);
}

fn fixture(body: impl FnOnce(HWND)) {
    let mut cfg = Config::default();
    crate::trial::starter(&mut cfg, 1920, 0, 1920, 1080);
    cfg.fences.truncate(1);
    cfg.look.auto_height = false;
    cfg.roll_ms = 0;
    cfg.inherit();
    crate::seaside::switch(&mut cfg, 2);
    let f = &mut cfg.fences[0];
    (f.x, f.y, f.w, f.h) = (80, 80, 520, 180);
    app::fixture(cfg, || unsafe {
        let class = w!("Seaside.Offscreen.Fence");
        register(class, Some(proc));
        let h = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_LAYERED,
            class,
            PCWSTR::null(),
            WS_POPUP,
            80,
            80,
            520,
            180,
            None,
            None,
            Some(inst()),
            None,
        )
        .unwrap();
        with(|a| a.views.push(View::new(h, &a.cfg.fences[0])));
        assert!(!IsWindowVisible(h).as_bool());
        body(h);
        assert!(!IsWindowVisible(h).as_bool());
        DestroyWindow(h).unwrap();
    });
}

#[test]
fn external_fold_reopens_on_first_entry_and_keeps_position() {
    fixture(|h| {
        let before = window_rect(h);
        fold_all(true);
        assert_eq!(view(h, |v| (v.hold, v.unroll, v.tick)), Some((false, 0., None)));
        assert_eq!(window_rect(h).bottom - before.top, layout::bar(h));
        peek::enter(h);
        assert_eq!(view(h, |v| v.unroll), Some(1.));
        assert_eq!(window_rect(h), before);
        peek::toggle(h);
        assert_eq!(read(h, |f| f.rolled), Some(false));
        let x = before.left + scale(h, 24);
        let y = before.top + scale(h, 20);
        assert!(header::on_fold(h, (x, y)));
        assert!(!header::on_fold(h, (x + scale(h, 110), y)));
        let point = LPARAM((x | (y << 16)) as isize);
        unsafe {
            let _ = SendMessageW(h, WM_NCLBUTTONDOWN, Some(WPARAM(HTCAPTION as usize)), Some(point));
        }
        assert_eq!(view(h, |v| (v.hold, v.unroll)), Some((true, 0.)));
        assert_eq!(read(h, |f| f.rolled), Some(true));
        fold_all(false);
        assert_eq!(window_rect(h), before);
        with(|a| a.cfg.simple_headers = true);
        assert!(!header::on_fold(h, (x, y)));
    });
}

#[test]
fn repeated_reversals_finish_and_release_the_frame_clock() {
    fixture(|h| {
        with(|a| a.cfg.roll_ms = 220);
        let original = window_rect(h);
        for _ in 0..8 {
            fold_all(true);
            for _ in 0..4 {
                tick_for(h, 16.);
            }
            let part = window_rect(h);
            assert!(part.bottom < original.bottom && part.bottom > original.top + layout::bar(h));
            fold_all(false);
            tick_for(h, 2.);
            assert!(window_rect(h).bottom >= part.bottom);
            for _ in 0..16 {
                tick_for(h, 17.);
            }
            assert!(!anim::animating(h));
            assert_eq!(window_rect(h), original);
        }
        assert_eq!(view(h, |v| v.unroll), Some(1.));
    });
}

#[test]
fn render_sample_and_header_fallbacks() {
    fixture(|h| {
        let sys = PathBuf::from(std::env::var_os("SystemRoot").unwrap());
        let samples = [
            ("explorer.exe", "文件资源管理器"),
            ("System32/Taskmgr.exe", "任务管理器"),
            ("System32/control.exe", "控制面板"),
            ("System32/cmd.exe", "命令提示符"),
            ("System32/WindowsPowerShell/v1.0/powershell.exe", "PowerShell"),
        ];
        let items = samples
            .into_iter()
            .map(|(file, title)| {
                let path = sys.join(file.replace('/', r"\"));
                let icon = crate::shell::info(&path).0;
                Item { path, icon, name: title.encode_utf16().collect(), thumb: None, info: None }
            })
            .collect();
        view(h, |v| {
            v.items = items;
            v.inside = true;
            v.hover = Some(1);
        });
        let mut f = fence_of(h).unwrap();
        let g = layout::geo_now(h);
        assert!(header::fits(&f, &g, &|v| v));
        let size = (scale(h, 520), scale(h, 166));
        let (mut fr, _) = paint::compose(h, &f, (size, size), true, None).unwrap();
        if let Some(dir) = std::env::var_os("SEASIDE_SHOTS") {
            let mut data = [fr.w.to_le_bytes(), fr.h.to_le_bytes()].concat();
            data.extend(fr.canvas.px().iter().flat_map(|px| px.to_le_bytes()));
            std::fs::write(PathBuf::from(dir).join("fence.bin"), data).unwrap();
        }
        assert!(!header::fits(&f, &g, &|v| v * 3));
        f.tabs[0].portal = Some(sys);
        assert!(!header::fits(&f, &g, &|v| v));
        f.tabs[0].portal = None;
        f.tabs.push(f.tabs[0].clone());
        assert!(!header::fits(&f, &g, &|v| v));
    });
}
