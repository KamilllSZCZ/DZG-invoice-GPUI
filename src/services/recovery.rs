//! One crash checkpoint per profile, separate from the last explicit save.
use super::{
    calculation::invalid,
    invoices::{decode, encode, write},
};
use crate::{db::DatabaseState, errors::AppError, models::invoice::Draft};
use rusqlite::{Connection, OptionalExtension, params};
use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};

#[derive(Default)]
pub struct Session(Arc<AtomicU64>);

pub struct Checkpoint {
    revision: u64,
    current: Arc<AtomicU64>,
}

impl Session {
    pub fn invalidate(&self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
    pub fn checkpoint(&self) -> Checkpoint {
        let revision = self.0.fetch_add(1, Ordering::SeqCst).wrapping_add(1);
        Checkpoint {
            current: self.0.clone(),
            revision,
        }
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        self.invalidate();
    }
}
impl Checkpoint {
    pub fn store(
        &self,
        db: &DatabaseState,
        id: Option<i64>,
        draft: Option<&Draft>,
    ) -> Result<(), AppError> {
        let snapshot = draft.map(encode).transpose()?;
        db.with_connection(|c| {
            // Check the generation after acquiring the lock shared with issuance.
            if self.current.load(Ordering::SeqCst) != self.revision {
                return Ok(());
            }
            let Some(snapshot) = snapshot else {
                return clear(c);
            };
            if let Some(id) = id
                && !c.query_row(
                    "SELECT EXISTS(SELECT 1 FROM invoices WHERE id=?1 AND number IS NULL)",
                    [id],
                    |row| row.get::<_, bool>(0),
                )?
            {
                return Err(invalid("Szkic źródłowy nie jest już dostępny."));
            }
            c.execute(
                "INSERT INTO draft_recovery(slot,source_id,snapshot) VALUES (1,?1,?2)
                 ON CONFLICT(slot) DO UPDATE SET source_id=excluded.source_id,
                 snapshot=excluded.snapshot",
                params![id, snapshot],
            )?;
            Ok(())
        })
    }
}
pub(super) fn finish(c: &Connection, id: Option<i64>) -> Result<(), AppError> {
    c.execute(
        "DELETE FROM draft_recovery WHERE slot=1 AND source_id IS ?1",
        [id],
    )?;
    Ok(())
}
pub(super) fn clear(c: &Connection) -> Result<(), AppError> {
    c.execute("DELETE FROM draft_recovery WHERE slot=1", [])?;
    Ok(())
}
pub fn discard(db: &DatabaseState) -> Result<(), AppError> {
    db.with_connection(|c| clear(c))
}
pub fn recover(db: &DatabaseState) -> Result<Option<i64>, AppError> {
    db.with_connection(recover_connection)
}
pub(super) fn recover_connection(c: &mut Connection) -> Result<Option<i64>, AppError> {
    let tx = c.transaction()?;
    let Some(raw) = tx
        .query_row(
            "SELECT snapshot FROM draft_recovery WHERE slot=1",
            [],
            |row| row.get::<_, String>(0),
        )
        .optional()?
    else {
        return Ok(None);
    };
    let data: Draft = decode(&raw)?;
    // Preserve the last manual save, even after an interrupted destructive edit.
    let id = write(&tx, None, &data, None)?;
    clear(&tx)?;
    tx.commit()?;
    Ok(Some(id))
}
