//! Projection of live Native Agent state into the local, read-only run ledger.

use std::collections::HashMap;
use std::sync::Arc;

use gpui::Context;
use nyaterm_core::ai::harness::{AgentRun, AgentRunStatus};
use nyaterm_core::ai::run_history::{
    AGENT_RUN_HISTORY_SCHEMA_VERSION, AgentRunAttentionItem, AgentRunCenterView,
    AgentRunEventRecord, AgentRunHistoryStatus, AgentRunPage, AgentRunPlanTaskRecord,
    AgentRunRecord, AgentRunSource, MAX_AGENT_RUN_TEXT_CHARS, sanitize_run_text,
};
use nyaterm_store::StoreDomain;

use super::super::NyaTermApp;
use crate::features::runtime_jobs::await_blocking_job;

#[derive(Default)]
pub(in crate::features) struct RunCenterState {
    pub(in crate::features) open: bool,
    pub(in crate::features) loading: bool,
    pub(in crate::features) error: Option<String>,
    pub(in crate::features) records: Vec<AgentRunRecord>,
    pub(in crate::features) total: usize,
    pub(in crate::features) has_more: bool,
    pub(in crate::features) selected_run: Option<String>,
    pub(in crate::features) events: Vec<AgentRunEventRecord>,
    pub(in crate::features) events_loading: bool,
    pub(in crate::features) attention: Vec<AgentRunAttentionItem>,
    generation: u64,
    cursors: HashMap<String, LedgerCursor>,
    pending_writes: Arc<std::sync::Mutex<Vec<NativeLedgerUpdate>>>,
}

impl RunCenterState {
    pub(in crate::features) fn view(&self) -> AgentRunCenterView {
        AgentRunCenterView {
            open: self.open,
            loading: self.loading,
            error: self.error.clone(),
            records: self.records.clone(),
            total: self.total,
            has_more: self.has_more,
            selected_run: self.selected_run.clone(),
            events: self.events.clone(),
            events_loading: self.events_loading,
            attention: self.attention.clone(),
        }
    }
    pub(in crate::features) fn begin_load(&mut self) -> u64 {
        self.generation = self.generation.wrapping_add(1);
        self.loading = true;
        self.error = None;
        self.generation
    }

    pub(in crate::features) fn finish_load(
        &mut self,
        generation: u64,
        result: Result<AgentRunPage, String>,
    ) -> bool {
        if generation != self.generation {
            return false;
        }
        self.loading = false;
        match result {
            Ok(page) => {
                self.records = page.records;
                self.total = page.total;
                self.has_more = page.has_more;
                self.error = None;
            }
            Err(error) => {
                self.error = Some(error);
                self.records.clear();
                self.total = 0;
                self.has_more = false;
            }
        }
        true
    }

    pub(in crate::features) fn begin_detail_load(&mut self, run_id: String) -> u64 {
        self.generation = self.generation.wrapping_add(1);
        self.selected_run = Some(run_id);
        self.events.clear();
        self.events_loading = true;
        self.generation
    }

    pub(in crate::features) fn finish_detail_load(
        &mut self,
        generation: u64,
        run_id: &str,
        result: Result<Vec<AgentRunEventRecord>, String>,
    ) -> bool {
        if generation != self.generation || self.selected_run.as_deref() != Some(run_id) {
            return false;
        }
        self.events_loading = false;
        match result {
            Ok(events) => self.events = events,
            Err(error) => {
                self.events.clear();
                self.error = Some(error);
            }
        }
        true
    }

    pub(in crate::features) fn clear_attention(&mut self) {
        self.attention.clear();
    }

    pub(in crate::features) fn clear_detail(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.selected_run = None;
        self.events.clear();
        self.events_loading = false;
    }
}

#[derive(Default)]
struct LedgerCursor {
    revision: u64,
    fingerprint: u64,
}

pub(in crate::features) struct NativeLedgerUpdate {
    pub record: AgentRunRecord,
    pub events: Vec<AgentRunEventRecord>,
}

