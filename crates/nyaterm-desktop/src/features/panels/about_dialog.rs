use nyaterm_i18n::t;

use gpui::{
    Animation, AnimationExt as _, AppContext as _, Context, Entity, FontWeight, IntoElement,
    Render, Subscription, Window, div, prelude::*, px, rgb,
};
use nyaterm_core::packaging;
use nyaterm_core::runtime::RuntimeMode;
use nyaterm_ui::icons::{ABOUT_ENTRANCE_DURATION, AboutBrandReveal};
use nyaterm_ui::{NyaButton, NyaButtonVariant, NyaDialogWindowExt as _};

use crate::features::NyaTermApp;
use crate::features::shell::gpui_code_font_family;
use crate::features::view_widgets::nyaterm_app_icon;

#[cfg(windows)]
fn conpty_display() -> String {
    use nyaterm_transport::local_conpty::{BUNDLED_VERSION, Backend, status};

    let status = status();
    let bundled = t!("about.conptyBundled", version = BUNDLED_VERSION).to_string();
    let system = if status.fallback {
        t!("about.conptySystemFallback").to_string()
    } else {
        t!("about.conptySystem").to_string()
    };
    if !status.available {
        t!("about.conptyUnavailable").to_string()
    } else if status.active_bundled > 0 && status.active_system > 0 {
        t!("about.conptyMixed", version = BUNDLED_VERSION).to_string()
    } else if status.active_bundled > 0 {
        bundled
    } else if status.active_system > 0 {
        system
    } else if let Some(last) = status.last_used {
        let source = match last {
            Backend::Bundled => bundled,
            Backend::System => system,
        };
        t!("about.conptyLastUsed", source = source).to_string()
    } else {
        t!("about.conptyNotStarted").to_string()
    }
}

struct AboutDialog {
    app: Entity<NyaTermApp>,
    _app_subscription: Subscription,
}

impl AboutDialog {
    fn new(app: Entity<NyaTermApp>, cx: &mut Context<Self>) -> Self {
        let app_subscription = cx.observe(&app, |_, _, cx| cx.notify());
        Self {
            app,
            _app_subscription: app_subscription,
        }
    }
}

impl Render for AboutDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let reduce_motion = cx.reduce_motion();
        let (palette, runtime_mode) = {
            let app = self.app.read(cx);
            (app.theme_palette(), app.runtime.mode())
        };

        let (support_info, support_rows) = {
            let mut support_info = format!(
                "NyaTerm {}\nOS: {}\nArchitecture: {}\nMode: {:?}",
                env!("CARGO_PKG_VERSION"),
                std::env::consts::OS,
                std::env::consts::ARCH,
                runtime_mode
            );
            let runtime_label = match runtime_mode {
                RuntimeMode::Portable => t!("about.portable"),
                RuntimeMode::Installed => t!("about.installed"),
            };
            let mut support_rows = vec![
                (t!("about.version"), env!("CARGO_PKG_VERSION").to_string()),
                (
                    t!("about.operatingSystem"),
                    std::env::consts::OS.to_string(),
                ),
                (t!("about.architecture"), std::env::consts::ARCH.to_string()),
                (t!("about.runtime"), runtime_label.to_string()),
            ];
            if let Some(package_manager) = packaging::external_package_manager() {
                support_info.push_str(&format!("\nPackageManager: {package_manager}"));
                support_rows.push((t!("about.packageManager"), package_manager.to_string()));
            }
            #[cfg(windows)]
            {
                let display = conpty_display();
                support_info.push_str(&format!("\nLocal Terminal ConPTY: {display}"));
                support_rows.push((t!("about.conpty"), display));
            }
            (support_info, support_rows)
        };

        let brand_name = nyaterm_core::app_identity::AppFlavor::current().display_name();
        let version_label = format!("v{}", env!("CARGO_PKG_VERSION"));
        let brand_header = if reduce_motion {
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .text_size(nyaterm_ui::typography::UI_PAGE_TITLE_REMS)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(palette.text))
                        .child(brand_name),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(palette.text_muted))
                        .child(version_label),
                )
                .into_any_element()
        } else {
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap_2()
                .with_animation(
                    "about-brand-reveal",
                    Animation::new(ABOUT_ENTRANCE_DURATION),
                    move |container, progress| {
                        let reveal = AboutBrandReveal::entrance(progress);
                        container
                            .child(
                                div()
                                    .relative()
                                    .top(px(reveal.title_offset_y_px))
                                    .opacity(reveal.title_opacity)
                                    .text_size(nyaterm_ui::typography::UI_PAGE_TITLE_REMS)
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(palette.text))
                                    .child(brand_name),
                            )
                            .child(
                                div()
                                    .relative()
                                    .top(px(reveal.meta_offset_y_px))
                                    .opacity(reveal.meta_opacity)
                                    .text_xs()
                                    .text_color(rgb(palette.text_muted))
                                    .child(version_label.clone()),
                            )
                    },
                )
                .into_any_element()
        };

        let website_app = self.app.clone();
        let issues_app = self.app.clone();

        div()
            .id("about-dialog-content")
            .debug_selector(|| "about-dialog-content".to_string())
            .w_full()
            .p_2()
            .flex()
            .flex_col()
            .items_center()
            .gap_4()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .debug_selector(|| "about-logo".to_string())
                            .child(nyaterm_app_icon(palette, 96.)),
                    )
                    .child(brand_header),
            )
            .child(
                div()
                    .px_3()
                    .text_xs()
                    .line_height(nyaterm_ui::typography::UI_CAPTION_LINE)
                    .text_center()
                    .text_color(rgb(palette.text_muted))
                    .child(t!("about.description")),
            )
            .child(
                div()
                    .w_full()
                    .p_3()
                    .rounded(px(6.))
                    .border_1()
                    .border_color(rgb(palette.border))
                    .bg(rgb(palette.surface))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_3()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight(500.))
                                    .text_color(rgb(palette.text))
                                    .child(t!("about.supportInfo")),
                            )
                            .child(
                                NyaButton::new("about-copy-support", t!("about.copySupportInfo"))
                                    .icon("icons/copy.svg")
                                    .small()
                                    .variant(NyaButtonVariant::Ghost)
                                    .tooltip(t!("about.copySupportInfo"))
                                    .on_click(cx.listener(move |_, _, window, cx| {
                                        use nyaterm_ui::notification::{
                                            NyaNotificationKind, NyaNotificationWindowExt as _,
                                        };
                                        cx.write_clipboard(
                                            gpui::ClipboardKind::Standard,
                                            gpui::ClipboardItem::new_string(support_info.clone()),
                                        );
                                        window.notify_operation(
                                            "support-info-copied",
                                            NyaNotificationKind::Success,
                                            t!("about.supportInfoCopied"),
                                            cx,
                                        );
                                    })),
                            ),
                    )
                    .child(div().flex().flex_col().gap_1p5().children(
                        support_rows.into_iter().map(|(label, value)| {
                            div()
                                .w_full()
                                .flex()
                                .items_start()
                                .gap_4()
                                .text_xs()
                                .line_height(nyaterm_ui::typography::UI_CAPTION_LINE)
                                .child(
                                    div()
                                        .flex_shrink_0()
                                        .text_color(rgb(palette.text_muted))
                                        .child(label),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .text_right()
                                        .font_family(gpui_code_font_family())
                                        .text_color(rgb(palette.text))
                                        .child(value),
                                )
                        }),
                    )),
            )
            .child(
                div()
                    .pt_2()
                    .w_full()
                    .flex()
                    .gap_3()
                    .child(
                        div().flex_1().min_w_0().child(
                            NyaButton::new("about-website", t!("about.website"))
                                .small()
                                .full_width()
                                .on_click(cx.listener(move |_, _, _, cx| {
                                    website_app.update(cx, |app, cx| {
                                        app.open_external_url_for_ui("https://nyaterm.app", cx);
                                    });
                                })),
                        ),
                    )
                    .child(
                        div().flex_1().min_w_0().child(
                            NyaButton::new("about-issues", t!("about.issues"))
                                .small()
                                .full_width()
                                .on_click(cx.listener(move |_, _, _, cx| {
                                    issues_app.update(cx, |app, cx| {
                                        app.open_external_url_for_ui(
                                            "https://github.com/nyakang/nyaterm/issues",
                                            cx,
                                        );
                                    });
                                })),
                        ),
                    ),
            )
    }
}

