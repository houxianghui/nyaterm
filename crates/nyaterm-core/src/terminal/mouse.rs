#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TerminalMouseReportEligibility {
    pub session_id_empty: bool,
    pub disconnected: bool,
    pub mouse_reporting: bool,
    pub motion: bool,
    pub mouse_drag_reporting: bool,
}

pub fn terminal_mouse_report_should_send(eligibility: TerminalMouseReportEligibility) -> bool {
    if eligibility.session_id_empty || eligibility.disconnected || !eligibility.mouse_reporting {
        return false;
    }
    if eligibility.motion && !eligibility.mouse_drag_reporting {
        return false;
    }
    true
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminalMousePassthroughState {
    TextMode,
    Sgr,
    Legacy,
}

impl TerminalMousePassthroughState {
    pub fn new(mouse_reporting: bool, mouse_sgr: bool) -> Self {
        if !mouse_reporting {
            Self::TextMode
        } else if mouse_sgr {
            Self::Sgr
        } else {
            Self::Legacy
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::TextMode => "text",
            Self::Sgr => "SGR",
            Self::Legacy => "legacy",
        }
    }
}

/// Toggling this cannot recover an app with legacy (non-SGR) encoding: its
/// escape parser may be idle, so the X10 motion bytes would paint raw `ESC[M`
/// text instead of moving the app's selection.
pub fn terminal_mouse_passthrough_toggle_allowed(state: TerminalMousePassthroughState) -> bool {
    state != TerminalMousePassthroughState::Legacy
}

/// Turn mouse reporting off without touching the alternate screen.
pub const TERMINAL_MOUSE_PASSTHROUGH_OFF: &[u8] = b"\x1b[?9;1000;1001;1002;1003l";

/// Which mode to report after a toggle; text mode re-arms click reporting so
/// the toggle can be pressed again.
pub fn terminal_mouse_passthrough_next(
    state: TerminalMousePassthroughState,
) -> (&'static str, &'static [u8]) {
    match state {
        TerminalMousePassthroughState::TextMode => ("legacy", b"\x1b[?1000h\x1b[?1006l"),
        _ => ("text", TERMINAL_MOUSE_PASSTHROUGH_OFF),
    }
}

#[cfg(test)]
mod tests {
    use super::{
        TERMINAL_MOUSE_PASSTHROUGH_OFF, TerminalMousePassthroughState,
        TerminalMouseReportEligibility, terminal_mouse_passthrough_next,
        terminal_mouse_passthrough_toggle_allowed, terminal_mouse_report_should_send,
    };

    fn eligible() -> TerminalMouseReportEligibility {
        TerminalMouseReportEligibility {
            session_id_empty: false,
            disconnected: false,
            mouse_reporting: true,
            motion: false,
            mouse_drag_reporting: false,
        }
    }

    #[test]
    fn mouse_report_requires_live_reporting_session() {
        assert!(terminal_mouse_report_should_send(eligible()));
        assert!(!terminal_mouse_report_should_send(
            TerminalMouseReportEligibility {
                session_id_empty: true,
                ..eligible()
            }
        ));
        assert!(!terminal_mouse_report_should_send(
            TerminalMouseReportEligibility {
                disconnected: true,
                ..eligible()
            }
        ));
        assert!(!terminal_mouse_report_should_send(
            TerminalMouseReportEligibility {
                mouse_reporting: false,
                ..eligible()
            }
        ));
    }

    #[test]
    fn motion_report_requires_drag_reporting() {
        assert!(!terminal_mouse_report_should_send(
            TerminalMouseReportEligibility {
                motion: true,
                mouse_drag_reporting: false,
                ..eligible()
            }
        ));
        assert!(terminal_mouse_report_should_send(
            TerminalMouseReportEligibility {
                motion: true,
                mouse_drag_reporting: true,
                ..eligible()
            }
        ));
    }

    #[test]
    fn passthrough_state_splits_text_sgr_and_legacy() {
        assert_eq!(
            TerminalMousePassthroughState::new(false, true),
            TerminalMousePassthroughState::TextMode
        );
        assert_eq!(
            TerminalMousePassthroughState::new(true, true),
            TerminalMousePassthroughState::Sgr
        );
        assert_eq!(
            TerminalMousePassthroughState::new(true, false),
            TerminalMousePassthroughState::Legacy
        );
        assert_eq!(TerminalMousePassthroughState::Sgr.label(), "SGR");
        assert_eq!(TerminalMousePassthroughState::Legacy.label(), "legacy");
        assert_eq!(TerminalMousePassthroughState::TextMode.label(), "text");
    }

    #[test]
    fn passthrough_toggle_refuses_legacy_encoding() {
        assert!(terminal_mouse_passthrough_toggle_allowed(
            TerminalMousePassthroughState::TextMode
        ));
        assert!(terminal_mouse_passthrough_toggle_allowed(
            TerminalMousePassthroughState::Sgr
        ));
        assert!(!terminal_mouse_passthrough_toggle_allowed(
            TerminalMousePassthroughState::Legacy
        ));
    }

    #[test]
    fn passthrough_toggle_switches_modes_without_leaving_alternate_screen() {
        let (label, bytes) =
            terminal_mouse_passthrough_next(TerminalMousePassthroughState::TextMode);
        assert_eq!(label, "legacy");
        assert_eq!(bytes, b"\x1b[?1000h\x1b[?1006l");
        for state in [
            TerminalMousePassthroughState::Sgr,
            TerminalMousePassthroughState::Legacy,
        ] {
            assert_eq!(
                terminal_mouse_passthrough_next(state),
                ("text", TERMINAL_MOUSE_PASSTHROUGH_OFF)
            );
        }
        assert!(!TERMINAL_MOUSE_PASSTHROUGH_OFF.contains(&b'J'));
        assert!(!TERMINAL_MOUSE_PASSTHROUGH_OFF.contains(&b'H'));
        assert!(
            !TERMINAL_MOUSE_PASSTHROUGH_OFF
                .windows(4)
                .any(|w| w == b"1049")
        );
    }
}