fn status(status: AgentRunStatus) -> AgentRunHistoryStatus {
    match status {
        AgentRunStatus::Planning => AgentRunHistoryStatus::Planning,
        AgentRunStatus::Running => AgentRunHistoryStatus::Running,
        AgentRunStatus::NeedsApproval => AgentRunHistoryStatus::NeedsApproval,
        AgentRunStatus::WaitingForUser => AgentRunHistoryStatus::WaitingForUser,
        AgentRunStatus::Completed => AgentRunHistoryStatus::Completed,
        AgentRunStatus::Unverified => AgentRunHistoryStatus::Unverified,
        AgentRunStatus::Blocked => AgentRunHistoryStatus::Blocked,
        AgentRunStatus::Failed => AgentRunHistoryStatus::Failed,
        AgentRunStatus::Cancelled => AgentRunHistoryStatus::Cancelled,
    }
}

fn fingerprint(run: &AgentRun) -> u64 {
    let plan = serde_json::to_string(&run.plan).unwrap_or_default();
    let verification = serde_json::to_string(&run.final_verification).unwrap_or_default();
    let call = run.pending_call().map(|call| {
        (
            call.id.clone(),
            call.tool.name().to_string(),
            call.model_risk.is_some(),
        )
    });
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    use std::hash::Hash as _;
    (
        run.status as u8,
        run.used_steps,
        &plan,
        &verification,
        call,
        run.questions.len(),
    )
        .hash(&mut hash);
    std::hash::Hasher::finish(&hash)
}

pub(in crate::features) fn project_run_record(
    run: &AgentRun,
    ai_session_id: &str,
    target_label: Option<String>,
    revision: u64,
    now: u64,
) -> AgentRunRecord {
    let final_verification = run
        .final_verification
        .as_ref()
        .map(|verification| sanitize_run_text(&verification.summary, MAX_AGENT_RUN_TEXT_CHARS));
    AgentRunRecord {
        schema_version: AGENT_RUN_HISTORY_SCHEMA_VERSION,
        run_id: run.id.clone(),
        ai_session_id: ai_session_id.to_owned(),
        revision,
        source: Default::default(),
        target_label: target_label
            .as_deref()
            .map(|label| sanitize_run_text(label, 128)),
        created_at: now,
        updated_at: now,
        status: status(run.status),
        objective: sanitize_run_text(&run.objective, MAX_AGENT_RUN_TEXT_CHARS),
        plan_tasks: run
            .plan
            .tasks
            .iter()
            .map(|task| AgentRunPlanTaskRecord {
                id: task.id.clone(),
                description: sanitize_run_text(&task.description, MAX_AGENT_RUN_TEXT_CHARS),
                status: task.status,
            })
            .collect(),
        plan_revision: revision,
        used_steps: run.used_steps,
        final_verification,
    }
}

impl RunCenterState {
    pub fn next_native_update(
        &mut self,
        run: &AgentRun,
        ai_session_id: &str,
        target_label: Option<String>,
        now: u64,
    ) -> Option<NativeLedgerUpdate> {
        let fingerprint = fingerprint(run);
        let cursor = self.cursors.entry(run.id.clone()).or_default();
        if cursor.fingerprint == fingerprint && cursor.revision > 0 {
            return None;
        }
        cursor.revision = cursor.revision.saturating_add(1);
        cursor.fingerprint = fingerprint;
        let revision = cursor.revision;
        let record = project_run_record(run, ai_session_id, target_label, revision, now);
        let call = run.pending_call();
        let events = vec![AgentRunEventRecord {
            schema_version: AGENT_RUN_HISTORY_SCHEMA_VERSION,
            run_id: run.id.clone(),
            seq: revision,
            recorded_at: now,
            kind: "run_snapshot".into(),
            call_id: call.map(|call| call.id.clone()),
            tool_name: call.map(|call| call.tool.name().to_string()),
            status: Some(format!("{:?}", run.status).to_ascii_snake_case()),
            risk: call
                .and_then(|call| call.model_risk.as_ref())
                .map(|risk| format!("{risk:?}").to_ascii_lowercase()),
            duration_ms: None,
            exit_code: None,
            error_kind: None,
            plan_revision: Some(revision),
            summary: record.final_verification.clone(),
        }];
        Some(NativeLedgerUpdate { record, events })
    }

