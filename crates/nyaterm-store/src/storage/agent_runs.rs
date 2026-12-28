//! Local-only, redacted ledger for the Agent Run Center.

use std::collections::HashSet;

use nyaterm_core::ai::run_history::{
    AGENT_RUN_HISTORY_SCHEMA_VERSION, AgentRunEventRecord, AgentRunPage, AgentRunRecord,
};
use redb::{ReadableDatabase, ReadableTable, TableDefinition};

use super::{ConnectionStore, META_TABLE, StorageError, cloud_sync_v4, deserialize_json};

pub(super) const AGENT_RUNS_TABLE: TableDefinition<&str, &[u8]> =
    TableDefinition::new("agent_runs");
pub(super) const AGENT_RUN_EVENTS_TABLE: TableDefinition<&str, &[u8]> =
    TableDefinition::new("agent_run_events");

const DELETE_TOMBSTONE_PREFIX: &str = "agent_run_delete/";
const DELETE_TOMBSTONE_ALL: &str = "agent_run_delete/*";
const MAX_RUNS: usize = 200;
const MAX_EVENTS_PER_RUN: usize = 2_000;

fn event_key(run_id: &str, seq: u64) -> String {
    format!("{run_id}:{seq:020}")
}

fn event_prefix(run_id: &str) -> String {
    format!("{run_id}:")
}

fn validate_schema(version: u32) -> Result<(), StorageError> {
    if version != AGENT_RUN_HISTORY_SCHEMA_VERSION {
        return Err(StorageError::UnsupportedAgentRunSchema(version));
    }
    Ok(())
}

fn decode_record(bytes: &[u8]) -> Result<AgentRunRecord, StorageError> {
    let value: serde_json::Value = serde_json::from_slice(bytes)?;
    let version = value
        .get("schema_version")
        .and_then(serde_json::Value::as_u64)
        .ok_or_else(|| StorageError::InvalidData("agent run is missing schema_version".into()))?;
    validate_schema(u32::try_from(version).unwrap_or(u32::MAX))?;
    deserialize_json(bytes)
}

fn decode_event(bytes: &[u8]) -> Result<AgentRunEventRecord, StorageError> {
    let value: serde_json::Value = serde_json::from_slice(bytes)?;
    let version = value
        .get("schema_version")
        .and_then(serde_json::Value::as_u64)
        .ok_or_else(|| {
            StorageError::InvalidData("agent run event is missing schema_version".into())
        })?;
    validate_schema(u32::try_from(version).unwrap_or(u32::MAX))?;
    deserialize_json(bytes)
}

impl ConnectionStore {
    fn is_deleted_agent_run(&self, run_id: &str) -> Result<bool, StorageError> {
        let txn = self.db.begin_read()?;
        let meta = match txn.open_table(META_TABLE) {
            Ok(table) => table,
            Err(redb::TableError::TableDoesNotExist(_)) => return Ok(false),
            Err(error) => return Err(error.into()),
        };
        if meta.get(DELETE_TOMBSTONE_ALL)?.is_some() {
            return Ok(true);
        }
        let key = format!("{DELETE_TOMBSTONE_PREFIX}{run_id}");
        Ok(meta.get(key.as_str())?.is_some())
    }

    fn ensure_not_deleted(&self, run_id: &str) -> Result<(), StorageError> {
        if self.is_deleted_agent_run(run_id)? {
            return Err(StorageError::DeletedAgentRun(run_id.to_owned()));
        }
        Ok(())
    }

