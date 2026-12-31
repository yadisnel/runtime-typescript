//! A connection of a core: the commands of a tick go out in one write, and a task reads the replies.

use std::cell::{Cell, RefCell};
use std::future::poll_fn;
use std::pin::pin;
use std::rc::Rc;
use std::task::Poll;

use rt_std_net::NetError;
use rt_std_net::link::{Link, detach, has_core};
use rt_std_net::wait::Slot;

use crate::error::Error;
use crate::pipeline::{Event, Login, Pipeline, Subscription};
use crate::resp3::Value;

/// A command: its name and its arguments.
pub type Command = Vec<Vec<u8>>;

/// How a command ended.
#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    /// The reply, which can be an error of the server.
    Reply(Value),
    /// The connection was lost before the command left, so another one can run it.
    Unsent,
    /// The command failed, and the server may have run it.
    Failed(Error),
}

/// The outcome of a command that is on its way.
pub struct Pending {
    slot: Rc<Slot<Outcome>>,
    connection: Rc<Connection>,
}

impl Pending {
    /// Waits for the outcome.
    pub async fn outcome(self) -> Outcome {
        let mut settled = pin!(self.slot.wait());
        if has_core() {
            return settled.await;
        }
        // Without a core there is no task that reads: who waits does it, and gives the others their replies.
        let mut read = pin!(Rc::clone(&self.connection).read());
        let mut has_read = false;
        poll_fn(|context| {
            if let Poll::Ready(outcome) = settled.as_mut().poll(context) {
                return Poll::Ready(outcome);
            }
            has_read = has_read || read.as_mut().poll(context).is_ready();
            settled.as_mut().poll(context)
        })
        .await
    }
}

/// Who gets what a server sends that no command asked for.
pub trait Pushes {
    /// A message came.
    fn push(&self, items: Vec<Value>);
    /// The connection ended.
    fn end(&self, error: &Error);
}

/// A connection.
pub struct Connection {
    link: Link,
    pipeline: RefCell<Pipeline<Rc<Slot<Outcome>>>>,
    ended: RefCell<Option<Error>>,
    pushes: Option<Rc<dyn Pushes>>,
    /// Whether a command waits for the end of the tick.
    has_output: Cell<bool>,
}

/// The error of a connection that the server closed.
pub(crate) fn is_closed_by_server() -> Error {
    let (code, syscall) = ("ECONNRESET", "read");
    let message = format!("{syscall} {code}: the server closed the connection");
    Error::Net(NetError { code, syscall, message })
}

/// Ends a connection whose login nobody waits for any more: its reader would keep it.
struct Opening(Option<Rc<Connection>>);

impl Drop for Opening {
    fn drop(&mut self) {
        if let Some(connection) = self.0.take() {
            connection.end(&Error::Closed);
        }
    }
}

impl Connection {
    /// Logs in over `link`. When the login fails or its future is dropped, the connection is closed.
    ///
    /// # Errors
    ///
    /// The [`Error`] of the connection or of the login.
    pub async fn open(link: Link, login: Login<'_>, pushes: Option<Rc<dyn Pushes>>) -> Result<Rc<Self>, Error> {
        let connection = Rc::new(Self {
            link,
            pipeline: RefCell::default(),
            ended: RefCell::default(),
            pushes,
            has_output: Cell::default(),
        });
        let mut replies = Vec::new();
        login.add_to(&mut connection.pipeline.borrow_mut(), || {
            let slot = Rc::new(Slot::default());
            replies.push(Rc::clone(&slot));
            slot
        });
        let mut opening = Opening(Some(Rc::clone(&connection)));
        connection.write_later();
        if has_core() {
            detach(Rc::clone(&connection).read());
        }
        for slot in replies {
            let reply = Pending { slot, connection: Rc::clone(&connection) };
            let error = match reply.outcome().await {
                Outcome::Reply(Value::Error(error)) => Error::Server(error),
                Outcome::Reply(_) => continue,
                Outcome::Unsent => connection.error(),
                Outcome::Failed(error) => error,
            };
            connection.end(&error);
            return Err(error);
        }
        opening.0.take();
        Ok(connection)
    }

