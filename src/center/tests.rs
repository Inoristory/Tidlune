use super::*;
use crate::{
    domain::{Config, pins::Pin},
    layered::Frame,
};
use std::{fs, path::PathBuf};

fn example() -> Config {
    let mut cfg = Config::default();
    crate::trial::starter(&mut cfg, 1920, 0, 1920, 1080);
    cfg.auto_sort = true;
    for (f, n) in cfg.fences.iter_mut().zip([10, 0, 5, 16]) {
        f.tabs[0].pins = (0..n).map(|i| Pin { path: PathBuf::from(format!("example-{}-{i}", f.id)), id: 0 }).collect();
    }
    cfg
}

#[test]
fn fits_odd_and_negative_work_areas() {
    for (w, h) in [(800, 600), (1366, 728), (1080, 1860), (2560, 1392), (640, 480)] {
        let area = RECT { left: -w, top: -100, right: 0, bottom: h - 100 };
        for pct in [100, 125, 150, 200, 250] {
            let (x, y, fw, fh) = fit(area, WIDTH * pct / 100, HEIGHT * pct / 100, (900, 800));
            assert!(x >= area.left && y >= area.top && x + fw <= area.right && y + fh <= area.bottom);
            assert!((fw * HEIGHT - fh * WIDTH).abs() <= WIDTH);
        }
    }
}

#[test]
fn painted_controls_are_reachable_and_nonoverlapping() {
    let mut a = app::App::new(example(), 0);
    let mut state = State::default();
    for &(pct, theme, light) in &[(100, 0, false), (125, 2, false), (150, 1, true), (200, 3, true), (75, 4, false)] {
        seaside::switch(&mut a.cfg, theme);
        let mut fr = Frame::new(WIDTH * pct / 100, HEIGHT * pct / 100).unwrap();
        paint::draw(&mut fr, &mut a, &mut state, light);
        assert_eq!(state.hits.len(), 32 + usize::from(theme != 0));
        let mut seen = Vec::new();
        for &(act, r) in &state.hits {
            assert!(!seen.contains(&act));
            seen.push(act);
            assert!(r.left >= 0 && r.top >= 0 && r.right <= fr.w && r.bottom <= fr.h);
            assert!(r.left < r.right && r.top < r.bottom);
            assert_eq!(state.at(((r.left + r.right) / 2, (r.top + r.bottom) / 2)), Some(act));
            for &(other, q) in &state.hits {
                assert!(
                    act == other || r.left >= q.right || q.left >= r.right || r.top >= q.bottom || q.top >= r.bottom,
                    "{act:?} overlaps {other:?}"
                );
            }
        }
        state.focus = None;
        for &act in &seen {
            state.next(false);
            assert_eq!(state.focus, Some(act));
        }
        state.next(false);
        assert_eq!(state.focus, Some(seen[0]));
        state.next(true);
        assert_eq!(state.focus, seen.last().copied());
        state.focus = None;
        if let Some(dir) = std::env::var_os("SEASIDE_SHOTS") {
            let path = PathBuf::from(dir).join(format!("center-{pct}.bin"));
            let mut data = [fr.w.to_le_bytes(), fr.h.to_le_bytes()].concat();
            data.extend(fr.canvas.px().iter().flat_map(|px| px.to_le_bytes()));
            fs::write(path, data).unwrap();
        }
    }
}

#[test]
fn pages_keep_actions_attached_to_the_correct_fences() {
    let mut a = app::App::new(example(), 0);
    let mut state = State { page: 99, ..Default::default() };
    let mut fr = Frame::new(WIDTH, HEIGHT).unwrap();
    let mut f = a.cfg.fences[0].clone();
    f.id = 99;
    f.tabs[0].title = "一个特别长的自定义分区名称，用于验证截断".into();
    a.cfg.fences.push(f);
    paint::draw(&mut fr, &mut a, &mut state, true);
    assert_eq!(state.page, 1);
    assert!(state.hits.iter().any(|x| x.0 == Action::Fold(99)));
    assert!(!state.hits.iter().any(|x| x.0 == Action::Fold(1)));
    a.cfg.fences.clear();
    paint::draw(&mut fr, &mut a, &mut state, true);
    assert_eq!(state.page, 0);
    assert!(!state.hits.iter().any(|x| matches!(x.0, Action::Fold(_))));
}

#[test]
fn native_clicks_persist_and_cancel_safely() {
    app::fixture(example(), || unsafe {
        register_class();
        let h = popup::open(CLASS, WS_EX_TOOLWINDOW | WS_EX_LAYERED, WIDTH, |a| a.top + 12).unwrap();
        STATE.with(|s| *s.borrow_mut() = Some(State { h, ..Default::default() }));
        position(h, true);
        assert!(!IsWindowVisible(h).as_bool());
        let point = |act| {
            state(|s| {
                let r = s.hits.iter().find(|x| x.0 == act).unwrap().1;
                LPARAM((((r.left + r.right) / 2) | (((r.top + r.bottom) / 2) << 16)) as isize)
            })
            .unwrap()
        };
        let click = |start, end| {
            let _ = SendMessageW(h, WM_LBUTTONDOWN, Some(WPARAM(0)), Some(point(start)));
            let _ = SendMessageW(h, WM_LBUTTONUP, Some(WPARAM(0)), Some(point(end)));
            render(h);
        };
        use Action::*;
        click(Theme(2), Theme(4));
        assert_eq!(with(|a| a.cfg.seaside), Some(0));
        for act in [Theme(3), Speed(120), Lift, Header, Auto] {
            click(act, act);
        }
        let path = crate::store::root().join("config.json");
        let saved = Config::parse(&fs::read(path).unwrap()).unwrap().sanitized();
        assert_eq!((saved.seaside, saved.roll_ms, saved.no_lift, saved.simple_headers, saved.auto_sort), (3, 120, true, true, false));
        assert_eq!(saved.pin_keys(), example().pin_keys());
        click(Theme(0), Theme(0));
        assert_eq!(with(|a| a.cfg.look.clone()), Some(example().look));
        let _ = SendMessageW(h, WM_KEYDOWN, Some(WPARAM(VK_ESCAPE.0 as usize)), None);
        assert!(state(|s| s.h).is_none());
    });
}

