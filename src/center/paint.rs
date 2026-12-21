use super::{Action, PAGE, State, WIDTH, seascape};
use crate::{
    app::App,
    domain::{Fence, Kind, anim},
    layered::{Frame, glyph as g},
    render::{fade, flat, over},
    seaside, visibility,
};
use windows::Win32::{Foundation::RECT, Graphics::Gdi::*};

type Box2 = (i32, i32, i32, i32);

// This panel uses RGB literals throughout. Colors are converted at the drawing boundary.
struct Palette {
    bg: u32,
    card: u32,
    ink: u32,
    sub: u32,
    line: u32,
    active: u32,
    accent: u32,
    track: u32,
    soft: u32,
}
const DARK: Palette = Palette {
    bg: 0x101920,
    card: 0x192630,
    ink: 0xf0f6fb,
    sub: 0xacc1d1,
    line: 0x2a3b48,
    active: 0x214858,
    accent: 0x78dddf,
    track: 0x425462,
    soft: 0x223441,
};
const LIGHT: Palette = Palette {
    bg: 0xeff5f8,
    card: 0xffffff,
    ink: 0x183441,
    sub: 0x556f7c,
    line: 0xdde8ed,
    active: 0xdaf4f3,
    accent: 0x036c76,
    track: 0xadc1cc,
    soft: 0xf1f6f8,
};

struct Painter<'a> {
    fr: &'a mut Frame,
    a: &'a mut App,
    state: &'a mut State,
    p: &'static Palette,
    text_regions: Vec<(RECT, u32)>,
    light: bool,
}

fn inset((l, t, r, b): Box2, k: i32) -> Box2 {
    (l + k, t + k, r - k, b - k)
}
fn rgb(c: u32) -> u32 {
    0xff000000 | c
}

