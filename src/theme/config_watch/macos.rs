use notify::{RecursiveMode, Watcher};
use std::{
    cell::Cell,
    fs, io,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
};

type Revision = (u64, i64, i64, u64);

pub(super) struct Source {
    _watcher: notify::RecommendedWatcher,
    path: PathBuf,
    seen: Cell<Option<Revision>>,
}

impl Source {
    pub(super) fn new(path: &Path) -> io::Result<Self> {
        let parent = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        fs::create_dir_all(parent)?;
        let name = path
            .file_name()
            .ok_or_else(|| io::Error::other("missing theme file name"))?
            .to_owned();
        let wake = crate::backend::task_wake::Source::new()?.wake();
        let mut watcher =
            notify::recommended_watcher(move |event: notify::Result<notify::Event>| match event {
                Ok(event) if event.paths.iter().any(|p| p.file_name() == Some(&name)) => {
                    wake.notify()
                }
                Err(error) => log::error!("【macOS主题】【配置通知】{error}"),
                _ => {}
            })
            .map_err(io::Error::other)?;
        watcher
            .watch(parent, RecursiveMode::NonRecursive)
            .map_err(io::Error::other)?;
        Ok(Self {
            _watcher: watcher,
            path: path.to_owned(),
            seen: Cell::new(None),
        })
    }

    pub(super) fn drain(&self) -> io::Result<bool> {
        let version = match fs::metadata(&self.path) {
            Ok(meta) => Some((meta.ino(), meta.mtime(), meta.mtime_nsec(), meta.len())),
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(error) => return Err(error),
        };
        Ok(self.seen.replace(version) != version)
    }
}
