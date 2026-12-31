//! A connection to a server of PostgreSQL or MySQL over any transport: it writes what the session asks for, reads what
//! the server says, and gives the rows as `packed` has them.

use std::collections::{BTreeMap, VecDeque};
use std::io;

use crate::decode::Plan;
use crate::dialect::{Columns, Description, Halt, Happened, Session};
use crate::failure::{Failure, code};
use crate::packed;
use crate::question::{BATCH, Outcome, Question};
use crate::row::Row;
use crate::value::{Mismatch, Value};

/// The bytes between the client and the server.
pub trait Transport {
    /// The next bytes, which are none when the server closed the connection.
    fn read(&mut self) -> impl Future<Output = io::Result<Vec<u8>>>;
    /// The bytes that came until now, or nothing when [`Transport::read`] would wait.
    fn glance(&mut self) -> impl Future<Output = Option<io::Result<Vec<u8>>>>;
    /// Writes all the bytes.
    fn write(&mut self, bytes: Vec<u8>) -> impl Future<Output = io::Result<()>>;
    /// Starts TLS and gives the digest of the certificate of the server for `tls-server-end-point`, when it has one.
    fn secure(&mut self) -> impl Future<Output = io::Result<Option<Vec<u8>>>>;
}

/// What a query gave until now.
#[derive(Default)]
pub(crate) struct Pending {
    pub(crate) columns: Option<Columns>,
    description: Option<Description>,
    rows: VecDeque<Row>,
    /// The data of a `COPY`.
    pub(crate) data: VecDeque<Vec<u8>>,
    /// The number of its rows and the identifier of the first new one.
    pub(crate) end: Option<Result<(u64, Option<u64>), Failure>>,
    /// Whether nobody wants its rows.
    is_left: bool,
    pub(crate) takes_data: bool,
}

/// A connection.
pub struct Server<T> {
    pub(crate) session: Session,
    transport: T,
    pub(crate) queries: BTreeMap<u64, Pending>,
    pub(crate) notifications: VecDeque<(String, String)>,
    is_ready: bool,
    /// Whether the connection is of no use any more.
    is_lost: bool,
}

pub(crate) fn signed(value: u64) -> i64 {
    i64::try_from(value).unwrap_or(i64::MAX)
}

fn of_transport(error: &io::Error) -> Failure {
    Failure::new(code::CONNECTION, error.to_string())
}

/// Packs `rows` in the fields that the program wants.
fn pack(fields: &str, columns: Option<&Columns>, rows: &[Row]) -> Result<Vec<u8>, Failure> {
    let mut out = Vec::new();
    let Some(columns) = columns.filter(|columns| !fields.is_empty() && !columns.names().is_empty()) else {
        return Ok(out);
    };
    let fields = packed::fields(fields).map_err(|_| Failure::malformed())?;
    let plan = Plan::new(fields, &columns.names())?;
    for row in rows {
        plan.decode(|at| columns.value(row, at))?.iter().for_each(|value| packed::put(value, &mut out));
    }
    Ok(out)
}

impl<T: Transport> Server<T> {
    /// Opens a connection: `session` has said who the client is when this ends.
    ///
    /// # Errors
    ///
    /// `ERR_SQL_CONNECTION`
    pub async fn open(session: Session, transport: T) -> Result<Self, Failure> {
        let mut server = Self {
            session,
            transport,
            queries: BTreeMap::new(),
            notifications: VecDeque::new(),
            is_ready: false,
            is_lost: false,
        };
        while !server.is_ready {
            server.advance().await?;
        }
        Ok(server)
    }

    /// Whether another one can use the connection.
    #[must_use]
    pub fn is_idle(&self) -> bool {
        !self.is_lost && self.session.is_idle()
    }

    /// Whether the connection is still of use, with what the server said while nobody asked it for anything. In a core this
    /// also begins the read that sees the server close a connection that rests.
    pub async fn is_awake(&mut self) -> bool {
        while !self.is_lost
            && let Some(read) = self.transport.glance().await
        {
            self.is_lost = match read {
                Ok(bytes) if !bytes.is_empty() => {
                    self.session.feed(&bytes);
                    self.take_all().await.is_err()
                }
                _ => true,
            };
        }
        !self.is_lost
    }

