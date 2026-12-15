use std::{
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};

unsafe extern "C" {
    fn ms_ui_init() -> bool;
    fn ms_ui_dispatch(seconds: f64) -> i32;
    fn ms_ui_wake();
}

struct Finish<'a>(&'a AtomicBool);

impl Drop for Finish<'_> {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Release);
        unsafe { ms_ui_wake() }
    }
}

pub(super) fn run(path: &Path, root: &Path) -> crate::AppResult {
    if !unsafe { ms_ui_init() } {
        return Err("macOS desktop service requires the AppKit main thread".into());
    }
    let finished = AtomicBool::new(false);
    std::thread::scope(|scope| {
        let worker = std::thread::Builder::new()
            .name("desktop-service".into())
            .spawn_scoped(scope, || {
                let _finish = Finish(&finished);
                super::drive(path, root).map_err(|error| error.to_string())
            })?;
        while !finished.load(Ordering::Acquire) {
            unsafe {
                ms_ui_dispatch(-1.0);
            }
        }
        worker
            .join()
            .map_err(|_| "macOS desktop worker panicked")??;
        Ok(())
    })
}
