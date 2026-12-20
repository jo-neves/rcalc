//! Embeds the icon into the Windows executable.

fn main() -> std::io::Result<()> {
    println!("cargo:rerun-if-changed=assets/rcalc.ico");
    if std::env::var_os("CARGO_CFG_TARGET_OS").is_some_and(|os| os == "windows") {
        // GPUI loads resource 1 as the window icon.
        winresource::WindowsResource::new()
            .set_icon_with_id("assets/rcalc.ico", "1")
            .compile()?;
    }
    Ok(())
}