impl NyaTermApp {
    pub(in crate::features) fn open_about(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if window.has_active_nya_dialog(cx) {
            return;
        }
        let app = cx.entity();
        let content = cx.new(|cx| AboutDialog::new(app, cx));
        window.open_nya_dialog(cx, move |dialog, _, _| {
            dialog.width(440.).content(content.clone())
        });
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use gpui::{AppContext as _, Context, Render, TestAppContext, Window, div};
    use nyaterm_ui::icons::ABOUT_ENTRANCE_DURATION;
    use nyaterm_ui::{NyaDialogWindowExt as _, nya_root};

    use crate::features::test_support::app_with_visible_local_session;
    use crate::test_support::{TestAppCleanup, TestConfigDir};

    struct Host;

    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl gpui::IntoElement {
            div()
        }
    }

    #[test]
    fn about_dialog_reopens_with_the_static_original_logo() {
        let root = TestConfigDir::new("nyaterm-about-dialog-animation");
        let mut cx = TestAppContext::single();
        let _cleanup = TestAppCleanup::new(&cx);
        let app = app_with_visible_local_session(&mut cx, root.path(), "about-animation");
        app.update(&mut cx, |app, cx| app.sync_component_theme(cx));
        let host = cx.new(|_| Host);
        let (_, ref mut cx) = cx.add_window_view(move |window, cx| nya_root(host, window, cx));

        cx.update(|window, cx| {
            app.update(cx, |app, cx| app.open_about(window, cx));
        });
        cx.run_until_parked();
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            assert!(window.has_active_nya_dialog(cx));
        });

        assert!(cx.debug_bounds("about-logo").is_some());

        // Advance past the brand entrance choreography before reopening.
        cx.advance_clock(ABOUT_ENTRANCE_DURATION);
        cx.update(|window, cx| window.draw(cx).clear(cx));

        // Dismiss and re-enter: the original static logo mounts cleanly.
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        cx.advance_clock(Duration::from_millis(250));
        cx.run_until_parked();
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            assert!(!window.has_active_nya_dialog(cx));
            app.update(cx, |app, cx| app.open_about(window, cx));
        });
        cx.run_until_parked();
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            assert!(window.has_active_nya_dialog(cx));
        });
        assert!(cx.debug_bounds("about-logo").is_some());
    }
}
