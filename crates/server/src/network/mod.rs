//! The classroom network: students on the same network as the teacher's PC
//! reach the app at one of its addresses.
//!
//! The server listens on its own address (`127.0.0.1:8080` unless
//! `SERVER_ADDR` says otherwise). A teacher opens the app to the network
//! without a restart: the server then also listens on every IPv4 address
//! of the PC, on the same port, and the teacher shows students an address
//! and its QR code (`routes`). It starts closed on every run (owner,
//! 2026-12-21). Each address is bound on its own, not `0.0.0.0`: Linux
//! refuses `0.0.0.0` on a port that `127.0.0.1` already holds.

mod routes;

use std::{
    net::{IpAddr, Ipv4Addr, SocketAddr},
    sync::{Mutex, OnceLock, PoisonError},
};

use axum::Router;
use tokio::sync::watch;

pub use routes::routes;

/// One IPv4 address of the PC and the name of its network adapter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Interface {
    /// The adapter's name ("Wi-Fi", "Ethernet", "eth0").
    pub name: String,
    /// The address.
    pub ip: Ipv4Addr,
}

/// Lists the addresses the app is opened on.
pub type ListInterfaces = fn() -> std::io::Result<Vec<Interface>>;

/// The IPv4 addresses of the PC other than loopback and link-local ones
/// (`169.254.x.x`, given when no network handed out an address). A VPN or
/// a virtual adapter adds addresses too, so the teacher picks the
/// classroom's among them.
///
/// # Errors
///
/// Fails when the operating system does not list its adapters.
pub fn pc_interfaces() -> std::io::Result<Vec<Interface>> {
    let interfaces = if_addrs::get_if_addrs()?
        .into_iter()
        .filter(|interface| !interface.is_loopback() && !interface.is_link_local())
        .filter_map(|interface| match interface.ip() {
            IpAddr::V4(ip) => Some(Interface {
                name: interface.name,
                ip,
            }),
            IpAddr::V6(_) => None,
        })
        .collect();
    Ok(interfaces)
}

/// Whether the app is open to the network, and on which addresses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Status {
    /// Students on the network reach the app.
    pub open: bool,
    /// The server's own address is on the network (`SERVER_ADDR`), so the
    /// teacher cannot close it.
    pub fixed: bool,
    /// The port of every address.
    pub port: u16,
    /// The addresses students reach; empty while closed.
    pub interfaces: Vec<Interface>,
}

/// Why the app could not be opened to the network.
#[derive(Debug, PartialEq, Eq)]
pub enum OpenError {
    /// The server has not started listening, so the port is unknown.
    NotServing,
    /// No address of the PC could be listened on: no network, or each
    /// bind failed (the failures are logged).
    NoAddress,
}

/// The listeners on the PC's addresses while the app is open.
struct Opened {
    /// The addresses listened on.
    interfaces: Vec<Interface>,
    /// Dropping it stops every listener.
    _stop: watch::Sender<()>,
}

/// The classroom network switch, shared by every request.
pub struct Network {
    /// The server's own address, set once it listens.
    local: OnceLock<SocketAddr>,
    /// Lists the addresses to open: [`pc_interfaces`] when the server runs.
    list: ListInterfaces,
    /// The listeners while open.
    opened: Mutex<Option<Opened>>,
}

impl Default for Network {
    fn default() -> Self {
        Self::new(pc_interfaces)
    }
}

impl Network {
    /// A closed switch that opens the addresses `list` returns; the tests
    /// list a loopback address, so no firewall asks.
    #[must_use]
    pub fn new(list: ListInterfaces) -> Self {
        Self {
            local: OnceLock::new(),
            list,
            opened: Mutex::new(None),
        }
    }

    /// Records the address the server listens on; the network addresses
    /// use its port. Only the first call counts.
    pub fn set_local(&self, addr: SocketAddr) {
        if self.local.set(addr).is_err() {
            tracing::warn!(%addr, "network: the server's address is already set");
        }
    }

    /// The address the server listens on, once [`Network::set_local`] set
    /// it.
    #[must_use]
    pub fn local(&self) -> Option<SocketAddr> {
        self.local.get().copied()
    }