    /// Takes what the bytes that came say.
    async fn take_all(&mut self) -> Result<(), Failure> {
        while let Some(happened) = self.session.next()? {
            self.take(happened).await?;
        }
        Ok(())
    }

    /// How to stop what the connection runs from another one, when it runs something.
    pub(crate) fn halt(&self) -> Option<Halt> {
        if self.is_lost { None } else { self.session.halt() }
    }

    /// The bytes between the client and the server.
    pub(crate) fn transport(&self) -> &T {
        &self.transport
    }

    /// Does the next thing that there is to do. After an error the connection is of no use.
    pub(crate) async fn advance(&mut self) -> Result<(), Failure> {
        if self.is_lost {
            return Err(Failure::closed());
        }
        let done = self.step().await;
        self.is_lost = done.is_err();
        done
    }

    async fn step(&mut self) -> Result<(), Failure> {
        if let Some(happened) = self.session.next()? {
            return self.take(happened).await;
        }
        let output = self.session.take_output();
        if !output.is_empty() {
            return self.transport.write(output).await.map_err(|error| of_transport(&error));
        }
        let bytes = self.transport.read().await.map_err(|error| of_transport(&error))?;
        if bytes.is_empty() {
            return Err(Failure::new(code::CONNECTION, "the server closed the connection"));
        }
        self.session.feed(&bytes);
        Ok(())
    }

    /// Writes what the session has to say.
    pub(crate) async fn flush(&mut self) -> Result<(), Failure> {
        let output = self.session.take_output();
        let done = self.transport.write(output).await.map_err(|error| of_transport(&error));
        self.is_lost |= done.is_err();
        done
    }

    async fn take(&mut self, happened: Happened) -> Result<(), Failure> {
        match happened {
            Happened::StartTls => {
                let output = self.session.take_output();
                self.transport.write(output).await.map_err(|error| of_transport(&error))?;
                let certificate = self.transport.secure().await.map_err(|error| of_transport(&error))?;
                self.session.secured(certificate);
            }
            Happened::Ready => self.is_ready = true,
            Happened::Described(id, description) => {
                self.pending(id).description = Some(description);
                self.end_of(id, Ok((0, None)));
            }
            Happened::Columns(id, columns) => {
                let query = self.pending(id);
                // Of the results of a procedure, the rows of the last one count.
                query.rows.clear();
                query.columns = Some(columns);
            }
            Happened::Row(id, row) => {
                let query = self.pending(id);
                if !query.is_left {
                    query.rows.push_back(row);
                }
            }
            Happened::Done(id, rows, last_id) => self.end_of(id, Ok((rows, last_id))),
            Happened::Failed(id, failure) => self.end_of(id, Err(failure)),
            Happened::CopyIn(id) => self.pending(id).takes_data = true,
            Happened::CopyData(id, data) => self.pending(id).data.push_back(data),
            Happened::Notified(channel, text) => self.notifications.push_back((channel, text)),
            Happened::Nothing => {}
        }
        Ok(())
    }

    /// What the query `id` gave until now.
    fn pending(&mut self, id: u64) -> &mut Pending {
        self.queries.entry(id).or_default()
    }

    fn end_of(&mut self, id: u64, end: Result<(u64, Option<u64>), Failure>) {
        let query = self.pending(id);
        query.end = Some(end);
        if query.is_left {
            self.queries.remove(&id);
        }
    }

    /// Goes on until `is_enough` says it of the query `id`, or until its end.
    pub(crate) async fn until(&mut self, id: u64, is_enough: impl Fn(&Pending) -> bool) -> Result<(), Failure> {
        while !self.queries.get(&id).is_some_and(|query| query.end.is_some() || is_enough(query)) {
            self.advance().await?;
        }
        Ok(())
    }

    pub(crate) async fn whole(&mut self, id: u64) -> Result<Pending, Failure> {
        self.until(id, |_| false).await?;
        self.queries.remove(&id).ok_or_else(Failure::closed)
    }

    fn ask(&mut self, question: &Question) -> Result<u64, Failure> {
        let values = packed::values(&question.values).map_err(|_| Failure::malformed())?;
        Ok(self.session.query(&question.text, values))
    }

