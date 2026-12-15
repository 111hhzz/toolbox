//! Pure process-supervision state machine and exponential backoff.
//!
//! This module contains no real spawning, killing, or Job Object logic. Callers
//! interpret [`SupervisorAction`]s with a platform backend (and tests use
//! [`mock::MockProcess`]).
//!
//! Semantics:
//! - Strategy is `OneForOne` (single supervised process).
//! - Exit code `Some(0)` is a normal exit: emit `Exited`, stop, never restart.
//! - Any other exit is a failure: emit `Exited`, then either schedule a restart
//!   with exponential backoff or stop with `RestartLimitReached`.
//! - `max_restarts` is the maximum number of restart attempts after the initial
//!   spawn. Attempt `n` (1-based) waits `initial_backoff * 2^(n-1)`, capped at
//!   `max_backoff`.
//! - Timeout emits `Timeout` and a `Kill { reason: Timeout }` cleanup action,
//!   then waits for the process `Exited` and stops with `TimedOut` (no restart).
//! - Events carrying a stale generation are ignored.

pub mod mock;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;

use core_model::CoreError;

/// Description of a process to supervise (no OS calls here).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessSpec {
    pub program: String,
    pub args: Vec<String>,
    pub working_dir: Option<PathBuf>,
    pub env: BTreeMap<String, String>,
    pub timeout: Option<Duration>,
}

impl ProcessSpec {
    pub fn new(program: impl Into<String>) -> Self {
        Self {
            program: program.into(),
            args: Vec::new(),
            working_dir: None,
            env: BTreeMap::new(),
            timeout: None,
        }
    }

    pub fn with_args<I, S>(mut self, args: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.args = args.into_iter().map(Into::into).collect();
        self
    }

    pub fn with_working_dir(mut self, dir: impl Into<PathBuf>) -> Self {
        self.working_dir = Some(dir.into());
        self
    }

    pub fn with_env(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.env.insert(key.into(), value.into());
        self
    }

    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = Some(timeout);
        self
    }

    /// Basic validation (program non-empty, timeout non-zero if set).
    pub fn validate(&self) -> Result<(), CoreError> {
        if self.program.trim().is_empty() {
            return Err(CoreError::InvalidArgument(
                "process program must not be empty".to_string(),
            ));
        }
        if self.timeout == Some(Duration::ZERO) {
            return Err(CoreError::InvalidArgument(
                "process timeout must be greater than zero".to_string(),
            ));
        }
        Ok(())
    }
}

/// Which processes are restarted. Only OneForOne is defined for a single
/// supervised process.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RestartStrategy {
    #[default]
    OneForOne,
}

/// Supervisor restart/backoff configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SupervisorConfig {
    pub strategy: RestartStrategy,
    /// Maximum restart attempts after the initial spawn.
    pub max_restarts: u32,
    pub initial_backoff: Duration,
    pub max_backoff: Duration,
}

impl Default for SupervisorConfig {
    fn default() -> Self {
        Self {
            strategy: RestartStrategy::OneForOne,
            max_restarts: 3,
            initial_backoff: Duration::from_millis(100),
            max_backoff: Duration::from_secs(5),
        }
    }
}

/// Why a running process is being killed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KillReason {
    Timeout,
    Stop,
}

/// Why the supervisor stopped supervising.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopReason {
    NormalExit,
    RestartLimitReached,
    TimedOut,
    ManualStop,
}

/// Lifecycle events emitted by the supervisor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProcessEvent {
    Started { generation: u64, pid: Option<u32> },
    Stdout { generation: u64, data: Vec<u8> },
    Stderr { generation: u64, data: Vec<u8> },
    Exited { generation: u64, code: Option<i32> },
    Timeout { generation: u64 },
}

/// Inputs fed into the state machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SupervisorInput {
    Start,
    ProcessStarted { generation: u64, pid: Option<u32> },
    Stdout { generation: u64, data: Vec<u8> },
    Stderr { generation: u64, data: Vec<u8> },
    Exited { generation: u64, code: Option<i32> },
    Timeout { generation: u64 },
    BackoffElapsed { generation: u64 },
    Stop,
}

/// Side effects requested by the state machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SupervisorAction {
    Spawn {
        generation: u64,
    },
    ScheduleRestart {
        generation: u64,
        attempt: u32,
        delay: Duration,
    },
    Kill {
        generation: u64,
        reason: KillReason,
    },
    Emit(ProcessEvent),
}

/// Current supervisor state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SupervisorState {
    Idle,
    Starting {
        generation: u64,
    },
    Running {
        generation: u64,
    },
    Backoff {
        generation: u64,
        attempt: u32,
        delay: Duration,
    },
    Stopping {
        generation: u64,
        reason: KillReason,
    },
    Stopped {
        reason: StopReason,
    },
}

/// Pure supervisor state machine.
#[derive(Debug, Clone)]
pub struct Supervisor {
    spec: ProcessSpec,
    config: SupervisorConfig,
    state: SupervisorState,
    next_generation: u64,
    restart_attempts: u32,
}

impl Supervisor {
    pub fn new(spec: ProcessSpec, config: SupervisorConfig) -> Self {
        Self {
            spec,
            config,
            state: SupervisorState::Idle,
            next_generation: 1,
            restart_attempts: 0,
        }
    }

    pub fn spec(&self) -> &ProcessSpec {
        &self.spec
    }

    pub fn config(&self) -> &SupervisorConfig {
        &self.config
    }

    pub fn state(&self) -> &SupervisorState {
        &self.state
    }

    /// Restart attempts scheduled so far.
    pub fn restart_attempts(&self) -> u32 {
        self.restart_attempts
    }

