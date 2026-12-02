//! Deletes held for undo, and those sent and not answered yet: kept in
//! pending.json so a stop never loses one.

use super::{Msg, Worker};
use crate::writes::{self, PendingDelete};

impl Worker {
    pub(super) fn spawn_delete(&mut self, d: PendingDelete) {
        let Some(a) = self.account(&d.account).cloned() else {
            return;
        };
        self.sending.push(d.clone());
        let (secrets, transport, tx) = (
            self.deps.secrets.clone(),
            self.deps.transport.clone(),
            self.tx.clone(),
        );
        spectra_rt::spawn(async move {
            let r = async {
                let dav = writes::connect(&a, &secrets, transport).await?;
                writes::delete(&dav, &d).await
            }
            .await;
            if let Err(e) = &r {
                eprintln!("calendar: {}: delete failed: {e}", a.name);
            }
            let _ = tx.send(Msg::Deleted(d, r.map_err(|e| writes::kind(&e))));
        });
    }

    pub(super) fn save_pending(&self) {
        let list: Vec<PendingDelete> = self
            .holds
            .iter()
            .map(|h| h.del.clone())
            .chain(self.sending.iter().cloned())
            .collect();
        writes::save_pending(&self.dir, &list);
    }

    /// Sends every held delete now (the daemon is stopping).
    pub(super) fn flush(&mut self) {
        let holds = std::mem::take(&mut self.holds);
        for h in holds {
            self.spawn_delete(h.del);
        }
        self.save_pending();
    }
}
