//! Mock process harness for driving the pure supervisor state machine in tests.
//!
//! It records requested side effects (spawn/kill/events) instead of touching
//! the operating system.

use std::time::Duration;

use super::{
    KillReason, ProcessEvent, ProcessSpec, Supervisor, SupervisorAction, SupervisorConfig,
    SupervisorInput, SupervisorState,
};

/// Records supervisor actions; use [`MockProcess::feed`] to script lifecycle
/// events.
#[derive(Debug, Clone)]
pub struct MockProcess {
    supervisor: Supervisor,
    spawned: Vec<u64>,
    killed: Vec<(u64, KillReason)>,
    emitted: Vec<ProcessEvent>,
    scheduled_restarts: Vec<(u64, u32, Duration)>,
}

impl MockProcess {
    pub fn new(spec: ProcessSpec, config: SupervisorConfig) -> Self {
        Self {
            supervisor: Supervisor::new(spec, config),
            spawned: Vec::new(),
            killed: Vec::new(),
            emitted: Vec::new(),
            scheduled_restarts: Vec::new(),
        }
    }

    pub fn start(&mut self) -> Vec<SupervisorAction> {
        let actions = self.supervisor.start();
        self.apply(&actions);
        actions
    }

    pub fn feed(&mut self, input: SupervisorInput) -> Vec<SupervisorAction> {
        let actions = self.supervisor.handle(input);
        self.apply(&actions);
        actions
    }

    /// Generated generations that were spawned.
    pub fn spawned(&self) -> &[u64] {
        &self.spawned
    }

    /// Generations that received a kill action, with reason.
    pub fn killed(&self) -> &[(u64, KillReason)] {
        &self.killed
    }

    /// Lifecycle events emitted so far.
    pub fn emitted(&self) -> &[ProcessEvent] {
        &self.emitted
    }

    /// Restart schedules requested so far: (generation, attempt, delay).
    pub fn scheduled_restarts(&self) -> &[(u64, u32, Duration)] {
        &self.scheduled_restarts
    }

    pub fn state(&self) -> &SupervisorState {
        self.supervisor.state()
    }

    pub fn supervisor(&self) -> &Supervisor {
        &self.supervisor
    }

    fn apply(&mut self, actions: &[SupervisorAction]) {
        for action in actions {
            match action {
                SupervisorAction::Spawn { generation } => self.spawned.push(*generation),
                SupervisorAction::Kill { generation, reason } => {
                    self.killed.push((*generation, *reason))
                }
                SupervisorAction::Emit(event) => self.emitted.push(event.clone()),
                SupervisorAction::ScheduleRestart {
                    generation,
                    attempt,
                    delay,
                } => self
                    .scheduled_restarts
                    .push((*generation, *attempt, *delay)),
            }
        }
    }
}
