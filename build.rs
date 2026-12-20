#[allow(dead_code)]
#[path = "src/locale_format.rs"]
mod locale_format;

fn main() -> std::io::Result<()> {
    println!("cargo:rerun-if-changed=build.rs");
    embed_locales()?;
    validate_licenses()?;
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

fn validate_licenses() -> std::io::Result<()> {
    use std::{fs, path::PathBuf};
    for path in [
        "LICENSE",
        "Cargo.lock",
        "THIRD_PARTY_LICENSES.html",
        "licenses/manifest.json",
    ] {
        println!("cargo:rerun-if-changed={path}");
    }
    let root = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let manifest: serde_json::Value =
        serde_json::from_slice(&fs::read(root.join("licenses/manifest.json"))?)?;
    let lock = fs::read_to_string(root.join("Cargo.lock"))?.replace("\r\n", "\n");
    let version = std::env::var("CARGO_PKG_VERSION").unwrap();
    let target = std::env::var("TARGET").unwrap();
    if manifest["cargo_lock"].as_str() != Some(lock.as_str())
        || manifest["version"].as_str() != Some(version.as_str())
        || manifest["target"].as_str() != Some(target.as_str())
    {
        return Err(std::io::Error::other(
            "License overview is out of date. Run scripts/generate-licenses.ps1 before building.",
        ));
    }
    if !root.join("THIRD_PARTY_LICENSES.html").is_file() {
        return Err(std::io::Error::other(
            "Missing HTML license overview. Run scripts/generate-licenses.ps1.",
        ));
    }
    Ok(())
}

fn embed_locales() -> std::io::Result<()> {
    use std::{collections::BTreeSet, fs, path::PathBuf};
    let root = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap());
    println!("cargo:rerun-if-changed=locales");
    println!("cargo:rerun-if-changed=assets/flags");
    println!("cargo:rerun-if-changed=src/locale_format.rs");
    let english: serde_json::Value =
        serde_json::from_slice(&fs::read(root.join("locales/en.json"))?)?;
    if english["_meta"]["locale"].as_str() != Some("en") {
        return Err(std::io::Error::other(
            "locales/en.json must identify the English locale as en",
        ));
    }
    let mut files: Vec<_> = fs::read_dir(root.join("locales"))?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "json")
        })
        .collect();
    files.sort();
    let mut registry = String::from("pub const CATALOGS: &[(&str, &str)] = &[\n");
    let mut identifiers = BTreeSet::new();
    for path in files {
        let catalog: serde_json::Value = serde_json::from_slice(&fs::read(&path)?)?;
        let id = catalog["_meta"]["locale"].as_str().ok_or_else(|| {
            std::io::Error::other(format!("Missing locale in {}", path.display()))
        })?;
        if id.is_empty() || id == "system" || !identifiers.insert(id.to_lowercase()) {
            return Err(std::io::Error::other(format!(
                "Duplicate/reserved locale: {id}"
            )));
        }
        if catalog["_meta"]["name"]
            .as_str()
            .is_none_or(|name| name.trim().is_empty())
        {
            return Err(std::io::Error::other(format!(
                "Missing language name: {id}"
            )));
        }
        for (key, value) in catalog
            .as_object()
            .ok_or_else(|| std::io::Error::other("Language files must contain JSON objects"))?
        {
            if key == "_meta" {
                continue;
            }
            let translated = value
                .as_str()
                .ok_or_else(|| std::io::Error::other(format!("{id}: {key} must be a string")))?;
            if let Some(source) = english[key].as_str() {
                if locale_format::fields(source) != locale_format::fields(translated) {
                    return Err(std::io::Error::other(format!(
                        "{id}: placeholders differ for {key}"
                    )));
                }
            } else {
                println!("cargo:warning={id}: unknown translation key {key}");
            }
        }
        for key in english
            .as_object()
            .unwrap()
            .keys()
            .filter(|key| key.as_str() != "_meta")
        {
            if catalog.get(key).is_none() {
                println!("cargo:warning={id}: missing {key}; using English");
            }
        }
        registry.push_str(&format!("({id:?}, include_str!({:?})),\n", path));
    }
    registry.push_str("];\npub const FLAGS: &[(&str, &[u8])] = &[\n");
    let mut flags: Vec<_> = fs::read_dir(root.join("assets/flags"))?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "png"))
        .collect();
    flags.sort();
    for path in flags {
        let id = path.file_stem().unwrap().to_string_lossy();
        registry.push_str(&format!("({id:?}, include_bytes!({:?})),\n", path));
    }
    registry.push_str("];\n");
    fs::write(
        PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("locales.rs"),
        registry,
    )
}
