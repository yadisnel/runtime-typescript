//! The resolver of the program: that of the core, or one that blocks where there is no engine.

use std::cell::RefCell;
use std::net::IpAddr;
use std::rc::Rc;

#[cfg(target_os = "linux")]
use rt_engine::engine::core::reactor::engine_is_ready;

use crate::dns::config::{Config, Hosts};
#[cfg(target_os = "linux")]
use crate::dns::system::SystemResolver;
use crate::dns::{Answer, Direct, Family, Resolver, files, message::Type, name::Name};
use crate::error::NetError;

thread_local! {
    static DIRECT: RefCell<Option<Rc<Resolver<Direct>>>> = const { RefCell::new(None) };
    #[cfg(target_os = "linux")]
    static OF_CORE: RefCell<Option<Rc<SystemResolver>>> = const { RefCell::new(None) };
}

fn direct() -> Rc<Resolver<Direct>> {
    DIRECT.with_borrow_mut(|known| {
        let resolver = known.get_or_insert_with(|| {
            let (_, config, hosts) = files::load();
            Rc::new(Resolver::new(Direct, config, hosts))
        });
        Rc::clone(resolver)
    })
}

/// Gives this thread, where there is no engine, other servers and hosts than those of the files of the system, for the
/// lookups that start from now on.
pub fn configure(config: Config, hosts: Hosts) {
    direct().configure(config, hosts);
}

#[cfg(target_os = "linux")]
async fn of_core() -> Result<Rc<SystemResolver>, NetError> {
    if let Some(known) = OF_CORE.with_borrow(Clone::clone) {
        return Ok(known);
    }
    let opened = Rc::new(SystemResolver::open().await.map_err(NetError::of("getaddrinfo", ""))?);
    // Another call may have opened it at the same time: the first one has the cache.
    Ok(OF_CORE.with_borrow_mut(|known| Rc::clone(known.get_or_insert(opened))))
}

/// Runs `$ask` with the resolver of the program.
macro_rules! with_resolver {
    ($resolver:ident => $ask:expr) => {{
        #[cfg(target_os = "linux")]
        if engine_is_ready() {
            let of_core = of_core().await?;
            let $resolver = of_core.get().await;
            return $ask.await.map_err(NetError::from);
        }
        let $resolver = direct();
        $ask.await.map_err(NetError::from)
    }};
}

/// The addresses of `host`, itself when it is an address.
pub(crate) async fn lookup(host: &str, family: Option<Family>) -> Result<Vec<IpAddr>, NetError> {
    with_resolver!(resolver => resolver.lookup(host, family))
}

/// The addresses of `host` for a connection, and whether they are all: see [`Resolver::lookup_soon`].
pub(crate) async fn lookup_soon(host: &str) -> Result<(Vec<IpAddr>, bool), NetError> {
    with_resolver!(resolver => resolver.lookup_soon(host))
}

pub(crate) async fn resolve(host: &str, kind: Type) -> Result<Answer, NetError> {
    with_resolver!(resolver => resolver.resolve(host, kind))
}

pub(crate) async fn reverse(address: IpAddr) -> Result<Vec<Name>, NetError> {
    with_resolver!(resolver => resolver.reverse(address))
}

/// Forgets what the core knows, at its end.
pub(crate) fn stop() {
    drop(DIRECT.take());
    #[cfg(target_os = "linux")]
    drop(OF_CORE.take());
}
