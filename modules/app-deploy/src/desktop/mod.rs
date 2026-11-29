//! Desktop side of application deployment (S05, feature `tauri`): the
//! provisioner for application plans, the sink that keeps the local app and
//! release records in step with operations, and `setup`. The typed `app_*`
//! commands are in [`crate::commands`].
//!
//! `ossiframe-desktop` is Core-level and does not depend on this module; the
//! generic engine, plan store, store tables and the shared activity registry
//! are reused from it, so there is one engine per app.
pub mod dto;
pub mod events;
pub mod plans;
pub mod provisioner;

pub use crate::commands::{APP_COMMAND_NAMES, Apps};

use ossiframe_core::Provisioner;
use ossiframe_desktop::provisioning::engine::OperationEvents;
use ossiframe_desktop::provisioning::{self, Provisioning};
use std::sync::Arc;
use tauri::{Manager, Runtime};

/// Registers provisioning with the application-aware provisioner and event
/// sink, runs startup recovery, and registers the `app_*` command state.
/// Call after `tauri_support::setup`.
pub fn setup<R: Runtime>(app: &mut tauri::App<R>) -> Result<(), Box<dyn std::error::Error>> {
    provisioning::setup_with(app, |store, ui| {
        let events: Arc<dyn OperationEvents> = Arc::new(events::AppEvents::new(ui, store.clone()));
        let provisioner: Arc<dyn Provisioner> =
            Arc::new(provisioner::DeployProvisioner::new(store));
        (provisioner, events)
    })?;
    let apps = Apps::from_provisioning(&app.state::<Provisioning>());
    app.manage(apps);
    Ok(())
}