    pub fn put_agent_run(&self, record: &AgentRunRecord) -> Result<(), StorageError> {
        validate_schema(record.schema_version)?;
        self.ensure_not_deleted(&record.run_id)?;
        let txn = self.db.begin_write()?;
        let meta = txn.open_table(META_TABLE)?;
        if meta.get(DELETE_TOMBSTONE_ALL)?.is_some() {
            return Err(StorageError::DeletedAgentRun(record.run_id.clone()));
        }
        let tombstone = format!("{DELETE_TOMBSTONE_PREFIX}{}", record.run_id);
        if meta.get(tombstone.as_str())?.is_some() {
            return Err(StorageError::DeletedAgentRun(record.run_id.clone()));
        }
        drop(meta);
        let mut table = txn.open_table(AGENT_RUNS_TABLE)?;
        if let Some(existing) = table.get(record.run_id.as_str())? {
            let previous = decode_record(existing.value())?;
            if record.revision <= previous.revision {
                return Ok(());
            }
            if previous.status.is_terminal()
                && !record.status.is_terminal()
                && record.revision == previous.revision
            {
                return Ok(());
            }
        }
        let bytes = serde_json::to_vec(record)?;
        table.insert(record.run_id.as_str(), bytes.as_slice())?;
        drop(table);

        let existing_runs = {
            let mut names = Vec::new();
            for entry in txn.open_table(AGENT_RUNS_TABLE)?.iter()? {
                let (key, value) = entry?;
                if let Ok(existing) = decode_record(value.value()) {
                    names.push((key.value().to_owned(), existing.updated_at, existing.status));
                }
            }
            names
        };
        if existing_runs.len() > MAX_RUNS {
            let all = existing_runs;
            let excess_count = all.len().saturating_sub(MAX_RUNS);
            // Evict oldest-first among terminal runs so a long-lived run that
            // is still waiting on approval or the user is never pushed out.
            let terminal_oldest = {
                let mut terminal: Vec<_> = all
                    .iter()
                    .filter(|(_, _, status)| status.is_terminal())
                    .collect();
                terminal.sort_by(|left, right| left.1.cmp(&right.1).then(left.0.cmp(&right.0)));
                terminal
                    .into_iter()
                    .take(excess_count)
                    .map(|(key, _, _)| key.clone())
                    .collect::<Vec<_>>()
            };
            let excess = if terminal_oldest.len() == excess_count {
                terminal_oldest
            } else {
                let evicted: HashSet<&str> = terminal_oldest.iter().map(String::as_str).collect();
                let mut remaining: Vec<_> = all
                    .iter()
                    .filter(|(key, _, _)| !evicted.contains(key.as_str()))
                    .collect();
                remaining.sort_by(|left, right| left.1.cmp(&right.1).then(left.0.cmp(&right.0)));
                let fallback = remaining
                    .into_iter()
                    .take(excess_count - terminal_oldest.len())
                    .map(|(key, _, _)| key.clone())
                    .collect::<Vec<_>>();
                terminal_oldest.into_iter().chain(fallback).collect()
            };
            let mut table = txn.open_table(AGENT_RUNS_TABLE)?;
            let mut events = txn.open_table(AGENT_RUN_EVENTS_TABLE)?;
            for key in excess {
                table.remove(key.as_str())?;
                let prefix = event_prefix(&key);
                let remove_events: Vec<String> = events
                    .iter()?
                    .filter_map(|item| item.ok())
                    .filter_map(|(event_key, _)| {
                        event_key
                            .value()
                            .starts_with(&prefix)
                            .then(|| event_key.value().to_owned())
                    })
                    .collect();
                for event_key in remove_events {
                    events.remove(event_key.as_str())?;
                }
            }
        }
        txn.commit()?;
        Ok(())
    }

