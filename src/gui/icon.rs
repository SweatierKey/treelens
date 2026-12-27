use egui::IconData;

const ICON_PNG: &[u8] = include_bytes!("../../assets/icon.png");

/// Decode the embedded PNG application icon into an [`egui::IconData`].
pub fn load_app_icon() -> Option<IconData> {
    let img = image::load_from_memory_with_format(ICON_PNG, image::ImageFormat::Png).ok()?;
    let rgba = img.to_rgba8();
    let (width, height) = rgba.dimensions();
    Some(IconData {
        rgba: rgba.into_raw(),
        width,
        height,
    })
}
