use std::io;

unsafe extern "C" {
    fn ms_ui_wake();
}

#[derive(Clone)]
pub struct Wake;
pub struct Source;

impl Source {
    pub fn new() -> io::Result<Self> {
        Ok(Self)
    }

    pub fn wake(&self) -> Wake {
        Wake
    }
}

impl Wake {
    pub fn notify(&self) {
        unsafe { ms_ui_wake() }
    }

    #[cfg(test)]
    pub(crate) fn detached() -> io::Result<Self> {
        Source::new().map(|source| source.wake())
    }
}