    pub fn put_agent_run_events(&self, events: &[AgentRunEventRecord]) -> Result<(), StorageError> {
        if events.is_empty() {
            return Ok(());
        }
        for event in events {
            validate_schema(event.schema_version)?;
            self.ensure_not_deleted(&event.run_id)?;
        }
        let txn = self.db.begin_write()?;
        let meta = txn.open_table(META_TABLE)?;
        let all_deleted = meta.get(DELETE_TOMBSTONE_ALL)?.is_some();
        for event in events {
            let tombstone = format!("{DELETE_TOMBSTONE_PREFIX}{}", event.run_id);
            if all_deleted || meta.get(tombstone.as_str())?.is_some() {
                return Err(StorageError::DeletedAgentRun(event.run_id.clone()));
            }
        }
        drop(meta);
        let mut table = txn.open_table(AGENT_RUN_EVENTS_TABLE)?;
        for event in events {
            let key = event_key(&event.run_id, event.seq);
            if table.get(key.as_str())?.is_some() {
                continue;
            }
            let bytes = serde_json::to_vec(event)?;
            table.insert(key.as_str(), bytes.as_slice())?;
        }
        let run_ids: HashSet<&str> = events.iter().map(|event| event.run_id.as_str()).collect();
        for run_id in run_ids {
            let prefix = event_prefix(run_id);
            let mut keys = Vec::new();
            for entry in table.iter()? {
                let (key, _) = entry?;
                if key.value().starts_with(&prefix)
                    && !keys.iter().any(|existing: &String| existing == key.value())
                {
                    keys.push(key.value().to_owned());
                }
            }
            if keys.len() > MAX_EVENTS_PER_RUN {
                let excess = keys.len() - MAX_EVENTS_PER_RUN;
                for key in keys.into_iter().take(excess) {
                    table.remove(key.as_str())?;
                }
            }
        }
        drop(table);
        cloud_sync_v4::record_change(&txn)?;
        txn.commit()?;
        Ok(())
    }

    pub fn list_agent_runs(
        &self,
        limit: usize,
        offset: usize,
    ) -> Result<AgentRunPage, StorageError> {
        let txn = self.db.begin_read()?;
        let table = match txn.open_table(AGENT_RUNS_TABLE) {
            Ok(table) => table,
            Err(redb::TableError::TableDoesNotExist(_)) => return Ok(AgentRunPage::default()),
            Err(error) => return Err(error.into()),
        };
        let mut records = Vec::new();
        for entry in table.iter()? {
            let (_, value) = entry?;
            match decode_record(value.value()) {
                Ok(mut record) => {
                    record.mark_interrupted_on_restart();
                    records.push(record);
                }
                Err(StorageError::UnsupportedAgentRunSchema(version)) => {
                    return Err(StorageError::UnsupportedAgentRunSchema(version));
                }
                Err(error) => {
                    eprintln!("skipping corrupted agent run record: {error}");
                }
            }
        }
        records.sort_by(|left, right| {
            right
                .updated_at
                .cmp(&left.updated_at)
                .then_with(|| left.run_id.cmp(&right.run_id))
        });
        let total = records.len();
        let limit = limit.max(1);
        let records = records
            .into_iter()
            .skip(offset)
            .take(limit)
            .collect::<Vec<_>>();
        let has_more = offset.saturating_add(records.len()) < total;
        Ok(AgentRunPage {
            records,
            total,
            has_more,
        })
    }

    pub fn get_agent_run(&self, run_id: &str) -> Result<Option<AgentRunRecord>, StorageError> {
        let txn = self.db.begin_read()?;
        let table = match txn.open_table(AGENT_RUNS_TABLE) {
            Ok(table) => table,
            Err(redb::TableError::TableDoesNotExist(_)) => return Ok(None),
            Err(error) => return Err(error.into()),
        };
        let Some(value) = table.get(run_id)? else {
            return Ok(None);
        };
        let mut record = decode_record(value.value())?;
        record.mark_interrupted_on_restart();
        Ok(Some(record))
    }

