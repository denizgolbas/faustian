//! HUB-12 acceptance: the idle policy table (plan/05 §2.3), every row, with a fake clock.
//! Nothing here sleeps; time moves only through `FakeClock::advance`.

use faustian_hub_life::idle::{DEFAULT_IDLE, JOB_HORIZON};
use faustian_hub_life::{Clock, FakeClock, Hold, Holds, IdlePolicy, IdleTracker, Verdict};
use std::time::Duration;

const MS: Duration = Duration::from_millis(1);
const MIN: Duration = Duration::from_secs(60);

fn clock() -> FakeClock {
    FakeClock::new(1_798_000_000_000)
}

/// Every row of the table keeps the hub up for as long as it holds (three fake hours here), and
/// once it goes, the hub exits exactly `hub.idleMinutes` (10) later: not 1 ms before.
#[test]
fn each_row_keeps_the_hub_up_then_ten_minutes_of_idle_end_it() {
    for hold in Hold::ALL {
        let c = clock();
        let mut t = IdleTracker::new(IdlePolicy::default());
        let holding = Holds::only(hold);

        for _ in 0..=180 {
            match t.observe(c.now(), &holding) {
                Verdict::Busy { holds, .. } => assert_eq!(holds, [hold], "{hold:?}"),
                v => panic!("{hold:?} must hold, got {v:?}"),
            }
            c.advance(MIN);
        }

        let released = c.now();
        let v = t.observe(released, &Holds::default());
        assert_eq!(
            v,
            Verdict::Idle {
                since: released,
                exit_at: Some(released + DEFAULT_IDLE),
                recheck_at: None
            },
            "{hold:?}"
        );
        assert_eq!(v.wake_at(), Some(released + DEFAULT_IDLE));

        c.advance(DEFAULT_IDLE - MS);
        assert!(
            matches!(t.observe(c.now(), &Holds::default()), Verdict::Idle { .. }),
            "{hold:?}: 1 ms early"
        );
        c.advance(MS);
        assert_eq!(
            t.observe(c.now(), &Holds::default()),
            Verdict::Exit,
            "{hold:?}"
        );
    }
}

#[test]
fn nothing_holding_from_the_start_ends_after_ten_minutes() {
    let c = clock();
    let mut t = IdleTracker::new(IdlePolicy::default());
    let start = c.now();
    assert!(
        matches!(t.observe(start, &Holds::default()), Verdict::Idle { since, .. } if since == start)
    );
    c.advance(9 * MIN);
    assert!(matches!(
        t.observe(c.now(), &Holds::default()),
        Verdict::Idle { .. }
    ));
    c.advance(MIN);
    assert_eq!(t.observe(c.now(), &Holds::default()), Verdict::Exit);
}

#[test]
fn sleeping_chats_do_not_keep_the_hub_up() {
    let c = clock();
    let mut t = IdleTracker::new(IdlePolicy::default());
    let sleeping = Holds {
        sleeping_chats: 25,
        ..Holds::default()
    };
    assert!(matches!(
        t.observe(c.now(), &sleeping),
        Verdict::Idle { .. }
    ));
    c.advance(DEFAULT_IDLE);
    assert_eq!(t.observe(c.now(), &sleeping), Verdict::Exit);
}

#[test]
fn a_hold_during_the_countdown_restarts_it() {
    let c = clock();
    let mut t = IdleTracker::new(IdlePolicy::default());
    t.observe(c.now(), &Holds::default());
    c.advance(9 * MIN);
    // A CLI call arrives a minute before the end and is served.
    assert!(matches!(
        t.observe(c.now(), &Holds::only(Hold::CallInFlight)),
        Verdict::Busy { .. }
    ));
    c.advance(MS);
    let again = c.now();
    assert_eq!(
        t.observe(again, &Holds::default()),
        Verdict::Idle {
            since: again,
            exit_at: Some(again + DEFAULT_IDLE),
            recheck_at: None
        }
    );
    c.advance(DEFAULT_IDLE - MS);
    assert!(matches!(
        t.observe(c.now(), &Holds::default()),
        Verdict::Idle { .. }
    ));
    c.advance(MS);
    assert_eq!(t.observe(c.now(), &Holds::default()), Verdict::Exit);
}

