use std::time::Duration;

use super::mock::MockProcess;
use super::*;

fn spec() -> ProcessSpec {
    ProcessSpec::new("mock-tool")
        .with_args(["--flag", "value"])
        .with_working_dir("/tmp/work")
        .with_env("MODE", "test")
        .with_timeout(Duration::from_millis(500))
}

fn config(max_restarts: u32, initial_ms: u64, max_ms: u64) -> SupervisorConfig {
    SupervisorConfig {
        strategy: RestartStrategy::OneForOne,
        max_restarts,
        initial_backoff: Duration::from_millis(initial_ms),
        max_backoff: Duration::from_millis(max_ms),
    }
}

fn start_and_run(process: &mut MockProcess) -> u64 {
    process.start();
    let generation = match process.state() {
        SupervisorState::Starting { generation } => *generation,
        other => panic!("expected Starting, got {other:?}"),
    };
    process.feed(SupervisorInput::ProcessStarted {
        generation,
        pid: Some(1000 + generation as u32),
    });
    generation
}

#[test]
fn process_spec_fields_and_validation() {
    let s = spec();
    assert_eq!(s.program, "mock-tool");
    assert_eq!(s.args, vec!["--flag", "value"]);
    assert_eq!(
        s.working_dir.as_deref(),
        Some(std::path::Path::new("/tmp/work"))
    );
    assert_eq!(s.env.get("MODE").map(String::as_str), Some("test"));
    assert_eq!(s.timeout, Some(Duration::from_millis(500)));
    assert!(s.validate().is_ok());

    assert!(ProcessSpec::new("  ").validate().is_err());
    assert!(ProcessSpec::new("x")
        .with_timeout(Duration::ZERO)
        .validate()
        .is_err());
}

#[test]
fn normal_exit_does_not_restart() {
    let mut mock = MockProcess::new(spec(), config(3, 100, 1000));
    let generation = start_and_run(&mut mock);
    assert_eq!(mock.spawned(), &[generation]);
    assert!(matches!(
        mock.state(),
        SupervisorState::Running { generation: g } if *g == generation
    ));
    assert!(matches!(
        mock.emitted(),
        [ProcessEvent::Started { generation: g, pid: Some(1001) }] if *g == generation
    ));

    let actions = mock.feed(SupervisorInput::Exited {
        generation,
        code: Some(0),
    });
    assert_eq!(
        actions,
        vec![SupervisorAction::Emit(ProcessEvent::Exited {
            generation,
            code: Some(0),
        })]
    );
    assert_eq!(
        mock.state(),
        &SupervisorState::Stopped {
            reason: StopReason::NormalExit
        }
    );
    assert_eq!(mock.spawned(), &[generation]);
    assert!(mock.scheduled_restarts().is_empty());
}

#[test]
fn abnormal_exit_restarts_with_exponential_backoff() {
    let mut mock = MockProcess::new(spec(), config(4, 100, 500));

    // Generation 1 fails.
    let gen1 = start_and_run(&mut mock);
    let actions = mock.feed(SupervisorInput::Exited {
        generation: gen1,
        code: Some(1),
    });
    assert_eq!(
        actions,
        vec![
            SupervisorAction::Emit(ProcessEvent::Exited {
                generation: gen1,
                code: Some(1),
            }),
            SupervisorAction::ScheduleRestart {
                generation: 2,
                attempt: 1,
                delay: Duration::from_millis(100),
            },
        ]
    );
    assert!(matches!(
        mock.state(),
        SupervisorState::Backoff {
            generation: 2,
            attempt: 1,
            ..
        }
    ));

    // Restart timer fires -> generation 2 spawns.
    let actions = mock.feed(SupervisorInput::BackoffElapsed { generation: 2 });
    assert_eq!(actions, vec![SupervisorAction::Spawn { generation: 2 }]);
    mock.feed(SupervisorInput::ProcessStarted {
        generation: 2,
        pid: Some(2),
    });

    // Generation 2 dies abnormally without exit code -> 200ms backoff.
    let actions = mock.feed(SupervisorInput::Exited {
        generation: 2,
        code: None,
    });
    assert_eq!(
        actions,
        vec![
            SupervisorAction::Emit(ProcessEvent::Exited {
                generation: 2,
                code: None,
            }),
            SupervisorAction::ScheduleRestart {
                generation: 3,
                attempt: 2,
                delay: Duration::from_millis(200),
            },
        ]
    );
    mock.feed(SupervisorInput::BackoffElapsed { generation: 3 });
    mock.feed(SupervisorInput::ProcessStarted {
        generation: 3,
        pid: Some(3),
    });

    // Generation 3 dies -> 400ms backoff.
    let actions = mock.feed(SupervisorInput::Exited {
        generation: 3,
        code: Some(2),
    });
    assert_eq!(
        actions.last(),
        Some(&SupervisorAction::ScheduleRestart {
            generation: 4,
            attempt: 3,
            delay: Duration::from_millis(400),
        })
    );
    mock.feed(SupervisorInput::BackoffElapsed { generation: 4 });
    mock.feed(SupervisorInput::ProcessStarted {
        generation: 4,
        pid: Some(4),
    });

    // Generation 4 dies -> 800ms capped at 500ms.
    let actions = mock.feed(SupervisorInput::Exited {
        generation: 4,
        code: Some(3),
    });
    assert_eq!(
        actions.last(),
        Some(&SupervisorAction::ScheduleRestart {
            generation: 5,
            attempt: 4,
            delay: Duration::from_millis(500),
        })
    );

    assert_eq!(mock.spawned(), &[1, 2, 3, 4]);
    assert_eq!(mock.scheduled_restarts().len(), 4);
}

