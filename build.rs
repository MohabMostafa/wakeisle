use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets");
    println!("cargo:rerun-if-changed=.git/HEAD");
    println!("cargo:rerun-if-env-changed=GITHUB_SHA");
    let commit = std::env::var("GITHUB_SHA").ok().or_else(|| {
        let o = Command::new("git").args(["rev-parse", "HEAD"]).output().ok()?;
        o.status.success().then(|| String::from_utf8_lossy(&o.stdout).trim().to_string())
    });
    let commit: String = commit.unwrap_or_default().chars().take(7).collect();
    println!("cargo:rustc-env=WAKEISLE_COMMIT={}", if commit.is_empty() { "local" } else { &commit });

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut r = winresource::WindowsResource::new();
        r.set_icon("assets/wakeisle.ico");
        r.set_manifest_file("assets/wakeisle.manifest");
        r.set("ProductName", "Wakeisle");
        r.set("FileDescription", "Wakeisle");
        r.set("LegalCopyright", "MIT licensed. Copyright (c) 2026 MohabMostafa");
        r.compile().expect("could not embed the icon and manifest");
    }
}