impl Painter<'_> {
    fn s(&self, v: i32) -> i32 {
        (v * self.fr.w + WIDTH / 2) / WIDTH
    }
    fn px(&self, (l, t, r, b): Box2) -> Box2 {
        (self.s(l), self.s(t), self.s(r), self.s(b))
    }
    fn rect(&self, b: Box2) -> RECT {
        let (left, top, right, bottom) = self.px(b);
        RECT { left, top, right, bottom }
    }
    fn shape(&mut self, b: Box2, r: i32, col: u32, stroke: bool) {
        let (b, r, ht) = (self.px(b), self.s(r) as f32, self.fr.h);
        self.fr.canvas().rrect(b, r, flat(rgb(col)), (0, ht), stroke);
    }
    fn fill(&mut self, b: Box2, r: i32, col: u32) {
        self.shape(b, r, col, false);
    }
    fn coast(&mut self, b: Box2, r: i32, i: usize, wide: bool) {
        let (b, r) = (self.px(b), self.s(r));
        seascape::draw(&mut self.fr.canvas(), b, r, i, wide);
    }
    fn text(&mut self, b: Box2, label: &str, size: i32, weight: u32, col: u32, align: DRAW_TEXT_FORMAT) {
        let font =
            if weight == 0 { self.a.icon_font(self.s(size)) } else { self.a.typeface("Microsoft YaHei UI", self.s(size), weight, 0) };
        let rect = self.rect(b);
        self.fr.text(font, label, rect, DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | align);
        self.text_regions.push((rect, rgb(col)));
    }
    fn glyph(&mut self, b: Box2, ch: char, px: i32, col: u32) {
        self.text(b, &ch.to_string(), px, 0, col, DT_CENTER);
    }
    fn finish(&mut self) {
        self.fr.flush();
        let (w, h) = (self.fr.w, self.fr.h);
        let (dst, mask) = (self.fr.canvas.px(), self.fr.mask.px());
        for (r, fg) in self.text_regions.drain(..) {
            for y in r.top.max(0)..r.bottom.min(h) {
                for x in r.left.max(0)..r.right.min(w) {
                    let i = (y * w + x) as usize;
                    let k = mask[i] & 255;
                    if k > 0 {
                        dst[i] = over(dst[i], fade(fg, k));
                        mask[i] = 0;
                    }
                }
            }
        }
        if let Some(focus) = self.state.focus {
            if let Some((_, r)) = self.state.hits.iter().find(|(act, _)| *act == focus) {
                let rect = (r.left - 1, r.top - 1, r.right + 1, r.bottom + 1);
                let rad = self.s(8) as f32;
                self.fr.canvas().rrect(rect, rad, flat(rgb(self.p.accent)), (0, h), true);
            } else {
                self.state.focus = None;
            }
        }
    }
    fn hit(&mut self, b: Box2, act: Action) -> bool {
        self.state.hits.push((act, self.rect(b)));
        self.state.hot == Some(act)
    }
    fn button(&mut self, b: Box2, act: Action, txt: &str) {
        let p = self.p;
        let hot = self.hit(b, act);
        self.fill(b, 9, if hot || self.state.down == Some(act) { p.active } else { p.soft });
        self.text(b, txt, 13, 500, if hot { p.accent } else { p.ink }, DT_CENTER);
    }
    fn icon_button(&mut self, b: Box2, act: Action, icon: char) {
        let hot = self.hit(b, act);
        if hot {
            self.fill(b, 8, if act == Action::Close { 0xd23d4d } else { self.p.active });
        }
        self.glyph(
            b,
            icon,
            15,
            match (hot, act) {
                (true, Action::Close) => 0xffffff,
                (true, _) => self.p.accent,
                _ => self.p.sub,
            },
        );
    }

    fn top(&mut self) {
        let p = self.p;
        let w = self.fr.w;
        let h = self.fr.h;
        let rad = self.s(18) as f32;
        self.fr.canvas().rrect((0, 0, w, h), rad, flat(rgb(p.bg)), (0, h), false);
        self.fr.canvas().rrect((0, 0, w, h), rad, flat(rgb(p.line)), (0, h), true);
        let logo = include_bytes!("../../assets/mark.bgra");
        let (x, y, size, w) = (self.s(19), self.s(9), self.s(42), self.fr.w);
        let dst = self.fr.canvas.px();
        for j in 0..size {
            for i in 0..size {
                let k = ((j * 96 / size * 96 + i * 96 / size) * 4) as usize;
                let idx = ((y + j) * w + x + i) as usize;
                dst[idx] = over(dst[idx], u32::from_le_bytes(logo[k..k + 4].try_into().unwrap()));
            }
        }
        self.text((63, 10, 141, 50), "Tidlune", 18, 700, p.ink, DT_LEFT);
        self.text((146, 13, 184, 49), "4.1", 13, 500, p.sub, DT_LEFT);
        for (i, name) in ["桌面总览", "工作空间", "外观组件", "自由画布"].iter().enumerate() {
            let x = 187 + i as i32 * 94;
            let b = (x, 12, x + 91, 48);
            let active = self.state.mode == i as u8;
            if self.hit(b, Action::Mode(i as u8)) || active {
                self.fill(b, 10, p.active);
            }
            self.text(b, name, 14, if active { 700 } else { 400 }, if active { p.accent } else { p.sub }, DT_CENTER);
        }
        self.icon_button((570, 13, 605, 47), Action::Search, g::SEARCH);
        let b = (615, 13, 709, 47);
        let hot = self.hit(b, Action::Advanced);
        if hot {
            self.fill(b, 9, p.active);
        }
        self.glyph((619, 13, 645, 47), g::SETTINGS, 15, p.sub);
        self.text((649, 13, 707, 47), "高级设置", 13, 500, p.ink, DT_LEFT);
        self.icon_button((724, 13, 758, 47), Action::Close, g::CLOSE);
        let cfg = &self.a.cfg;
        let n: usize = cfg.fences.iter().flat_map(|f| &f.tabs).map(|t| t.pins.len()).sum();
        let info = format!("{} 个分区    ·    {} 个固定项目", cfg.fences.len(), n);
        self.coast((22, 60, 758, 174), 15, cfg.seaside, true);
        self.text((46, 78, 329, 120), crate::studio::name(self.a.cfg.workspace), 25, 700, 0xffffff, DT_LEFT);
        self.text((47, 120, 339, 151), &info, 14, 400, 0xe6f5ff, DT_LEFT);
        let b = (606, 97, 734, 137);
        let hot = self.hit(b, Action::Sort);
        self.fill(b, 12, if hot { 0xd5fffb } else { 0xffffff });
        self.glyph((619, 97, 649, 137), g::SORT, 16, 0x164459);
        self.text((652, 97, 729, 137), "预览整理", 15, 600, 0x164459, DT_LEFT);
    }

    fn left(&mut self) {
        use Action::*;
        let p = self.p;
        self.fill((22, 192, 400, 550), 15, p.card);
        self.text((42, 202, 145, 243), "分区管理", 17, 700, p.ink, DT_LEFT);
        let n = self.a.cfg.fences.len();
        let pages = n.div_ceil(PAGE);
        let page = self.state.page.min(pages.saturating_sub(1));
        self.state.page = page;
        if pages > 1 {
            if page > 0 {
                self.icon_button((154, 207, 186, 239), Turn(false), g::CHEVRON_LEFT);
            }
            self.text((188, 205, 249, 241), &format!("{} / {pages}", page + 1), 13, 400, p.sub, DT_CENTER);
            if page + 1 < pages {
                self.icon_button((251, 207, 283, 239), Turn(true), g::CHEVRON_RIGHT);
            }
        }
        let hot = self.hit((303, 205, 383, 241), New);
        if hot {
            self.fill((303, 205, 383, 241), 8, p.active);
        }
        self.glyph((310, 205, 335, 241), g::ADD, 13, p.accent);
        self.text((340, 205, 380, 241), "新建", 14, 600, p.accent, DT_LEFT);
        if n == 0 {
            self.glyph((84, 293, 339, 340), g::LAYERS, 28, p.sub);
            self.text((36, 341, 386, 378), "点击右上角的「新建」添加分区", 14, 400, p.sub, DT_CENTER);
        }
        let privacy = self.a.cfg.privacy;
        for i in 0..PAGE {
            let Some(f) = self.a.cfg.fences.get(page * PAGE + i) else { break };
            let id = f.id;
            let rolled = f.rolled;
            let title = if privacy.on && privacy.titles { "•••".into() } else { f.active().title.clone() };
            let (ic, col) = category(f, self.light, privacy.on && (privacy.titles || privacy.icons));
            let status = if f.active().note.is_some() {
                "便笺".to_string()
            } else if f.active().portal.is_some() {
                "映射".to_string()
            } else if f.tabs.len() > 1 {
                format!("{} 页", f.tabs.len())
            } else {
                format!(
                    "{} 项",
                    self.a
                        .views
                        .iter()
                        .find(|v| v.id == id)
                        .map_or_else(|| f.active().pins.len(), |v| v.all().iter().filter(|it| it.icon >= 0).count())
                )
            };
            let y = 246 + 56 * i as i32;
            let b = (34, y, 278, y + 50);
            let hot = self.hit(b, Customize(id));
            if hot {
                self.fill(b, 10, p.soft);
            }
            self.fill((42, y + 7, 78, y + 43), 11, if self.light { 0xf0f6fa } else { 0x243744 });
            self.glyph((42, y + 7, 78, y + 43), ic, 18, col);
            self.text((91, y, 211, y + 50), &title, 15, 500, if hot { p.accent } else { p.ink }, DT_LEFT);
            if hot {
                self.glyph((235, y, 269, y + 50), g::SETTINGS, 16, p.accent);
            } else {
                self.text((215, y, 268, y + 50), &status, 13, 400, p.sub, DT_RIGHT);
            }
            self.button((294, y + 8, 380, y + 42), Fold(id), if rolled { "展开" } else { "收起" });
        }
        self.fill((42, 477, 380, 478), 0, p.line);
        self.button((42, 493, 148, 530), All(true), "全部收起");
        self.button((158, 493, 264, 530), All(false), "全部展开");
        self.button((274, 493, 380, 530), Hide, if visibility::hidden() { "显示分区" } else { "隐藏分区" });
    }

    fn toggle(&mut self, top: i32, act: Action, label: &str, on: bool) {
        let p = self.p;
        let hot = self.hit((428, top, 746, top + 39), act);
        if hot {
            self.fill((428, top, 746, top + 39), 8, p.soft);
        }
        self.text((438, top, 683, top + 39), label, 14, 400, p.ink, DT_LEFT);
        self.fill((701, top + 9, 738, top + 30), 11, if on { p.accent } else { p.track });
        let l = if on { 720 } else { 704 };
        self.fill((l, top + 12, l + 15, top + 27), 8, if on && !self.light { 0x143639 } else { 0xffffff });
    }

    fn right(&mut self) {
        use Action::*;
        let p = self.p;
        self.fill((416, 192, 758, 550), 15, p.card);
        self.text((437, 202, 570, 243), "玻璃主题", 17, 700, p.ink, DT_LEFT);
        if self.a.cfg.before_seaside.is_some() {
            let hot = self.hit((633, 204, 746, 240), Theme(0));
            self.text((638, 204, 738, 240), "恢复原外观", 13, 500, if hot { p.ink } else { p.accent }, DT_RIGHT);
        }
        for (i, (name, ..)) in seaside::STYLES.iter().enumerate() {
            let x = 434 + 78 * i as i32;
            let b = (x, 245, x + 70, 322);
            let selected = self.a.cfg.seaside == i + 1;
            let hot = self.hit(b, Theme(i + 1));
            if selected || hot {
                self.fill(b, 10, p.active);
            }
            self.coast(inset((x, 245, x + 70, 297), 4), 7, i + 1, false);
            self.text(
                (x, 293, x + 70, 321),
                name,
                13,
                if selected { 700 } else { 400 },
                if selected { p.accent } else { p.ink },
                DT_CENTER,
            );
            if selected {
                self.shape(b, 10, p.accent, true);
                self.fill((x + 7, 253, x + 25, 271), 9, 0xffffff);
                self.glyph((x + 7, 253, x + 25, 271), g::CHECK, 11, 0x056571);
            }
        }
        let ms = self.a.cfg.roll_ms;
        self.text((438, 330, 601, 362), "展开与收起速度", 14, 500, p.ink, DT_LEFT);
        self.text((605, 330, 738, 362), &if ms == 0 { "无动画".into() } else { format!("{ms} 毫秒") }, 13, 400, p.sub, DT_RIGHT);
        self.fill((436, 364, 738, 401), 9, p.soft);
        for (i, speed) in anim::SPEEDS.into_iter().enumerate() {
            let x = 437 + 60 * i as i32;
            let b = (x, 365, x + 60, 400);
            let selected = ms == speed;
            let hot = self.hit(b, Speed(speed));
            if selected || hot {
                self.fill(inset(b, 2), 7, if selected { p.active } else { p.line });
            }
            self.text(
                b,
                ["关闭", "很快", "轻快", "标准", "舒缓"][i],
                13,
                if selected { 700 } else { 400 },
                if selected { p.accent } else { p.sub },
                DT_CENTER,
            );
        }
        self.fill((437, 413, 738, 414), 0, p.line);
        self.toggle(420, Lift, "悬停图标上浮", !self.a.cfg.no_lift);
        self.toggle(459, Header, "标题栏箭头与计数", !self.a.cfg.simple_headers);
        self.toggle(498, Auto, "自动整理新增图标", self.a.cfg.auto_sort);
    }
}