    pub fn list_agent_run_events(
        &self,
        run_id: &str,
        after_seq: u64,
        limit: usize,
    ) -> Result<Vec<AgentRunEventRecord>, StorageError> {
        let txn = self.db.begin_read()?;
        let table = match txn.open_table(AGENT_RUN_EVENTS_TABLE) {
            Ok(table) => table,
            Err(redb::TableError::TableDoesNotExist(_)) => return Ok(Vec::new()),
            Err(error) => return Err(error.into()),
        };
        let prefix = event_prefix(run_id);
        let limit = limit.max(1);
        let mut events = Vec::new();
        for entry in table.iter()? {
            let (_, value) = entry?;
            match decode_event(value.value()) {
                Ok(event) if event.run_id == run_id && event.seq > after_seq => events.push(event),
                Ok(_) => {}
                Err(StorageError::UnsupportedAgentRunSchema(version)) => {
                    return Err(StorageError::UnsupportedAgentRunSchema(version));
                }
                Err(error) => eprintln!("skipping corrupted agent run event: {error}"),
            }
        }
        events.sort_by_key(|event| event.seq);
        events.truncate(limit);
        let _ = prefix;
        Ok(events)
    }

    pub fn delete_agent_runs_for_ai_session(
        &self,
        ai_session_id: &str,
    ) -> Result<(), StorageError> {
        let run_ids: Vec<String> = self
            .list_agent_runs(MAX_RUNS, 0)?
            .records
            .into_iter()
            .filter(|record| record.ai_session_id == ai_session_id)
            .map(|record| record.run_id)
            .collect();
        self.delete_agent_runs(&run_ids)?;
        Ok(())
    }

    pub fn clear_agent_runs(&self) -> Result<(), StorageError> {
        let txn = self.db.begin_write()?;
        let mut runs = txn.open_table(AGENT_RUNS_TABLE)?;
        let mut events = txn.open_table(AGENT_RUN_EVENTS_TABLE)?;
        let all_runs: Vec<String> = runs
            .iter()?
            .filter_map(|item| item.ok())
            .map(|(key, _)| key.value().to_owned())
            .collect();
        let all_events: Vec<String> = events
            .iter()?
            .filter_map(|item| item.ok())
            .map(|(key, _)| key.value().to_owned())
            .collect();
        let mut meta = txn.open_table(META_TABLE)?;
        meta.insert(DELETE_TOMBSTONE_ALL, "deleted")?;
        for run_id in all_runs {
            let tombstone = format!("{DELETE_TOMBSTONE_PREFIX}{run_id}");
            meta.insert(tombstone.as_str(), "deleted")?;
            runs.remove(run_id.as_str())?;
        }
        for key in all_events {
            events.remove(key.as_str())?;
        }
        drop(meta);
        drop(runs);
        drop(events);
        cloud_sync_v4::record_change(&txn)?;
        txn.commit()?;
        Ok(())
    }

