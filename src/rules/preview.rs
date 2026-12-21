//! Read-only desktop plans. Only selected items that still match the
//! same path, file identity, rule and destination may be pinned.
use super::{games, listing, loose, movable};
use crate::{
    app,
    domain::{Config, pins::Pin},
    fence, keep, shell, store,
};
use std::{
    collections::{BTreeMap, HashSet},
    path::PathBuf,
};

#[derive(Clone, Debug, PartialEq)]
pub struct Suggestion {
    path: PathBuf,
    file_id: u64,
    target: (u64, u64),
    pub title: String,
    pub name: String,
    pub checked: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub items: Vec<Suggestion>,
    pub unmatched: usize,
    pub fixed: usize,
    targets: Vec<(u64, u64, String)>,
}

pub fn preview(cfg: &Config) -> Result<Plan, ()> {
    scan(cfg, &shell::desktops())
}

fn scan(cfg: &Config, desks: &[PathBuf]) -> Result<Plan, ()> {
    let (items, missed) = listing(desks).ok_or(())?;
    if desks.is_empty() || !missed.is_empty() {
        return Err(());
    }
    let paths = loose(items, |_| true, &cfg.pin_keys(), movable);
    let known = games::Known::new();
    Ok(Plan::classify(cfg, paths, |p| (games::kinds(p, &known), shell::file_id(p))))
}

impl Plan {
    fn classify(cfg: &Config, paths: Vec<PathBuf>, identify: impl Fn(&std::path::Path) -> (Vec<crate::domain::Kind>, u64)) -> Self {
        let mut items = vec![];
        let mut unmatched = 0;
        let targets = cfg.targets();
        for path in paths {
            let name = store::name(&path);
            let (kinds, file_id) = identify(&path);
            let Some(target) = cfg.target_for(&name, &kinds) else {
                unmatched += 1;
                continue;
            };
            let Some((_, _, title)) = targets.iter().find(|(f, t, _)| (*f, *t) == target) else {
                unmatched += 1;
                continue;
            };
            items.push(Suggestion { path, file_id, target, title: title.clone(), name, checked: true });
        }
        items.sort_by(|a, b| (a.target, &a.name, &a.path).cmp(&(b.target, &b.name, &b.path)));
        Self { items, unmatched, fixed: cfg.pin_keys().len(), targets }
    }

    pub fn count(&self) -> usize {
        self.items.iter().filter(|x| x.checked).count()
    }

    pub fn summary(&self, private: bool) -> String {
        let mut totals = BTreeMap::new();
        for x in &self.items {
            *totals.entry(x.target).or_insert(0usize) += 1;
        }
        let mut lines = vec![format!("已固定  {}    ·    预计新增  {}    ·    未匹配  {}", self.fixed, self.items.len(), self.unmatched)];
        for (i, (f, t, title)) in self.targets.iter().enumerate() {
            let label = if private { format!("分区 {}", i + 1) } else { title.clone() };
            lines.push(format!("{}    {}", label, totals.get(&(*f, *t)).copied().unwrap_or(0)));
        }
        lines.join("\n")
    }

    fn staged(&self, fresh: &Plan, cfg: &Config) -> Result<(Config, Vec<u64>), &'static str> {
        if !cfg.keep_on_desktop || self.count() == 0 {
            return Err("没有可固定的项目。");
        }
        if self.targets != cfg.targets() || fresh.targets != self.targets {
            return Err("分区已变化，请刷新清单后重试。");
        }
        let mut next = cfg.clone();
        let mut pins: BTreeMap<(u64, u64), Vec<Pin>> = BTreeMap::new();
        let mut taken = cfg.pin_keys();
        let ready: HashSet<_> = fresh.items.iter().map(|x| (&x.path, x.file_id, x.target)).collect();
        for x in self.items.iter().filter(|x| x.checked) {
            if !ready.contains(&(&x.path, x.file_id, x.target)) || !taken.insert(crate::domain::pins::key(&x.path)) {
                return Err("有项目已变化，请刷新清单后重新选择。");
            }
            pins.entry(x.target).or_default().push(Pin { path: x.path.clone(), id: x.file_id });
        }
        let mut changed = vec![];
        for ((f, t), group) in pins {
            next.pin(f, t, group);
            changed.push(f);
        }
        changed.dedup();
        Ok((next, changed))
    }

    // Selected paths already belong to the desktop. Commit metadata only, and
    // persist before notifying any windows or changing Explorer visibility.
    pub fn apply(&self, fresh: &Plan, scanned: &Config) -> Result<usize, &'static str> {
        if !keep::live() {
            return Err("此运行模式只支持预览。");
        }
        let changed = self.save(fresh, scanned)?;
        keep::soon();
        changed.into_iter().filter_map(fence::window).for_each(fence::reload);
        crate::center::refresh();
        Ok(self.count())
    }

    fn save(&self, fresh: &Plan, scanned: &Config) -> Result<Vec<u64>, &'static str> {
        let (next, changed) = self.staged(fresh, scanned)?;
        app::with(|a| {
            if &a.cfg != scanned {
                return Err("设置已变化，请刷新清单后重试。");
            }
            store::save(&next).map_err(|_| "无法保存配置，未执行整理。请检查磁盘空间。")?;
            a.cfg = next;
            Ok(())
        })
        .ok_or("收纳程序尚未就绪。")??;
        let listed: HashSet<_> = fresh.items.iter().map(|x| (&x.path, x.file_id)).collect();
        for x in &self.items {
            if x.checked || listed.contains(&(&x.path, x.file_id)) {
                super::ignore(x.path.clone());
            }
        }
        Ok(changed)
    }
}