    /// Adds commands that go one after another, with no other command between them.
    pub fn send(self: &Rc<Self>, commands: &[Command]) -> Vec<Pending> {
        let pending = commands.iter().map(|command| {
            let args: Vec<&[u8]> = command.iter().map(Vec::as_slice).collect();
            let slot = Rc::new(Slot::default());
            if self.is_open() {
                self.pipeline.borrow_mut().add(&args, Rc::clone(&slot));
            } else {
                slot.settle(Outcome::Unsent);
            }
            Pending { slot, connection: Rc::clone(self) }
        });
        let pending = pending.collect();
        self.write_later();
        pending
    }

    /// Changes the subscriptions, with at least one name.
    pub fn subscribe(self: &Rc<Self>, how: Subscription, names: &[String]) -> Pending {
        let names: Vec<&[u8]> = names.iter().map(String::as_bytes).collect();
        let slot = Rc::new(Slot::default());
        let is_added = self.is_open() && self.pipeline.borrow_mut().subscribe(how, &names, Rc::clone(&slot)).is_ok();
        if !is_added {
            slot.settle(Outcome::Unsent);
        }
        self.write_later();
        Pending { slot, connection: Rc::clone(self) }
    }

    /// Whether commands can use it.
    pub fn is_open(&self) -> bool {
        self.ended.borrow().is_none()
    }

    /// How many commands wait for their reply.
    pub fn waiting(&self) -> usize {
        self.pipeline.borrow().waiting()
    }

    /// Whether the commands of this tick go here.
    pub fn has_output(&self) -> bool {
        self.has_output.get()
    }

    /// Writes at the end of the tick, once for all its commands.
    fn write_later(self: &Rc<Self>) {
        if self.is_open() && self.waiting() > 0 && !self.has_output.replace(true) {
            detach(Rc::clone(self).write());
        }
    }

    async fn write(self: Rc<Self>) {
        self.has_output.set(false);
        let output = self.pipeline.borrow_mut().take_output();
        if let Err(error) = self.link.write(output).await {
            self.end(&error.into());
        }
    }

    async fn read(self: Rc<Self>) {
        while self.is_open() && (has_core() || self.waiting() > 0) {
            let taken = match self.link.read().await {
                Ok(data) if data.is_empty() => Err(is_closed_by_server()),
                Ok(data) => self.take(&data),
                Err(error) => Err(error.into()),
            };
            if let Err(error) = taken {
                return self.end(&error);
            }
        }
    }

    /// Gives each reply to who waits for it.
    fn take(&self, data: &[u8]) -> Result<(), Error> {
        self.pipeline.borrow_mut().feed(data);
        loop {
            // Who gets the event may add a command.
            let event = self.pipeline.borrow_mut().next_event()?;
            match (event, &self.pushes) {
                (None, _) => return Ok(()),
                (Some(Event::Reply(slot, value)), _) => slot.settle(Outcome::Reply(value)),
                (Some(Event::Push(items)), Some(pushes)) => pushes.push(items),
                (Some(Event::Push(_)), None) => {}
            }
        }
    }

    fn error(&self) -> Error {
        self.ended.borrow().clone().unwrap_or(Error::Closed)
    }

    /// Closes the connection, whose commands without a reply end with `error`.
    pub fn end(&self, error: &Error) {
        if self.ended.borrow().is_some() {
            return;
        }
        self.ended.replace(Some(error.clone()));
        let lost = self.pipeline.take().lost();
        lost.sent.iter().for_each(|slot| slot.settle(Outcome::Failed(error.clone())));
        lost.unsent.iter().for_each(|slot| slot.settle(Outcome::Unsent));
        if let Some(pushes) = &self.pushes {
            pushes.end(error);
        }
        let link = self.link.clone();
        detach(async move { link.close().await });
    }
}
