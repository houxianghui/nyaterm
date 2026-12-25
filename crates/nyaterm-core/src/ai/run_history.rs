//! Versioned, redacted records for the local Agent Run Center ledger.

use serde::{Deserialize, Serialize};

use crate::ai::redact_sensitive_text;

pub const AGENT_RUN_HISTORY_SCHEMA_VERSION: u32 = 1;
pub const MAX_AGENT_RUN_TEXT_CHARS: usize = 256;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentRunSource {
    #[default]
    Native,
    Acp,
    Mcp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentRunHistoryStatus {
    Planning,
    Running,
    NeedsApproval,
    WaitingForUser,
    Completed,
    Unverified,
    Blocked,
    Failed,
    Cancelled,
    Interrupted,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct AgentRunCenterView {
    pub open: bool,
    pub loading: bool,
    pub error: Option<String>,
    pub records: Vec<AgentRunRecord>,
    pub total: usize,
    pub has_more: bool,
    pub selected_run: Option<String>,
    pub events: Vec<AgentRunEventRecord>,
    pub events_loading: bool,
    pub attention: Vec<AgentRunAttentionItem>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentRunAttentionItem {
    pub source: AgentRunSource,
    pub window_id: crate::WorkspaceId,
    pub ai_session_id: String,
    pub summary: String,
}

impl AgentRunCenterView {
    pub fn is_read_only(&self, run_id: &str) -> bool {
        self.records
            .iter()
            .find(|record| record.run_id == run_id)
            .is_some_and(|record| record.status == AgentRunHistoryStatus::Interrupted)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct AgentRunRecord {
    pub schema_version: u32,
    pub run_id: String,
    pub ai_session_id: String,
    pub revision: u64,
    #[serde(default)]
    pub source: AgentRunSource,
    #[serde(default)]
    pub target_label: Option<String>,
    pub created_at: u64,
    pub updated_at: u64,
    pub status: AgentRunHistoryStatus,
    pub objective: String,
    #[serde(default)]
    pub plan_tasks: Vec<AgentRunPlanTaskRecord>,
    #[serde(default)]
    pub plan_revision: u64,
    #[serde(default)]
    pub used_steps: u16,
    #[serde(default)]
    pub final_verification: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct AgentRunPlanTaskRecord {
    pub id: String,
    pub description: String,
    pub status: crate::ai::harness::AgentTaskStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct AgentRunEventRecord {
    pub schema_version: u32,
    pub run_id: String,
    pub seq: u64,
    pub recorded_at: u64,
    pub kind: String,
    #[serde(default)]
    pub call_id: Option<String>,
    #[serde(default)]
    pub tool_name: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub risk: Option<String>,
    #[serde(default)]
    pub duration_ms: Option<u64>,
    #[serde(default)]
    pub exit_code: Option<i32>,
    #[serde(default)]
    pub error_kind: Option<String>,
    #[serde(default)]
    pub plan_revision: Option<u64>,
    #[serde(default)]
    pub summary: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct AgentRunPage {
    pub records: Vec<AgentRunRecord>,
    pub total: usize,
    pub has_more: bool,
}

impl AgentRunHistoryStatus {
    pub fn is_terminal(self) -> bool {
        matches!(
            self,
            Self::Completed
                | Self::Unverified
                | Self::Blocked
                | Self::Failed
                | Self::Cancelled
                | Self::Interrupted
        )
    }
}

impl AgentRunRecord {
    pub fn mark_interrupted_on_restart(&mut self) {
        if matches!(
            self.status,
            AgentRunHistoryStatus::Planning
                | AgentRunHistoryStatus::Running
                | AgentRunHistoryStatus::NeedsApproval
                | AgentRunHistoryStatus::WaitingForUser
        ) {
            self.status = AgentRunHistoryStatus::Interrupted;
        }
    }
}

pub fn sanitize_run_text(raw: &str, max_chars: usize) -> String {
    let redacted = redact_sensitive_text(raw);
    redacted.chars().take(max_chars).collect()
}

#[cfg(test)]
mod tests {
    use super::{
        AGENT_RUN_HISTORY_SCHEMA_VERSION, AgentRunEventRecord, AgentRunHistoryStatus,
        AgentRunPlanTaskRecord, AgentRunRecord, AgentRunSource, sanitize_run_text,
    };
    use crate::ai::harness::AgentTaskStatus;

    fn record(status: AgentRunHistoryStatus) -> AgentRunRecord {
        AgentRunRecord {
            schema_version: AGENT_RUN_HISTORY_SCHEMA_VERSION,
            run_id: "run-1".into(),
            ai_session_id: "ai-1".into(),
            revision: 4,
            source: AgentRunSource::Native,
            target_label: Some("prod-api".into()),
            created_at: 10,
            updated_at: 20,
            status,
            objective: "检查服务".into(),
            plan_tasks: vec![AgentRunPlanTaskRecord {
                id: "p1".into(),
                description: "检查端口".into(),
                status: AgentTaskStatus::Pending,
            }],
            plan_revision: 2,
            used_steps: 3,
            final_verification: None,
        }
    }

    #[test]
    fn records_round_trip_without_execution_payloads() {
        let record = record(AgentRunHistoryStatus::Running);
        let text = serde_json::to_string(&record).unwrap();
        assert_eq!(
            serde_json::from_str::<AgentRunRecord>(&text).unwrap(),
            record
        );
        for forbidden in [
            "provider_request",
            "thought",
            "arguments",
            "terminal_output",
            "user_answer",
        ] {
            assert!(!text.contains(forbidden));
        }
        let event = AgentRunEventRecord {
            schema_version: AGENT_RUN_HISTORY_SCHEMA_VERSION,
            run_id: "run-1".into(),
            seq: 1,
            recorded_at: 21,
            kind: "tool_completed".into(),
            call_id: Some("call-1".into()),
            tool_name: Some("terminal_execute".into()),
            status: Some("failed".into()),
            risk: Some("high".into()),
            duration_ms: Some(120),
            exit_code: Some(1),
            error_kind: Some("exit_nonzero".into()),
            plan_revision: Some(2),
            summary: Some("检查完成".into()),
        };
        assert_eq!(
            serde_json::from_str::<AgentRunEventRecord>(&serde_json::to_string(&event).unwrap())
                .unwrap(),
            event
        );
    }

    #[test]
    fn only_unfinished_runs_become_interrupted() {
        for status in [
            AgentRunHistoryStatus::Planning,
            AgentRunHistoryStatus::Running,
            AgentRunHistoryStatus::NeedsApproval,
            AgentRunHistoryStatus::WaitingForUser,
        ] {
            let mut item = record(status);
            item.mark_interrupted_on_restart();
            assert_eq!(item.status, AgentRunHistoryStatus::Interrupted);
        }
        for status in [
            AgentRunHistoryStatus::Completed,
            AgentRunHistoryStatus::Unverified,
            AgentRunHistoryStatus::Blocked,
            AgentRunHistoryStatus::Failed,
            AgentRunHistoryStatus::Cancelled,
        ] {
            let mut item = record(status);
            item.mark_interrupted_on_restart();
            assert_eq!(item.status, status);
        }
    }

    #[test]
    fn run_text_is_redacted_and_unicode_safe() {
        let secret = "Authorization: Bearer secret-token-value";
        let sanitized = sanitize_run_text(secret, 32);
        assert!(!sanitized.contains("secret-token-value"));
        let unicode = sanitize_run_text(&"检查服务".repeat(20), 8);
        assert_eq!(unicode.chars().count(), 8);
        assert_eq!(sanitize_run_text("", 10), "");
    }
}
