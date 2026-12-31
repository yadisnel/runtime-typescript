//! What happens to the operations that wait when the program ends what they wait for. Only on the engine something waits.

use std::future::{Future, poll_fn};
use std::pin::{Pin, pin};
use std::task::Poll;

use rt_std_net::calls::{Operation, serve};

use super::checks::{LOCAL, NONE, asked, error, failure, now, waited};

/// More than the system keeps for a side that does not read.
const MUCH: usize = 24 << 20;

/// Starts an operation, which has to wait.
async fn starts<T>(mut operation: Pin<&mut impl Future<Output = T>>) {
    let first = poll_fn(|context| Poll::Ready(operation.as_mut().poll(context).is_pending())).await;
    assert!(first, "it ended at once");
}

pub async fn check_ends() {
    let socket = now(Operation::Bind, &[0, 0, 0], &[LOCAL]).expect("a socket").numbers[0];
    let mut receives = pin!(serve(asked(Operation::Receive, &[socket], &[], b"")));
    starts(receives.as_mut()).await;
    now(Operation::CloseDatagrams, &[socket], &[]).expect("closed");
    assert_eq!(failure(receives.await), error("EBADF", "recv"));

    let listener = now(Operation::Listen, &[0, NONE, 0], &[LOCAL]).expect("a listener").numbers;
    let to = [listener[1], NONE, 1, NONE];
    let client = waited(Operation::Connect, &to, &[LOCAL, ""]).await.expect("a connection").numbers[0];
    let server = waited(Operation::Accept, &[listener[0]], &[]).await.expect("the other side").numbers[0];
    now(Operation::SetKeepAlive, &[client, 500_000_000], &[]).expect("a second, the least that there is");
    let mut writes = pin!(serve(asked(Operation::Write, &[client], &[], &vec![0; MUCH])));
    starts(writes.as_mut()).await;
    now(Operation::StopWrites, &[client], &[]).expect("stopped");
    assert_eq!(failure(writes.await).1, "write");
    waited(Operation::Close, &[client], &[]).await.expect("closed");
    now(Operation::StopWrites, &[client], &[]).expect("one that is closed writes nothing");
    waited(Operation::Close, &[server], &[]).await.expect("closed");
    now(Operation::CloseListener, &[listener[0]], &[]).expect("closed");
}