    pub fn retry_native_update(&mut self, run_id: &str) {
        if let Some(cursor) = self.cursors.get_mut(run_id) {
            cursor.fingerprint = 0;
        }
    }
}

impl NyaTermApp {
    pub(in crate::features) fn open_run_center(&mut self, cx: &mut Context<Self>) {
        self.ai.close_run_center_for_attention();
        self.ai.run_center.open = true;
        self.ai.run_center.clear_detail();
        self.refresh_run_center_attention(cx);
        self.refresh_run_center(cx);
        self.defer_ai_panel_snapshot_flush(cx);
    }

    pub(in crate::features) fn toggle_run_center(&mut self, cx: &mut Context<Self>) {
        if self.ai.run_center.open {
            self.close_run_center(cx);
        } else {
            self.open_run_center(cx);
        }
    }

    pub(in crate::features) fn close_run_center(&mut self, cx: &mut Context<Self>) {
        self.ai.run_center.open = false;
        self.ai.run_center.clear_detail();
        self.defer_ai_panel_snapshot_flush(cx);
    }

    pub(in crate::features) fn refresh_run_center(&mut self, cx: &mut Context<Self>) {
        let generation = self.ai.run_center.begin_load();
        let store = self.store_blocking_client();
        let task = self.blocking_jobs.submit_task("agent-run-list", move |_| {
            store
                .request_fn(StoreDomain::Ai, |store| store.list_agent_runs(200, 0))
                .map_err(|error| error.to_string())
        });
        cx.spawn(async move |this, cx| {
            let result = await_blocking_job(task).await.and_then(|result| result);
            cx.update(|cx| {
                let _ = this.update(cx, |this, cx| {
                    if this.ai.run_center.finish_load(generation, result) {
                        this.defer_ai_panel_snapshot_flush(cx);
                    }
                });
            });
        })
        .detach();
    }

    pub(in crate::features) fn open_run_center_detail(
        &mut self,
        run_id: String,
        cx: &mut Context<Self>,
    ) {
        let generation = self.ai.run_center.begin_detail_load(run_id.clone());
        let store = self.store_blocking_client();
        let detail_run_id = run_id.clone();
        let task = self
            .blocking_jobs
            .submit_task("agent-run-detail", move |_| {
                store
                    .request_fn(StoreDomain::Ai, move |store| {
                        store.list_agent_run_events(&detail_run_id, 0, 2_000)
                    })
                    .map_err(|error| error.to_string())
            });
        cx.spawn(async move |this, cx| {
            let result = await_blocking_job(task).await.and_then(|result| result);
            cx.update(|cx| {
                let _ = this.update(cx, |this, cx| {
                    if this
                        .ai
                        .run_center
                        .finish_detail_load(generation, &run_id, result)
                    {
                        this.defer_ai_panel_snapshot_flush(cx);
                    }
                });
            });
        })
        .detach();
    }

    pub(in crate::features) fn refresh_run_center_attention(&mut self, cx: &mut Context<Self>) {
        self.ai.run_center.clear_attention();
        let Some(global) = cx.try_global::<crate::app_shell::DesktopControllerGlobal>() else {
            return;
        };
        let controller = global.0.clone();
        let workspaces = controller.read(cx).workspace_window_ids();
        let apps = workspaces
            .into_iter()
            .filter_map(|workspace_id| {
                controller
                    .read(cx)
                    .workspace_app(workspace_id, cx)
                    .map(|app| (workspace_id, app))
            })
            .collect::<Vec<_>>();
        let mut attention = Vec::new();
        for (window_id, app) in apps {
            if window_id == self.workspace_id {
                continue;
            }
            let app = app.read(cx);
            for scope in app.workspace_pending_ai_scopes() {
                attention.push(AgentRunAttentionItem {
                    source: AgentRunSource::Native,
                    window_id,
                    ai_session_id: scope.ai_session_id,
                    summary: format!("待审批 {} · 待回答 {}", scope.approvals, scope.questions),
                });
            }
            for request in app.mcp_pending_approval_requests() {
                attention.push(AgentRunAttentionItem {
                    source: AgentRunSource::Mcp,
                    window_id,
                    ai_session_id: request.target.unwrap_or_default(),
                    summary: format!("MCP 待审批 · {}", request.capability),
                });
            }
        }
        self.ai.run_center.attention = attention;
    }

