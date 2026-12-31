use gpui::{App, Context, IntoElement, SharedString, Window};
use nyaterm_ui::NyaSegmentedControl;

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

pub(in crate::features::pages) use nyaterm_settings_gpui::forms::settings_switch;
pub(super) use nyaterm_settings_gpui::forms::{
    settings_button, settings_form_row, settings_form_section, settings_input_action_control,
    settings_input_control, settings_preference_disclosure_row, settings_preference_row,
    settings_preference_rows, settings_preference_section, settings_preference_section_with_action,
    settings_preference_toggle_row, settings_switch_with_enabled,
};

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
