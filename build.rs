use std::{env, fs, path::Path};

fn collect(dir: &Path, sources: &mut Vec<std::path::PathBuf>) -> std::io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let file = entry?;
        let path = file.path();
        if file.file_type()?.is_dir() {
            collect(&path, sources)?;
        } else if path.extension().is_some_and(|extension| extension == "m") {
            sources.push(path);
        }
    }
    Ok(())
}

fn main() -> std::io::Result<()> {
    println!("cargo::rerun-if-changed=build.rs");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos") {
        return Ok(());
    }
    let plist = Path::new("src/backend/macos/Info.plist").canonicalize()?;
    println!(
        "cargo::rustc-link-arg-bin=mark-shot=-Wl,-sectcreate,__TEXT,__info_plist,{}",
        plist.display()
    );
    println!("cargo::rerun-if-changed=src");
    let mut sources = Vec::new();
    collect(Path::new("src"), &mut sources)?;
    sources.sort();
    if !sources.is_empty() {
        cc::Build::new()
            .files(sources)
            .flag("-fobjc-arc")
            .flag("-fblocks")
            .compile("mark_shot_macos");
    }
    for framework in [
        "AppKit",
        "Foundation",
        "CoreGraphics",
        "QuartzCore",
        "Carbon",
        "UniformTypeIdentifiers",
        "UserNotifications",
        "ScreenCaptureKit",
        "AVFoundation",
        "AVFAudio",
        "AudioToolbox",
        "CoreMedia",
        "CoreVideo",
        "VideoToolbox",
    ] {
        println!("cargo::rustc-link-lib=framework={framework}");
    }
    Ok(())
}
