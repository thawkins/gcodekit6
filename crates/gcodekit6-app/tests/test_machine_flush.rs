//! `MachineController::flush_line_buffer`: a lone newline that ends whatever noise a
//! controller's line buffer holds after it boots (an ESP32 reset prints garbage), so the
//! next line (`$G`) is not glued to it and refused. Its reply is counted but never shown.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use gcodekit6_app::machine::{MachineController, MachineEvent};
use gcodekit6_app::test_support::{LoopbackShared, Wrote, loopback_controller, tcp_settings};

const EVENTUALLY: Duration = Duration::from_secs(10);

fn connected() -> (MachineController, Arc<LoopbackShared>) {
    let shared = Arc::new(LoopbackShared::default());
    let mut controller = loopback_controller(&shared, Duration::from_millis(1));
    controller.connect(&tcp_settings()).expect("connect");
    let deadline = Instant::now() + EVENTUALLY;
    while !controller.poll().contains(&MachineEvent::Connected) {
        assert!(Instant::now() < deadline, "no Connected event");
        std::thread::sleep(Duration::from_millis(1));
    }
    (controller, shared)
}

/// Polls until `cond` holds, collecting the events seen.
fn collect_until(
    controller: &mut MachineController,
    cond: impl Fn(&MachineController) -> bool,
) -> Vec<MachineEvent> {
    let deadline = Instant::now() + EVENTUALLY;
    let mut events = Vec::new();
    loop {
        events.extend(controller.poll());
        if cond(controller) {
            return events;
        }
        assert!(Instant::now() < deadline, "timed out: {events:?}");
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// The newline goes out before `$G`; its `error` reply (the noise it ended) is neither an
/// error event nor a sent line, and `$G`'s reply still reaches the front end.
#[test]
fn test_flush_line_buffer_hides_its_reply() {
    let (mut controller, shared) = connected();
    shared.hold_acks.store(true, Ordering::SeqCst);
    controller.flush_line_buffer().expect("flush");
    controller.send_query("$G").expect("query");
    assert!(!controller.lines_answered());
    collect_until(&mut controller, |_| {
        shared.log().contains(&Wrote::Line("$G".to_string()))
    });
    let lines: Vec<Wrote> = shared
        .log()
        .into_iter()
        .filter(|w| matches!(w, Wrote::Line(_)))
        .collect();
    assert_eq!(
        lines,
        [Wrote::Line(String::new()), Wrote::Line("$G".to_string())]
    );
    shared.inject("error:1\n");
    shared.inject("[GC:G0 G54 G17 G21 G90 G94 M5 M9 T0 F0 S0]\nok\n");
    let events = collect_until(&mut controller, MachineController::lines_answered);
    assert!(
        !events.iter().any(|e| matches!(e, MachineEvent::Error(_))),
        "{events:?}"
    );
    assert!(
        !events.contains(&MachineEvent::Sent(String::new())),
        "{events:?}"
    );
    assert!(
        events
            .iter()
            .any(|e| matches!(e, MachineEvent::Received(l) if l.starts_with("[GC:"))),
        "{events:?}"
    );
}
