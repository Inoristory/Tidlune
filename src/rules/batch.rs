use crate::{domain::Config, fence, keep};
use std::path::{Path, PathBuf};

pub struct Batch {
    keep: bool,
    places: Vec<((u64, u64), Vec<PathBuf>)>,
    touched: Vec<u64>,
}

impl Batch {
    pub fn new(keep: bool) -> Self {
        Batch { keep, places: vec![], touched: vec![] }
    }

    pub fn put(&mut self, cfg: &Config, p: &Path, (f, t): (u64, u64)) -> Result<bool, (String, bool)> {
        if !self.keep {
            return Err(("试用版无法保留文件原位，本次已跳过".into(), false));
        }
        if cfg.tab(f, t).is_none() {
            return Ok(false);
        }
        match self.places.iter_mut().find(|(k, _)| *k == (f, t)) {
            Some((_, v)) => v.push(p.to_path_buf()),
            None => self.places.push(((f, t), vec![p.to_path_buf()])),
        }
        self.touched.push(f);
        Ok(true)
    }

    pub fn from(&mut self, fence: u64) {
        self.touched.push(fence);
    }

    pub fn finish(mut self) -> Vec<String> {
        let errors = self.places.drain(..).flat_map(|((f, t), paths)| keep::place(&paths, f, t)).collect();
        self.touched.sort_unstable();
        self.touched.dedup();
        self.touched.iter().filter_map(|id| fence::window(*id)).for_each(fence::reload);
        errors
    }
}
#[cfg(test)]
mod trial {
    use super::*;
    #[test]
    fn refuses_physical_move_when_keep_is_unavailable() {
        let mut cfg = Config::default();
        crate::trial::starter(&mut cfg, 1920, 0, 1920, 1080);
        let dest = cfg.rule_target(crate::domain::Kind::Apps).unwrap();
        let path = std::env::temp_dir().join(format!("Seaside-trial-{}.lnk", std::process::id()));
        std::fs::File::create_new(&path).unwrap();
        let mut fallback = Batch::new(false);
        assert!(fallback.put(&cfg, &path, dest).is_err());
        assert!(fallback.places.is_empty());
        let mut virtual_only = Batch::new(true);
        assert_eq!(virtual_only.put(&cfg, &path, dest), Ok(true));
        assert_eq!(virtual_only.places[0].1[0], path);
        assert!(path.is_file());
        std::fs::remove_file(path).unwrap();
    }
}
