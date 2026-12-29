//! A connection for a program without the engine, such as `rt sql`, which waits for each answer.

use std::pin::pin;
use std::task::{Context, Poll, Waker};

use crate::dialect::Description;
use crate::failure::{Failure, code};
use crate::network::{Line, Remote};
use crate::question::Question;
use crate::server::Server;
use crate::value::Value;

/// A connection to a server.
pub struct Client {
    server: Server<Line>,
}

/// What a future gives. Without the engine the sockets block, so nothing in it waits.
fn now<T>(future: impl Future<Output = Result<T, Failure>>) -> Result<T, Failure> {
    match pin!(future).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(result) => result,
        Poll::Pending => Err(Failure::new(code::CONNECTION, "the connection waits for an engine that is not there")),
    }
}

impl Client {
    /// Connects to a server.
    ///
    /// # Errors
    ///
    /// `ERR_SQL_CONNECTION`
    pub fn open(remote: &Remote) -> Result<Self, Failure> {
        now(Box::pin(remote.connect())).map(|server| Self { server })
    }

    /// Runs the statements of a text.
    ///
    /// # Errors
    ///
    /// Those of [`Server::query`].
    pub fn script(&mut self, text: &str) -> Result<(), Failure> {
        now(self.server.script(text))
    }

    /// What a query takes and gives. It does not run.
    ///
    /// # Errors
    ///
    /// Those of [`Server::query`].
    pub fn describe(&mut self, text: &str) -> Result<Description, Failure> {
        now(self.server.describe(text))
    }

    /// The values of the rows of a query without parameters.
    ///
    /// # Errors
    ///
    /// Those of [`Server::query`].
    pub fn rows(&mut self, text: &str) -> Result<Vec<Vec<Value>>, Failure> {
        now(self.server.values(Question { text: text.to_owned(), ..Question::default() }))
    }

    /// Says goodbye to the server.
    pub fn close(self) {
        // The connection is of no use whatever the server says.
        let closed = async {
            self.server.close().await;
            Ok(())
        };
        drop(now(closed));
    }
}
