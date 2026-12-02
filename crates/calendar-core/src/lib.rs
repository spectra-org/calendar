//! What the calendar service and its clients share: wire types, config,
//! socket protocol, paths and how the service is started.

pub mod accounts;
pub mod config;
pub mod launch;
pub mod model;
pub mod paths;
pub mod protocol;

pub use config::Config;
