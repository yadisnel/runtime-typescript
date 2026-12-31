//! An open connection of any of the databases, as the operations of `std/sql/` use it.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use crate::failure::{Failure, code};
use crate::file::File;
use crate::network::{Line, leave};
use crate::question::{Outcome, Question};
use crate::server::Server;
use crate::streams::{CopyIn, CopyOut};

/// An open connection.
pub(crate) enum Held {
    /// A database of SQLite.
    File(File),
    /// A connection to a server; nothing once it is left.
    Server(Remaining),
}

/// The connection to a server, which says goodbye when it goes away, and its `COPY`.
pub(crate) struct Remaining {
    pub(crate) server: Option<Box<Server<Line>>>,
    pub(crate) copy_in: Option<CopyIn>,
    /// By the number of its query.
    pub(crate) copies_out: BTreeMap<i64, CopyOut>,
}

impl Drop for Remaining {
    fn drop(&mut self) {
        if let Some(server) = self.server.take() {
            leave(*server);
        }
    }
}

impl Remaining {
    pub(crate) fn server(&mut self) -> Result<&mut Server<Line>, Failure> {
        self.server.as_deref_mut().ok_or_else(Failure::closed)
    }
}

/// The connection, when it did not go away with the call, and what the call gives.
type After<T> = (Option<Held>, Result<T, Failure>);

fn of_file<T>((file, result): (Option<File>, Result<T, Failure>)) -> After<T> {
    (file.map(Held::File), result)
}

impl From<Server<Line>> for Held {
    fn from(server: Server<Line>) -> Self {
        Self::Server(Remaining { server: Some(Box::new(server)), copy_in: None, copies_out: BTreeMap::new() })
    }
}

impl Held {
    /// Runs `act` with the connection to a server, or fails with a file.
    pub(crate) async fn with_server<T>(
        mut self,
        act: impl AsyncFnOnce(&mut Remaining) -> Result<T, Failure>,
    ) -> After<T> {
        let result = match &mut self {
            Self::File(_) => Err(Failure::new(code::DATABASE, "the database is of SQLite, which has no server")),
            Self::Server(remaining) => act(remaining).await,
        };
        (Some(self), result)
    }

    /// The connection, or another one to the same server when that one closed it while nobody used it.
    pub(crate) async fn awake(mut self) -> Result<Self, Failure> {
        let Self::Server(Remaining { server: Some(server), .. }) = &mut self else { return Ok(self) };
        if server.is_awake().await {
            return Ok(self);
        }
        let remote = Rc::clone(&server.transport().remote);
        Box::pin(remote.connect()).await.map(Self::from)
    }

    /// Leaves the connection as [`Self::awake`] wants it, when it does nothing now.
    pub(crate) async fn rest(&mut self) {
        if let Self::Server(Remaining { server: Some(server), .. }) = self
            && server.is_idle()
        {
            server.is_awake().await;
        }
    }

    pub(crate) async fn query(self, question: Question) -> After<Outcome> {
        match self {
            Self::File(file) => of_file(file.query(question).await),
            held @ Self::Server(_) => {
                held.with_server(async |remaining| remaining.server()?.query(question).await).await
            }
        }
    }

    pub(crate) async fn script(self, text: String) -> After<()> {
        match self {
            Self::File(file) => of_file(file.script(text).await),
            held @ Self::Server(_) => held.with_server(async |remaining| remaining.server()?.script(&text).await).await,
        }
    }

    pub(crate) async fn start(self, question: Question) -> After<i64> {
        match self {
            Self::File(file) => of_file(file.start(question).await),
            held @ Self::Server(_) => {
                held.with_server(async |remaining| remaining.server()?.start(question).await).await
            }
        }
    }

    pub(crate) async fn next_rows(self, cursor: i64, fields: String) -> After<Outcome> {
        match self {
            Self::File(file) => of_file(file.next_rows(cursor, fields).await),
            held @ Self::Server(_) => {
                held.with_server(async |remaining| remaining.server()?.next_rows(cursor, &fields).await).await
            }
        }
    }

    pub(crate) async fn backup(self, to: PathBuf, busy_timeout: Duration) -> After<()> {
        match self {
            Self::File(file) => of_file(file.backup(to, busy_timeout).await),
            held @ Self::Server(_) => {
                (Some(held), Err(Failure::new(code::DATABASE, "only a database of SQLite has a copy")))
            }
        }
    }

    pub(crate) fn end(&mut self, cursor: i64) {
        match self {
            Self::File(file) => file.end(cursor),
            Self::Server(remaining) => {
                remaining.copies_out.remove(&cursor);
                if let Ok(server) = remaining.server() {
                    server.end(cursor);
                }
            }
        }
    }

    /// Whether the next one who uses it finds nothing of the one before: no query and no transaction. The rows of a file
    /// that nobody read go away here; those of a server are still on their way, so that connection closes.
    pub(crate) fn is_free(&mut self) -> bool {
        match self {
            Self::File(file) => {
                file.end_all();
                file.is_idle()
            }
            Self::Server(remaining) => remaining.server().is_ok_and(|server| server.is_idle()),
        }
    }
}
