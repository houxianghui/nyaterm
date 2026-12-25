use std::borrow::Cow;

use gpui::{
    App, ClickEvent, FontWeight, IntoElement, Role, SharedString, Window, div, prelude::*, px, rgb,
    rgba,
};

use crate::theme::ThemePalette;
use nyaterm_ui::icons::mono_icon;
use nyaterm_ui::{NyaButton, NyaSegmentedControl, NyaSwitch, radius_xl};

use super::super::NyaTermApp;

mod ai;
mod flush;
mod global_search;
mod inputs;
pub(in crate::features) mod panel;
mod security;
mod sync_backup;
mod tab_strip;
mod terminal;
mod transfer;
mod translation;
mod workspace;

// Row controls share one width regardless of their component type. Stacked
// fields and toolbar controls take their width from their own containers.
const SETTINGS_ROW_CONTROL_WIDTH_PX: f32 =
    nyaterm_ui::presentation::forms::SETTINGS_CONTROL_WIDTH_PX;

impl NyaTermApp {
    pub(in crate::features) fn settings_view(
        &mut self,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        self.request_settings_panel_refresh(cx);
        self.settings_panel
            .clone()
            .cached(crate::features::layout::cached_panel_style())
    }
}

pub(super) fn settings_form_section(
    palette: ThemePalette,
    title: Option<Cow<'static, str>>,
    desc: Option<Cow<'static, str>>,
    content: impl IntoElement,
) -> impl IntoElement {
    settings_form_section_with_action(palette, title, desc, None, content)
}

pub(super) fn settings_form_section_with_action(
    palette: ThemePalette,
    title: Option<Cow<'static, str>>,
    desc: Option<Cow<'static, str>>,
    header_action: Option<gpui::AnyElement>,
    content: impl IntoElement,
) -> impl IntoElement {
    let has_header = title.is_some() || desc.is_some() || header_action.is_some();
    div()
        .flex_none()
        .rounded(radius_xl())
        .border_1()
        .border_color(rgba((palette.border << 8) | 0xb3))
        .bg(rgba((palette.surface << 8) | 0x99))
        .overflow_hidden()
        .when(has_header, |this| {
            this.child(
                div()
                    .px_4()
                    .py_4()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .when_some(title, |this, title| {
                                this.child(
                                    div()
                                        .text_size(nyaterm_ui::typography::UI_BODY_REMS)
                                        .font_weight(FontWeight(600.))
                                        .text_color(rgb(palette.text))
                                        .child(title),
                                )
                            })
                            .when_some(desc, |this, desc| {
                                this.child(
                                    div()
                                        .text_size(nyaterm_ui::typography::UI_CAPTION_REMS)
                                        .text_color(rgb(palette.text_dimmed))
                                        .child(desc),
                                )
                            }),
                    )
                    .when_some(header_action, |this, action| {
                        this.child(div().flex_none().flex().items_center().child(action))
                    }),
            )
        })
        .child(div().px_4().py_4().flex().flex_col().gap_4().child(content))
}

pub(super) use nyaterm_ui::presentation::forms::settings_preference_rows;

pub(super) fn settings_preference_section(
    palette: ThemePalette,
    title: Option<Cow<'static, str>>,
    desc: Option<Cow<'static, str>>,
    content: impl IntoElement,
) -> impl IntoElement {
    settings_preference_section_with_action(palette, title, desc, None, content)
}

pub(super) fn settings_preference_section_with_action(
    palette: ThemePalette,
    title: Option<Cow<'static, str>>,
    desc: Option<Cow<'static, str>>,
    action: Option<gpui::AnyElement>,
    content: impl IntoElement,
) -> impl IntoElement {
    nyaterm_ui::presentation::forms::settings_section_body(
        palette,
        title.map(|title| div().child(title).into_any_element()),
        desc.map(SharedString::from),
        action,
        content.into_any_element(),
        nyaterm_ui::presentation::forms::SettingsSectionStyle::Grouped,
    )
}

pub(super) fn settings_preference_row(
    palette: ThemePalette,
    content_width: f32,
    label: impl Into<SharedString>,
    desc: Option<SharedString>,
    control: impl IntoElement,
) -> gpui::Div {
    nyaterm_ui::presentation::forms::settings_preference_row_body(
        palette,
        (content_width - 2. * nyaterm_ui::presentation::forms::SETTINGS_PREFERENCE_GROUP_INSET_PX)
            .max(0.),
        label.into(),
        desc,
        control.into_any_element(),
        SETTINGS_ROW_CONTROL_WIDTH_PX,
    )
}

/// Switches use their intrinsic width so explanations can occupy the whole row.
pub(super) fn settings_preference_toggle_row(
    palette: ThemePalette,
    content_width: f32,
    label: impl Into<SharedString>,
    desc: Option<SharedString>,
    control: impl IntoElement,
) -> gpui::Div {
    nyaterm_ui::presentation::forms::settings_preference_row_body(
        palette,
        (content_width - 2. * nyaterm_ui::presentation::forms::SETTINGS_PREFERENCE_GROUP_INSET_PX)
            .max(0.),
        label.into(),
        desc,
        control.into_any_element(),
        0.,
    )
}

