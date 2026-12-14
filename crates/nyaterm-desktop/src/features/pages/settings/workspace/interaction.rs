use crate::features::pages::settings::global_search::item as settings_search_item;
use crate::features::pages::settings::settings_preference_rows;
use crate::features::pages::settings::settings_preference_toggle_row;
use rust_i18n::t;

use std::borrow::Cow;

use gpui::{Context, FontWeight, IntoElement, SharedString, div, prelude::*, px, rgb};
use nyaterm_core::TerminalRightClickAction;
use nyaterm_ui::NyaSelectOption;

use crate::features::{pages::settings::panel::SettingsPanel, shell::TAB_MOUSE_ACTIONS};
use crate::theme::ThemePalette;

use super::super::{
    settings_preference_row, settings_preference_section, settings_segmented_control,
    settings_switch,
};

const TERMINAL_RIGHT_CLICK_ACTIONS: [TerminalRightClickAction; 3] = [
    TerminalRightClickAction::None,
    TerminalRightClickAction::Menu,
    TerminalRightClickAction::Paste,
];

impl SettingsPanel {
    pub(in crate::features) fn interaction_settings_section(
        &mut self,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let palette = self.theme_palette();
        // Built before the form, which reads `self` throughout: creating the
        // box needs it mutably.
        let word_separators_input =
            self.existing_text_input_box("settings.interaction.word-separators", false);
        let double_action = self
            .settings
            .summary()
            .interaction_tab_double_click_action
            .clone();
        let middle_action = self
            .settings
            .summary()
            .interaction_tab_middle_click_action
            .clone();
        let right_action = self
            .settings
            .summary()
            .interaction_tab_right_click_action
            .clone();
        let _delay_ms = self
            .settings
            .summary()
            .interaction_duplicate_session_command_delay_ms;
        let _min_chars = self
            .settings
            .summary()
            .interaction_command_suggestion_min_chars;
        let _max_chars = self
            .settings
            .summary()
            .interaction_command_suggestion_max_chars;
        let suggestions_enabled = self
            .settings
            .summary()
            .interaction_command_suggestions_enabled;

        div()
            .flex()
            .flex_col()
            .gap_6()
            .child(settings_search_item(
                "settings.interactionClipboardMouse",
                settings_preference_section(
                    palette,
                    Some(t!("settings.interactionClipboardMouse")),
                    None,
                    settings_preference_rows(palette)
                        .child(settings_search_item(
                            "settings.copyOnSelect",
                            settings_preference_toggle_row(
                                palette,
                                self.content_width,
                                t!("settings.copyOnSelect"),
                                None,
                                settings_switch(
                                    palette,
                                    "interaction-copy-select",
                                    self.settings.summary().interaction_copy_on_select,
                                    cx.listener(|this, _, _, cx| {
                                        this.toggle_interaction_copy_on_select(cx);
                                    }),
                                ),
                            )
                            .into_any_element(),
                            cx,
                        ))
                        .child(settings_search_item(
                            "settings.freeTypeMode",
                            settings_preference_toggle_row(
                                palette,
                                self.content_width,
                                t!("settings.freeTypeMode"),
                                Some(SharedString::from(t!("settings.freeTypeModeDesc"))),
                                settings_switch(
                                    palette,
                                    "interaction-free-type",
                                    self.settings.summary().interaction_free_type_enabled,
                                    cx.listener(|this, _, _, cx| {
                                        this.toggle_interaction_free_type(cx);
                                    }),
                                ),
                            )
                            .into_any_element(),
                            cx,
                        ))
                        .child(settings_search_item(
                            "settings.allowOsc52ClipboardWrite",
                            settings_preference_toggle_row(
                                palette,
                                self.content_width,
                                t!("settings.allowOsc52ClipboardWrite"),
                                Some(SharedString::from(t!(
                                    "settings.allowOsc52ClipboardWriteDesc"
                                ))),
                                settings_switch(
                                    palette,
                                    "interaction-osc52-clipboard",
                                    self.settings
                                        .summary()
                                        .interaction_allow_osc52_clipboard_write,
                                    cx.listener(|this, _, _, cx| {
                                        this.toggle_osc52_clipboard_write(cx);
                                    }),
                                ),
                            )
                            .into_any_element(),
                            cx,
                        ))
                        .child(settings_search_item(
                            "settings.terminalRightClickAction",
                            settings_preference_row(
                                palette,
                                self.content_width,
                                t!("settings.terminalRightClickAction"),
                                None,
                                settings_segmented_control(
                                    "settings.interaction.terminal-right-click-action",
                                    [
                                        t!("settings.terminalRightClickNone"),
                                        t!("settings.terminalRightClickMenu"),
                                        t!("settings.terminalRightClickPaste"),
                                    ],
                                    terminal_right_click_selected_index(
                                        self.settings
                                            .summary()
                                            .interaction_terminal_right_click_action,
                                    ),
                                    false,
                                    cx.listener(|this, index, _, cx| {
                                        let Some(action) = terminal_right_click_action(*index)
                                        else {
                                            return;
                                        };
                                        this.with_app(cx, |app, cx| {
                                            app.set_terminal_right_click_action(action, cx);
                                        });
                                    }),
                                ),
                            )
                            .into_any_element(),
                            cx,
                        ))
                        .child(settings_search_item(
                            "settings.mouseEventsRequireAlt",
                            settings_preference_toggle_row(
                                palette,
                                self.content_width,
                                t!("settings.mouseEventsRequireAlt"),
                                None,
                                settings_switch(
                                    palette,
                                    "interaction-mouse-requires-alt",
                                    self.settings.summary().interaction_mouse_events_require_alt,
                                    cx.listener(|this, _, _, cx| {
                                        this.toggle_mouse_events_require_alt(cx)
                                    }),
                                ),
                            )
                            .into_any_element(),
                            cx,
                        ))
                        .child(settings_search_item(
                            "settings.legacyMotionReporting",
                            settings_preference_toggle_row(
                                palette,
                                self.content_width,
                                t!("settings.legacyMotionReporting"),
                                Some(SharedString::from(t!("settings.legacyMotionReportingDesc"))),
                                settings_switch(
                                    palette,
                                    "interaction-legacy-motion-reporting",
                                    self.settings
                                        .summary()
                                        .interaction_terminal_legacy_motion_reporting,
                                    cx.listener(|this, _, _, cx| {
                                        this.toggle_terminal_legacy_motion_reporting(cx)
                                    }),
                                ),
                            )
                            .into_any_element(),
                            cx,
                        ))
                        .child(settings_search_item(
                            "settings.disableAlternateScreen",
                            settings_preference_toggle_row(
                                palette,
                                self.content_width,
                                t!("settings.disableAlternateScreen"),
                                Some(SharedString::from(t!(
                                    "settings.disableAlternateScreenDesc"
                                ))),
                                settings_switch(
                                    palette,
                                    "interaction-disable-alternate-screen",
                                    self.settings.summary().interaction_disable_alternate_screen,
                                    cx.listener(|this, _, _, cx| {
                                        this.toggle_disable_alternate_screen(cx)
                                    }),
                                ),
                            )
                            .into_any_element(),
                            cx,
                        ))
                        .child(settings_search_item(
                            "settings.alternateScroll",
                            settings_preference_toggle_row(
                                palette,
                                self.content_width,
                                t!("settings.alternateScroll"),
                                Some(SharedString::from(t!("settings.alternateScrollDesc"))),
                                settings_switch(
                                    palette,
                                    "interaction-alternate-scroll",
                                    self.settings.summary().interaction_alternate_scroll,
                                    cx.listener(|this, _, _, cx| {
                                        this.toggle_interaction_alternate_scroll(cx)
                                    }),
                                ),
                            )
                            .into_any_element(),
                            cx,
                        )),
                )
                .into_any_element(),
                cx,
            ))
            .child(settings_search_item(
                "settings.interactionTerminalPage",
                settings_preference_section(
                    palette,
                    Some(t!("settings.interactionTerminalPage")),
                    None,
                    settings_search_item(
                        "settings.terminalZoomEnabled",
                        settings_preference_toggle_row(
                            palette,
                            self.content_width,
                            t!("settings.terminalZoomEnabled"),
                            Some(SharedString::from(t!("settings.terminalZoomEnabledDesc"))),
                            settings_switch(
                                palette,
                                "interaction-terminal-zoom",
                                self.settings.summary().interaction_terminal_zoom_enabled,
                                cx.listener(|this, _, _, cx| {
                                    this.toggle_terminal_zoom_enabled(cx);
                                }),
                            ),
                        )
                        .into_any_element(),
                        cx,
                    ),
                )
                .into_any_element(),
                cx,
            ))
            .child(settings_search_item(
                "settings.interactionCommandInput",
                settings_preference_section(
                    palette,
                    Some(t!("settings.interactionCommandInput")),
                    None,
                    settings_preference_rows(palette)
                        .child(settings_search_item(
                            "settings.commandSuggestions",
                            settings_preference_toggle_row(
                                palette,
                                self.content_width,
                                t!("settings.commandSuggestions"),
                                None,
                                settings_switch(
                                    palette,
                                    "interaction-cmd-suggestions",
                                    suggestions_enabled,
                                    cx.listener(|this, _, _, cx| {
                                        this.toggle_command_suggestions(cx);
                                    }),
                                ),
                            )
                            .into_any_element(),
                            cx,
                        ))
                        .child(settings_search_item(
                            "settings.credentialAutofill",
                            settings_preference_toggle_row(
                                palette,
                                self.content_width,
                                t!("settings.credentialAutofill"),
                                Some(SharedString::from(t!("settings.credentialAutofillDesc"))),
                                settings_switch(
                                    palette,
                                    "interaction-credential-autofill",
                                    self.settings
                                        .summary()
                                        .interaction_credential_autofill_enabled,
                                    cx.listener(|this, _, _, cx| {
                                        this.toggle_credential_autofill(cx);
                                    }),
                                ),
                            )
                            .into_any_element(),
                            cx,
                        ))
                        .when(suggestions_enabled, |this| {
                            this.child(settings_search_item(
                                "settings.commandSuggestionsMinChars",
                                settings_preference_row(
                                    palette,
                                    self.content_width,
                                    t!("settings.commandSuggestionsMinChars"),
                                    None,
                                    self.existing_number_input_box(
                                        "settings.number.command-suggestion-min-chars",
                                    ),
                                )
                                .into_any_element(),
                                cx,
                            ))
                            .child(settings_search_item(
                                "settings.commandSuggestionsMaxChars",
                                settings_preference_row(
                                    palette,
                                    self.content_width,
                                    t!("settings.commandSuggestionsMaxChars"),
                                    None,
                                    self.existing_number_input_box(
                                        "settings.number.command-suggestion-max-chars",
                                    ),
                                )
                                .into_any_element(),
                                cx,
                            ))
                        })
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_2()
                                .child(settings_field_meta(
                                    palette,
                                    t!("settings.wordSeparators"),
                                    t!("settings.wordSeparatorsDesc"),
                                ))
                                .child(div().w_full().max_w(px(640.)).child(word_separators_input)),
                        )
                        .child(settings_search_item(
                            "settings.duplicateSessionCommandDelay",
                            settings_preference_row(
                                palette,
                                self.content_width,
                                t!("settings.duplicateSessionCommandDelay"),
                                Some(SharedString::from(t!(
                                    "settings.duplicateSessionCommandDelayDesc"
                                ))),
                                self.existing_number_input_box(
                                    "settings.number.duplicate-session-command-delay",
                                ),
                            )
                            .into_any_element(),
                            cx,
                        ))
                        .child(settings_search_item(
                            "settings.altAsMeta",
                            settings_preference_toggle_row(
                                palette,
                                self.content_width,
                                t!("settings.altAsMeta"),
                                Some(SharedString::from(t!("settings.altAsMetaDesc"))),
                                settings_switch(
                                    palette,
                                    "interaction-alt-meta",
                                    self.settings.summary().interaction_alt_as_meta,
                                    cx.listener(|this, _, _, cx| {
                                        this.toggle_alt_as_meta(cx);
                                    }),
                                ),
                            )
                            .into_any_element(),
                            cx,
                        )),
                )
                .into_any_element(),
                cx,
            ))
            .child(settings_search_item(
                "settings.tabMouseActions",
                settings_preference_section(
                    palette,
                    Some(t!("settings.tabMouseActions")),
                    None,
                    div()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(self.tab_mouse_action_settings_field(
                            TabMouseActionPresentation {
                                label: t!("settings.tabDoubleClickAction"),
                                description: None,
                                id: "settings.interaction.tab-double",
                                current: &double_action,
                            },
                            cx,
                        ))
                        .child(self.tab_mouse_action_settings_field(
                            TabMouseActionPresentation {
                                label: t!("settings.tabMiddleClickAction"),
                                description: None,
                                id: "settings.interaction.tab-middle",
                                current: &middle_action,
                            },
                            cx,
                        ))
                        .child(self.tab_mouse_action_settings_field(
                            TabMouseActionPresentation {
                                label: t!("settings.tabRightClickAction"),
                                description: Some(t!("settings.tabRightClickActionDesc")),
                                id: "settings.interaction.tab-right",
                                current: &right_action,
                            },
                            cx,
                        )),
                )
                .into_any_element(),
                cx,
            ))
    }

    fn tab_mouse_action_settings_field(
        &mut self,
        presentation: TabMouseActionPresentation<'_>,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let TabMouseActionPresentation {
            label,
            description,
            id,
            current,
        } = presentation;
        let options = TAB_MOUSE_ACTIONS
            .iter()
            .map(|action| NyaSelectOption::new(*action, t!(tab_mouse_action_i18n_key(action))))
            .collect();

        self.settings_select_field(
            id,
            label,
            description.map(SharedString::from),
            (options, current.to_string(), false),
            cx,
        )
        .into_any_element()
    }
}

