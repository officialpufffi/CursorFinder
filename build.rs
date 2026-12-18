fn main() -> std::io::Result<()> {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/icons/app.ico");
    println!("cargo:rerun-if-env-changed=CURSORFINDER_DEV_BUILD");
    let build_number = std::env::var("CURSORFINDER_DEV_BUILD").unwrap_or_else(|_| "local".into());
    println!("cargo:rustc-env=CURSORFINDER_DEV_BUILD={build_number}");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        winresource::WindowsResource::new()
            .set_icon("assets/icons/app.ico")
            .set("ProductName", "CursorFinder")
            .set("FileDescription", "CursorFinder")
            .compile()?;
    }
    Ok(())
}
