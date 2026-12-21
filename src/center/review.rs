use super::{Action, open, refresh, state};
use crate::{
    app::with,
    domain::Config,
    rules::{self, preview::Plan},
};
use std::{
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
};
use windows::Win32::{
    Foundation::HWND,
    System::Ole::{OleInitialize, OleUninitialize},
    UI::WindowsAndMessaging::{KillTimer, SetTimer},
};

pub(super) const TIMER: usize = 21;
pub(super) const ROWS: usize = 7;

#[derive(Default)]
pub(super) struct Review {
    pub plan: Option<Plan>,
    pub page: usize,
    pub message: Option<String>,
    pub loading: bool,
    pub done: bool,
    pub(super) job: Option<Receiver<(Config, Result<Plan, ()>)>>,
}

pub fn reviewing() -> bool {
    state(|s| s.review.is_some()).unwrap_or(false)
}
pub fn paused() -> bool {
    state(|s| s.review.as_ref().is_some_and(|r| r.loading || r.plan.as_ref().is_some_and(|p| !p.items.is_empty()))).unwrap_or(false)
}

pub fn review() {
    open();
    if !reviewing()
        && let Some(h) = state(|s| s.h)
    {
        start(h, false);
    }
}

fn stop(h: HWND) {
    if !h.is_invalid() {
        let _ = unsafe { KillTimer(Some(h), TIMER) };
    }
    state(|s| {
        s.review = None;
        s.hits.clear();
        s.hot = None;
        s.focus = None;
    });
}

fn status(h: HWND, msg: String, done: bool) {
    stop(h);
    state(|s| s.review = Some(Review { message: Some(msg), done, ..Default::default() }));
    refresh();
}

fn start(h: HWND, confirm: bool) {
    let Some(cfg) = with(|a| a.cfg.clone()) else { return };
    if confirm && state(|s| s.review.as_ref().and_then(|r| r.plan.as_ref()).is_some_and(|p| p.count() > 0)) != Some(true) {
        return;
    }
    let (tx, rx) = mpsc::channel();
    state(|s| {
        let old = s.review.take();
        let plan = if confirm { old.and_then(|r| r.plan) } else { None };
        s.review = Some(Review { job: Some(rx), loading: true, plan, ..Default::default() });
        s.hot = None;
        s.focus = None;
        s.hits.clear();
    });
    let worker = thread::Builder::new().name("seaside-review".into()).spawn(move || {
        let ready = unsafe { OleInitialize(None) }.is_ok();
        let result = if ready { rules::preview(&cfg) } else { Err(()) };
        if ready {
            unsafe { OleUninitialize() };
        }
        let _ = tx.send((cfg, result));
    });
    if worker.is_err() || unsafe { SetTimer(Some(h), TIMER, 55, None) } == 0 {
        return status(h, "暂时无法读取桌面，请重试。".into(), false);
    }
    refresh();
}

pub(super) fn receive(h: HWND) {
    let result = state(|s| Some(s.review.as_ref()?.job.as_ref()?.try_recv())).flatten();
    let Some(result) = result else { return };
    if matches!(result, Err(TryRecvError::Empty)) {
        return;
    }
    let _ = unsafe { KillTimer(Some(h), TIMER) };
    let Ok((cfg, Ok(fresh))) = result else {
        return status(h, "未能完整读取桌面，已取消本次整理。".into(), false);
    };
    let old = state(|s| s.review.take().and_then(|r| r.plan)).flatten();
    if let Some(plan) = old {
        match crate::undo::step(|| plan.apply(&fresh, &cfg)) {
            Ok(n) => status(h, format!("已归入 {n} 项，文件仍在原位置。"), true),
            Err(e) => status(h, e.into(), false),
        }
        crate::settings::refresh();
    } else {
        state(|s| s.review = Some(Review { plan: Some(fresh), ..Default::default() }));
    }
    refresh();
}

pub(super) fn turn(next: bool) {
    state(|s| {
        let Some(r) = s.review.as_mut() else { return };
        let Some(p) = r.plan.as_ref() else { return };
        let last = p.items.len().div_ceil(ROWS).saturating_sub(1);
        r.page = if next { (r.page + 1).min(last) } else { r.page.saturating_sub(1) };
        s.focus = None;
        s.hot = None;
    });
    refresh();
}

pub(super) fn act(h: HWND, act: Action) {
    match act {
        Action::Back => stop(h),
        Action::Rescan => start(h, false),
        Action::Confirm => start(h, true),
        _ => {
            state(|s| {
                let Some(p) = s.review.as_mut().filter(|r| !r.loading).and_then(|r| r.plan.as_mut()) else { return };
                match act {
                    Action::Check(i) => {
                        if let Some(item) = p.items.get_mut(i) {
                            item.checked ^= true;
                        }
                    }
                    Action::CheckAll => {
                        let all = p.count() == p.items.len();
                        p.items.iter_mut().for_each(|it| it.checked = !all);
                    }
                    _ => {}
                }
            });
        }
    }
    refresh();
}
