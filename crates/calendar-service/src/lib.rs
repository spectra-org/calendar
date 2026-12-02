//! The calendar service: CalDAV accounts, sync with a local cache, repeating
//! events expanded, writes, published with the privacy rules applied. Sources
//! sit behind `caldav`, secrets behind `SecretStore`, the network behind
//! `Transport`. `run` is the calendar loop on the service's own bus (`hub`),
//! `service` the socket and its clients, `cli` the command line.

pub mod accounts;
pub mod caldav;
pub mod cli;
pub mod hub;
pub mod ical;
pub mod quick;
pub mod run;
pub mod secret;
pub mod service;
pub mod store;
pub mod view;

pub use caldav::{dav, http, login, share, sync, xml};
pub use ical::{ics, write};
pub use spectra_calendar_core::config;
pub use store::{cache, shown, writes};

pub use config::Config;
pub use http::{Transport, system_transport};
pub use run::{Clock, Deps, run, system_clock};
pub use secret::{Keyring, SecretStore};
pub use view::cut;
