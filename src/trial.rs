//! Local trial: a read-only preflight can run even when the installed version is open.
use crate::{
    domain::{Config, Fence, Kind},
    rules,
};
use windows::{
    Win32::UI::WindowsAndMessaging::*,
    core::{HSTRING, w},
};

pub fn notice(text: &str, ask: bool) -> bool {
    let flags = if ask { MB_YESNO | MB_DEFBUTTON2 | MB_ICONQUESTION } else { MB_OK | MB_ICONINFORMATION };
    unsafe { MessageBoxW(None, &HSTRING::from(text), w!("Tidlune 4.1"), flags | MB_SETFOREGROUND) == IDYES }
}

pub fn starter(c: &mut Config, right: i32, top: i32, width: i32, height: i32) {
    c.auto_sort = false;
    c.look.glass = true;
    c.lang = Some("zh".into());
    c.dblclick_hide = true;
    c.keep_on_desktop = true;
    c.autostart = false;
    c.auto_update = false;
    let rows = [
        ("应用与游戏", vec![Kind::Apps, Kind::Games]),
        ("工作文档", vec![Kind::Documents, Kind::Archives]),
        ("影音图片", vec![Kind::Videos, Kind::Music, Kind::Images]),
        ("文件夹", vec![Kind::Folders]),
    ];
    let gap = (height / 75).clamp(6, 18);
    let h = (height - 5 * gap) / 4;
    let w = (width / 4).clamp(280, 540).min(width - gap * 2);
    for (i, (label, kinds)) in rows.into_iter().enumerate() {
        let mut f = Fence::new(c.next_id(&[]), label, (right - gap - w, top + gap + i as i32 * (gap + h), w, h), c.look.clone());
        f.tabs[0].kinds = kinds;
        c.fences.push(f);
    }
}
pub fn sort_now() {
    crate::center::review();
}

// Loading through store::load could repair/rename files. CLI inspection must be read-only.
fn inspect_config(defaults: bool) -> Result<Config, ()> {
    if !defaults {
        match std::fs::read(crate::store::root().join("config.json")) {
            Ok(bytes) => return Config::parse(&bytes).map(Config::sanitized).map_err(|_| ()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
            Err(_) => return Err(()),
        }
    }
    let mut c = Config::default();
    starter(&mut c, 1920, 0, 1920, 1080);
    Ok(c)
}

pub fn inspect(silent: bool, defaults: bool) {
    let ole = unsafe { windows::Win32::System::Ole::OleInitialize(None) }.is_ok();
    let result = inspect_config(defaults).and_then(|c| rules::preview(&c).map(|p| p.summary(c.privacy.on && c.privacy.titles)));
    if ole {
        unsafe { windows::Win32::System::Ole::OleUninitialize() };
    }
    match result {
        Ok(summary) if silent => println!("{summary}"),
        Ok(summary) => {
            notice(&format!("{summary}\n\n只读预览，未修改桌面。"), false);
        }
        Err(()) if silent => std::process::exit(2),
        Err(()) => {
            notice("未能完整读取配置或桌面，未执行整理。", false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn defaults_are_non_moving_and_disjoint() {
        let mut c = Config::default();
        starter(&mut c, 2560, 0, 2560, 1380);
        assert!(!c.auto_sort && c.keep_on_desktop && !c.autostart && !c.auto_update);
        assert_eq!(c.fences.len(), 4);
        assert!(c.fences.windows(2).all(|p| p[0].id != p[1].id && p[0].y + p[0].h < p[1].y));
        for k in Kind::ALL {
            assert_eq!(c.rule_target(k).is_some(), k != Kind::Other);
        }
    }
}
