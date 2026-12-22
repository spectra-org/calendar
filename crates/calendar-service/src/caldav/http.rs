//! The kit's DAV transport (`spectra_dav::http`) with the calendar's user
//! agent.

pub use spectra_dav::http::*;

pub fn system_transport() -> Transport {
    spectra_dav::http::system_transport("Spectra calendar")
}
