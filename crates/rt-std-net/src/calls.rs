//! The operations that `std/net/` asks for (`contracts/api-rt-abi-calls.md`), numbered as in its `calls.ts`.

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

use rt_abi::calls::{Answer, Arguments, Asked, AtEnd, Ended, Module, Table};

use crate::error::NetError;
use crate::socket::{Datagrams, Listener, Stream};
use crate::tls::options;
use crate::tls::shared::Server;
use crate::{asks, datagrams, names, secured, streams};

/// The module that `rt_net_module` gives.
pub static MODULE: Module = Module { start, now, stop, at_end: AtEnd::stops };

/// An operation; its number is its place. The comments say what each one takes and what it gives. A number that the program
/// did not give is -1 and a text is empty. A place is its port, its family (0 for a path) and its address.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    /// Takes a host, a port, the nanoseconds to wait, the address of this side, whether to send at once and the
    /// nanoseconds of silence before a probe; gives the number of the connection and its two places, this one first.
    Connect,
    /// Takes a path and gives what [`Operation::Connect`] does.
    ConnectUnix,
    /// Takes a connection and gives its next bytes, none at the end.
    Read,
    /// Takes a connection and bytes.
    Write,
    /// Takes a connection, which ends after what it is writing.
    Close,
    /// Takes a listener and gives what [`Operation::Connect`] does.
    Accept,
    /// Takes a socket, a host and a port, none for the place where it is connected, and bytes.
    Send,
    /// Takes a socket and gives the bytes of the next datagram, and the place that it came from.
    Receive,
    /// Takes a socket, a host and a port.
    ConnectDatagrams,
    /// Takes a host and a family, 0 for both, and gives its addresses.
    Lookup,
    /// Takes a name and the number of a type of records, and gives their data as [`asks::resolve`] says.
    Resolve,
    /// Takes an address and gives its names.
    Reverse,
    /// Takes an address, a port, how many connections wait and whether the kernel's hash spreads them; gives the number of
    /// the listener and its place. This operation and the next ones never wait.
    Listen,
    /// Takes a path and gives what [`Operation::Listen`] does.
    ListenUnix,
    /// Takes a listener.
    CloseListener,
    /// Takes a connection and what ends: 0 for reads, 1 for writes and 2 for both.
    Shutdown,
    /// Takes a connection and whether it sends at once.
    SetNoDelay,
    /// Takes a connection and the nanoseconds of silence before a probe.
    SetKeepAlive,
    /// Takes an address, a port, whether others may use them and whether to allow broadcasts; gives what
    /// [`Operation::Listen`] does.
    Bind,
    /// Takes a socket, a group, an interface and whether to join the group or leave it.
    SetMember,
    /// Takes a socket and whether to allow broadcasts.
    SetBroadcast,
    /// Takes a socket and a number of hops.
    SetTtl,
    /// Takes a socket.
    CloseDatagrams,
    /// Takes what [`Operation::Connect`] does, the name of the server and the options of [`secured::client_options`]; gives
    /// what [`Operation::Connect`] does and what [`secured::add_agreed`] says. This operation and the next two wait.
    ConnectTls,
    /// Takes a connection, the nanoseconds to wait, the name of the server and the options; gives what
    /// [`Operation::ConnectTls`] does.
    Upgrade,
    /// Takes a connection, a configuration and the nanoseconds to wait; gives what [`Operation::ConnectTls`] does.
    AcceptTls,
    /// Takes the texts and the flags of a [`crate::tls::options::ServerOptions`] in its order, the OCSP response and the
    /// protocols, after how many there are; gives the number of the configuration. It never waits, as the next one.
    NewServer,
    /// Takes a configuration, a certificate, its key and an OCSP response.
    Reload,
    /// Takes a connection, whose writes in progress fail. One that is closed has none.
    StopWrites,
}

