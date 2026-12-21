use crate::{
    app::change,
    domain::{Config, Corner},
    fence,
    win::*,
};
use windows::Win32::UI::WindowsAndMessaging::HMENU;

// Colors are Win32 COLORREF, not CSS hex.
pub(crate) const STYLES: [(&str, u32, u8, u32, u32); 4] = [
    ("海盐白", 0xfff5ea, 193, 0xd4ac60, 0xc3d670),
    ("夜航蓝", 0x35251a, 221, 0xffb371, 0xbade47),
    ("樱花雾", 0xefe3ff, 202, 0xaf79ed, 0xf699bd),
    ("松石绿", 0x352e11, 209, 0xcdec60, 0xf0b958),
];
pub fn menu_for(m: HMENU, c: &Config) {
    let themes = menu();
    for (i, (name, _, _, _, _)) in STYLES.iter().enumerate() {
        item(themes, 301 + i, name, c.seaside == i + 1);
    }
    separator(themes);
    item(themes, 300, "恢复切换前的外观", c.seaside == 0);
    submenu(m, "Tidlune 主题", themes);
    let layout = menu();
    item(layout, 310, "全部收起 · 悬停展开", false);
    item(layout, 311, "全部展开", false);
    separator(layout);
    item(layout, 312, "显示或隐藏分区", false);
    item(layout, 313, "悬停图标上浮", !c.no_lift);
    item(layout, 314, "标题栏图标与计数", !c.simple_headers);
    submenu(m, "分区显示", layout);
}
pub(crate) fn switch(c: &mut Config, index: usize) {
    if index == 0 {
        let Some(old) = c.before_seaside.take() else { return };
        c.look.color = old.color;
        c.look.alpha = old.alpha;
        c.look.glass = old.glass;
        c.look.corner = old.corner;
        c.look.corners = old.corners;
        c.look.bar_color = old.bar_color;
        c.look.label_color = old.label_color;
    } else if let Some(&(_, base, opacity, _, _)) = STYLES.get(index - 1) {
        c.before_seaside.get_or_insert_with(|| c.look.clone());
        c.look.color = base;
        c.look.alpha = opacity;
        c.look.glass = true;
        c.look.corner = Corner::Large;
        c.look.corners = None;
        c.look.bar_color = None;
        c.look.label_color = None;
    } else {
        return;
    }
    c.seaside = index;
    c.inherit();
}
pub fn handle(id: usize) {
    match id {
        300..=304 => {
            change(|c| switch(c, id - 300));
            fence::restyle_all();
        }
        310 | 311 => {
            crate::visibility::reveal();
            fence::fold_all(id == 310);
        }
        312 => crate::visibility::toggle_hidden(),
        313 | 314 => {
            change(|c| if id == 313 { c.no_lift ^= true } else { c.simple_headers ^= true });
            fence::restyle_all();
        }
        _ => {}
    }
}
pub fn edge(c: &Config) -> Option<(u32, u32)> {
    let (_, base, _, from, to) = *STYLES.get(c.seaside.checked_sub(1)?)?;
    (base == c.look.color).then_some((from, to))
}
pub fn backup() -> bool {
    let dir = crate::store::root();
    let src = dir.join("config.json");
    let dest = dir.join("before-tidlune-4.1.json");
    if !src.exists() || dest.exists() {
        return true;
    }
    let Ok(bytes) = std::fs::read(src) else {
        return false;
    };
    if Config::parse(&bytes).is_err() {
        return false;
    }
    let temp = dir.join("before-tidlune-4.1.tmp");
    std::fs::write(&temp, &bytes).and_then(|_| std::fs::rename(temp, dest)).is_ok()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn palette_round_trip_preserves_layout_and_rules() {
        let mut c = Config::default();
        crate::trial::starter(&mut c, 1920, 0, 1920, 1080);
        let before = c.clone();
        for id in 1..=4 {
            switch(&mut c, id);
            assert!(edge(&c).is_some());
            assert_eq!(c.fences[0].look.color, c.look.color);
        }
        let mut restored = Config::parse(&serde_json::to_vec(&c).unwrap()).unwrap();
        switch(&mut restored, 0);
        assert_eq!(restored, before);
    }
    #[test]
    fn custom_color_and_later_icon_size_survive() {
        let mut c = Config::default();
        crate::trial::starter(&mut c, 1920, 0, 1920, 1080);
        c.restyle(c.fences[0].id, |l| l.color = 0x123456);
        switch(&mut c, 2);
        assert_eq!(c.fences[0].look.color, 0x123456);
        c.look.icon = 40;
        switch(&mut c, 0);
        assert_eq!(c.look.icon, 40);
        assert_eq!(c.fences[0].look.color, 0x123456);
    }
    #[test]
    fn existing_layout_round_trip() {
        let Some(path) = std::env::var_os("SEASIDE_TEST_CONFIG") else { return };
        let before = Config::parse(&std::fs::read(path).unwrap()).unwrap().sanitized();
        let mut c = before.clone();
        for id in 1..=4 {
            switch(&mut c, id);
            c = Config::parse(&serde_json::to_vec(&c).unwrap()).unwrap().sanitized();
            assert_eq!(c.seaside, id);
        }
        switch(&mut c, 0);
        let mut expected = before;
        switch(&mut expected, 0);
        assert!(c == expected, "layout changed");
    }
}

#[cfg(test)]
#[test]
fn startup_backup_is_verified_and_never_overwritten() {
    use std::fs;
    let d = crate::store::root();
    fs::create_dir_all(&d).unwrap();
    let (src, bak) = (d.join("config.json"), d.join("before-tidlune-4.1.json"));
    fs::write(&src, b"{bad").unwrap();
    assert!(!backup());
    assert!(!bak.exists());
    let bytes = serde_json::to_vec(&Config::default()).unwrap();
    fs::write(&src, &bytes).unwrap();
    assert!(backup());
    fs::write(&src, b"{}").unwrap();
    assert!(backup());
    assert_eq!(fs::read(&bak).unwrap(), bytes);
    assert_eq!(fs::read(&src).unwrap(), b"{}");
}
