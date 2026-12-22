//! Application window options; shell widgets and placement live in nyaterm-ui.
use gpui::{App, WindowOptions};
#[cfg(test)]
use gpui::{Entity, Render, Window, WindowHandle};
use nyaterm_ui::NyaWindowHandle;
pub(in crate::features) use nyaterm_ui::child_window::shell::{
    ChildWindowChrome, ChildWindowCloseHandler, ChildWindowSpec, child_window_root,
    focus_child_window_shell_if_idle, init_key_bindings, modal_scrim_is_drawn,
    modal_scrim_owns_input,
};
pub(in crate::features) fn child_window_options(
    spec: &ChildWindowSpec,
    parent: Option<NyaWindowHandle>,
    cx: &mut App,
) -> WindowOptions {
    let decorations = if cfg!(target_os = "linux") {
        #[cfg(target_os = "linux")]
        {
            Some(crate::window_chrome::window_decorations_for_kind(
                &spec.kind,
                crate::window_chrome::requested_window_decorations(cx),
            ))
        }
        #[cfg(not(target_os = "linux"))]
        {
            None
        }
    } else {
        None
    };
    let options = nyaterm_ui::child_window::shell::child_window_options(
        spec,
        parent,
        Some(
            nyaterm_core::app_identity::AppFlavor::current()
                .desktop_id()
                .to_string(),
        ),
        decorations,
        cx,
    );
    crate::platform::app_icon::window_options(options, cx)
}

/// Open a secondary window with the shared native window configuration applied.
///
/// Every child window (editors, documents, topmost prompts) must go through this
/// entry point instead of calling `cx.open_window` directly: GPUI's undecorated
/// windows stay square on Windows 11 unless DWM is asked for rounded corners
/// explicitly, and applying that in one place keeps new child windows from
/// silently losing the rounded frame. The configuration is best-effort -- on
/// Windows 10, headless test windows, or any native failure the window still
/// opens with square corners.
#[cfg(test)]
pub(in crate::features) fn open_child_window<V: 'static + Render>(
    options: WindowOptions,
    cx: &mut App,
    build_root_view: impl FnOnce(&mut Window, &mut App) -> Entity<V>,
) -> anyhow::Result<WindowHandle<V>> {
    cx.open_window_sync(options, |window, cx| {
        #[cfg(target_os = "windows")]
        crate::platform::apply_rounded_window_corners(window);
        build_root_view(window, cx)
    })
}

#[cfg(test)]
mod tests {
    use gpui::{AppContext as _, Context, IntoElement, Render, TestAppContext, Window, div};

    use super::{ChildWindowSpec, child_window_options, open_child_window};

    struct StubChildView;

    impl Render for StubChildView {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            div()
        }
    }

    #[test]
    fn open_child_window_builds_root_even_without_native_window_handles() {
        // Headless test windows report no raw HWND, so the DWM rounded-corner
        // setup inside `open_child_window` cannot succeed here. Window creation
        // must still work: native corner configuration is best-effort and never
        // blocks the child window from opening.
        let cx = TestAppContext::single();
        let _cleanup = crate::test_support::TestAppCleanup::new(&cx);
        cx.update(|cx| {
            let before = cx.windows().len();
            let spec = ChildWindowSpec::topmost_prompt("stub".into(), 320., 200.);
            let options = child_window_options(&spec, None, cx);
            let handle = open_child_window(options, cx, |_, cx| cx.new(|_| StubChildView))
                .expect("child window opens without a native handle for DWM corner setup");
            assert_eq!(cx.windows().len(), before + 1);
            handle.root(cx).expect("child window root is installed");
        });
    }
}