/// A job due in more than 10 min does not hold yet, but the tracker says when it will: the hub
/// looks again then and finds the job inside the horizon.
#[test]
fn a_job_due_later_holds_from_ten_minutes_before_it() {
    let c = clock();
    let mut t = IdleTracker::new(IdlePolicy::default());
    let due_in = 15 * MIN;
    let first = c.now();
    let v = t.observe(
        first,
        &Holds {
            next_job_due: Some(due_in),
            ..Holds::default()
        },
    );
    let horizon_starts = first + (due_in - JOB_HORIZON);
    assert_eq!(
        v,
        Verdict::Idle {
            since: first,
            exit_at: Some(first + DEFAULT_IDLE),
            recheck_at: Some(horizon_starts)
        }
    );
    assert_eq!(
        v.wake_at(),
        Some(horizon_starts),
        "wakes at 5 min, before the 10-min exit"
    );

    c.advance(5 * MIN);
    assert_eq!(c.now(), horizon_starts);
    let v = t.observe(
        c.now(),
        &Holds {
            next_job_due: Some(JOB_HORIZON),
            ..Holds::default()
        },
    );
    assert_eq!(
        v,
        Verdict::Busy {
            holds: vec![Hold::JobDueSoon],
            recheck_at: None
        }
    );
}

#[test]
fn a_job_due_in_more_than_ten_minutes_alone_lets_the_hub_exit() {
    let c = clock();
    let mut t = IdleTracker::new(IdlePolicy::default());
    // Seen at each wake: the job is always 11 min away (it keeps moving, e.g. rescheduled).
    let far = Holds {
        next_job_due: Some(11 * MIN),
        ..Holds::default()
    };
    t.observe(c.now(), &far);
    c.advance(DEFAULT_IDLE);
    assert_eq!(t.observe(c.now(), &far), Verdict::Exit);
}

#[test]
fn idle_minutes_is_a_setting() {
    let c = clock();
    let mut t = IdleTracker::new(IdlePolicy::minutes(3));
    t.observe(c.now(), &Holds::default());
    c.advance(3 * MIN - MS);
    assert!(matches!(
        t.observe(c.now(), &Holds::default()),
        Verdict::Idle { .. }
    ));
    c.advance(MS);
    assert_eq!(t.observe(c.now(), &Holds::default()), Verdict::Exit);
}

#[test]
fn changing_idle_minutes_keeps_the_countdown_start() {
    let c = clock();
    let start = c.now();
    let mut t = IdleTracker::new(IdlePolicy::default());
    t.observe(start, &Holds::default());
    c.advance(4 * MIN);
    t.set_policy(IdlePolicy::minutes(5));
    assert_eq!(
        t.observe(c.now(), &Holds::default()),
        Verdict::Idle {
            since: start,
            exit_at: Some(start + 5 * MIN),
            recheck_at: None
        }
    );
    c.advance(MIN);
    assert_eq!(t.observe(c.now(), &Holds::default()), Verdict::Exit);
}

#[test]
fn stay_never_exits() {
    let c = clock();
    let mut t = IdleTracker::new(IdlePolicy::stay());
    for _ in 0..48 {
        let v = t.observe(c.now(), &Holds::default());
        assert!(matches!(v, Verdict::Idle { exit_at: None, .. }), "{v:?}");
        assert_eq!(v.wake_at(), None);
        c.advance(60 * MIN);
    }
}

#[test]
fn several_holds_are_all_reported() {
    let c = clock();
    let mut t = IdleTracker::new(IdlePolicy::default());
    let h = Holds {
        ui_clients: 1,
        terminals: 2,
        phone_access: true,
        sleeping_chats: 3,
        ..Holds::default()
    };
    assert_eq!(
        t.observe(c.now(), &h),
        Verdict::Busy {
            holds: vec![Hold::UiClient, Hold::PhoneAccess, Hold::Terminal],
            recheck_at: None
        }
    );
}
