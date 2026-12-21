use crate::{
    app::{self, change, with},
    domain::{Config, Corner, Fence, Kind, Tab, inherit::Field, layouts::beside},
    fence, visibility,
    win::*,
};
use windows::Win32::{
    Foundation::{HWND, RECT, SYSTEMTIME},
    Graphics::Gdi::*,
    System::SystemInformation::GetLocalTime,
};

pub fn name(page: u8) -> &'static str {
    match page {
        0 => "所有页面",
        2 => "工作桌面",
        3 => "休闲桌面",
        _ => "我的桌面",
    }
}
impl Config {
    pub fn tile(&self) -> [i32; 2] {
        self.tiles[self.workspace.clamp(1, 3) as usize - 1]
    }
}
fn rect(f: &Fence) -> RECT {
    RECT { left: f.x, top: f.y, right: f.x + f.w, bottom: f.y + f.h }
}
fn bounds(r: RECT) -> [i32; 4] {
    [r.left, r.top, r.right - r.left, r.bottom - r.top]
}
fn shared(a: u8, b: u8) -> bool {
    a == 0 || b == 0 || a == b
}
fn free(c: &Config, f: &Fence, r: RECT, gap: i32) -> (i32, i32) {
    let others = c
        .fences
        .iter()
        .filter(|x| x.id != f.id && shared(x.workspace, f.workspace) && (x.workspace == 0 || f.workspace == 0 || x.tile == f.tile))
        .map(|x| [x.x, x.y, x.w, x.h])
        .collect::<Vec<_>>();
    if others.iter().all(|[x, y, w, h]| f.x + f.w <= *x || f.y + f.h <= *y || f.x >= x + w || f.y >= y + h) {
        return (f.x, f.y);
    }
    beside(f, bounds(r), gap, &others)
}
pub fn avoid(h: HWND) {
    let Some((id, pos)) = with(|a| {
        if !a.cfg.avoid_overlap {
            return None;
        }
        let f = a.fence_of(h)?.clone();
        if f.group.is_some() || f.locked || f.vertical || f.rolled {
            return None;
        }
        let pos = free(&a.cfg, &f, work_area(&rect(&f)), scale(h, 10));
        (pos != (f.x, f.y)).then_some((f.id, pos))
    })
    .flatten() else {
        return;
    };
    change(|c| {
        if let Some(f) = c.fence_mut(id) {
            (f.x, f.y) = pos;
        }
    });
    fence::restyle_one(Some(id));
}
fn create(c: &mut Config, kind: u8, r: RECT, dpi: i32, taken: &[u64]) {
    let s = |n| n * dpi / 96;
    let names = ["时钟", "月历", "待办清单", "便笺", "其他项目"];
    let id = c.next_id(taken);
    let label = names[(kind - 40) as usize];
    let mut f = Fence::new(
        id,
        label,
        (
            r.left + s(24),
            r.top + s(24),
            s(336),
            s(match kind {
                40 => 166,
                41 => 310,
                _ => 240,
            }),
        ),
        c.look.clone(),
    );
    f.workspace = c.workspace;
    f.tile = c.tile();
    if kind != 44 {
        f.tabs[0] = Tab::note(id, label);
        if kind <= 41 {
            f.tabs[0].widget = kind - 39;
        }
        if kind == 42 {
            f.tabs[0].note = Some("[ ] 第一项任务\n[ ] 第二项任务".into());
        }
        f.set(Field::AutoHeight, |l| l.auto_height = false);
    } else {
        f.tabs[0].kinds.push(Kind::Other);
    }
    (f.x, f.y) = free(c, &f, r, s(12));
    c.fences.push(f);
}
fn arrange(c: &mut Config, r: RECT, cmd: u8, g: i32) {
    let page = c.workspace;
    let tile = c.tile();
    let targets: Vec<_> =
        c.fences.iter_mut().filter(|f| f.workspace == page && f.tile == tile && !f.locked && !f.vertical && f.group.is_none()).collect();
    if targets.is_empty() {
        return;
    }
    let n = targets.len() as i32;
    let [x, y, w, h] = bounds(r);
    let cols = match cmd {
        21 => ((n as f64 * w as f64 / h.max(1) as f64).sqrt().ceil() as i32).clamp(1, n),
        _ => 1,
    };
    let rows = (n + cols - 1) / cols;
    let cw = if cmd == 21 { (w - g) / cols - g } else { (w / 4).max(260).min(w - 2 * g) };
    let ch = (h - g) / rows - g;
    if cw < 120 || ch < 80 {
        return;
    }
    for (i, f) in targets.into_iter().enumerate() {
        let i = i as i32;
        f.x = if cmd == 20 { x + w - g - cw } else { x + g + i % cols * (cw + g) };
        f.y = y + g + i / cols * (ch + g);
        f.w = cw;
        f.h = ch;
        f.set(Field::AutoHeight, |l| l.auto_height = false);
    }
}
pub fn execute(h: HWND, cmd: u8, i: usize) {
    let id = with(|a| a.cfg.fences.get(i).map(|f| f.id)).flatten();
    let r = work_area(&window_rect(h));
    match cmd {
        10..=12 => {
            fence::commit_edits();
            fence::save_notes();
            change(|c| c.workspace = cmd - 9);
            visibility::reveal();
            visibility::desks::apply();
        }
        13..=16 => {
            change(|c| {
                let tile = c.tiles[cmd.saturating_sub(14) as usize];
                if let Some(f) = id.and_then(|id| c.fence_mut(id)) {
                    f.workspace = cmd - 13;
                    f.tile = tile;
                }
            });
            visibility::desks::apply();
        }
        17 => {
            change(|c| {
                if let Some(f) = id.and_then(|id| c.fence_mut(id)) {
                    f.locked ^= true;
                }
            });
        }
        18 => change(|c| c.avoid_overlap ^= true),
        19 => {
            let screens = app::screens::current();
            if screens.len() < 2 {
                return;
            }
            change(|c| {
                if let Some(f) = id.and_then(|id| c.fence_mut(id)).filter(|f| !f.locked) {
                    let idx = screens
                        .iter()
                        .position(|s| {
                            let [x, y, r, b] = s.full;
                            (x..r).contains(&f.x) && (y..b).contains(&f.y)
                        })
                        .unwrap_or(0);
                    let [x, y, r, b] = screens[(idx + 1) % screens.len()].work;
                    (f.x, f.y) = (x + 16, y + 16);
                    f.w = f.w.min(r - x - 32).max(120);
                    f.h = f.h.min(b - y - 32).max(80);
                }
            });
            fence::restyle_one(id);
        }
        20..=22 => {
            change(|c| arrange(c, r, cmd, scale(h, 14)));
            fence::restyle_all();
        }
        23 => {
            crate::backup::export(h);
        }
        24 => crate::backup::import(h),
        25 => crate::settings::open(),
        26 => {
            change(|c| c.snapshot(format!("{} · {}", name(c.workspace), stamp(false))));
        }
        27 => {
            change(|c| {
                if let Some(i) = c.snapshots.len().checked_sub(1) {
                    c.restore(i);
                }
            });
            app::reopen();
        }
        30..=39 | 46..=49 => {
            if id.is_none() && cmd != 38 {
                return;
            }
            change(|c| match cmd {
                38 => c.blur_level = (c.blur_level + 1) % 4,
                39 => c.reset_look(id),
                _ => {
                    if let Some(id) = id {
                        c.restyle(id, |l| match cmd {
                            30 => l.alpha = l.alpha.saturating_sub(16).max(16),
                            31 => l.alpha = l.alpha.saturating_add(16),
                            32 | 33 => l.icon = crate::domain::icons::step(l.icon, cmd == 33),
                            34 => {
                                l.corner = Corner::ALL[(Corner::ALL.iter().position(|v| *v == l.corner).unwrap_or(0) + 1) % 6];
                                l.corners = None;
                            }
                            35 => l.glass ^= true,
                            36 => l.wallpaper ^= true,
                            37 => l.borderless ^= true,
                            46 => l.labels ^= true,
                            47 => l.bar_hover ^= true,
                            48 => l.chameleon ^= true,
                            49 => l.auto_height ^= true,
                            _ => {}
                        });
                    }
                }
            });
            if cmd == 38 {
                fence::wallpaper_changed();
            } else {
                fence::restyle_one(id);
            }
        }
        40..=44 => {
            let taken = crate::store::dir_ids();
            if cmd == 44 && with(|a| a.cfg.rule_target(Kind::Other).is_some()) == Some(true) {
                crate::trial::notice("已指定其他项目的目标分区。", false);
                return;
            }
            change(|c| create(c, cmd, r, scale(h, 96), &taken));
            app::rebuild();
        }
        45 => app::new_portal(h),
        50..=56 => {
            fence::save_notes();
            fence::commit_edits();
            change(|c| {
                let k = c.workspace.clamp(1, 3) as usize - 1;
                match cmd {
                    50..=53 => {
                        let coord = &mut c.tiles[k][(cmd - 50) as usize / 2];
                        *coord = coord.saturating_add(if cmd % 2 == 0 { -1 } else { 1 });
                    }
                    54 => c.tiles[k] = [0; 2],
                    55 => {
                        if let Some(f) = c.fences.get(i).filter(|f| f.workspace > 0) {
                            c.workspace = f.workspace;
                            c.tiles[f.workspace.clamp(1, 3) as usize - 1] = f.tile;
                        }
                    }
                    56 => {
                        if let Some(f) = c.fences.get_mut(i) {
                            f.workspace = c.workspace;
                            f.tile = c.tiles[k];
                        }
                    }
                    _ => {}
                }
            });
            visibility::reveal();
            visibility::desks::apply();
        }
        57 => {
            if let Some(id) = id {
                crate::settings::customize(id);
            }
        }
        58 => {
            if let Some(id) = id {
                change(|c| {
                    if let Some(f) = c.fence(id) {
                        c.look = f.look.clone();
                        c.inherit();
                    }
                });
                fence::restyle_all();
            }
        }
        60 => {
            let Some(path) = crate::shell::pick::folder(h) else { return };
            let taken = crate::store::dir_ids();
            change(|c| {
                create(c, 43, r, scale(h, 96), &taken);
                let t = &mut c.fences.last_mut().unwrap().tabs[0];
                t.title = "照片".into();
                t.album = Some(path);
                t.widget = 3;
            });
            app::rebuild();
        }
        59 => fill_rules(r, scale(h, 96)),
        _ => {}
    }
}
fn fill_rules(r: RECT, dpi: i32) {
    let taken = crate::store::dir_ids();
    let mut base = Config::default();
    crate::trial::starter(&mut base, r.right, r.top, r.right - r.left, r.bottom - r.top);
    let mut added = false;
    change(|c| {
        for mut f in base.fences {
            f.tabs[0].kinds.retain(|k| c.rule_target(*k).is_none());
            if f.tabs[0].kinds.is_empty() {
                continue;
            }
            let id = c.next_id(&taken);
            f.id = id;
            f.tabs[0].id = id;
            f.workspace = c.workspace;
            f.tile = c.tile();
            f.look = c.look.clone();
            (f.x, f.y) = free(c, &f, r, 12 * dpi / 96);
            c.fences.push(f);
            added = true;
        }
    });
    if added {
        app::rebuild();
    } else {
        crate::trial::notice("常用分类均已有目标分区。", false);
    }
}
pub fn update_clock() {
    let now = unsafe { GetLocalTime() };
    thread_local! {static MIN:std::cell::Cell<u16>=const{std::cell::Cell::new(99)};}
    if MIN.replace(now.wMinute) == now.wMinute {
        return;
    }
    if let Some(list) =
        with(|a| a.views.iter().filter(|v| a.cfg.fence(v.id).is_some_and(|f| f.active().widget != 0)).map(|v| v.hwnd).collect::<Vec<_>>())
    {
        for h in list {
            photo(h);
            fence::render(h);
        }
    }
}

