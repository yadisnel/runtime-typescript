//! The connections to servers of PostgreSQL and MySQL over the network (036 FR-007, FR-008).

use std::io;
use std::time::Duration;

use rt_std_net::link::{Limit, Link, detach, random};
use rt_std_net::{ClientOptions, NetError};

use crate::address::{Address, Kind};
use crate::dialect::Session;
use crate::failure::{Failure, code};
use crate::postgres::session::Tls;
use crate::server::{Server, Transport};
use crate::{mysql, postgres};

/// How long a connection may take to open when nothing says it.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// A server and how to connect to it.
#[derive(Clone, Debug)]
pub struct Remote {
    /// The address.
    pub address: Address,
    /// The options of TLS.
    pub tls: ClientOptions,
}

/// The connection of a session.
pub(crate) struct Line {
    link: Link,
    host: String,
    tls: ClientOptions,
}

fn of_net(error: NetError) -> io::Error {
    io::Error::other(error.message)
}

impl Transport for Line {
    async fn read(&mut self) -> io::Result<Vec<u8>> {
        self.link.read().await.map_err(of_net)
    }

    async fn write(&mut self, bytes: Vec<u8>) -> io::Result<()> {
        self.link.write(bytes).await.map_err(of_net)
    }

    async fn secure(&mut self) -> io::Result<Option<Vec<u8>>> {
        // The limit of the connection holds for all that it does before it is ready.
        let secured = self.link.clone().secure(&self.host, self.tls.clone(), Limit::after(None)).await;
        self.link = secured.map_err(of_net)?;
        Ok(self.link.end_point())
    }
}

impl Drop for Line {
    fn drop(&mut self) {
        let link = self.link.clone();
        detach(async move { link.close().await });
    }
}

impl Remote {
    fn session(&self) -> Result<Session, Failure> {
        let Address { user, password, database, parameters, tls, .. } = self.address.clone();
        let tls = tls.unwrap_or(Tls::Prefer);
        Ok(match self.address.kind {
            Kind::Postgres => {
                let nonce: [u8; 16] = random().map_err(|error| Failure::new(code::CONNECTION, error.message))?;
                let nonce = format!("{:032x}", u128::from_ne_bytes(nonce));
                let config = postgres::session::Config { user, password, database, parameters, tls };
                Session::Postgres(Box::new(postgres::session::Session::new(config, &nonce)))
            }
            Kind::MySql => {
                let password = password.unwrap_or_default();
                let config = mysql::session::Config { user, password, database, tls };
                Session::MySql(Box::new(mysql::session::Session::new(config)))
            }
        })
    }

    /// Opens a connection in the time of the address.
    ///
    /// # Errors
    ///
    /// `ERR_SQL_CONNECTION`
    pub(crate) async fn connect(&self) -> Result<Server<Line>, Failure> {
        let session = self.session()?;
        let Address { host, port, connect_timeout, .. } = &self.address;
        let time = connect_timeout.unwrap_or(CONNECT_TIMEOUT);
        let limit = Limit::after(Some(time).filter(|time| !time.is_zero()));
        let opened = async {
            let link = Link::connect(host, *port, limit, None).await?;
            let transport = Line { link, host: host.clone(), tls: self.tls.clone() };
            Ok(Server::open(session, transport).await)
        };
        let late = |error: NetError| Failure::new(code::CONNECTION, error.message);
        Box::pin(limit.on("connect", opened)).await.map_err(late)?
    }
}

/// Says goodbye to the server of a connection that nobody needs, and closes it.
pub(crate) fn leave(server: Server<Line>) {
    detach(server.close());
}