#[test]
fn selection_survives_page_turns_and_cancel_does_not_save() {
    let mut a = app::App::new(example(), 0);
    let plan = crate::rules::preview::example(&a.cfg);
    let n = plan.count();
    let mut s = State { review: Some(review::Review { plan: Some(plan), ..Default::default() }), ..Default::default() };
    let mut fr = Frame::new(WIDTH, HEIGHT).unwrap();
    paint::draw(&mut fr, &mut a, &mut s, false);
    assert!(s.hits.iter().any(|x| x.0 == Action::Turn(true)));
    STATE.with(|t| *t.borrow_mut() = Some(s));
    let h = HWND::default();
    review::act(h, Action::Check(2));
    review::turn(true);
    state(|s| {
        assert_eq!(s.review.as_ref().unwrap().page, 1);
        assert_eq!(s.review.as_ref().unwrap().plan.as_ref().unwrap().count(), n - 1);
        paint::draw(&mut fr, &mut a, s, false);
        assert!(s.hits.iter().any(|x| x.0 == Action::Check(7)));
        assert!(!s.hits.iter().any(|x| x.0 == Action::Check(2)));
    });
    review::turn(false);
    state(|s| {
        paint::draw(&mut fr, &mut a, s, false);
        if let Some(dir) = std::env::var_os("SEASIDE_SHOTS") {
            let mut data = [fr.w.to_le_bytes(), fr.h.to_le_bytes()].concat();
            data.extend(fr.canvas.px().iter().flat_map(|px| px.to_le_bytes()));
            fs::write(PathBuf::from(dir).join("review.bin"), data).unwrap();
        }
    });
    for _ in 0..2 {
        review::act(h, Action::CheckAll);
    }
    state(|s| {
        paint::draw(&mut fr, &mut a, s, false);
        assert!(!s.hits.iter().any(|x| x.0 == Action::Confirm));
    });
    review::act(h, Action::Back);
    assert!(!reviewing());
    STATE.with(|s| s.borrow_mut().take());
    assert!(a.cfg == example());
}

#[test]
fn background_scan_can_be_cancelled_and_reopened_without_saving() {
    let Some(path) = std::env::var_os("SEASIDE_TEST_CONFIG") else {
        return;
    };
    let original = fs::read(&path).unwrap();
    let cfg = Config::parse(&original).unwrap().sanitized();
    app::fixture(cfg.clone(), || unsafe {
        register_class();
        let h = popup::open(CLASS, WS_EX_TOOLWINDOW | WS_EX_LAYERED, WIDTH, |a| a.top + 12).unwrap();
        STATE.with(|s| *s.borrow_mut() = Some(State { h, ..Default::default() }));
        position(h, true);
        review::act(h, Action::Rescan);
        assert!(paused());
        review::act(h, Action::Back);
        assert!(!reviewing());
        review::act(h, Action::Rescan);
        for _ in 0..300 {
            review::receive(h);
            if state(|s| s.review.as_ref().unwrap().loading) == Some(false) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(40));
        }
        assert!(state(|s| s.review.as_ref().unwrap().plan.is_some()).unwrap());
        render(h);
        assert!(!IsWindowVisible(h).as_bool());
        let _ = SendMessageW(h, WM_KEYDOWN, Some(WPARAM(VK_ESCAPE.0 as usize)), None);
        assert!(!reviewing());
        assert!(with(|a| a.cfg == cfg).unwrap());
        assert!(!crate::store::root().join("config.json").exists());
        DestroyWindow(h).unwrap();
    });
    assert_eq!(fs::read(path).unwrap(), original);
}

#[test]
fn studio_panels() {
    let mut a = app::App::new(example(), 0);
    for mode in 1..=3 {
        let mut state = State { mode, ..Default::default() };
        let mut fr = Frame::new(WIDTH, HEIGHT).unwrap();
        paint::draw(&mut fr, &mut a, &mut state, false);
        assert!(state.hits.len() > 10);
        if let Some(dir) = std::env::var_os("SEASIDE_SHOTS") {
            let mut data = [fr.w.to_le_bytes(), fr.h.to_le_bytes()].concat();
            data.extend(fr.canvas.px().iter().flat_map(|px| px.to_le_bytes()));
            fs::write(PathBuf::from(dir).join(format!("panel{mode}.bin")), data).unwrap();
        }
    }
}