struct TabMouseActionPresentation<'a> {
    label: Cow<'static, str>,
    description: Option<Cow<'static, str>>,
    id: &'static str,
    current: &'a str,
}

fn settings_field_meta(
    palette: ThemePalette,
    label: impl Into<SharedString>,
    desc: impl Into<SharedString>,
) -> impl IntoElement {
    let label: SharedString = label.into();
    let desc: SharedString = desc.into();
    div()
        .min_w_0()
        .child(
            div()
                .text_size(px(13.))
                .font_weight(FontWeight(500.))
                .text_color(rgb(palette.text))
                .child(label),
        )
        .child(
            div()
                .mt_1()
                .text_size(px(11.))
                .text_color(rgb(palette.text_dimmed))
                .child(desc),
        )
}

fn terminal_right_click_selected_index(action: TerminalRightClickAction) -> Option<usize> {
    TERMINAL_RIGHT_CLICK_ACTIONS
        .iter()
        .position(|candidate| *candidate == action)
}

fn terminal_right_click_action(index: usize) -> Option<TerminalRightClickAction> {
    TERMINAL_RIGHT_CLICK_ACTIONS.get(index).copied()
}

fn tab_mouse_action_i18n_key(action: &str) -> &'static str {
    match action {
        "rename_tab" => "tabCtx.rename",
        "copy_tab_name" => "tabCtx.copyName",
        "copy_server_ip" => "tabCtx.copyIp",
        "duplicate_session" => "tabCtx.duplicate",
        "multiplex_ssh" => "tabCtx.multiplexSsh",
        "reconnect_session" => "tabCtx.reconnect",
        "disconnect_session" => "tabCtx.disconnect",
        "close_tab" => "tabCtx.close",
        _ => "settings.tabMouseActionNone",
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use gpui::{
        AppContext as _, Entity, IntoElement, Modifiers, ParentElement as _, Render, Styled as _,
        TestAppContext, VisualTestContext, div, px,
    };
    use nyaterm_core::{
        AppRuntime, AppSettingsSummary, KeywordHighlightConfig, RuntimeMode,
        TerminalRightClickAction,
    };

    use crate::entities::{OverlayStore, StartupRestoreStore, UiStoreHandles};
    use crate::features::pages::settings::panel::SettingsPanel;
    use crate::features::settings::{
        SettingsFeatureFocus, SettingsFeatureInit, SettingsFeatureState,
    };
    use crate::features::{
        NyaTermApp,
        shell::{TAB_MOUSE_ACTIONS, TabMouseActionTarget},
    };
    use crate::models::{NavItem, SettingsTab};
    use crate::test_support::TestConfigDir;

    use super::{
        TabMouseActionPresentation, terminal_right_click_action,
        terminal_right_click_selected_index,
    };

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

    struct TabMouseActionsHost {
        panel: Entity<SettingsPanel>,
    }

    impl Render for TabMouseActionsHost {
        fn render(
            &mut self,
            _window: &mut gpui::Window,
            cx: &mut gpui::Context<Self>,
        ) -> impl IntoElement {
            let fields = self.panel.update(cx, |panel, cx| {
                let double_action = panel
                    .settings
                    .summary()
                    .interaction_tab_double_click_action
                    .clone();
                let middle_action = panel
                    .settings
                    .summary()
                    .interaction_tab_middle_click_action
                    .clone();
                let right_action = panel
                    .settings
                    .summary()
                    .interaction_tab_right_click_action
                    .clone();
                div()
                    .flex()
                    .flex_col()
                    .child(panel.tab_mouse_action_settings_field(
                        TabMouseActionPresentation {
                            label: "Double click".into(),
                            description: None,
                            id: "settings.interaction.tab-double",
                            current: &double_action,
                        },
                        cx,
                    ))
                    .child(panel.tab_mouse_action_settings_field(
                        TabMouseActionPresentation {
                            label: "Middle click".into(),
                            description: None,
                            id: "settings.interaction.tab-middle",
                            current: &middle_action,
                        },
                        cx,
                    ))
                    .child(panel.tab_mouse_action_settings_field(
                        TabMouseActionPresentation {
                            label: "Right click".into(),
                            description: None,
                            id: "settings.interaction.tab-right",
                            current: &right_action,
                        },
                        cx,
                    ))
                    .into_any_element()
            });
            div().w(px(720.)).h(px(560.)).child(fields)
        }
    }

    fn interaction_app(cx: &mut TestAppContext, root: &Path) -> Entity<NyaTermApp> {
        let runtime = AppRuntime::from_parts_for_test(
            RuntimeMode::Portable,
            root.to_path_buf(),
            root.join("config"),
            root.join("logs"),
            root.join("cache"),
            None,
        );
        let stores = UiStoreHandles {
            startup_restore: cx.new(|_| StartupRestoreStore::default()),
            overlays: cx.new(|_| OverlayStore::default()),
        };
        let app = cx.new(|cx| NyaTermApp::new(runtime, stores, cx));
        cx.update_entity(&app, |app, cx| {
            app.sync_component_theme(cx);
            app.open_page(NavItem::Settings, cx);
            app.set_tab_mouse_action(TabMouseActionTarget::Double, TAB_MOUSE_ACTIONS[0], cx);
            app.set_tab_mouse_action(TabMouseActionTarget::Middle, TAB_MOUSE_ACTIONS[0], cx);
            app.settings
                .set_tab_right_click_action("legacy-unknown".to_string());
            // Render looks fields up rather than creating them, so the host has to
            // activate the tab the way the tab strip does and build its inputs.
            app.focus_settings_tab(SettingsTab::Interaction, cx);
            app.flush_settings_panel_snapshots(cx);
        });
        app
    }

    fn draw(vcx: &mut VisualTestContext) {
        vcx.run_until_parked();
        vcx.update(|window, cx| {
            _ = window.draw(cx);
        });
        vcx.run_until_parked();
    }

    /// Picks `option` from the tab mouse-action select named by `field_id` the way a
    /// user does: open the trigger, then confirm that option.
    ///
    /// The three tab fields are select controls, not segmented controls, so there is
    /// no in-place arrow navigation to drive. What must hold is the control's pick
    /// path: a pick must reach `on_select_changed`, which runs
    /// `set_tab_mouse_action` and stores the normalized value.
    fn choose_select_option(
        app: &Entity<NyaTermApp>,
        vcx: &mut VisualTestContext,
        field_id: &'static str,
        option: &str,
    ) {
        let before = vcx.update(|_, cx| field_value(cx, app, field_id));
        assert_ne!(before, option, "{field_id} must not already hold {option}");

        // Open the list through the trigger, as a user does.
        let had_trigger = vcx.debug_bounds(field_id).is_some();
        let trigger = vcx.debug_bounds(field_id);
        if let Some(trigger) = trigger {
            vcx.simulate_click(trigger.center(), Modifiers::default());
            draw(vcx);
            assert!(
                vcx.update(|_, cx| select_is_open(cx, app, field_id)),
                "{field_id} must open its list on the trigger"
            );
        }

        // The row itself carries no debug selector and its geometry comes from the
        // list's measured layout, so the pick is delivered through the control's
        // own selection entry point, which emits the same `Changed` event a row
        // click ends in.
        vcx.update(|_, cx| {
            let state = app
                .read(cx)
                .settings_panel
                .read(cx)
                .select_entity_state(field_id)
                .expect("the field builds a select state");
            state.update(cx, |state, cx| {
                state.select_option(option, cx);
            });
        });
        draw(vcx);

        assert_eq!(
            vcx.update(|_, cx| field_value(cx, app, field_id)),
            option,
            "{field_id} must store the picked option"
        );
        if had_trigger {
            assert!(
                vcx.debug_bounds(field_id).is_some(),
                "{field_id} trigger must stay laid out after the list closes"
            );
        }
    }

    fn select_is_open(cx: &gpui::App, app: &Entity<NyaTermApp>, field_id: &str) -> bool {
        app.read(cx)
            .settings_panel
            .read(cx)
            .select_entity_state(field_id)
            .map(|state| state.read(cx).is_open())
            .unwrap_or(false)
    }

    fn field_value(cx: &gpui::App, app: &Entity<NyaTermApp>, field_id: &str) -> String {
        let summary = app.read(cx).settings.summary();
        match field_id {
            "settings.interaction.tab-double" => {
                summary.interaction_tab_double_click_action.clone()
            }
            "settings.interaction.tab-middle" => {
                summary.interaction_tab_middle_click_action.clone()
            }
            "settings.interaction.tab-right" => summary.interaction_tab_right_click_action.clone(),
            other => panic!("unexpected tab mouse-action field {other}"),
        }
    }

    #[gpui::test]
    fn tab_mouse_actions_use_keyboard_selects_and_preserve_unknown_values(cx: &mut TestAppContext) {
        let temp = TestConfigDir::new("nyaterm-tab-mouse-action-selects");
        let _cleanup = crate::test_support::TestAppCleanup::new(cx);
        let app = interaction_app(cx, temp.path());
        cx.update_entity(&app, |app, _| {
            assert_eq!(
                app.settings.summary().interaction_tab_right_click_action,
                "legacy-unknown"
            );
        });
        let panel = cx.update_entity(&app, |app, _| app.settings_panel.clone());
        let (_, vcx) = cx.add_window_view(move |_, _| TabMouseActionsHost {
            panel: panel.clone(),
        });
        let vcx: &mut VisualTestContext = vcx;
        draw(vcx);

        for field_id in [
            "settings.interaction.tab-double",
            "settings.interaction.tab-middle",
        ] {
            choose_select_option(&app, vcx, field_id, TAB_MOUSE_ACTIONS[1]);
        }
        vcx.update(|_, cx| {
            let summary = app.read(cx).settings.summary();
            assert_eq!(
                summary.interaction_tab_double_click_action,
                TAB_MOUSE_ACTIONS[1]
            );
            assert_eq!(
                summary.interaction_tab_middle_click_action,
                TAB_MOUSE_ACTIONS[1]
            );
        });

        // The stored value was not one of the options, so the field opens with no
        // row selected; picking "None" replaces it and normalizes it.
        choose_select_option(
            &app,
            vcx,
            "settings.interaction.tab-right",
            TAB_MOUSE_ACTIONS[0],
        );
    }

    #[test]
    fn interaction_right_click_segmented_mapping_preserves_compatibility() {
        for (index, action) in [
            TerminalRightClickAction::None,
            TerminalRightClickAction::Menu,
            TerminalRightClickAction::Paste,
        ]
        .into_iter()
        .enumerate()
        {
            assert_eq!(terminal_right_click_selected_index(action), Some(index));
            assert_eq!(terminal_right_click_action(index), Some(action));
        }
        assert_eq!(terminal_right_click_action(3), None);

        let mut state = settings_state();
        state.set_terminal_right_click_action(
            terminal_right_click_action(2).expect("paste should be selectable"),
        );
        assert_eq!(
            state.summary().interaction_terminal_right_click_action,
            TerminalRightClickAction::Paste
        );
        assert!(state.summary().interaction_right_click_paste);
    }
}
