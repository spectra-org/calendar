//! Text search over the published events (for the calendar window):
//! every whitespace-separated term must be in the title, the location or
//! the notes (any case). Only what clients see anyway is searched (shown
//! calendars, held deletes out); while sharing (`busy` or `hidden`) nothing
//! is found and the answer says `hidden`, so no text leaves while a screen
//! is shared.

use spectra_calendar_core::model::{CalendarEvent, CalendarEvents, CalendarFound};

/// Results when the client gives no limit.
pub const DEFAULT_LIMIT: usize = 200;
/// The most a client may ask for.
pub const MAX_LIMIT: usize = 500;

/// The answer to `calendar_search`. `private`: the privacy in force
/// (`CalendarInfo::private`: `none`, `busy` or `hidden`).
pub fn search(
    ev: &CalendarEvents,
    private: &str,
    req: String,
    text: String,
    limit: Option<usize>,
) -> CalendarFound {
    let mut found = CalendarFound {
        req,
        text,
        ..Default::default()
    };
    if private != "none" || ev.hidden {
        found.hidden = true;
        return found;
    }
    let terms: Vec<String> = found
        .text
        .split_whitespace()
        .map(str::to_lowercase)
        .collect();
    if terms.is_empty() {
        return found;
    }
    let limit = limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT);
    let mut hits: Vec<&CalendarEvent> = ev.events.iter().filter(|e| matches(e, &terms)).collect();
    hits.sort_by(|a, b| a.start_ts.cmp(&b.start_ts).then_with(|| a.id.cmp(&b.id)));
    found.more = hits.len() > limit;
    found.events = hits.into_iter().take(limit).cloned().collect();
    found
}

fn matches(e: &CalendarEvent, terms: &[String]) -> bool {
    let hay = [&e.title, &e.location, &e.notes].map(|f| f.to_lowercase());
    terms
        .iter()
        .all(|t| hay.iter().any(|h| h.contains(t.as_str())))
}

#[cfg(test)]
mod tests;
