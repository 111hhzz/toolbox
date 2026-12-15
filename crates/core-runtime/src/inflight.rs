//! In-flight request table: maps request id to cancellation handle.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::dispatch::CancelHandle;

/// Record of one active request.
#[derive(Debug, Clone)]
pub struct InFlightEntry {
    pub request_id: String,
    pub tool_id: String,
    pub cancel: CancelHandle,
}

/// Concurrency-safe table of currently executing requests.
///
/// The table is handed to the dispatcher and may be queried/cancelled from any
/// task (e.g. a future Tauri `cancel_request` command).
#[derive(Debug, Clone, Default)]
pub struct InFlightTable {
    inner: Arc<Mutex<HashMap<String, InFlightEntry>>>,
}

impl InFlightTable {
    pub fn new() -> Self {
        Self::default()
    }

    /// Insert an entry. Returns `false` if the id is already in flight.
    pub fn insert(&self, entry: InFlightEntry) -> bool {
        let mut map = self.lock();
        if map.contains_key(&entry.request_id) {
            return false;
        }
        map.insert(entry.request_id.clone(), entry);
        true
    }

    /// Remove an entry, returning it if present.
    pub fn remove(&self, request_id: &str) -> Option<InFlightEntry> {
        self.lock().remove(request_id)
    }

    /// Cancel an in-flight request. Returns `true` iff it was in flight.
    pub fn cancel(&self, request_id: &str) -> bool {
        let entry = self.lock().get(request_id).cloned();
        match entry {
            Some(entry) => {
                entry.cancel.cancel();
                true
            }
            None => false,
        }
    }

    pub fn contains(&self, request_id: &str) -> bool {
        self.lock().contains_key(request_id)
    }

    pub fn get(&self, request_id: &str) -> Option<InFlightEntry> {
        self.lock().get(request_id).cloned()
    }

    pub fn len(&self) -> usize {
        self.lock().len()
    }

    pub fn is_empty(&self) -> bool {
        self.lock().is_empty()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, InFlightEntry>> {
        self.inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// Removes its request id from the table on drop (including task panic).
pub(crate) struct InFlightGuard {
    table: InFlightTable,
    request_id: String,
}

impl InFlightGuard {
    pub(crate) fn new(table: InFlightTable, request_id: impl Into<String>) -> Self {
        Self {
            table,
            request_id: request_id.into(),
        }
    }
}

impl Drop for InFlightGuard {
    fn drop(&mut self) {
        self.table.remove(&self.request_id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str) -> InFlightEntry {
        InFlightEntry {
            request_id: id.to_string(),
            tool_id: "tool".to_string(),
            cancel: CancelHandle::new(),
        }
    }

    #[test]
    fn insert_rejects_duplicate_and_remove_works() {
        let table = InFlightTable::new();
        assert!(table.insert(entry("r1")));
        assert!(!table.insert(entry("r1")));
        assert_eq!(table.len(), 1);
        assert!(table.contains("r1"));

        let removed = table.remove("r1").expect("removed");
        assert_eq!(removed.request_id, "r1");
        assert!(table.is_empty());
        assert!(!table.contains("r1"));
    }

    #[test]
    fn cancel_marks_only_that_entry() {
        let table = InFlightTable::new();
        let e1 = entry("r1");
        let e2 = entry("r2");
        let h1 = e1.cancel.clone();
        let h2 = e2.cancel.clone();
        table.insert(e1);
        table.insert(e2);

        assert!(table.cancel("r1"));
        assert!(h1.is_cancelled());
        assert!(!h2.is_cancelled());
        assert!(!table.cancel("unknown"));
    }
}