#[cfg(test)]
pub fn example(cfg: &Config) -> Plan {
    use crate::domain::Kind::*;
    let sample = [
        "绘图工具.lnk",
        "音乐播放器.lnk",
        "本周安排.docx",
        "阅读笔记.pdf",
        "预算表.xlsx",
        "海边日落.png",
        "随手拍.jpg",
        "旅行资料",
        "学习资料",
    ];
    Plan::classify(cfg, sample.map(PathBuf::from).to_vec(), |path| {
        let k = match path.extension().and_then(|e| e.to_str()) {
            Some("lnk") => Apps,
            Some("png" | "jpg") => Images,
            None => Folders,
            _ => Documents,
        };
        (vec![k], 42)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn config() -> Config {
        let mut c = Config::default();
        crate::trial::starter(&mut c, 1920, 0, 1920, 1080);
        c
    }

    #[test]
    fn files_are_unchanged_after_choosing_one_and_saving() {
        use std::fs;
        let root = store::root();
        let dirs = [root.join("模拟桌面")];
        fs::create_dir_all(&dirs[0]).unwrap();
        let chosen = dirs[0].join("重要文档.txt");
        let skipped = dirs[0].join("暂不整理.png");
        let arrived = dirs[0].join("另一个文档.docx");
        fs::write(&chosen, b"first").unwrap();
        fs::write(&skipped, b"second").unwrap();
        let c = config();
        app::fixture(c.clone(), || {
            store::save(&c).unwrap();
            let mut review = scan(&c, &dirs).unwrap();
            assert_eq!(review.count(), 2);
            let original = fs::read(root.join("config.json")).unwrap();
            review.items.iter_mut().for_each(|x| x.checked = x.path == chosen);
            fs::write(&arrived, b"third").unwrap();
            let current = scan(&c, &dirs).unwrap();
            assert_eq!(current.count(), 3);
            let mut stale = current.clone();
            stale.items.retain(|x| x.path != chosen);
            assert!(review.save(&stale, &c).is_err());
            assert_eq!(fs::read(root.join("config.json")).unwrap(), original);
            crate::undo::step(|| review.save(&current, &c)).unwrap();
            assert!(crate::undo::available());
            let saved = store::load().0;
            assert_eq!(saved.pinned(), vec![chosen.clone()]);
            assert_eq!(scan(&saved, &dirs).unwrap().count(), 2);
            assert_eq!(fs::read(&chosen).unwrap(), b"first");
            assert_eq!(fs::read(&skipped).unwrap(), b"second");
            assert_eq!(fs::read(&arrived).unwrap(), b"third");
            assert_eq!(fs::read_dir(&dirs[0]).unwrap().count(), 3);
        });
    }

    #[test]
    fn only_selected_paths_are_pinned_and_new_arrivals_are_untouched() {
        let c = config();
        let mut plan = example(&c);
        let mut fresh = plan.clone();
        plan.items[0].checked = false;
        let mut extra = plan.items[1].clone();
        extra.path = "just-created.lnk".into();
        fresh.items.push(extra);
        let (mut staged, changed) = plan.staged(&fresh, &c).unwrap();
        assert_eq!(staged.pinned().len(), plan.count());
        assert_eq!(changed.len(), 4);
        assert!(!staged.pinned().contains(&plan.items[0].path));
        assert!(!staged.pinned().contains(&PathBuf::from("just-created.lnk")));
        assert!(plan.staged(&fresh, &staged).is_err());
        staged.unpin(&staged.pinned());
        assert!(staged == c);
    }

    #[test]
    fn changed_identity_destination_and_deleted_entries_cancel_the_batch() {
        let c = config();
        let mut plan = example(&c);
        let mut changed = plan.clone();
        changed.items[2].file_id += 1;
        assert!(plan.staged(&changed, &c).is_err());
        changed = plan.clone();
        changed.items[1].target = (999, 999);
        assert!(plan.staged(&changed, &c).is_err());
        changed = plan.clone();
        changed.items.remove(3);
        assert!(plan.staged(&changed, &c).is_err());
        assert!(!plan.summary(true).contains("应用与游戏"));
        plan.items.iter_mut().for_each(|x| x.checked = false);
        assert!(plan.staged(&plan, &c).is_err());
    }
}
