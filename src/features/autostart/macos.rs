use std::{
    fs,
    io::{self, Write},
    path::Path,
};

const LABEL: &str = "io.github.jswysnemc.MarkShot";

pub(super) fn update(executable: &Path, config: &Path, enabled: bool) -> io::Result<()> {
    let home = dirs::home_dir().ok_or_else(|| io::Error::other("home directory unavailable"))?;
    write(&home, executable, config, enabled)
}

fn argument(path: &Path) -> io::Result<String> {
    let text = path
        .to_str()
        .filter(|text| !text.chars().any(char::is_control))
        .ok_or_else(|| io::Error::other("invalid login item path"))?;
    Ok(text
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;"))
}

fn write(home: &Path, executable: &Path, config: &Path, enabled: bool) -> io::Result<()> {
    let directory = home.join("Library/LaunchAgents");
    let path = directory.join(format!("{LABEL}.plist"));
    let current = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(error),
    };
    let config = format!(
        "<string>--config</string><string>{}</string>",
        argument(config)?
    );
    if !enabled {
        if current.contains(&config) {
            fs::remove_file(path)?;
        }
        return Ok(());
    }
    let executable = argument(executable)?;
    let entry = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key><string>{LABEL}</string>
    <key>ProgramArguments</key>
    <array>
        <string>{executable}</string>
        <string>--background</string>
        {config}
    </array>
    <key>LimitLoadToSessionType</key><string>Aqua</string>
    <key>RunAtLoad</key><true/>
</dict>
</plist>
"#
    );
    if entry != current {
        fs::create_dir_all(&directory)?;
        let mut temporary = tempfile::NamedTempFile::new_in(directory)?;
        temporary.write_all(entry.as_bytes())?;
        temporary.as_file().sync_all()?;
        temporary.persist(path).map_err(|error| error.error)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn login_agent_preserves_paths_and_only_removes_its_own_configuration() {
        let home = tempfile::tempdir().unwrap();
        let executable = Path::new("/Applications/Mark & Shot.app/Contents/MacOS/mark-shot");
        let config = Path::new("/Users/测试/配置 <1>.toml");
        let path = home
            .path()
            .join("Library/LaunchAgents/io.github.jswysnemc.MarkShot.plist");
        write(home.path(), executable, config, true).unwrap();
        for (key, value) in [
            ("Label", "io.github.jswysnemc.MarkShot"),
            ("RunAtLoad", "true"),
            ("ProgramArguments.0", executable.to_str().unwrap()),
            ("ProgramArguments.1", "--background"),
            ("ProgramArguments.2", "--config"),
            ("ProgramArguments.3", config.to_str().unwrap()),
        ] {
            let output = std::process::Command::new("/usr/bin/plutil")
                .args(["-extract", key, "raw", "-o", "-"])
                .arg(&path)
                .output()
                .unwrap();
            assert!(output.status.success(), "{output:?}");
            assert_eq!(String::from_utf8(output.stdout).unwrap().trim_end(), value);
        }
        write(home.path(), executable, Path::new("/other.toml"), false).unwrap();
        assert!(path.exists());
        write(home.path(), executable, config, false).unwrap();
        assert!(!path.exists());
        write(home.path(), executable, config, false).unwrap();
    }
}
