use std::{
    collections::{HashMap, VecDeque},
    rc::Rc,
};

use gpui_kit::{App, Context, Task, Window};
use matrix_workspace_core::{
    AuthenticatedAccount, ConversationDraft, ConversationDraftStore, DraftStorageError,
};

use super::{WorkspaceScreen, composer_mentions::mention_input_content};

#[derive(Clone, Eq, Hash, PartialEq)]
struct DraftScope {
    account: AuthenticatedAccount,
    room_id: String,
}

#[derive(Clone, Copy)]
enum DraftFailure {
    Load,
    Save(DraftStorageError),
}

pub(super) struct PersistentDrafts {
    store: Rc<dyn ConversationDraftStore>,
    read_generation: u64,
    reader: Option<(DraftScope, Task<()>)>,
    writer: Option<(DraftScope, Task<()>)>,
    pending: VecDeque<(DraftScope, ConversationDraft)>,
    failures: HashMap<DraftScope, DraftFailure>,
}

impl PersistentDrafts {
    pub(super) fn new(store: Rc<dyn ConversationDraftStore>) -> Self {
        Self {
            store,
            read_generation: 0,
            reader: None,
            writer: None,
            pending: VecDeque::new(),
            failures: HashMap::new(),
        }
    }

    pub(super) fn clear_reader(&mut self) {
        self.read_generation = self.read_generation.wrapping_add(1);
        self.reader = None;
    }

    pub(super) fn reload_blocker(&self) -> Option<&'static str> {
        if self.writer.is_some() || !self.pending.is_empty() {
            Some("Saving drafts…")
        } else if self
            .failures
            .values()
            .any(|failure| matches!(failure, DraftFailure::Save(_)))
        {
            Some("A draft couldn’t be saved. Save or copy it before reloading.")
        } else {
            None
        }
    }

    fn has_unsaved_edit(&self, scope: &DraftScope) -> bool {
        self.writer
            .as_ref()
            .is_some_and(|(writing, _)| writing == scope)
            || self.pending.iter().any(|(queued, _)| queued == scope)
            || matches!(self.failures.get(scope), Some(DraftFailure::Save(_)))
    }
}

impl WorkspaceScreen {
    pub(super) fn restore_saved_draft(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let scope = self.draft_scope(cx);
        let empty = self.composer_draft(cx).is_empty();
        let Some(persistence) = self
            .live_rooms
            .as_mut()
            .and_then(|live| live.persistent_drafts.as_mut())
        else {
            return;
        };
        persistence.clear_reader();
        let Some(scope) = scope else {
            return;
        };
        if !empty || persistence.has_unsaved_edit(&scope) {
            return;
        }
        let generation = persistence.read_generation;
        let load = persistence
            .store
            .load_draft(scope.account.clone(), scope.room_id.clone());
        let requested = scope.clone();
        let task = cx.spawn_in(window, async move |screen, cx| {
            let result = load.await;
            let _ = screen.update_in(cx, |screen, window, cx| {
                let still_selected = screen.draft_scope(cx).as_ref() == Some(&requested);
                let Some(persistence) = screen
                    .live_rooms
                    .as_mut()
                    .and_then(|live| live.persistent_drafts.as_mut())
                else {
                    return;
                };
                if persistence.read_generation != generation {
                    return;
                }
                persistence.reader = None;
                if !still_selected {
                    return;
                }
                match result {
                    Ok(draft) => {
                        persistence.failures.remove(&requested);
                        if let Some(draft) = draft {
                            screen.composer_reply_to = draft.reply_to;
                            screen.composer.update(cx, |composer, cx| {
                                composer.set_value(mention_input_content(draft.text), window, cx)
                            });
                        }
                    }
                    Err(_) => {
                        persistence.failures.insert(requested, DraftFailure::Load);
                    }
                }
                cx.notify();
            });
        });
        persistence.reader = Some((scope, task));
    }

    pub(super) fn persist_composer_draft(&mut self, cx: &mut Context<Self>) {
        let Some(scope) = self.draft_scope(cx) else {
            return;
        };
        let draft = self.composer_draft(cx);
        self.queue_draft_write(scope, draft, cx);
    }

    pub(super) fn persist_sent_draft(
        &mut self,
        account: AuthenticatedAccount,
        room_id: String,
        cx: &mut Context<Self>,
    ) {
        self.queue_draft_write(
            DraftScope { account, room_id },
            ConversationDraft::default(),
            cx,
        );
    }

    fn queue_draft_write(
        &mut self,
        scope: DraftScope,
        draft: ConversationDraft,
        cx: &mut Context<Self>,
    ) {
        let Some(persistence) = self
            .live_rooms
            .as_mut()
            .and_then(|live| live.persistent_drafts.as_mut())
        else {
            return;
        };
        if persistence
            .reader
            .as_ref()
            .is_some_and(|(reading, _)| reading == &scope)
        {
            persistence.clear_reader();
        }
        if let Some((_, queued)) = persistence
            .pending
            .iter_mut()
            .find(|(pending_scope, _)| pending_scope == &scope)
        {
            *queued = draft;
        } else {
            persistence.pending.push_back((scope, draft));
        }
        self.write_next_draft(cx);
    }

    fn write_next_draft(&mut self, cx: &mut Context<Self>) {
        let Some(persistence) = self
            .live_rooms
            .as_mut()
            .and_then(|live| live.persistent_drafts.as_mut())
        else {
            return;
        };
        if persistence.writer.is_some() {
            return;
        }
        let Some((scope, draft)) = persistence.pending.pop_front() else {
            return;
        };
        // One writer prevents a late save from racing a newer change or clear.
        // Pending edits to the same conversation collapse into the latest text.
        let write =
            persistence
                .store
                .save_draft(scope.account.clone(), scope.room_id.clone(), draft);
        let writing = scope.clone();
        let task = cx.spawn(async move |screen, cx| {
            let result = write.await;
            let _ = screen.update(cx, |screen, cx| {
                let Some(persistence) = screen
                    .live_rooms
                    .as_mut()
                    .and_then(|live| live.persistent_drafts.as_mut())
                else {
                    return;
                };
                persistence.writer = None;
                if let Err(error) = result {
                    persistence
                        .failures
                        .insert(writing, DraftFailure::Save(error));
                } else {
                    persistence.failures.remove(&writing);
                }
                screen.write_next_draft(cx);
                cx.notify();
            });
        });
        persistence.writer = Some((scope, task));
    }

    pub(super) fn draft_storage_error(&self, cx: &App) -> Option<&'static str> {
        let scope = self.draft_scope(cx)?;
        let persistence = self.live_rooms.as_ref()?.persistent_drafts.as_ref()?;
        Some(match persistence.failures.get(&scope)? {
            DraftFailure::Load => "Couldn’t load the saved draft.",
            DraftFailure::Save(DraftStorageError::TooLarge) => {
                "This draft is too large to save on this device."
            }
            DraftFailure::Save(_) => "Couldn’t save this draft on this device.",
        })
    }

    fn draft_scope(&self, cx: &App) -> Option<DraftScope> {
        self.current_live_rooms(cx)?;
        Some(DraftScope {
            account: self.active_account(cx)?.clone(),
            room_id: self.workspace.selected_room()?.id.clone(),
        })
    }
}
