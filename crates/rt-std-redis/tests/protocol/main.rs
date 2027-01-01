//! The protocol of Redis without a server.

mod cluster;
mod pipeline;
mod sentinel;
mod subscriptions;
mod values;

use std::pin::pin;
use std::task::{Context, Poll, Waker};

use rt_std_redis::cluster::Node;
use rt_std_redis::resp3::Value;

fn text(text: &str) -> Value {
    Value::Text(text.into())
}

fn node(host: &str, port: u16) -> Node {
    Node { host: host.to_owned(), port }
}

/// Runs a future that never waits for anything outside.
fn run<T>(future: impl Future<Output = T>) -> T {
    match pin!(future).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(value) => value,
        Poll::Pending => panic!("nothing wakes it"),
    }
}

/// Numbers that look random and are the same in each run.
struct Numbers(u64);

impl Numbers {
    fn below(&mut self, end: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(self.0 >> 33).expect("31 bits") % end
    }
}
