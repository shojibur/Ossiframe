//! Desktop foundation for Ossiframe applications: local storage, keychain
//! access, session management, host key approvals and IPC data types.
//!
//! This crate has no Tauri dependency so that its logic can be reused and
//! tested on its own. Apps register Tauri commands that call into it.

pub mod activity;
pub mod dispatch;
#[cfg(feature = "files")]
pub mod files;
pub mod ipc;
#[cfg(feature = "provisioning")]
pub mod provisioning;
#[cfg(feature = "provisioning")]
pub mod remote_lock;
pub mod service;
pub mod session;
pub mod ssh_keys;
pub mod store;
#[cfg(feature = "tauri")]
pub mod tauri_support;
#[cfg(feature = "terminal")]
pub mod terminal;
pub mod tokens;
#[cfg(feature = "tunnels")]
pub mod tunnels;
pub mod vault;

pub use service::{ConnectOutcome, Connector, ServerService, ServiceError, SshConnector};
pub use session::{ConnState, Connection, SessionEvents};
pub use store::Store;
pub use vault::{KeychainVault, SecretVault};
