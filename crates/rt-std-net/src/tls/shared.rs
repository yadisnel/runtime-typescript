//! The configurations of the servers, which every core has and one call changes on all of them (032 FR-004).

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock, Weak};

use rt_tls::ServerConfig;

use super::options::{ServerOptions, server_config};
use crate::error::NetError;

/// The configuration of a server. The ones made with the same options are one.
#[derive(Debug)]
pub(crate) struct Server {
    options: ServerOptions,
    current: RwLock<Arc<ServerConfig>>,
}

/// The configurations that some core has, by the options that they were made with.
static ALL: Mutex<BTreeMap<ServerOptions, Weak<Server>>> = Mutex::new(BTreeMap::new());

fn all() -> MutexGuard<'static, BTreeMap<ServerOptions, Weak<Server>>> {
    // The map is whole after any panic: nothing between its changes can fail.
    ALL.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Server {
    pub(crate) fn of(options: ServerOptions) -> Result<Arc<Self>, NetError> {
        if let Some(server) = all().get(&options).and_then(Weak::upgrade) {
            return Ok(server);
        }
        let current = RwLock::new(Arc::new(server_config(&options)?));
        let mut all = all();
        // Another core may have made it in the meantime.
        if let Some(server) = all.get(&options).and_then(Weak::upgrade) {
            return Ok(server);
        }
        all.retain(|_, server| server.strong_count() > 0);
        let server = Arc::new(Self { options: options.clone(), current });
        all.insert(options, Arc::downgrade(&server));
        Ok(server)
    }

    /// Changes the certificate for the handshakes that start from now on.
    pub(crate) fn reload(&self, cert: String, key: String, ocsp: Vec<u8>) -> Result<(), NetError> {
        let config = Arc::new(server_config(&ServerOptions { cert, key, ocsp, ..self.options.clone() })?);
        *self.current.write().unwrap_or_else(PoisonError::into_inner) = config;
        Ok(())
    }

    pub(crate) fn config(&self) -> Arc<ServerConfig> {
        Arc::clone(&self.current.read().unwrap_or_else(PoisonError::into_inner))
    }
}
