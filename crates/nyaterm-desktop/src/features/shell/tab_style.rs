use gpui::{Hsla, rgba};

/// Fill for a regular workspace tab. Pointer hover deliberately has no fill
/// override; only selection and an explicit custom tab color paint a surface.
pub(in crate::features) fn workspace_tab_background(
    selected: bool,
    custom_color: Option<u32>,
    selected_fill: Hsla,
) -> Hsla {
    match (custom_color, selected) {
        (Some(color), true) => rgba((color << 8) | 0x24).into(),
        (Some(color), false) => rgba((color << 8) | 0x14).into(),
        (None, true) => selected_fill,
        (None, false) => rgba(0x00000000).into(),
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Hsla, rgb, rgba};

    use super::workspace_tab_background;

    #[test]
    fn selected_fill_is_returned_unchanged() {
        let selected_fill = Hsla::from(rgba((0x131316 << 8) | 0x80));
        assert_eq!(
            workspace_tab_background(true, None, selected_fill),
            selected_fill
        );
        assert_eq!(
            workspace_tab_background(false, None, selected_fill),
            Hsla::from(rgba(0x00000000))
        );
    }

    #[test]
    fn custom_color_tabs_keep_exact_tint_alpha() {
        let selected_fill = Hsla::from(rgb(0x131316));
        assert_eq!(
            workspace_tab_background(true, Some(0x336699), selected_fill),
            Hsla::from(rgba((0x336699 << 8) | 0x24))
        );
        assert_eq!(
            workspace_tab_background(false, Some(0x336699), selected_fill),
            Hsla::from(rgba((0x336699 << 8) | 0x14))
        );
    }
}
