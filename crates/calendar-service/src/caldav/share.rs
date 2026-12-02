//! Shared calendars: who owns a calendar and whether others see it,
//! from the properties Nextcloud (and other sabre/dav servers) send with the
//! calendar list. Servers without them: never shared.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use spectra_calendar_core::model::CalendarShared;

use crate::cache::CalFile;
use crate::dav::{Dav, RemoteCal, principal_url, same_principal};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Share {
    /// You own it and others have access (sharees or a public link);
    /// `false`: someone else owns it and shares it with you.
    pub mine: bool,
    /// The owner's principal as the server gave it (`mine` false).
    pub owner: Option<String>,
    /// The owner's display name, when known.
    pub owner_name: Option<String>,
    /// How many sharees (`mine`), when there are any.
    pub with: Option<u32>,
}

impl Share {
    pub fn info(&self) -> CalendarShared {
        CalendarShared {
            by: if self.mine { "you" } else { "other" }.into(),
            owner: if self.mine {
                None
            } else {
                self.owner_name.clone()
            },
            with: if self.mine { self.with } else { None },
        }
    }
}

/// How `c` is shared, seen by the principal `me`; no owner name lookups.
pub fn classify(me: &str, c: &RemoteCal) -> Option<Share> {
    if let Some(o) = &c.owner
        && !same_principal(me, o)
    {
        return Some(Share {
            mine: false,
            owner: Some(o.clone()),
            owner_name: c.owner_name.clone(),
            with: None,
        });
    }
    let n = c.invites.unwrap_or(0);
    (n > 0 || c.published).then(|| Share {
        mine: true,
        owner: None,
        owner_name: None,
        with: (n > 0).then_some(n),
    })
}

/// Classifies `cals` and fills in the owners' display names: from the
/// list itself, else from `known` (the cache) for the same owner, else one
/// `displayname` PROPFIND per distinct owner. A failed look-up leaves the
/// name out and never fails the sync.
pub async fn shares(
    dav: &Dav,
    me: &str,
    cals: &[RemoteCal],
    known: &BTreeMap<String, CalFile>,
) -> Vec<Option<Share>> {
    let mut names: Vec<(String, Option<String>)> = Vec::new();
    let mut out = Vec::with_capacity(cals.len());
    for c in cals {
        let mut s = classify(me, c);
        if let Some(sh) = &mut s
            && !sh.mine
            && sh.owner_name.is_none()
            && let Some(owner) = sh.owner.clone()
        {
            let cached = names
                .iter()
                .find(|(o, _)| same_principal(o, &owner))
                .map(|(_, n)| n.clone())
                .or_else(|| {
                    known
                        .values()
                        .filter_map(|f| f.shared.as_ref())
                        .find(|k| {
                            k.owner_name.is_some()
                                && k.owner
                                    .as_deref()
                                    .is_some_and(|o| same_principal(o, &owner))
                        })
                        .map(|k| k.owner_name.clone())
                });
            sh.owner_name = match cached {
                Some(n) => n,
                None => {
                    let n = match principal_url(me, &owner) {
                        Some(u) => dav.display_name(&u).await.ok().flatten(),
                        None => None,
                    };
                    names.push((owner, n.clone()));
                    n
                }
            };
        }
        out.push(s);
    }
    out
}