pub const PHOTO: u32 = 0x8000 + 190;
pub fn photo(h: HWND) {
    let Some((id, dir)) = with(|a| {
        let t = a.fence_of(h)?.active();
        if t.widget != 3 {
            return None;
        };
        Some((t.id, t.album.clone()?))
    })
    .flatten() else {
        return;
    };
    let hwnd = h.0 as isize;
    let _ = std::thread::Builder::new().spawn(move || {
        use windows::Win32::System::Ole::{OleInitialize, OleUninitialize};
        if unsafe { OleInitialize(None) }.is_err() {
            return;
        }
        let mut files: Vec<_> = std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                matches!(
                    p.extension().and_then(|v| v.to_str()).unwrap_or("").to_ascii_lowercase().as_str(),
                    "jpg" | "jpeg" | "png" | "webp" | "bmp"
                )
            })
            .take(2048)
            .collect();
        files.sort();
        let minute = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs() / 60;
        let pic = files.get(minute as usize % files.len().max(1)).and_then(|p| crate::shell::thumb::thumbnail(p, 512));
        unsafe {
            OleUninitialize();
        }
        crate::mail::post(HWND(hwnd as _), PHOTO, (id, pic));
    });
}
fn month(t: SYSTEMTIME) -> (i32, i32) {
    let y = t.wYear;
    let days = match t.wMonth {
        2 if y % 4 == 0 && (y % 100 != 0 || y % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    ((t.wDayOfWeek as i32 - t.wDay as i32).rem_euclid(7), days)
}
pub fn widget(frame: &mut crate::layered::Frame, kind: u8, (x, y, r, b): (i32, i32, i32, i32), fonts: [HFONT; 3], fg: u32) {
    let t = unsafe { GetLocalTime() };
    let (w, h) = (r - x, b - y);
    if w < 80 || h < 32 {
        return;
    }
    let days = ["一", "二", "三", "四", "五", "六", "日"];
    let label = |font, txt: &str, l, top, rr, bot| {
        frame.text(font, txt, RECT { left: l, top, right: rr, bottom: bot }, DT_CENTER | DT_VCENTER | DT_SINGLELINE)
    };
    if kind == 3 {
        label(fonts[1], "等待照片预览", x, y, r, b);
    } else if kind == 1 {
        label(fonts[0], &format!("{:02}:{:02}", t.wHour, t.wMinute), x, y, r, y + h * 2 / 3);
        label(fonts[1], &format!("{} 月 {} 日   星期{}", t.wMonth, t.wDay, days[(t.wDayOfWeek as usize + 6) % 7]), x, y + h * 2 / 3, r, b);
    } else {
        let (offset, n) = month(t);
        label(fonts[2], &format!("{} 年 {} 月", t.wYear, t.wMonth), x, y, r, y + h / 7);
        let row = h * 6 / 49;
        for j in 0..7 {
            label(fonts[1], days[j as usize], x + j * w / 7, y + h / 7, x + (j + 1) * w / 7, y + h / 7 + row);
        }
        for d in 1..=n {
            let i = offset + d - 1;
            let top = y + h / 7 + (1 + i / 7) * row;
            label(
                if d == t.wDay as i32 { fonts[2] } else { fonts[1] },
                &d.to_string(),
                x + i % 7 * w / 7,
                top,
                x + (i % 7 + 1) * w / 7,
                top + row,
            );
        }
    }
    frame.flush();
    frame.text_layers_with(fg, (0, 0), 1, (y, b));
    if kind == 2 {
        let i = month(t).0 + t.wDay as i32 - 1;
        let row = h * 6 / 49;
        let top = y + h / 7 + (1 + i / 7) * row;
        frame.canvas().rrect(
            (x + i % 7 * w / 7 + 3, top, x + (i % 7 + 1) * w / 7 - 3, top + row),
            7.,
            crate::render::flat(crate::render::premul(fg, 55)),
            (y, b),
            false,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn calendar() {
        let mut t = SYSTEMTIME { wYear: 2024, wMonth: 2, wDay: 29, wDayOfWeek: 4, ..Default::default() };
        assert_eq!(month(t), (3, 29));
        t.wYear = 2100;
        assert_eq!(month(t).1, 28);
    }
    #[test]
    fn workspace_roundtrip() {
        let mut c = Config::default();
        c.workspace = 2;
        c.tiles[1] = [-4, 6];
        let r = RECT { left: 0, top: 0, right: 1920, bottom: 1080 };
        for k in 40..=43 {
            create(&mut c, k, r, 96, &[]);
        }
        c.fences[0].locked = true;
        let before = c.fences[0].clone();
        arrange(&mut c, r, 21, 14);
        assert_eq!(c.fences[0], before);
        let c = Config::parse(&serde_json::to_vec(&c).unwrap()).unwrap().sanitized();
        assert_eq!(c.tile(), [-4, 6]);
        assert!(c.fences.iter().all(|f| f.workspace == 2 && f.tile == c.tile()));
        assert_eq!(c.fences[1].active().widget, 2);
    }
}