#[test]
fn consecutive_failures_stop_at_restart_limit() {
    let mut mock = MockProcess::new(spec(), config(2, 50, 1000));

    let mut gen = start_and_run(&mut mock);
    for attempt in 1..=2 {
        let actions = mock.feed(SupervisorInput::Exited {
            generation: gen,
            code: Some(1),
        });
        assert!(matches!(
            actions.last(),
            Some(SupervisorAction::ScheduleRestart { attempt: a, .. }) if *a == attempt
        ));
        let next_gen = match mock.state() {
            SupervisorState::Backoff { generation, .. } => *generation,
            other => panic!("expected Backoff, got {other:?}"),
        };
        mock.feed(SupervisorInput::BackoffElapsed {
            generation: next_gen,
        });
        mock.feed(SupervisorInput::ProcessStarted {
            generation: next_gen,
            pid: None,
        });
        gen = next_gen;
    }

    // Third failure exceeds max_restarts = 2 -> stop, no further restart.
    let actions = mock.feed(SupervisorInput::Exited {
        generation: gen,
        code: Some(1),
    });
    assert_eq!(
        actions,
        vec![SupervisorAction::Emit(ProcessEvent::Exited {
            generation: gen,
            code: Some(1),
        })]
    );
    assert_eq!(
        mock.state(),
        &SupervisorState::Stopped {
            reason: StopReason::RestartLimitReached
        }
    );
    assert_eq!(mock.spawned(), &[1, 2, 3]);
    assert_eq!(mock.supervisor().restart_attempts(), 2);

    // Late backoff timer / events after stop are ignored.
    assert!(mock
        .feed(SupervisorInput::BackoffElapsed { generation: 4 })
        .is_empty());
    assert!(mock
        .feed(SupervisorInput::Exited {
            generation: gen,
            code: Some(0),
        })
        .is_empty());
}

#[test]
fn max_restarts_zero_stops_on_first_failure() {
    let mut mock = MockProcess::new(spec(), config(0, 100, 1000));
    let gen = start_and_run(&mut mock);
    let actions = mock.feed(SupervisorInput::Exited {
        generation: gen,
        code: Some(1),
    });
    assert_eq!(actions.len(), 1);
    assert_eq!(
        mock.state(),
        &SupervisorState::Stopped {
            reason: StopReason::RestartLimitReached
        }
    );
    assert!(mock.scheduled_restarts().is_empty());
}

#[test]
fn timeout_emits_timeout_and_kill_cleanup_then_stops() {
    let mut mock = MockProcess::new(spec(), config(3, 100, 1000));
    let gen = start_and_run(&mut mock);

    let actions = mock.feed(SupervisorInput::Timeout { generation: gen });
    assert_eq!(
        actions,
        vec![
            SupervisorAction::Emit(ProcessEvent::Timeout { generation: gen }),
            SupervisorAction::Kill {
                generation: gen,
                reason: KillReason::Timeout,
            },
        ]
    );
    assert_eq!(
        mock.state(),
        &SupervisorState::Stopping {
            generation: gen,
            reason: KillReason::Timeout
        }
    );
    assert_eq!(mock.killed(), &[(gen, KillReason::Timeout)]);

    // Stale timeout is ignored after entering Stopping.
    assert!(mock
        .feed(SupervisorInput::Timeout { generation: gen })
        .is_empty());
    // Output after timeout kill starts is ignored (not active).
    assert!(mock
        .feed(SupervisorInput::Stdout {
            generation: gen,
            data: b"late".to_vec(),
        })
        .is_empty());

    let actions = mock.feed(SupervisorInput::Exited {
        generation: gen,
        code: None,
    });
    assert_eq!(
        actions,
        vec![SupervisorAction::Emit(ProcessEvent::Exited {
            generation: gen,
            code: None,
        })]
    );
    assert_eq!(
        mock.state(),
        &SupervisorState::Stopped {
            reason: StopReason::TimedOut
        }
    );
    assert!(mock.scheduled_restarts().is_empty());
    assert_eq!(mock.spawned(), &[gen]);
}