    pub(in crate::features) fn focus_run_attention(
        &mut self,
        window_id: nyaterm_core::WorkspaceId,
        cx: &mut Context<Self>,
    ) {
        if window_id == self.workspace_id {
            if self.workspace_pending_ai_scopes().is_empty()
                && self.mcp_pending_approval_requests().is_empty()
            {
                return;
            }
            self.ai.close_run_center_for_attention();
            self.ensure_panel_open(crate::models::NavItem::AiAssistant, cx);
            self.defer_ai_panel_snapshot_flush(cx);
            return;
        }
        let Some(global) = cx.try_global::<crate::app_shell::DesktopControllerGlobal>() else {
            return;
        };
        let controller = global.0.clone();
        controller.update(cx, |controller, cx| {
            controller.focus_workspace_window(window_id, cx);
        });
    }
}

trait SnakeCase {
    fn to_ascii_snake_case(&self) -> String;
}

impl NyaTermApp {
    pub(in crate::features) fn record_native_run_ledger(&mut self, cx: &mut Context<Self>) {
        let Some(run_id) = self.ai.active_native_run_id().map(str::to_owned) else {
            return;
        };
        let Some((run, ai_session_id, target_label)) = self
            .ai
            .native_run_snapshot_for_ledger(&run_id)
            .map(|(run, session)| {
                let label = self.native_run_target_label(&run.scope);
                (run, session, label)
            })
        else {
            return;
        };
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .ok()
            .and_then(|duration| u64::try_from(duration.as_millis()).ok())
            .unwrap_or(0);
        let Some(update) =
            self.ai
                .run_center
                .next_native_update(&run, &ai_session_id, target_label, now)
        else {
            return;
        };
        self.persist_run_center_update(update, cx);
    }

    fn native_run_target_label(
        &self,
        scope: &nyaterm_core::capabilities::CapabilityScope,
    ) -> Option<String> {
        match scope {
            nyaterm_core::capabilities::CapabilityScope::Explicit {
                session_ids,
                default_session_id,
            } => default_session_id
                .as_deref()
                .or_else(|| {
                    (session_ids.len() == 1)
                        .then(|| session_ids.iter().next().map(String::as_str))
                        .flatten()
                })
                .map(|id| {
                    self.session
                        .display_name(id)
                        .unwrap_or_else(|| nyaterm_core::truncate_preview(id, 48))
                }),
            nyaterm_core::capabilities::CapabilityScope::CurrentWindow { owner_window_label } => {
                Some(owner_window_label.clone())
            }
            nyaterm_core::capabilities::CapabilityScope::AllSessions => {
                Some("All sessions".to_string())
            }
        }
    }