    /// Start the initial process.
    pub fn start(&mut self) -> Vec<SupervisorAction> {
        if self.state != SupervisorState::Idle {
            return Vec::new();
        }
        let generation = self.next_generation;
        self.next_generation += 1;
        self.state = SupervisorState::Starting { generation };
        vec![SupervisorAction::Spawn { generation }]
    }

    /// Feed one lifecycle input; returns actions to execute in order.
    pub fn handle(&mut self, input: SupervisorInput) -> Vec<SupervisorAction> {
        match input {
            SupervisorInput::Start => self.start(),
            SupervisorInput::ProcessStarted { generation, pid } => {
                if self.state == (SupervisorState::Starting { generation }) {
                    self.state = SupervisorState::Running { generation };
                    vec![SupervisorAction::Emit(ProcessEvent::Started {
                        generation,
                        pid,
                    })]
                } else {
                    Vec::new()
                }
            }
            SupervisorInput::Stdout { generation, data } => {
                if self.is_active(generation) {
                    vec![SupervisorAction::Emit(ProcessEvent::Stdout {
                        generation,
                        data,
                    })]
                } else {
                    Vec::new()
                }
            }
            SupervisorInput::Stderr { generation, data } => {
                if self.is_active(generation) {
                    vec![SupervisorAction::Emit(ProcessEvent::Stderr {
                        generation,
                        data,
                    })]
                } else {
                    Vec::new()
                }
            }
            SupervisorInput::Exited { generation, code } => self.on_exited(generation, code),
            SupervisorInput::Timeout { generation } => {
                if self.is_active(generation) {
                    self.state = SupervisorState::Stopping {
                        generation,
                        reason: KillReason::Timeout,
                    };
                    vec![
                        SupervisorAction::Emit(ProcessEvent::Timeout { generation }),
                        SupervisorAction::Kill {
                            generation,
                            reason: KillReason::Timeout,
                        },
                    ]
                } else {
                    Vec::new()
                }
            }
            SupervisorInput::BackoffElapsed { generation } => match &self.state {
                SupervisorState::Backoff {
                    generation: current,
                    ..
                } if *current == generation => {
                    self.state = SupervisorState::Starting { generation };
                    vec![SupervisorAction::Spawn { generation }]
                }
                _ => Vec::new(),
            },
            SupervisorInput::Stop => self.on_stop(),
        }
    }

    fn is_active(&self, generation: u64) -> bool {
        match self.state {
            SupervisorState::Starting { generation: g }
            | SupervisorState::Running { generation: g } => g == generation,
            _ => false,
        }
    }

    fn on_exited(&mut self, generation: u64, code: Option<i32>) -> Vec<SupervisorAction> {
        // Exited during Stopping (timeout/manual kill): finish stopping.
        if let SupervisorState::Stopping {
            generation: current,
            reason,
        } = self.state
        {
            if current == generation {
                let stop_reason = match reason {
                    KillReason::Timeout => StopReason::TimedOut,
                    KillReason::Stop => StopReason::ManualStop,
                };
                self.state = SupervisorState::Stopped {
                    reason: stop_reason,
                };
                return vec![SupervisorAction::Emit(ProcessEvent::Exited {
                    generation,
                    code,
                })];
            }
            return Vec::new();
        }

        if !self.is_active(generation) {
            return Vec::new();
        }

        let mut actions = vec![SupervisorAction::Emit(ProcessEvent::Exited {
            generation,
            code,
        })];

        if code == Some(0) {
            self.state = SupervisorState::Stopped {
                reason: StopReason::NormalExit,
            };
            return actions;
        }

        // Abnormal exit: restart with backoff until the restart budget is spent.
        let next_attempt = self.restart_attempts + 1;
        if next_attempt > self.config.max_restarts {
            self.state = SupervisorState::Stopped {
                reason: StopReason::RestartLimitReached,
            };
            return actions;
        }

        self.restart_attempts = next_attempt;
        let next_generation = self.next_generation;
        self.next_generation += 1;
        let delay = backoff_delay(
            self.config.initial_backoff,
            self.config.max_backoff,
            next_attempt,
        );
        self.state = SupervisorState::Backoff {
            generation: next_generation,
            attempt: next_attempt,
            delay,
        };
        actions.push(SupervisorAction::ScheduleRestart {
            generation: next_generation,
            attempt: next_attempt,
            delay,
        });
        actions
    }

    fn on_stop(&mut self) -> Vec<SupervisorAction> {
        match self.state {
            SupervisorState::Idle => {
                self.state = SupervisorState::Stopped {
                    reason: StopReason::ManualStop,
                };
                Vec::new()
            }
            SupervisorState::Starting { generation } | SupervisorState::Running { generation } => {
                self.state = SupervisorState::Stopping {
                    generation,
                    reason: KillReason::Stop,
                };
                vec![SupervisorAction::Kill {
                    generation,
                    reason: KillReason::Stop,
                }]
            }
            SupervisorState::Backoff { .. } => {
                self.state = SupervisorState::Stopped {
                    reason: StopReason::ManualStop,
                };
                Vec::new()
            }
            SupervisorState::Stopping { .. } | SupervisorState::Stopped { .. } => Vec::new(),
        }
    }
}

/// Exponential backoff delay for 1-based `attempt`, capped at `max_backoff`.
pub fn backoff_delay(initial_backoff: Duration, max_backoff: Duration, attempt: u32) -> Duration {
    let capped_max = max_backoff;
    if initial_backoff >= capped_max {
        return capped_max;
    }
    if attempt <= 1 {
        return initial_backoff.min(capped_max);
    }
    let shift = (attempt - 1).min(62);
    let factor = 1u32.checked_shl(shift).unwrap_or(u32::MAX);
    match initial_backoff.checked_mul(factor) {
        Some(delay) => delay.min(capped_max),
        None => capped_max,
    }
}

#[cfg(test)]
mod tests;
