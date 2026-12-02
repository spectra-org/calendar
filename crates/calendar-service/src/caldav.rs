//! CalDAV: the client (`dav`, `xml` over `http`), sharing properties
//! (`share`), one account's sync (`sync`) and the Nextcloud login
//! (`login`).

pub mod dav;
pub mod http;
pub mod login;
pub mod share;
pub mod sync;
pub mod xml;