    /// Runs a query to its end.
    ///
    /// # Errors
    ///
    /// What the server refuses, a row that is not of its type and a connection that ended.
    pub async fn query(&mut self, question: Question) -> Result<Outcome, Failure> {
        let id = self.ask(&question)?;
        let Pending { columns, rows, end, .. } = self.whole(id).await?;
        let (affected, last_id) = end.unwrap_or(Ok((0, None)))?;
        let rows = Vec::from(rows);
        Ok(Outcome {
            affected: signed(affected),
            last_id: last_id.map(signed),
            count: i64::try_from(rows.len()).unwrap_or(i64::MAX),
            rows: pack(&question.fields, columns.as_ref(), &rows)?,
        })
    }

    /// The values of the rows of a query, one after another.
    ///
    /// # Errors
    ///
    /// Those of [`Server::query`].
    pub async fn values(&mut self, question: Question) -> Result<Vec<Vec<Value>>, Failure> {
        let id = self.ask(&question)?;
        let Pending { columns, rows, end, .. } = self.whole(id).await?;
        end.unwrap_or(Ok((0, None)))?;
        let Some(columns) = columns else { return Ok(Vec::new()) };
        let count = columns.names().len();
        let wrong = |Mismatch| Failure::new(code::DECODE, "a value is not of the type of its column");
        rows.iter().map(|row| (0..count).map(|at| columns.value(row, at).map_err(wrong)).collect()).collect()
    }

    /// What a query takes and gives. It does not run.
    ///
    /// # Errors
    ///
    /// Those of [`Server::query`].
    pub async fn describe(&mut self, text: &str) -> Result<Description, Failure> {
        let id = self.session.describe(text);
        let Pending { description, end, .. } = self.whole(id).await?;
        end.unwrap_or(Ok((0, None)))?;
        description.ok_or_else(Failure::closed)
    }

    /// Runs the statements of a text.
    ///
    /// # Errors
    ///
    /// Those of [`Server::query`].
    pub async fn script(&mut self, text: &str) -> Result<(), Failure> {
        let id = self.session.script(text);
        self.whole(id).await?.end.unwrap_or(Ok((0, None))).map(|_| ())
    }

    /// Starts a query and gives its cursor, whose rows [`Server::next_rows`] gives. The server sends them as they are
    /// read.
    ///
    /// # Errors
    ///
    /// Those of [`Server::query`].
    pub async fn start(&mut self, question: Question) -> Result<i64, Failure> {
        let id = self.ask(&question)?;
        self.until(id, |query| query.columns.is_some()).await?;
        if let Some(Some(Err(failure))) = self.queries.get(&id).map(|query| query.end.clone()) {
            self.queries.remove(&id);
            return Err(failure);
        }
        Ok(signed(id))
    }

    /// The next rows of a cursor, which are none at its end.
    ///
    /// # Errors
    ///
    /// Those of [`Server::query`].
    pub async fn next_rows(&mut self, cursor: i64, fields: &str) -> Result<Outcome, Failure> {
        let id = u64::try_from(cursor).map_err(|_| Failure::closed())?;
        if self.queries.get(&id).is_none_or(|query| query.is_left) {
            return Err(Failure::closed());
        }
        self.until(id, |query| query.rows.len() >= BATCH).await?;
        let query = self.queries.get_mut(&id).ok_or_else(Failure::closed)?;
        if query.rows.is_empty()
            && let Some(Err(failure)) = &query.end
        {
            return Err(failure.clone());
        }
        let count = query.rows.len().min(BATCH);
        let rows: Vec<Row> = query.rows.drain(..count).collect();
        let count = i64::try_from(count).unwrap_or(i64::MAX);
        Ok(Outcome { count, rows: pack(fields, query.columns.as_ref(), &rows)?, ..Outcome::default() })
    }

    /// Leaves a cursor. The rows that are still to come go nowhere.
    pub fn end(&mut self, cursor: i64) {
        let Ok(id) = u64::try_from(cursor) else { return };
        match self.queries.get_mut(&id) {
            Some(query) if query.end.is_none() => {
                query.is_left = true;
                query.rows.clear();
            }
            _ => drop(self.queries.remove(&id)),
        }
    }

    /// Says goodbye to the server.
    pub async fn close(mut self) {
        self.session.close();
        let output = self.session.take_output();
        // The server closes the connection anyway when it does not get this.
        drop(self.transport.write(output).await);
    }
}
