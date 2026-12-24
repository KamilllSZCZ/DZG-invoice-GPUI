use super::*;
use dualzone_garage_lib::services::recovery;
use std::time::{Duration, Instant};

#[derive(Default, PartialEq, Eq, Clone, Copy)]
enum Status {
    #[default]
    Clean,
    Pending,
    Stored,
    Failed,
}

#[derive(Default)]
pub(super) struct Autosave {
    session: recovery::Session,
    job: Option<Task<()>>,
    since: Option<Instant>,
    status: Status,
}

impl Autosave {
    pub(super) fn label(&self) -> Option<&'static str> {
        match self.status {
            Status::Clean => None,
            Status::Pending => Some("Oczekiwanie na autozapis…"),
            Status::Stored => Some("Autozapis • kopia awaryjna gotowa"),
            Status::Failed => Some("Błąd autozapisu • zapisz szkic ręcznie"),
        }
    }
    #[cfg(test)]
    pub(super) fn stored(&self) -> bool {
        self.status == Status::Stored
    }
    pub(super) fn pause(&mut self) {
        self.job = None;
        self.since = None;
        self.session.invalidate();
    }
}

impl Workspace {
    pub(super) fn schedule_autosave(&mut self, cx: &mut Context<Self>) {
        let Some(editor) = self.editor.as_mut() else {
            return;
        };
        if editor.autosave.status == Status::Clean && !editor.dirty(cx) {
            return;
        }
        let state = &mut editor.autosave;
        let since = *state.since.get_or_insert_with(Instant::now);
        // Keep typing responsive but also checkpoint a continuous stream of edits.
        let delay =
            Duration::from_millis(900).min(Duration::from_secs(4).saturating_sub(since.elapsed()));
        let db = self.db.clone();
        state.status = Status::Pending;
        state.job = Some(cx.spawn(async move |view, cx| {
            cx.background_executor().timer(delay).await;
            let Ok(Some((ticket, id, data))) = view.update(cx, |v, cx| {
                let editor = v.editor.as_mut()?;
                editor.autosave.since = None;
                let data = editor.dirty(cx).then(|| editor.data(cx));
                Some((editor.autosave.session.checkpoint(), editor.id, data))
            }) else {
                return;
            };
            let dirty = data.is_some();
            let result = cx
                .background_executor()
                .spawn(async move { ticket.store(&db, id, data.as_ref()) })
                .await;
            let _ = view.update(cx, |v, cx| {
                let Some(editor) = v.editor.as_mut() else {
                    return;
                };
                match result {
                    Ok(()) => {
                        editor.autosave.status = if dirty { Status::Stored } else { Status::Clean }
                    }
                    Err(error) => {
                        editor.autosave.status = Status::Failed;
                        v.fail(error, cx);
                    }
                }
                cx.notify();
            });
        }));
    }
    pub(super) fn pause_autosave(&mut self) {
        if let Some(editor) = &mut self.editor {
            editor.autosave.pause();
        }
    }
    pub(super) fn has_checkpoint(&self) -> bool {
        self.editor
            .as_ref()
            .is_some_and(|e| e.autosave.status != Status::Clean)
    }
    pub(super) fn leave_editor(
        &mut self,
        w: &mut Window,
        cx: &mut Context<Self>,
        leave: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) {
        if self.has_checkpoint() {
            self.pause_autosave();
            self.operation(w, cx, recovery::discard, move |v, (), w, cx| {
                leave(v, w, cx)
            });
        } else {
            leave(self, w, cx);
            cx.notify();
        }
    }
}