fn category(f: &Fence, light: bool, masked: bool) -> (char, u32) {
    let tab = f.active();
    let (icon, d, l) = match tab.kinds.first() {
        _ if masked => (g::LOCK, 0xc2d0dd, 0x4c6576),
        _ if tab.note.is_some() => (g::NOTE, 0xffce7c, 0x976006),
        _ if tab.portal.is_some() => (g::PORTAL, 0xa6cfed, 0x247288),
        Some(Kind::Apps | Kind::Games) => (g::PC, 0x83cdff, 0x2873c6),
        Some(Kind::Archives | Kind::Documents) => (g::NOTE, 0x7ddfc6, 0x098264),
        Some(Kind::Images | Kind::Videos | Kind::Music) => (g::IMAGE, 0xe1b3fa, 0x8b50b9),
        Some(Kind::Folders) => (g::FOLDER, 0xffcf7b, 0xab640b),
        _ => (g::LAYERS, 0x80dcdd, 0x047581),
    };
    (icon, if light { l } else { d })
}

pub(super) fn draw(fr: &mut Frame, a: &mut App, state: &mut State, light: bool) {
    state.hits.clear();
    let mut painter = Painter { fr, a, state, p: if light { &LIGHT } else { &DARK }, text_regions: vec![], light };
    if painter.state.review.is_some() {
        painter.preview();
    } else {
        painter.top();
        if painter.state.mode == 0 {
            painter.left();
            painter.right();
        } else {
            painter.studio();
        }
    }
    painter.finish();
}