    /// Whether the app is open, and on which addresses.
    #[must_use]
    pub fn status(&self) -> Status {
        let port = self.local.get().map_or(0, SocketAddr::port);
        if let Some(interfaces) = self.fixed_interfaces() {
            return Status {
                open: true,
                fixed: true,
                port,
                interfaces,
            };
        }
        let opened = self.opened.lock().unwrap_or_else(PoisonError::into_inner);
        Status {
            open: opened.is_some(),
            fixed: false,
            port,
            interfaces: opened
                .as_ref()
                .map_or_default(|opened| opened.interfaces.clone()),
        }
    }

    /// Opens the app to the network: serves `router` on every address of
    /// the PC that can be listened on. Opening an open app changes nothing.
    ///
    /// # Errors
    ///
    /// [`OpenError`] when no address is listened on; the app stays closed.
    pub fn open(&self, router: &Router) -> Result<Status, OpenError> {
        let local = *self.local.get().ok_or(OpenError::NotServing)?;
        if self.fixed_interfaces().is_some() {
            return Ok(self.status());
        }
        {
            let mut opened = self.opened.lock().unwrap_or_else(PoisonError::into_inner);
            if opened.is_none() {
                *opened = Some(self.listen(router, local.port())?);
            }
        }
        Ok(self.status())
    }

    /// Closes the app to the network: the listeners take no new
    /// connections; those already open (a live lesson) end on their own.
    pub fn close(&self) {
        let closed = self
            .opened
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if closed.is_some() {
            tracing::info!("network: closed to the network");
        }
    }

    /// The addresses of a server whose own address is on the network, or
    /// `None` when it listens on loopback only.
    fn fixed_interfaces(&self) -> Option<Vec<Interface>> {
        let local = self.local.get()?;
        match local.ip() {
            ip if ip.is_loopback() => None,
            ip if ip.is_unspecified() => Some(self.list_or_log()),
            IpAddr::V4(ip) => Some(vec![Interface {
                name: String::new(),
                ip,
            }]),
            IpAddr::V6(_) => Some(Vec::new()),
        }
    }

    /// The addresses [`Self::list`] gives; none, logged, when it fails.
    fn list_or_log(&self) -> Vec<Interface> {
        (self.list)().unwrap_or_else(|error| {
            tracing::error!(%error, "network: cannot list the PC's addresses");
            Vec::new()
        })
    }

    /// Binds every listed address on `port` and serves `router` on each.
    fn listen(&self, router: &Router, port: u16) -> Result<Opened, OpenError> {
        let (stop, stopped) = watch::channel(());
        let interfaces: Vec<Interface> = self
            .list_or_log()
            .into_iter()
            .filter(|interface| serve_on(interface, port, router, stopped.clone()))
            .collect();
        if interfaces.is_empty() {
            return Err(OpenError::NoAddress);
        }
        Ok(Opened {
            interfaces,
            _stop: stop,
        })
    }
}

/// Serves `router` on the interface's address until `stopped` loses its
/// sender; `false`, logged, when the address cannot be listened on.
fn serve_on(
    interface: &Interface,
    port: u16,
    router: &Router,
    mut stopped: watch::Receiver<()>,
) -> bool {
    let addr = SocketAddr::from((interface.ip, port));
    let listener = std::net::TcpListener::bind(addr)
        .and_then(|listener| {
            listener.set_nonblocking(true)?;
            Ok(listener)
        })
        .and_then(tokio::net::TcpListener::from_std);
    let listener = match listener {
        Ok(listener) => listener,
        Err(error) => {
            tracing::warn!(%error, %addr, name = interface.name, "network: cannot listen");
            return false;
        }
    };
    tracing::info!(%addr, name = interface.name, "network: listening");
    let router = router.clone();
    tokio::spawn(async move {
        let app = router.into_make_service_with_connect_info::<SocketAddr>();
        let serve = axum::serve(listener, app).with_graceful_shutdown(async move {
            // Nothing is ever sent: the loop ends when the sender is dropped.
            while stopped.changed().await.is_ok() {}
        });
        if let Err(error) = serve.await {
            tracing::error!(%error, %addr, "network: serving stopped");
        }
    });
    true
}
