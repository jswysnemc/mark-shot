#![cfg(target_os = "macos")]

use std::{
    fs,
    process::{Child, Command},
    time::{Duration, Instant},
};

struct Service(Child);

impl Drop for Service {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn wait(mut ready: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !ready() {
        assert!(Instant::now() < deadline, "background service timed out");
        std::thread::sleep(Duration::from_millis(25));
    }
}

#[test]
fn background_shares_lock_and_reloads_atomic_configuration_changes() {
    let home = tempfile::tempdir().unwrap();
    let alias = home.path().join("alias");
    let directory = home.path().join("config");
    fs::create_dir(&directory).unwrap();
    std::os::unix::fs::symlink(&directory, &alias).unwrap();
    let config = directory.join("config.toml");
    let write = |key: &str| {
        let temporary = directory.join("new.toml");
        fs::write(
            &temporary,
            format!(
                "[desktop]\ntray_enabled=false\nshortcuts_enabled={}\n\
             screenshot_shortcut='{key}'\nactive_window_shortcut=''\n\
             [keys]\nrecord_video=[]\nrecord_stop=[]\n[update]\ncheck_enabled=false\n",
                !key.is_empty()
            ),
        )
        .unwrap();
        fs::rename(temporary, &config).unwrap();
    };
    let start = |directory: &std::path::Path, display: &str| {
        Service(
            Command::new(env!("CARGO_BIN_EXE_mark-shot"))
                .env("HOME", home.path())
                .env("DISPLAY", display)
                .args(["--nonotify", "--background", "--config"])
                .arg(directory.join("config.toml"))
                .spawn()
                .unwrap(),
        )
    };
    write("MissingFirstKey");
    let mut service = start(&alias, ":2");
    let status = || {
        let root = home.path().join("Library/Caches/mark-shot/desktop");
        let folder = fs::read_dir(root).ok()?.next()?.ok()?;
        fs::read_to_string(folder.path().join("status.json")).ok()
    };
    wait(|| status().is_some_and(|text| text.contains("MissingFirstKey")));
    let mut other = start(&directory, ":99");
    wait(|| other.0.try_wait().unwrap().is_some());
    assert!(other.0.wait().unwrap().success());
    write("MissingSecondKey");
    wait(|| status().is_some_and(|text| text.contains("MissingSecondKey")));
    write("");
    wait(|| service.0.try_wait().unwrap().is_some());
    assert!(service.0.wait().unwrap().success());
    assert!(status().unwrap().contains("stopped"));
}
