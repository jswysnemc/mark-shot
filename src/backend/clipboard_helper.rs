pub const DAEMON_ARG: &str = "--clipboard-daemon";

pub mod daemon {
    pub fn cli(args: impl Iterator<Item = String>) {
        use crate::backend::{ClipboardProvider, clipboard};
        use std::io::{Read, Write};
        let text = args.into_iter().any(|arg| arg == "text");
        let mut bytes = Vec::new();
        let result: crate::AppResult = (|| {
            std::io::stdin()
                .take(128 * 1024 * 1024 + 1)
                .read_to_end(&mut bytes)?;
            if bytes.len() > 128 * 1024 * 1024 {
                return Err("clipboard data exceeds limit".into());
            }
            if text {
                clipboard::copy_text(std::str::from_utf8(&bytes)?)
            } else {
                clipboard::Provider.copy_image_to_clipboard(&bytes)
            }
        })();
        match result {
            Ok(()) => {
                println!();
                let _ = std::io::stdout().flush();
            }
            Err(error) => {
                println!("{error}");
                std::process::exit(1);
            }
        }
    }
}
