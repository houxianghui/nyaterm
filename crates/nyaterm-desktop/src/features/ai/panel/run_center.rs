use gpui::{Context, FontWeight, IntoElement, MouseButton, SharedString, div, prelude::*, px, rgb};
use nyaterm_core::ai::run_history::{
    AgentRunCenterView, AgentRunHistoryStatus, AgentRunRecord, AgentRunSource,
};
use nyaterm_ui::NyaScrollable;
use nyaterm_ui::radius_md;

use super::AiPanel;
use super::AiPanelSnapshot;
use crate::widgets::small_button;

impl AiPanel {
    pub(super) fn ai_run_center_overlay(
        &self,
        snapshot: &AiPanelSnapshot,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let palette = snapshot.chrome.palette;
        let Some(view) = snapshot.history_run_center.as_ref() else {
            return div().into_any_element();
        };
        let mut rows = Vec::new();
        for record in &view.records {
            rows.push(run_center_row(record, view, palette, cx));
        }
        let mut events = Vec::new();
        for event in &view.events {
            events.push(run_center_event(event, palette));
        }
        let attention = run_center_attention(view, palette, cx);
        div()
            .id("ai-run-center")
            .debug_selector(|| "ai-run-center".to_string())
            .absolute()
            .inset(px(8.))
            .rounded(radius_md())
            .border_1()
            .border_color(rgb(palette.border))
            .bg(snapshot.chrome.surface)
            .shadow_lg()
            .flex()
            .flex_col()
            .overflow_hidden()
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(run_center_header(view, palette, cx))
            .child(attention)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .overflow_y_scrollbar()
                    .p_2()
                    .gap_2()
                    .when(view.events_loading, |this| {
                        this.child(run_center_hint("加载运行时间线…", palette))
                    })
                    .when_some(view.error.as_ref(), |this, error| {
                        this.child(run_center_hint(error, palette))
                    })
                    .when(view.records.is_empty() && view.error.is_none(), |this| {
                        this.child(run_center_hint("暂无 Agent 运行记录", palette))
                    })
                    .children(rows)
                    .children(events),
            )
            .into_any_element()
    }
}

fn run_center_header(
    view: &AgentRunCenterView,
    palette: nyaterm_ui::ThemePalette,
    cx: &mut Context<AiPanel>,
) -> impl IntoElement + use<> {
    div()
        .flex_none()
        .h(px(32.))
        .px_2()
        .border_b_1()
        .border_color(rgb(palette.border))
        .flex()
        .items_center()
        .justify_between()
        .child(
            div()
                .text_size(nyaterm_ui::typography::UI_CAPTION_REMS)
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(palette.text))
                .child(format!("Agent Runs · {}", view.total)),
        )
        .child(small_button(
            palette,
            "ai-run-center-close",
            "关闭",
            cx.listener(|panel, _, _, cx| {
                panel.with_app(cx, |app, cx| app.close_run_center(cx));
            }),
        ))
}

fn run_center_attention(
    view: &AgentRunCenterView,
    palette: nyaterm_ui::ThemePalette,
    cx: &mut Context<AiPanel>,
) -> impl IntoElement + use<> {
    if view.attention.is_empty() {
        return div().into_any_element();
    }
    div()
        .flex_none()
        .px_2()
        .py_1()
        .gap_1()
        .flex()
        .flex_col()
        .border_b_1()
        .border_color(rgb(palette.border))
        .children(view.attention.iter().map(|item| {
            let window_id = item.window_id;
            let summary = item.summary.clone();
            div()
                .id(SharedString::from(format!(
                    "ai-run-attention-{:?}-{}",
                    item.window_id, item.ai_session_id
                )))
                .debug_selector(|| "ai-run-attention".to_string())
                .px_2()
                .py_1()
                .rounded(radius_md())
                .bg(rgb(palette.warning).opacity(0.12))
                .text_size(nyaterm_ui::typography::UI_MICRO_REMS)
                .text_color(rgb(palette.warning))
                .cursor_pointer()
                .child(summary)
                .on_click(cx.listener(move |panel, _, _, cx| {
                    panel.with_app(cx, |app, cx| app.focus_run_attention(window_id, cx));
                }))
        }))
        .into_any_element()
}