    fn delete_agent_runs(&self, run_ids: &[String]) -> Result<(), StorageError> {
        if run_ids.is_empty() {
            return Ok(());
        }
        let txn = self.db.begin_write()?;
        let mut meta = txn.open_table(META_TABLE)?;
        let mut runs = txn.open_table(AGENT_RUNS_TABLE)?;
        let mut events = txn.open_table(AGENT_RUN_EVENTS_TABLE)?;
        for run_id in run_ids {
            let tombstone = format!("{DELETE_TOMBSTONE_PREFIX}{run_id}");
            meta.insert(tombstone.as_str(), "deleted")?;
            runs.remove(run_id.as_str())?;
            let prefix = event_prefix(run_id);
            let keys: Vec<String> = events
                .iter()?
                .filter_map(|item| item.ok())
                .filter_map(|(key, _)| {
                    key.value()
                        .starts_with(&prefix)
                        .then(|| key.value().to_owned())
                })
                .collect();
            for key in keys {
                events.remove(key.as_str())?;
            }
        }
        drop(meta);
        drop(runs);
        drop(events);
        cloud_sync_v4::record_change(&txn)?;
        txn.commit()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{ConnectionStore, MAX_EVENTS_PER_RUN, MAX_RUNS, StorageError};
    use nyaterm_core::ai::harness::AgentTaskStatus;
    use nyaterm_core::ai::run_history::{
        AGENT_RUN_HISTORY_SCHEMA_VERSION, AgentRunEventRecord, AgentRunHistoryStatus,
        AgentRunRecord, AgentRunSource,
    };
    use nyaterm_core::test_support::TestTempDir;

    fn record(
        run_id: &str,
        session: &str,
        revision: u64,
        status: AgentRunHistoryStatus,
    ) -> AgentRunRecord {
        AgentRunRecord {
            schema_version: AGENT_RUN_HISTORY_SCHEMA_VERSION,
            run_id: run_id.into(),
            ai_session_id: session.into(),
            revision,
            source: AgentRunSource::Native,
            target_label: None,
            created_at: 1,
            updated_at: revision,
            status,
            objective: "检查服务".into(),
            plan_tasks: vec![nyaterm_core::ai::run_history::AgentRunPlanTaskRecord {
                id: "p1".into(),
                description: "检查端口".into(),
                status: AgentTaskStatus::Pending,
            }],
            plan_revision: 1,
            used_steps: 0,
            final_verification: None,
        }
    }

    fn event(run_id: &str, seq: u64) -> AgentRunEventRecord {
        AgentRunEventRecord {
            schema_version: AGENT_RUN_HISTORY_SCHEMA_VERSION,
            run_id: run_id.into(),
            seq,
            recorded_at: seq,
            kind: "tool_completed".into(),
            call_id: Some(format!("call-{seq}")),
            tool_name: Some("terminal_execute".into()),
            status: Some("completed".into()),
            risk: Some("low".into()),
            duration_ms: Some(10),
            exit_code: Some(0),
            error_kind: None,
            plan_revision: Some(1),
            summary: None,
        }
    }

    #[test]
    fn agent_run_ledger_round_trips_reopen_and_orders_events() {
        let dir = TestTempDir::new("nyaterm-agent-runs-roundtrip");
        {
            let store = ConnectionStore::open(dir.path()).unwrap();
            store
                .put_agent_run(&record("run-1", "ai-1", 1, AgentRunHistoryStatus::Running))
                .unwrap();
            store
                .put_agent_run(&record(
                    "run-1",
                    "ai-1",
                    2,
                    AgentRunHistoryStatus::Completed,
                ))
                .unwrap();
            store
                .put_agent_run(&record("run-1", "ai-1", 1, AgentRunHistoryStatus::Failed))
                .unwrap();
            store
                .put_agent_run_events(&[event("run-1", 2), event("run-1", 1)])
                .unwrap();
            store.put_agent_run_events(&[event("run-1", 2)]).unwrap();
        }
        let reopened = ConnectionStore::open(dir.path()).unwrap();
        let page = reopened.list_agent_runs(10, 0).unwrap();
        assert_eq!(page.total, 1);
        assert_eq!(page.records[0].status, AgentRunHistoryStatus::Completed);
        assert_eq!(page.records[0].revision, 2);
        let events = reopened.list_agent_run_events("run-1", 0, 10).unwrap();
        assert_eq!(
            events.iter().map(|event| event.seq).collect::<Vec<_>>(),
            vec![1, 2]
        );
        assert!(reopened.list_agent_run_events("run-1", 1, 10).unwrap()[0].seq == 2);
    }

    #[test]
    fn deleting_ai_session_rejects_late_writes_and_retains_new_session_isolation() {
        let dir = TestTempDir::new("nyaterm-agent-runs-delete");
        let store = ConnectionStore::open(dir.path()).unwrap();
        store
            .put_agent_run(&record("run-a", "ai-a", 1, AgentRunHistoryStatus::Running))
            .unwrap();
        store
            .put_agent_run(&record("run-b", "ai-b", 1, AgentRunHistoryStatus::Running))
            .unwrap();
        store.delete_agent_runs_for_ai_session("ai-a").unwrap();
        assert!(matches!(
            store.put_agent_run(&record("run-a", "ai-a", 2, AgentRunHistoryStatus::Failed)),
            Err(StorageError::DeletedAgentRun(_))
        ));
        assert!(matches!(
            store.put_agent_run_events(&[event("run-a", 3)]),
            Err(StorageError::DeletedAgentRun(_))
        ));
        assert!(store.get_agent_run("run-a").unwrap().is_none());
        assert!(store.get_agent_run("run-b").unwrap().is_some());
    }

    #[test]
    fn schema_mismatch_is_isolated_from_ai_history() {
        let dir = TestTempDir::new("nyaterm-agent-runs-schema");
        let store = ConnectionStore::open(dir.path()).unwrap();
        let mut future = record("run-future", "ai", 1, AgentRunHistoryStatus::Running);
        future.schema_version = 99;
        assert!(matches!(
            store.put_agent_run(&future),
            Err(StorageError::UnsupportedAgentRunSchema(99))
        ));
        store
            .save_ai_history(nyaterm_core::AiHistoryFile::default())
            .unwrap();
        assert!(store.load_ai_history().unwrap().sessions.is_empty());
    }

    #[test]
    fn capacity_and_clear_reject_late_writes() {
        let dir = TestTempDir::new("nyaterm-agent-runs-capacity");
        let store = ConnectionStore::open(dir.path()).unwrap();
        for index in 0..(MAX_RUNS + 2) {
            let mut item = record(
                &format!("run-{index}"),
                "ai",
                1,
                AgentRunHistoryStatus::Running,
            );
            item.updated_at = index as u64;
            store.put_agent_run(&item).unwrap();
        }
        let page = store.list_agent_runs(MAX_RUNS + 10, 0).unwrap();
        assert_eq!(page.total, MAX_RUNS);
        store.put_agent_run_events(&[event("run-1", 1)]).unwrap();
        for seq in 2..=(MAX_EVENTS_PER_RUN as u64 + 2) {
            store.put_agent_run_events(&[event("run-1", seq)]).unwrap();
        }
        let events = store
            .list_agent_run_events("run-1", 0, MAX_EVENTS_PER_RUN + 10)
            .unwrap();
        assert_eq!(events.len(), MAX_EVENTS_PER_RUN);
        assert_eq!(events[0].seq, 3);
        store.clear_agent_runs().unwrap();
        assert!(matches!(
            store.put_agent_run_events(&[event("run-1", 999)]),
            Err(StorageError::DeletedAgentRun(_))
        ));
    }

    #[test]
    fn capacity_eviction_spares_unfinished_runs() {
        let dir = TestTempDir::new("nyaterm-agent-runs-eviction");
        let store = ConnectionStore::open(dir.path()).unwrap();
        // An oldest, still-active run plus MAX_RUNS terminal ones.
        let mut active = record("run-active", "ai", 1, AgentRunHistoryStatus::WaitingForUser);
        active.updated_at = 0;
        store.put_agent_run(&active).unwrap();
        for index in 0..MAX_RUNS {
            let mut item = record(
                &format!("run-old-{index}"),
                "ai",
                1,
                AgentRunHistoryStatus::Completed,
            );
            item.updated_at = 1 + index as u64;
            store.put_agent_run(&item).unwrap();
        }
        // One more terminal run forces eviction of the oldest terminal run,
        // never the older but unfinished run.
        let mut newest = record("run-newest", "ai", 1, AgentRunHistoryStatus::Failed);
        newest.updated_at = 10_000;
        store.put_agent_run(&newest).unwrap();
        let page = store.list_agent_runs(MAX_RUNS + 10, 0).unwrap();
        assert_eq!(page.total, MAX_RUNS);
        assert!(store.get_agent_run("run-active").unwrap().is_some());
        assert!(store.get_agent_run("run-old-0").unwrap().is_none());
        assert!(store.get_agent_run("run-newest").unwrap().is_some());
    }
}
