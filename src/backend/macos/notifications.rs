use std::ffi::{CStr, CString, c_char, c_void};
use tokio::sync::oneshot;

pub(crate) struct System;
type Sender = oneshot::Sender<Result<(), String>>;

unsafe extern "C" {
    fn ms_notify(
        title: *const c_char,
        body: *const c_char,
        context: *mut c_void,
        finish: unsafe extern "C" fn(*mut c_void, *const c_char),
    ) -> bool;
}

unsafe extern "C" fn finish(context: *mut c_void, error: *const c_char) {
    let sender = unsafe { Box::from_raw(context.cast::<Sender>()) };
    let result = if error.is_null() {
        Ok(())
    } else {
        Err(unsafe { CStr::from_ptr(error) }
            .to_string_lossy()
            .into_owned())
    };
    let _ = sender.send(result);
}

#[async_trait::async_trait]
impl crate::backend::Notifier for System {
    async fn notify(
        &self,
        n: &crate::backend::notify::Notification<'_>,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let title = CString::new(n.summary)?;
        let body = CString::new(n.body.as_str())?;
        let (sender, result) = oneshot::channel::<Result<(), String>>();
        let context = Box::into_raw(Box::new(sender));
        if unsafe { ms_notify(title.as_ptr(), body.as_ptr(), context.cast(), finish) } {
            result.await??;
        } else {
            drop(unsafe { Box::from_raw(context) });
            let output = tokio::process::Command::new("/usr/bin/osascript")
                .args(["-e", r#"display notification (system attribute "MS_BODY") with title (system attribute "MS_TITLE")"#])
                .env("MS_TITLE", n.summary)
                .env("MS_BODY", &n.body)
                .kill_on_drop(true)
                .output()
                .await?;
            if !output.status.success() {
                return Err(String::from_utf8_lossy(&output.stderr).into_owned().into());
            }
        }
        Ok(())
    }
}
