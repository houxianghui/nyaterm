use super::AiPanel;
use gpui::{Context, IntoElement};
pub(super) use nyaterm_ai_gpui::components::{
    ai_command_target_label, ai_setup_step, execution_mode_label,
};
use nyaterm_ui::ThemePalette;
pub(super) fn ai_send_button(
    _palette: ThemePalette,
    running: bool,
    disabled: bool,
    cx: &mut Context<AiPanel>,
) -> impl IntoElement {
    nyaterm_ai_gpui::components::ai_send_button(
        _palette,
        running,
        disabled,
        cx.listener(move |panel, _, _, cx| {
            panel.with_app(cx, move |app, cx| {
                if app.ai.chat_or_agent_is_running() {
                    app.cancel_ai_chat(cx);
                } else if !disabled {
                    app.start_ai_ask(cx);
                }
            });
        }),
    )
}

#[cfg(test)]
mod tests {
    use nyaterm_core::ai::{AiCommandCard, AiTerminalTarget};

    use super::ai_command_target_label;

    #[test]
    fn legacy_command_target_is_compact_and_keeps_its_execution_id() {
        let mut card: AiCommandCard = serde_json::from_value(serde_json::json!({
            "id": "legacy-command",
            "title": "Inspect resources",
            "command": "pwd",
            "explanation": "",
            "expectedEffect": "",
            "targetTerminalSessionId": "af0280b6-e62b-4d17-8f3c-000000000001"
        }))
        .unwrap();
        assert_eq!(ai_command_target_label(&card), "af0280b6..0001");
        assert_eq!(
            card.target_terminal_session_id.as_deref(),
            Some("af0280b6-e62b-4d17-8f3c-000000000001")
        );
        card.target = Some(AiTerminalTarget {
            terminal_session_id: card.target_terminal_session_id.clone().unwrap(),
            connection_id: None,
            label: "Production SSH".into(),
            host: Some("example.test".into()),
            username: None,
            session_type: "SSH".into(),
        });
        assert_eq!(ai_command_target_label(&card), "Production SSH");
        card.target.as_mut().unwrap().label = " ".into();
        assert_eq!(ai_command_target_label(&card), "af0280b6..0001");
    }
}
