//! Compiles the NyaTerm identity resource into this crate's Windows binaries.
//!
//! Every executable the workspace builds (the app, its bins, and the libtest
//! harnesses under `cargo test`) carries the product identity, so managed
//! endpoints see "NyaTerm" in file properties instead of an unsigned-looking
//! unnamed executable. The icon is only applied when the crate ships it.

use std::path::PathBuf;

pub fn compile() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=build/version_info.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        compile_version_info();
    }
}

fn compile_version_info() {
    let manifest_dir =
        PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("Cargo manifest directory"));
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("Cargo OUT_DIR"));
    let version = std::env::var("CARGO_PKG_VERSION").expect("Cargo package version");
    let identity_path = manifest_dir
        .parent()
        .and_then(std::path::Path::parent)
        .expect("workspace root")
        .join(".product-identity.json");
    println!("cargo:rerun-if-changed={}", identity_path.display());
    let identity: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(&identity_path).expect("read product identity"),
    )
    .expect("parse product identity");
    let company = identity["companyName"].as_str().expect("companyName");
    let product = identity["productName"].as_str().expect("productName");
    let description = identity["fileDescription"]
        .as_str()
        .expect("fileDescription");
    let language = identity["stringFileInfoLanguage"]
        .as_str()
        .expect("stringFileInfoLanguage");
    let translation = identity["translation"].as_array().expect("translation");
    let language_id = format!("{:04x}", translation[0].as_u64().expect("language id"));
    let codepage = translation[1].as_u64().expect("codepage");
    let copyright = identity["legalCopyrightTemplate"]
        .as_str()
        .expect("legalCopyrightTemplate")
        .replace("{companyName}", company)
        .replace("{year}", "2026");
    // Cargo has already validated SemVer. Match package_native.py: the final
    // numeric prerelease identifier becomes the fourth WORD; otherwise use 0.
    let without_build = version.split('+').next().expect("SemVer version");
    let (release, prerelease) = without_build
        .split_once('-')
        .map_or((without_build, None), |(release, pre)| (release, Some(pre)));
    let revision = prerelease
        .and_then(|pre| pre.rsplit('.').next())
        .filter(|part| part.bytes().all(|byte| byte.is_ascii_digit()))
        .unwrap_or("0");
    let numeric: Vec<u16> = release
        .split('.')
        .chain(std::iter::once(revision))
        .map(|part| {
            part.parse()
                .expect("Windows version component exceeds 65535")
        })
        .collect();
    let dotted = numeric
        .iter()
        .map(u16::to_string)
        .collect::<Vec<_>>()
        .join(".");
    let comma = numeric
        .iter()
        .map(u16::to_string)
        .collect::<Vec<_>>()
        .join(",");
    let flags = if prerelease.is_some() { "0x2" } else { "0x0" };

    // GPUI's Windows backend loads the application icon from resource ID 1
    // and assigns it to the registered window class used by taskbar windows.
    // Only the app crate ships the icon; other crates carry identity only.
    let icon_path = manifest_dir.join("resources/icons/icon.ico");
    let icon_block = if icon_path.exists() {
        println!("cargo:rerun-if-changed={}", icon_path.display());
        let icon = icon_path.to_string_lossy().replace('\\', "\\\\");
        format!("1 ICON \"{icon}\"\n")
    } else {
        String::new()
    };

    let resource = out_dir.join("nyaterm.rc");
    std::fs::write(
        &resource,
        format!(
            r#"#include <winver.h>
LANGUAGE 0x09, 0x01
{icon_block}1 VERSIONINFO
FILEVERSION {comma}
PRODUCTVERSION {comma}
FILEFLAGSMASK VS_FFI_FILEFLAGSMASK
FILEFLAGS {flags}
FILEOS VOS_NT_WINDOWS32
FILETYPE VFT_APP
FILESUBTYPE 0
BEGIN
    BLOCK "StringFileInfo"
    BEGIN
        BLOCK "{language}"
        BEGIN
            VALUE "CompanyName", "{company}\0"
            VALUE "FileDescription", "{description}\0"
            VALUE "ProductName", "{product}\0"
            VALUE "LegalCopyright", "{copyright}\0"
            VALUE "FileVersion", "{dotted}\0"
            VALUE "ProductVersion", "{version}\0"
            VALUE "InternalName", "nyaterm\0"
            VALUE "OriginalFilename", "NyaTerm.exe\0"
        END
    END
    BLOCK "VarFileInfo"
    BEGIN
        VALUE "Translation", 0x{language_id}, {codepage}
    END
END
"#
        ),
    )
    .expect("write NyaTerm Windows resource script");
    embed_resource::compile(&resource, embed_resource::NONE)
        .manifest_optional()
        .expect("compile NyaTerm Windows resources");
}