fn run_center_row(
    record: &AgentRunRecord,
    view: &AgentRunCenterView,
    palette: nyaterm_ui::ThemePalette,
    cx: &mut Context<AiPanel>,
) -> impl IntoElement + use<> {
    let selected = view.selected_run.as_deref() == Some(record.run_id.as_str());
    let run_id = record.run_id.clone();
    let status_color = match record.status {
        AgentRunHistoryStatus::Blocked => palette.warning,
        AgentRunHistoryStatus::Failed | AgentRunHistoryStatus::Interrupted => palette.danger,
        AgentRunHistoryStatus::Completed | AgentRunHistoryStatus::Unverified => palette.success,
        _ => palette.text_muted,
    };
    let source = match record.source {
        AgentRunSource::Native => "Native",
        AgentRunSource::Acp => "ACP",
        AgentRunSource::Mcp => "MCP",
    };
    let status = format!("{:?}", record.status);
    let plan = record
        .plan_tasks
        .iter()
        .map(|task| format!("• {} [{:?}]", task.description, task.status))
        .collect::<Vec<_>>()
        .join("  ");
    let verification = record.final_verification.clone().unwrap_or_default();
    div()
        .id(SharedString::from(format!("ai-run-{}", record.run_id)))
        .debug_selector(|| format!("ai-run-row-{}", record.run_id))
        .flex()
        .flex_col()
        .gap_1()
        .p_2()
        .rounded(radius_md())
        .border_1()
        .border_color(rgb(if selected {
            palette.primary
        } else {
            palette.border
        }))
        .bg(if selected {
            rgb(palette.surface_elevated)
        } else {
            rgb(palette.surface)
        })
        .cursor_pointer()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .font_weight(FontWeight::MEDIUM)
                        .child(record.objective.clone()),
                )
                .child(
                    div()
                        .flex_none()
                        .text_color(rgb(status_color))
                        .text_size(nyaterm_ui::typography::UI_MICRO_REMS)
                        .child(status),
                ),
        )
        .child(
            div()
                .text_size(nyaterm_ui::typography::UI_MICRO_REMS)
                .text_color(rgb(palette.text_muted))
                .child(format!(
                    "{source} · {} · steps {}",
                    record.target_label.as_deref().unwrap_or("全局"),
                    record.used_steps
                )),
        )
        .when(!plan.is_empty(), |this| {
            this.child(
                div()
                    .text_size(nyaterm_ui::typography::UI_MICRO_REMS)
                    .child(plan),
            )
        })
        .when(!verification.is_empty(), |this| {
            this.child(
                div()
                    .text_size(nyaterm_ui::typography::UI_MICRO_REMS)
                    .text_color(rgb(palette.text_muted))
                    .child(format!("验证：{verification}")),
            )
        })
        .when(view.is_read_only(&record.run_id), |this| {
            this.child(
                div()
                    .text_size(nyaterm_ui::typography::UI_MICRO_REMS)
                    .text_color(rgb(palette.text_muted))
                    .child("已中断 · 只读回看（不可审批或续跑）"),
            )
        })
        .on_click(cx.listener(move |panel, _, _, cx| {
            panel.with_app(cx, |app, cx| app.open_run_center_detail(run_id.clone(), cx));
        }))
        .into_any_element()
}

fn run_center_event(
    event: &nyaterm_core::ai::run_history::AgentRunEventRecord,
    palette: nyaterm_ui::ThemePalette,
) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap_2()
        .px_2()
        .py_1()
        .rounded(radius_md())
        .bg(rgb(palette.surface_elevated))
        .text_size(nyaterm_ui::typography::UI_MICRO_REMS)
        .child(format!("#{} {}", event.seq, event.kind))
        .child(
            div().text_color(rgb(palette.text_muted)).child(
                event
                    .tool_name
                    .clone()
                    .unwrap_or_else(|| event.summary.clone().unwrap_or_default()),
            ),
        )
}

fn run_center_hint(text: &str, palette: nyaterm_ui::ThemePalette) -> impl IntoElement {
    div()
        .p_2()
        .text_center()
        .text_size(nyaterm_ui::typography::UI_CAPTION_REMS)
        .text_color(rgb(palette.text_dimmed))
        .child(text.to_owned())
}