fn settings_preference_disclosure_row(
    palette: ThemePalette,
    content_width: f32,
    id: impl Into<SharedString>,
    title: SharedString,
    description: SharedString,
    expanded: bool,
) -> gpui::Stateful<gpui::Div> {
    let id = id.into();
    let chevron = if expanded {
        "icons/chevron-down.svg"
    } else {
        "icons/fe/forward.svg"
    };
    settings_preference_toggle_row(
        palette,
        content_width,
        title.clone(),
        Some(description.clone()),
        mono_icon(chevron, rgb(palette.text_muted).into(), 16.),
    )
    .id(id.clone())
    .debug_selector(move || id.to_string())
    .role(Role::Button)
    .aria_label(title)
    .aria_description(description)
    .aria_expanded(expanded)
    .focusable()
    .tab_stop(true)
    .cursor_pointer()
    .hover(move |row| row.bg(rgb(palette.hover)))
    .focus_visible(move |row| row.bg(rgb(palette.hover)))
}

/// Labels and controls stay centered, including rows without a description.
pub(super) fn settings_form_row(
    palette: ThemePalette,
    label: impl Into<SharedString>,
    desc: Option<SharedString>,
    control: impl IntoElement,
) -> gpui::Div {
    nyaterm_ui::presentation::forms::settings_form_row_body(
        palette,
        label.into(),
        desc,
        control.into_any_element(),
        SETTINGS_ROW_CONTROL_WIDTH_PX,
    )
}

/// Settings actions use the same height as neighboring inputs and selects.
fn settings_button(
    id: impl Into<String>,
    label: impl Into<SharedString>,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> NyaButton {
    NyaButton::new(id.into(), label)
        .form_control()
        .on_click(on_click)
}

/// Gives an input a definite width inside a content-sized settings row control slot.
pub(super) fn settings_input_control(input: impl IntoElement) -> gpui::Div {
    div()
        .w(px(SETTINGS_ROW_CONTROL_WIDTH_PX))
        .max_w_full()
        .min_w_0()
        .flex()
        .child(div().min_w_0().flex_1().child(input))
}

/// Keeps an input and its trailing action on one line in a settings row.
pub(super) fn settings_input_action_control(
    width: f32,
    input: impl IntoElement,
    action: impl IntoElement,
) -> impl IntoElement {
    div()
        .w(px(width))
        .max_w_full()
        .min_w_0()
        .flex()
        .items_center()
        .gap_2()
        .child(div().min_w_0().flex_1().child(input))
        .child(div().flex_none().child(action))
}

/// Maps a persisted value to its segmented option without inventing a selection.
pub(super) fn settings_segmented_selected_index<T: PartialEq>(
    options: &[T],
    selected: &T,
) -> Option<usize> {
    options.iter().position(|option| option == selected)
}

pub(super) fn settings_segmented_control(
    id: impl Into<String>,
    labels: impl IntoIterator<Item = impl Into<SharedString>>,
    selected_index: Option<usize>,
    disabled: bool,
    on_select: impl Fn(&usize, &mut Window, &mut App) + 'static,
) -> NyaSegmentedControl {
    NyaSegmentedControl::new(id.into())
        .items(labels)
        .selected_index(selected_index)
        .disabled(disabled)
        .on_select(on_select)
}

/// Compact on/off switch control (Tauri SettingSwitch look).
pub(in crate::features::pages) fn settings_switch(
    palette: ThemePalette,
    id: impl Into<String>,
    checked: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    settings_switch_with_enabled(palette, id, checked, true, on_click)
}

pub(super) fn settings_switch_with_enabled(
    _palette: ThemePalette,
    id: impl Into<String>,
    checked: bool,
    enabled: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    NyaSwitch::new(id.into())
        .checked(checked)
        .disabled(!enabled)
        .on_click(move |_, window, cx| {
            if enabled {
                on_click(&ClickEvent::default(), window, cx);
            }
        })
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;
    use nyaterm_core::{AppSettingsSummary, KeywordHighlightConfig};

    use crate::features::settings::{
        SettingsFeatureFocus, SettingsFeatureInit, SettingsFeatureState,
    };

    use super::settings_segmented_selected_index;

    fn settings_state() -> SettingsFeatureState {
        let cx = TestAppContext::single();
        let _test_app_cleanup = crate::test_support::TestAppCleanup::new(&cx);
        let focus = || cx.update(|cx| cx.focus_handle());
        SettingsFeatureState::new(
            SettingsFeatureInit {
                summary: AppSettingsSummary::default(),
                system_appearance: Default::default(),
                keyword_config: KeywordHighlightConfig::default(),
                store_path: String::new(),
                store_message: String::new(),
                store_ready: true,
                ui_font_options: vec!["Inter".to_string()],
                terminal_font_options: vec!["JetBrains Mono".to_string()],
            },
            SettingsFeatureFocus {
                search_engine: focus(),
                keyword_highlight: focus(),
                keybindings: focus(),
            },
        )
    }

    #[test]
    fn settings_segmented_selected_index_matches_only_known_values() {
        let levels = ["warn", "info", "debug"];
        assert_eq!(settings_segmented_selected_index(&levels, &"info"), Some(1));
        assert_eq!(settings_segmented_selected_index(&levels, &"trace"), None);

        let retention_days = [3, 7, 14, 30];
        assert_eq!(
            settings_segmented_selected_index(&retention_days, &14),
            Some(2)
        );
        assert_eq!(
            settings_segmented_selected_index(&retention_days, &99),
            None
        );
    }

    #[test]
    fn settings_segmented_diagnostics_updates_only_the_selected_draft_field() {
        let mut state = settings_state();
        let mut expected = state.summary().clone();
        expected.diagnostics_level = "debug".to_string();
        assert!(state.set_diagnostics_level("debug"));
        assert_eq!(state.summary(), &expected);

        expected.diagnostics_retention_days = 14;
        assert!(state.set_diagnostics_retention_days(14));
        assert_eq!(state.summary(), &expected);
    }
}
