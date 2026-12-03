use gpui::{
    App, ClickEvent, IntoElement, RenderOnce, SharedString, Window, div, prelude::*, px, rgb, svg,
};
use gpui_kit::component::button::{Button, ButtonVariants as _};

use crate::sizing::radius_pill;
use crate::theme::ThemePalette;

type CloseHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// A fixed trailing tab action. The parent must declare the supplied hover group.
///
/// The button is a circular 20px target that reveals itself on tab hover or
/// keyboard focus. Its hover surface is a soft tint of the theme text color, so
/// it reads as a separate control inside the capsule instead of a square block
/// welded to the capsule edge.
#[derive(IntoElement)]
pub struct NyaTabCloseButton {
    id: SharedString,
    tab_group: SharedString,
    palette: ThemePalette,
    tooltip: SharedString,
    active: bool,
    dirty: bool,
    locked: bool,
    on_click: Option<CloseHandler>,
}

impl NyaTabCloseButton {
    pub fn new(
        id: impl Into<SharedString>,
        tab_group: impl Into<SharedString>,
        palette: ThemePalette,
        tooltip: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            tab_group: tab_group.into(),
            palette,
            tooltip: tooltip.into(),
            active: false,
            dirty: false,
            locked: false,
            on_click: None,
        }
    }

    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }

    pub fn dirty(mut self, dirty: bool) -> Self {
        self.dirty = dirty;
        self
    }

    /// A locked tab keeps the lock affordance visible and never dims the
    /// action, so the blocked-close state stays discoverable.
    pub fn locked(mut self, locked: bool) -> Self {
        self.locked = locked;
        self
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }
}

impl RenderOnce for NyaTabCloseButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // Share the kit button's keyed focus handle so keyboard focus reveals
        // the action even when the pointer is outside the tab.
        let focused = window
            .use_keyed_state(self.id.clone(), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .is_focused(window);
        let close_group = SharedString::from(format!("{}-hover", self.id));
        let debug_id = self.id.clone();
        let palette = self.palette;
        let locked = self.locked;
        // Flat tabs paint no surface of their own, so the action needs a
        // visible tint; capsules with a fill only need the glyph to darken.
        let hover_surface = || gpui::rgba((palette.text << 8) | 0x1a);
        let button = Button::new(self.id)
            .debug_selector(move || debug_id.to_string())
            .ghost()
            .size(px(20.))
            .p_0()
            .border_0()
            .rounded(radius_pill())
            // The tab's flex row owns the space; this fixed target stays
            // outside taffy sizing so the title is the only item that shrinks.
            .flex_none()
            .group(close_group.clone())
            .accessibility_label(self.tooltip.clone())
            .tooltip(self.tooltip)
            .when(!locked && !self.active && !self.dirty && !focused, |this| {
                this.opacity(0.)
                    .group_hover(self.tab_group.clone(), |style| style.opacity(1.))
            })
            .child(
                // Both glyphs share one footprint; neither affects tab width.
                div()
                    .id(SharedString::from(format!("{}-glyph", close_group)))
                    .size(px(14.))
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    // Hover lives on this keyed glyph wrapper, not on the kit
                    // button: the button's hover restyles its content layer,
                    // which caches the whole subtree and drops the mask.
                    .hover(move |this| {
                        this.bg(hover_surface()).text_color(if locked {
                            rgb(palette.warning)
                        } else {
                            rgb(palette.danger)
                        })
                    })
                    // Keyed tint for the mask: `svg()` paints with the color
                    // resolved on the svg or its nearest keyed ancestor.
                    .text_color(rgb(palette.text_muted))
                    .child(
                        div()
                            .size_full()
                            .when(self.dirty && !focused, |this| {
                                this.opacity(0.)
                                    .group_hover(self.tab_group.clone(), |style| style.opacity(1.))
                            })
                            .child(
                                svg()
                                    .size_full()
                                    .path(if locked {
                                        "icons/lock.svg"
                                    } else {
                                        "icons/window/close.svg"
                                    })
                                    .group_hover(close_group, move |style| {
                                        style.text_color(if locked {
                                            rgb(palette.warning)
                                        } else {
                                            rgb(palette.danger)
                                        })
                                    }),
                            ),
                    )
                    .when(self.dirty && !focused, |this| {
                        this.child(
                            div()
                                .absolute()
                                .top(px(4.))
                                .left(px(4.))
                                .size(px(6.))
                                .rounded_full()
                                .bg(rgb(palette.link))
                                .group_hover(self.tab_group, |style| style.opacity(0.)),
                        )
                    }),
            )
            .on_click(move |event, window, cx| {
                cx.stop_propagation();
                if let Some(on_click) = &self.on_click {
                    on_click(event, window, cx);
                }
            });
        button
    }
}