    pub(in crate::features) fn persist_run_center_update(
        &mut self,
        update: NativeLedgerUpdate,
        cx: &mut Context<Self>,
    ) {
        let pending = Arc::clone(&self.ai.run_center.pending_writes);
        let store = self.store_blocking_client();
        // Capture the run this update belongs to: by the time the write fails,
        // the active run may have changed (terminal, user switched terminals),
        // and the retry must reset that run's fingerprint, not the active one's.
        let failed_run_id = update.record.run_id.clone();
        let task = self
            .blocking_jobs
            .submit_task("agent-run-ledger", move |_| {
                let _guard = pending
                    .lock()
                    .map_err(|_| "Agent Run Center lock poisoned".to_string())?;
                store
                    .request_fn(StoreDomain::Ai, move |store| {
                        let record = update.record.clone();
                        let events = update.events.clone();
                        store
                            .put_agent_run(&record)
                            .and_then(|()| store.put_agent_run_events(&events))
                    })
                    .map_err(|error| error.to_string())
            });
        cx.spawn(async move |this, cx| {
            if await_blocking_job(task)
                .await
                .and_then(|result| result)
                .is_err()
            {
                cx.update(|cx| {
                    let _ = this.update(cx, |this, _| {
                        this.ai.run_center.retry_native_update(&failed_run_id);
                    });
                });
            }
        })
        .detach();
    }
}

impl SnakeCase for str {
    fn to_ascii_snake_case(&self) -> String {
        let mut output = String::new();
        for (index, ch) in self.chars().enumerate() {
            if ch.is_ascii_uppercase() {
                if index > 0 {
                    output.push('_');
                }
                output.push(ch.to_ascii_lowercase());
            } else {
                output.push(ch);
            }
        }
        output
    }
}

#[cfg(test)]
mod tests {
    use super::{MAX_AGENT_RUN_TEXT_CHARS, RunCenterState, project_run_record};
    use nyaterm_core::ai::harness::{AgentRun, AgentRunStatus};
    use nyaterm_core::ai::run_history::AgentRunHistoryStatus;
    use nyaterm_core::capabilities::CapabilityScope;

    fn run() -> AgentRun {
        AgentRun::new(
            "检查生产服务".into(),
            CapabilityScope::explicit(vec!["session-1".into()], Some("session-1".into())),
            12,
        )
    }

    #[test]
    fn blocked_is_distinct_and_changed_states_advance_revision() {
        let mut state = RunCenterState::default();
        let mut run = run();
        run.status = AgentRunStatus::Blocked;
        let first = state
            .next_native_update(&run, "ai-1", Some("prod".into()), 10)
            .unwrap();
        assert_eq!(first.record.status, AgentRunHistoryStatus::Blocked);
        assert_eq!(first.record.revision, 1);
        assert!(
            state
                .next_native_update(&run, "ai-1", Some("prod".into()), 11)
                .is_none()
        );
        run.status = AgentRunStatus::Failed;
        let second = state
            .next_native_update(&run, "ai-1", Some("prod".into()), 12)
            .unwrap();
        assert_eq!(second.record.status, AgentRunHistoryStatus::Failed);
        assert!(second.record.revision > first.record.revision);
        assert_eq!(second.events[0].seq, second.record.revision);
    }

    #[test]
    fn objective_and_plan_are_redacted_and_length_limited() {
        let mut run = run();
        run.objective = format!(
            "Authorization: Bearer secret-token-value {}",
            "检查".repeat(100)
        );
        let record = project_run_record(&run, "ai-1", None, 1, 10);
        assert!(!record.objective.contains("secret-token-value"));
        assert!(record.objective.chars().count() <= MAX_AGENT_RUN_TEXT_CHARS);
        assert_eq!(record.ai_session_id, "ai-1");
    }

    #[test]
    fn update_carries_its_own_run_id_for_failure_retry() {
        let mut state = RunCenterState::default();
        let mut run = run();
        run.status = AgentRunStatus::WaitingForUser;
        let update = state
            .next_native_update(&run, "ai-1", Some("prod".into()), 10)
            .unwrap();
        // The retry path must reset the fingerprint of the run this update
        // belongs to — not whatever run is active when the write fails —
        // so a background run's terminal state is not silently lost.
        assert_eq!(update.record.run_id, run.id);
        assert!(
            state
                .next_native_update(&run, "ai-1", Some("prod".into()), 11)
                .is_none()
        );
        state.retry_native_update(&update.record.run_id);
        assert!(
            state
                .next_native_update(&run, "ai-1", Some("prod".into()), 12)
                .is_some()
        );
    }
}