impl Operation {
    const ALL: [Self; 29] = [
        Self::Connect,
        Self::ConnectUnix,
        Self::Read,
        Self::Write,
        Self::Close,
        Self::Accept,
        Self::Send,
        Self::Receive,
        Self::ConnectDatagrams,
        Self::Lookup,
        Self::Resolve,
        Self::Reverse,
        Self::Listen,
        Self::ListenUnix,
        Self::CloseListener,
        Self::Shutdown,
        Self::SetNoDelay,
        Self::SetKeepAlive,
        Self::Bind,
        Self::SetMember,
        Self::SetBroadcast,
        Self::SetTtl,
        Self::CloseDatagrams,
        Self::ConnectTls,
        Self::Upgrade,
        Self::AcceptTls,
        Self::NewServer,
        Self::Reload,
        Self::StopWrites,
    ];

    fn of(asked: &Asked) -> Option<Self> {
        usize::try_from(asked.operation).ok().and_then(|at| Self::ALL.get(at).copied())
    }
}

/// What the program has open in a core.
#[derive(Default)]
pub(crate) struct Open {
    pub(crate) streams: Table<Stream>,
    pub(crate) listeners: Table<Listener>,
    pub(crate) datagrams: Table<Rc<Datagrams>>,
    pub(crate) servers: Table<Arc<Server>>,
}

thread_local! {
    pub(crate) static OPEN: RefCell<Open> = RefCell::default();
}

/// What an operation gives.
pub(crate) type Given = Result<Answer, NetError>;

/// The answer of a call that failed: its message, its code and the system call.
fn failed(error: &NetError) -> Answer {
    Answer::of_texts(vec![error.message.clone(), error.code.to_owned(), error.syscall.to_owned()])
}

fn start(asked: Asked) {
    crate::link::answer(asked.id, serve(asked));
}

/// Ends what the program left open.
fn stop() {
    let open = OPEN.take();
    streams::stop(open.streams);
    open.listeners.into_values().for_each(|listener| listener.close());
    open.datagrams.into_values().for_each(|socket| socket.close());
    options::stop();
    names::stop();
}

fn now(asked: Asked) -> Ended {
    let Some(operation) = Operation::of(&asked) else { return Err(failed(&NetError::closed("call"))) };
    let mut given = asked.arguments();
    let answer = match operation {
        Operation::Listen => streams::listen(&mut given),
        Operation::ListenUnix => streams::listen_unix(Path::new(&given.text())),
        Operation::CloseListener => {
            streams::close_listener(given.number());
            Ok(Answer::default())
        }
        Operation::Shutdown | Operation::SetNoDelay | Operation::SetKeepAlive => streams::change(operation, &mut given),
        Operation::Bind => datagrams::bind(&mut given),
        Operation::SetMember | Operation::SetBroadcast | Operation::SetTtl | Operation::CloseDatagrams => {
            datagrams::change(operation, &mut given)
        }
        Operation::NewServer => secured::new_server(&mut given),
        Operation::Reload => secured::reload(&mut given),
        Operation::StopWrites => {
            streams::stop_writes(given.number());
            Ok(Answer::default())
        }
        _ => Err(NetError::closed("call")),
    };
    answer.map_err(|error| failed(&error))
}

/// Runs the operation that a call asks for.
///
/// # Errors
///
/// The message, the code and the system call of the error.
pub async fn serve(asked: Asked) -> Ended {
    let Some(operation) = Operation::of(&asked) else { return Err(failed(&NetError::closed("call"))) };
    waited(operation, asked.arguments()).await.map_err(|error| failed(&error))
}

async fn waited(operation: Operation, mut given: Arguments) -> Given {
    match operation {
        Operation::Connect => streams::connect(given).await,
        Operation::ConnectUnix => streams::connect_unix(Path::new(&given.text())).await,
        Operation::Read => streams::read(given.number()).await,
        Operation::Write => streams::write(given.number(), given.data()).await,
        Operation::Close => streams::close(given.number()).await,
        Operation::Accept => streams::accept(given.number()).await,
        Operation::Send => datagrams::send(given).await,
        Operation::Receive => datagrams::receive(given.number()).await,
        Operation::ConnectDatagrams => datagrams::connect(given).await,
        Operation::Lookup => asks::lookup(given).await,
        Operation::Resolve => asks::resolve(given).await,
        Operation::Reverse => asks::reverse(given).await,
        Operation::ConnectTls => secured::connect(given).await,
        Operation::Upgrade => secured::upgrade(given).await,
        Operation::AcceptTls => secured::accept(given).await,
        _ => Err(NetError::closed("call")),
    }
}
