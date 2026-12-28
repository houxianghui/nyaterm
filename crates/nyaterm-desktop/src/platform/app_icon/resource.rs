//! Explorer caches icons by path, including across process restarts.
use std::{
    io::Write,
    path::{Path, PathBuf},
};

use image::{
    ExtendedColorType,
    codecs::ico::{IcoEncoder, IcoFrame},
};
use sha2::{Digest, Sha256};

pub(super) fn write(directory: &Path) -> anyhow::Result<PathBuf> {
    let mut frames = Vec::new();
    for size in [16, 20, 24, 32, 40, 48, 64, 128, 256] {
        let image = super::original_image(size)
            .ok_or_else(|| anyhow::anyhow!("invalid bundled application icon"))?;
        frames.push(IcoFrame::as_png(
            image.as_raw(),
            size,
            size,
            ExtendedColorType::Rgba8,
        )?);
    }
    let mut bytes = Vec::new();
    IcoEncoder::new(&mut bytes).encode_images(&frames)?;
    let digest = hex::encode(Sha256::digest(&bytes));
    let path = directory.join(format!("nyaterm-{digest}.ico"));
    if std::fs::read(&path).is_ok_and(|old| old == bytes) {
        return Ok(path);
    }
    std::fs::create_dir_all(directory)?;
    let mut file = tempfile::NamedTempFile::new_in(directory)?;
    file.write_all(&bytes)?;
    file.persist(&path)?;
    Ok(path)
}

#[test]
fn taskbar_icon_always_uses_the_original_artwork_and_reuses_one_file() {
    let dir = tempfile::tempdir().unwrap();
    let original = write(dir.path()).unwrap();
    assert_eq!(write(dir.path()).unwrap(), original);
    assert_eq!(write(dir.path()).unwrap(), original);
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);

    let bytes = std::fs::read(&original).unwrap();
    assert_eq!(&bytes[..6], &[0, 0, 1, 0, 9, 0]);
    let icon = image::load_from_memory(&bytes).unwrap().into_rgba8();
    assert_eq!(icon.dimensions(), (256, 256));
    let original = image::load_from_memory(include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../nyaterm-app/assets/color/app/app-icon.png"
    )))
    .unwrap()
    .into_rgba8();
    assert_eq!(icon.as_raw(), original.as_raw());
}
