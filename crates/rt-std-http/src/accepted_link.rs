//! The bytes of a WebSocket between its connection and the program (035 FR-002).

use std::future::poll_fn;
use std::task::Poll;
use std::time::Duration;

use rt_runtime::Alarm;

use crate::accepted::Accepted;
use crate::connection::Connection;

/// Gives `accepted` what its client sends, and the client what the program leaves, until one of them ends.
pub(crate) async fn speak(connection: &Connection, accepted: &Accepted) {
    let (mut alarm, mut rings_ms) = (Alarm::default(), u64::MAX);
    poll_fn(|context| {
        accepted.watch(context);
        loop {
            let received = connection.protocol.borrow_mut().take_received();
            if !received.is_empty() {
                accepted.receive(&received, connection.now_ms());
            }
            if connection.has_client_gone() {
                return Poll::Ready(());
            }
            if connection.is_ending() {
                accepted.go_away();
            }
            connection.set_reading(accepted.has_room());
            let is_writing = connection.is_writing();
            if !is_writing {
                accepted.written();
            }
            let now = connection.now_ms();
            let next = accepted.tick(now);
            if next <= now {
                continue;
            }
            // The bytes wait in the WebSocket, which counts them, until the client has taken those before.
            if !is_writing {
                let output = accepted.take_output();
                if !output.is_empty() {
                    connection.protocol.borrow_mut().send(&output);
                    connection.has_moved.set(true);
                } else if accepted.is_over() {
                    return Poll::Ready(());
                }
            }
            if next < rings_ms {
                alarm.set(Duration::from_millis(next - now));
                rings_ms = next;
            }
            if next == u64::MAX || alarm.poll_rung(context).is_pending() {
                return Poll::Pending;
            }
            rings_ms = u64::MAX;
        }
    })
    .await;
    accepted.lose();
}