impl Painter<'_> {
    fn preview(&mut self) {
        use super::review::ROWS;
        use Action::*;
        let Some(r) = self.state.review.as_ref() else {
            return;
        };
        let (loading, done, msg, page) = (r.loading, r.done, r.message.clone(), r.page);
        let selected = r.plan.as_ref().map_or(0, |p| p.count());
        let (n, fixed, unmatched) = r.plan.as_ref().map_or((0, 0, 0), |p| (p.items.len(), p.fixed, p.unmatched));
        let items: Vec<_> = r
            .plan
            .as_ref()
            .into_iter()
            .flat_map(|p| p.items.iter().enumerate())
            .skip(page * ROWS)
            .take(ROWS)
            .map(|(i, x)| (i, x.name.clone(), x.title.clone(), x.checked))
            .collect();
        let p = self.p;
        let (w, h, rad) = (self.fr.w, self.fr.h, self.s(18) as f32);
        self.fr.canvas().rrect((0, 0, w, h), rad, flat(rgb(p.bg)), (0, h), false);
        self.fr.canvas().rrect((0, 0, w, h), rad, flat(rgb(p.line)), (0, h), true);
        self.icon_button((19, 13, 53, 47), Back, g::CHEVRON_LEFT);
        self.text((64, 10, 243, 50), "整理预览", 18, 700, p.ink, DT_LEFT);
        self.icon_button((724, 13, 758, 47), Close, g::CLOSE);
        if !loading {
            self.button((606, 13, 704, 47), Rescan, "重新扫描");
        }
        self.fill((22, 62, 758, 489), 16, p.card);
        if loading || n == 0 {
            self.coast((294, 142, 486, 215), 13, self.a.cfg.seaside, false);
            let title = match (loading, done, msg.is_some()) {
                (true, _, _) if selected > 0 => "正在复核所选项目…",
                (true, _, _) => "正在读取桌面…",
                (_, true, _) => "整理完成",
                (_, _, true) => "未执行整理",
                _ if unmatched > 0 => "暂无符合规则的新项目",
                _ => "桌面已经整理好了",
            };
            self.text((45, 238, 735, 277), title, 21, 700, p.ink, DT_CENTER);
            let info = msg.unwrap_or_else(|| {
                if loading {
                    "可以随时返回，文件不会被移动。".into()
                } else {
                    format!("已固定 {fixed} 项    ·    未匹配 {unmatched} 项    ·    未改动桌面")
                }
            });
            self.text((35, 282, 745, 320), &info, 15, 400, p.sub, DT_CENTER);
            self.button((316, 351, 464, 394), Back, "返回控制中心");
            if done {
                self.text((33, 503, 745, 548), "需要撤销时，返回控制中心按 Ctrl + Z。", 14, 400, p.sub, DT_CENTER);
            }
            return;
        }
        let privacy = self.a.cfg.privacy;
        let all = n == selected;
        let pages = n.div_ceil(ROWS);
        self.button((38, 77, 130, 110), CheckAll, if all { "取消全选" } else { "全选" });
        self.text(
            (146, 75, 575, 112),
            &format!("已选 {selected} / {n} 项    ·    已固定 {fixed} 项    ·    未匹配 {unmatched} 项"),
            14,
            400,
            p.ink,
            DT_LEFT,
        );
        if page > 0 {
            self.icon_button((603, 77, 636, 110), Turn(false), g::CHEVRON_LEFT);
        }
        self.text((637, 77, 704, 110), &format!("{} / {pages}", page + 1), 13, 500, p.sub, DT_CENTER);
        if page + 1 < pages {
            self.icon_button((705, 77, 738, 110), Turn(true), g::CHEVRON_RIGHT);
        }
        self.text((80, 119, 410, 152), "桌面项目", 13, 500, p.sub, DT_LEFT);
        self.text((515, 119, 738, 152), "目标分区", 13, 500, p.sub, DT_LEFT);
        self.fill((40, 152, 740, 153), 0, p.line);
        for (idx, name, title, on) in items {
            let y = 158 + (idx % ROWS) as i32 * 46;
            let b = (36, y, 744, y + 44);
            let hot = self.hit(b, Check(idx));
            if hot {
                self.fill(b, 9, p.soft);
            }
            let check = (48, y + 13, 66, y + 31);
            if on {
                self.fill(check, 5, p.accent);
                self.glyph(check, g::CHECK, 12, if self.light { 0xffffff } else { 0x103b40 });
            } else {
                self.shape(check, 5, p.sub, true);
            }
            let text = if privacy.on && privacy.names { format!("项目 {}", idx + 1) } else { name };
            let group = if privacy.on && privacy.titles { "•••" } else { &title };
            self.text((80, y, 446, y + 44), &text, 14, 400, if on { p.ink } else { p.sub }, DT_LEFT);
            self.glyph((459, y, 492, y + 44), g::CHEVRON_RIGHT, 12, p.sub);
            self.text((515, y, 730, y + 44), group, 14, 500, if on { p.accent } else { p.sub }, DT_LEFT);
        }
        let help = if self.a.cfg.auto_sort {
            "预览时暂停自动整理。只固定勾选项，文件保留在原处。"
        } else {
            "只固定勾选项，文件保留在原位置。"
        };
        self.text((30, 503, 479, 549), help, 14, 400, p.sub, DT_LEFT);
        self.button((498, 505, 592, 547), Back, "取消");
        let b = (606, 505, 758, 547);
        let enabled = selected > 0;
        let hot = enabled && self.hit(b, Confirm);
        self.fill(
            b,
            11,
            if !enabled {
                p.soft
            } else if hot {
                if self.light { 0x005963 } else { 0x9df6ef }
            } else {
                p.accent
            },
        );
        self.text(
            b,
            &format!("确认整理 {selected} 项"),
            15,
            600,
            if !enabled {
                p.sub
            } else if self.light {
                0xffffff
            } else {
                0x12343c
            },
            DT_CENTER,
        );
    }
}
impl Painter<'_> {
    fn studio(&mut self) {
        use Action::Studio;
        let p = self.p;
        let mode = self.state.mode;
        let n = self.a.cfg.fences.len();
        let i = self.state.selected.min(n.saturating_sub(1));
        self.state.selected = i;
        let page = self.a.cfg.workspace;
        let f = self.a.cfg.fences.get(i).cloned();
        let title = if self.a.cfg.privacy.on && self.a.cfg.privacy.titles {
            "•••".into()
        } else {
            f.as_ref().map_or("暂无分区".into(), |f| f.active().title.clone())
        };
        self.fill((22, 190, 394, 550), 16, p.card);
        self.fill((408, 190, 758, 550), 16, p.card);
        self.text(
            (42, 201, 260, 240),
            if mode == 1 {
                "切换桌面"
            } else if mode == 3 {
                "画布导航"
            } else {
                "添加组件"
            },
            17,
            700,
            p.ink,
            DT_LEFT,
        );
        self.text((428, 201, 650, 240), "当前分区", 17, 700, p.ink, DT_LEFT);
        if n > 0 {
            self.icon_button((425, 244, 458, 278), Studio(1), g::CHEVRON_LEFT);
            self.icon_button((704, 244, 737, 278), Studio(2), g::CHEVRON_RIGHT);
            self.text((459, 244, 704, 278), &format!("{}   {}/{}", title, i + 1, n), 15, 600, p.accent, DT_CENTER);
        } else {
            self.button((432, 244, 732, 278), Action::New, "新建分区");
        }
        if mode == 3 {
            let [x, y] = self.a.cfg.tile();
            self.text(
                (42, 248, 374, 288),
                &format!("{}    ·    坐标  ( {x}, {y} )", crate::studio::name(page)),
                15,
                600,
                p.accent,
                DT_CENTER,
            );
            for (j, (a, b, t)) in [(0, 1, "向左"), (2, 1, "向右"), (1, 0, "向上"), (1, 2, "向下"), (1, 1, "原点")].into_iter().enumerate()
            {
                let x = 42 + a * 113;
                let y = 299 + b * 50;
                self.button((x, y, x + 105, y + 40), Studio(50 + j as u8), t);
            }
            self.button((42, 479, 372, 526), Studio(59), "补齐缺失的分类分区");
            if let Some(f) = f {
                let pos = if f.workspace == 0 {
                    "所有页面".into()
                } else {
                    format!("{}    ·    坐标  ( {}, {} )", crate::studio::name(f.workspace), f.tile[0], f.tile[1])
                };
                self.text((428, 292, 738, 332), &pos, 15, 500, p.sub, DT_CENTER);
                self.button((428, 339, 579, 381), Studio(55), "前往分区");
                self.button((587, 339, 738, 381), Studio(56), "移到这里");
                self.button((428, 397, 738, 437), Studio(57), "自定义分区外观");
                self.button((428, 447, 738, 487), Studio(58), "将此外观设为全局默认");
            }
            self.button((428, 497, 738, 534), Studio(25), "高级设置");
            return;
        }
        if mode == 1 {
            for j in 0..3 {
                let x = 40 + 113 * j;
                let b = (x, 248, x + 108, 333);
                let k = j as u8 + 1;
                let hot = self.hit(b, Studio(k + 9));
                if hot || k == page {
                    self.fill(b, 10, p.active);
                }
                self.coast((x + 4, 252, x + 104, 300), 8, [4, 2, 3][j as usize], false);
                self.text((x, 301, x + 108, 332), crate::studio::name(k), 14, 600, if k == page { p.accent } else { p.ink }, DT_CENTER);
            }
            self.text((42, 341, 368, 379), "当前页布局", 16, 600, p.ink, DT_LEFT);
            for (j, t) in ["左侧栏", "平铺", "右侧栏"].into_iter().enumerate() {
                let x = 41 + 113 * j as i32;
                self.button((x, 383, x + 106, 421), Studio([22, 21, 20][j]), t);
            }
            self.button((41, 434, 202, 473), Studio(26), "保存布局快照");
            if !self.a.cfg.snapshots.is_empty() {
                self.button((213, 434, 374, 473), Studio(27), "恢复最近布局");
            }
            self.button(
                (41, 487, 374, 528),
                Studio(18),
                if self.a.cfg.avoid_overlap { "拖动避让   ·   已开启" } else { "拖动避让   ·   已关闭" },
            );
            if let Some(f) = f {
                self.text((430, 290, 738, 327), &format!("归属页面    ·    {}", crate::studio::name(f.workspace)), 14, 500, p.sub, DT_LEFT);
                for j in 0..4 {
                    let x = 428 + j % 2 * 159;
                    let y = 331 + j / 2 * 48;
                    self.button((x, y, x + 151, y + 39), Studio(j as u8 + 13), crate::studio::name(j as u8));
                }
                self.button((428, 432, 579, 471), Studio(17), if f.locked { "解锁位置" } else { "锁定位置" });
                self.button((587, 432, 738, 471), Studio(19), "移至下一屏");
            }
            self.button((428, 487, 579, 528), Studio(23), "导出配置");
            self.button((587, 487, 738, 528), Studio(24), "导入配置");
        } else {
            self.button((249, 202, 374, 237), Studio(60), "照片轮播");
            for (j, t) in ["数字时钟", "月历", "待办清单", "便笺", "其他分类", "文件夹映射"].into_iter().enumerate() {
                let x = 42 + (j % 2) as i32 * 171;
                let y = 250 + (j / 2) as i32 * 57;
                self.button((x, y, x + 160, y + 47), Studio(40 + j as u8), t);
            }
            self.text((42, 428, 370, 465), "全局玻璃效果", 16, 600, p.ink, DT_LEFT);
            self.button(
                (42, 480, 372, 526),
                Studio(38),
                &format!("壁纸模糊    ·    {}", ["关闭", "轻柔", "标准", "浓雾"][self.a.cfg.blur_level.min(3) as usize]),
            );
            if let Some(f) = f {
                let l = &f.look;
                for (j, txt) in [format!("不透明度   {}%", l.alpha as u32 * 100 / 255), format!("图标   {} px", l.icon)].iter().enumerate()
                {
                    let y = 288 + j as i32 * 42;
                    self.text((430, y, 620, y + 35), txt, 14, 500, p.ink, DT_LEFT);
                    self.button((627, y, 676, y + 35), Studio(30 + j as u8 * 2), "−");
                    self.button((687, y, 736, y + 35), Studio(31 + j as u8 * 2), "+");
                }
                for (j, (cmd, t, on)) in [
                    (35, "玻璃", l.glass),
                    (36, "壁纸取色", l.wallpaper),
                    (37, "无边框", l.borderless),
                    (46, "图标文字", l.labels),
                    (47, "悬停标题", l.bar_hover),
                    (49, "自动高度", l.auto_height),
                ]
                .into_iter()
                .enumerate()
                {
                    let x = 428 + j as i32 % 2 * 159;
                    let y = 377 + j as i32 / 2 * 39;
                    self.button((x, y, x + 151, y + 33), Studio(cmd), &format!("{}   ·   {}", t, if on { "开" } else { "关" }));
                }
                self.button((428, 496, 579, 531), Studio(34), &format!("圆角    {} px", l.radius()));
                self.button((587, 496, 738, 531), Studio(39), "恢复全局外观");
            }
        }
    }
}