#[test]
fn stdout_and_stderr_are_forwarded_only_for_active_generation() {
    let mut mock = MockProcess::new(spec(), config(3, 100, 1000));
    let gen = start_and_run(&mut mock);

    let actions = mock.feed(SupervisorInput::Stdout {
        generation: gen,
        data: b"out".to_vec(),
    });
    assert_eq!(
        actions,
        vec![SupervisorAction::Emit(ProcessEvent::Stdout {
            generation: gen,
            data: b"out".to_vec(),
        })]
    );
    let actions = mock.feed(SupervisorInput::Stderr {
        generation: gen,
        data: b"err".to_vec(),
    });
    assert_eq!(
        actions,
        vec![SupervisorAction::Emit(ProcessEvent::Stderr {
            generation: gen,
            data: b"err".to_vec(),
        })]
    );

    // Wrong generation is ignored.
    assert!(mock
        .feed(SupervisorInput::Stdout {
            generation: gen + 99,
            data: b"stale".to_vec(),
        })
        .is_empty());
    assert!(mock
        .feed(SupervisorInput::ProcessStarted {
            generation: gen + 99,
            pid: None,
        })
        .is_empty());
}

#[test]
fn manual_stop_kills_running_process_and_ignores_restart() {
    let mut mock = MockProcess::new(spec(), config(3, 100, 1000));
    let gen = start_and_run(&mut mock);

    let actions = mock.feed(SupervisorInput::Stop);
    assert_eq!(
        actions,
        vec![SupervisorAction::Kill {
            generation: gen,
            reason: KillReason::Stop,
        }]
    );
    assert_eq!(
        mock.state(),
        &SupervisorState::Stopping {
            generation: gen,
            reason: KillReason::Stop
        }
    );

    let actions = mock.feed(SupervisorInput::Exited {
        generation: gen,
        code: Some(1),
    });
    assert_eq!(actions.len(), 1);
    assert_eq!(
        mock.state(),
        &SupervisorState::Stopped {
            reason: StopReason::ManualStop
        }
    );
    assert!(mock.scheduled_restarts().is_empty());
}

#[test]
fn manual_stop_during_backoff_cancels_restart() {
    let mut mock = MockProcess::new(spec(), config(3, 100, 1000));
    let gen = start_and_run(&mut mock);
    mock.feed(SupervisorInput::Exited {
        generation: gen,
        code: Some(1),
    });
    let pending_gen = match mock.state() {
        SupervisorState::Backoff { generation, .. } => *generation,
        other => panic!("expected Backoff, got {other:?}"),
    };

    let actions = mock.feed(SupervisorInput::Stop);
    assert!(actions.is_empty());
    assert_eq!(
        mock.state(),
        &SupervisorState::Stopped {
            reason: StopReason::ManualStop
        }
    );
    assert!(mock
        .feed(SupervisorInput::BackoffElapsed {
            generation: pending_gen,
        })
        .is_empty());
}

#[test]
fn start_is_ignored_outside_idle() {
    let mut supervisor = Supervisor::new(spec(), config(1, 10, 100));
    assert_eq!(supervisor.state(), &SupervisorState::Idle);
    let actions = supervisor.start();
    assert_eq!(actions, vec![SupervisorAction::Spawn { generation: 1 }]);
    assert!(supervisor.start().is_empty());
    assert!(supervisor.handle(SupervisorInput::Start).is_empty());
}

#[test]
fn stop_from_idle_and_stopped_is_safe() {
    let mut supervisor = Supervisor::new(spec(), config(1, 10, 100));
    assert!(supervisor.handle(SupervisorInput::Stop).is_empty());
    assert_eq!(
        supervisor.state(),
        &SupervisorState::Stopped {
            reason: StopReason::ManualStop
        }
    );
    assert!(supervisor.handle(SupervisorInput::Stop).is_empty());
}

#[test]
fn backoff_delay_formula_and_cap() {
    let initial = Duration::from_millis(100);
    let max = Duration::from_millis(1000);
    assert_eq!(backoff_delay(initial, max, 0), Duration::from_millis(100));
    assert_eq!(backoff_delay(initial, max, 1), Duration::from_millis(100));
    assert_eq!(backoff_delay(initial, max, 2), Duration::from_millis(200));
    assert_eq!(backoff_delay(initial, max, 3), Duration::from_millis(400));
    assert_eq!(backoff_delay(initial, max, 4), Duration::from_millis(800));
    assert_eq!(backoff_delay(initial, max, 5), Duration::from_millis(1000));
    assert_eq!(
        backoff_delay(initial, max, 100),
        Duration::from_millis(1000)
    );
    // initial above max is clamped.
    assert_eq!(
        backoff_delay(Duration::from_millis(2000), max, 1),
        Duration::from_millis(1000)
    );
}
