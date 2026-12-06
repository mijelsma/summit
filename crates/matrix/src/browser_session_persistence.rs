mod retained_stores;

use std::{future::Future, pin::Pin, rc::Rc};

use matrix_workspace_core::{AuthenticatedAccount, DraftStorageError};
use zeroize::Zeroizing;

use crate::{
    account_artifact::AccountArtifact, session_catalog::SessionCatalog,
    session_credential_storage::SessionCredentialStorage,
    session_persistence_error::SessionPersistenceError, session_record::SessionRecord,
};

trait BrowserSessionStorage {
    fn load(&self, key: &str) -> Result<Option<String>, SessionPersistenceError>;
    fn save(&self, key: &str, value: &str) -> Result<(), SessionPersistenceError>;
    fn remove(&self, key: &str) -> Result<(), SessionPersistenceError>;
    fn keys_with_prefix(&self, prefix: &str) -> Result<Vec<String>, SessionPersistenceError>;
}

type BrowserDatabaseDeletionFuture =
    Pin<Box<dyn Future<Output = Result<(), SessionPersistenceError>>>>;

trait BrowserDatabaseDeleter {
    fn delete(&self, name: String) -> BrowserDatabaseDeletionFuture;
}

#[derive(Clone)]
pub(crate) struct BrowserSessionPersistence {
    storage: Rc<dyn BrowserSessionStorage>,
    database_deleter: Rc<dyn BrowserDatabaseDeleter>,
}

impl BrowserSessionPersistence {
    #[cfg(target_family = "wasm")]
    pub(crate) fn system() -> Result<Self, SessionPersistenceError> {
        let window = web_sys::window().ok_or(SessionPersistenceError::Unavailable)?;
        let storage = window
            .local_storage()
            .map_err(|_| SessionPersistenceError::Unavailable)?
            .ok_or(SessionPersistenceError::Unavailable)?;
        let database_factory = window
            .indexed_db()
            .map_err(|_| SessionPersistenceError::Unavailable)?
            .ok_or(SessionPersistenceError::Unavailable)?;
        Ok(Self::new(
            Rc::new(OriginSessionStorage(storage)),
            Rc::new(OriginDatabaseDeleter(database_factory)),
        ))
    }

    fn new(
        storage: Rc<dyn BrowserSessionStorage>,
        database_deleter: Rc<dyn BrowserDatabaseDeleter>,
    ) -> Self {
        Self {
            storage,
            database_deleter,
        }
    }

    pub(crate) async fn load(&self) -> Result<Option<SessionRecord>, SessionPersistenceError> {
        SessionCatalog::new(self).active()
    }

    pub(crate) async fn find(
        &self,
        account_id: String,
    ) -> Result<Option<SessionRecord>, SessionPersistenceError> {
        SessionCatalog::new(self).find(&account_id)
    }

    pub(crate) async fn accounts(
        &self,
    ) -> Result<Vec<AuthenticatedAccount>, SessionPersistenceError> {
        let accounts = SessionCatalog::new(self).accounts()?;
        let _ = self.remove_orphaned_artifacts();
        Ok(accounts)
    }

    pub(crate) async fn select(&self, account_id: String) -> Result<(), SessionPersistenceError> {
        SessionCatalog::new(self).select(&account_id)
    }

    pub(crate) fn load_credentials(
        &self,
        account_id: &str,
    ) -> Result<Option<SessionRecord>, SessionPersistenceError> {
        SessionCatalog::new(self).load_credentials(account_id)
    }

    pub(crate) async fn save(
        &self,
        record: SessionRecord,
    ) -> Result<SessionRecord, SessionPersistenceError> {
        SessionCatalog::new(self)
            .save_and_select(&record, |previous| self.retain_store(previous))?;
        Ok(record)
    }

    pub(crate) async fn remove_credentials(
        &self,
        account_id: String,
    ) -> Result<(), SessionPersistenceError> {
        SessionCatalog::new(self).remove(&account_id)
    }

    pub(crate) fn update_credentials(
        &self,
        account_id: &str,
        update: impl FnOnce(&mut SessionRecord) -> bool,
    ) -> Result<bool, SessionPersistenceError> {
        SessionCatalog::new(self).update_credentials(account_id, update)
    }

    pub(crate) async fn read_draft_bytes(
        &self,
        store_id: &str,
        room_id: &str,
    ) -> Result<Option<Vec<u8>>, DraftStorageError> {
        self.read_account_artifact(store_id, AccountArtifact::Draft(room_id))
            .await
            .map_err(|error| match error {
                SessionPersistenceError::Corrupt => DraftStorageError::Corrupt,
                _ => DraftStorageError::Unavailable,
            })
    }

    pub(crate) async fn read_account_artifact(
        &self,
        store_id: &str,
        artifact: AccountArtifact<'_>,
    ) -> Result<Option<Vec<u8>>, SessionPersistenceError> {
        self.read_artifact_key(&artifact_key(store_id, artifact), artifact.byte_limit())
    }

    pub(crate) async fn read_bookmark_records(
        &self,
        store_id: &str,
        room_id: &str,
    ) -> Result<Vec<(String, Vec<u8>)>, SessionPersistenceError> {
        let store = draft_prefix(store_id);
        let prefix = format!("{store}{}", AccountArtifact::bookmark_prefix(room_id));
        let mut records = Vec::new();
        for key in self.storage.keys_with_prefix(&prefix)? {
            if let Some(name) = key.strip_prefix(&store)
                && AccountArtifact::matches_bookmark_filename(name)
                && let Some(bytes) =
                    self.read_artifact_key(&key, AccountArtifact::BOOKMARK_RECORD_LIMIT)?
            {
                records.push((name.to_owned(), bytes));
            }
        }
        Ok(records)
    }

    fn read_artifact_key(
        &self,
        key: &str,
        limit: usize,
    ) -> Result<Option<Vec<u8>>, SessionPersistenceError> {
        let Some(value) = self.storage.load(key)? else {
            return Ok(None);
        };
        if value.len() > limit * 2 {
            return Err(SessionPersistenceError::Corrupt);
        }
        hex::decode(value)
            .map(Some)
            .map_err(|_| SessionPersistenceError::Corrupt)
    }

    pub(crate) async fn write_draft_bytes(
        &self,
        record: &SessionRecord,
        room_id: &str,
        bytes: Option<Vec<u8>>,
    ) -> Result<(), DraftStorageError> {
        self.write_account_artifact(record, AccountArtifact::Draft(room_id), bytes, || true)
            .await
            .map_err(|_| DraftStorageError::Unavailable)
    }

    pub(crate) async fn write_account_artifact(
        &self,
        record: &SessionRecord,
        artifact: AccountArtifact<'_>,
        bytes: Option<Vec<u8>>,
        is_current: impl FnOnce() -> bool,
    ) -> Result<(), SessionPersistenceError> {
        if !is_current() {
            return Ok(());
        }
        let store_id_still_matches = || {
            self.load_credentials(record.account_id()).map(|current| {
                current.is_some_and(|current| current.store_id() == record.store_id())
            })
        };
        if !store_id_still_matches()? {
            return Err(SessionPersistenceError::Unavailable);
        }
        let key = artifact_key(record.store_id(), artifact);
        let Some(bytes) = bytes else {
            return self.storage.remove(&key);
        };
        self.storage.save(&key, &hex::encode(bytes))?;
        // Another browser context can remove the account between the credential
        // check and the synchronous storage write. Reap only the departed store's key.
        if matches!(
            artifact,
            AccountArtifact::WorkspaceThumbnail | AccountArtifact::Bookmark { .. }
        ) && !store_id_still_matches()?
        {
            self.storage.remove(&key)?;
            return Err(SessionPersistenceError::Unavailable);
        }
        Ok(())
    }
}

impl SessionCredentialStorage for BrowserSessionPersistence {
    fn read(&self, key: &str) -> Result<Option<Zeroizing<Vec<u8>>>, SessionPersistenceError> {
        self.storage
            .load(&browser_key(key))
            .map(|item| item.map(|value| Zeroizing::new(value.into_bytes())))
    }

    fn write(&self, key: &str, bytes: &[u8]) -> Result<(), SessionPersistenceError> {
        let value = std::str::from_utf8(bytes).map_err(|_| SessionPersistenceError::Corrupt)?;
        self.storage.save(&browser_key(key), value)
    }

    fn delete(&self, key: &str) -> Result<(), SessionPersistenceError> {
        self.storage.remove(&browser_key(key))
    }
}

fn browser_key(key: &str) -> String {
    format!("matrix-workspace-client.{key}")
}

const ACCOUNT_ARTIFACT_PREFIX: &str = "matrix-workspace-client.draft.v1.";

fn artifact_key(store_id: &str, artifact: AccountArtifact<'_>) -> String {
    format!("{}{}", draft_prefix(store_id), artifact.file_name())
}

fn draft_prefix(store_id: &str) -> String {
    format!("{ACCOUNT_ARTIFACT_PREFIX}{store_id}.")
}

#[cfg(target_family = "wasm")]
struct OriginDatabaseDeleter(web_sys::IdbFactory);

#[cfg(target_family = "wasm")]
struct OriginDatabaseDeletionCallbacks {
    request: web_sys::IdbOpenDbRequest,
    _on_success: wasm_bindgen::closure::Closure<dyn FnMut()>,
    _on_error: wasm_bindgen::closure::Closure<dyn FnMut()>,
    _on_blocked: wasm_bindgen::closure::Closure<dyn FnMut()>,
}

#[cfg(target_family = "wasm")]
impl Drop for OriginDatabaseDeletionCallbacks {
    fn drop(&mut self) {
        // A GPUI task may be cancelled when its view closes. Detaching the JS
        // handlers before their Rust closures are dropped prevents a later
        // IndexedDB event from calling a released WASM closure.
        self.request.set_onsuccess(None);
        self.request.set_onerror(None);
        self.request.set_onblocked(None);
    }
}

#[cfg(target_family = "wasm")]
impl BrowserDatabaseDeleter for OriginDatabaseDeleter {
    fn delete(&self, name: String) -> BrowserDatabaseDeletionFuture {
        use std::{cell::RefCell, rc::Rc};

        use futures_channel::oneshot;
        use wasm_bindgen::{JsCast as _, closure::Closure};

        let factory = self.0.clone();
        Box::pin(async move {
            let request = factory
                .delete_database(&name)
                .map_err(|_| SessionPersistenceError::Unavailable)?;
            let (sender, receiver) = oneshot::channel();
            let sender = Rc::new(RefCell::new(Some(sender)));

            let success_sender = sender.clone();
            let on_success = Closure::<dyn FnMut()>::new(move || {
                if let Some(sender) = success_sender.borrow_mut().take() {
                    let _ = sender.send(Ok(()));
                }
            });
            let error_sender = sender;
            let on_error = Closure::<dyn FnMut()>::new(move || {
                if let Some(sender) = error_sender.borrow_mut().take() {
                    let _ = sender.send(Err(SessionPersistenceError::Unavailable));
                }
            });
            // A blocked request is still live and cannot be cancelled. Waiting
            // for its eventual success/error avoids reporting a false result or
            // starting a second deletion while another tab holds the database.
            let on_blocked = Closure::<dyn FnMut()>::new(|| {});

            request.set_onsuccess(Some(on_success.as_ref().unchecked_ref()));
            request.set_onerror(Some(on_error.as_ref().unchecked_ref()));
            request.set_onblocked(Some(on_blocked.as_ref().unchecked_ref()));
            let _callbacks = OriginDatabaseDeletionCallbacks {
                request,
                _on_success: on_success,
                _on_error: on_error,
                _on_blocked: on_blocked,
            };
            receiver
                .await
                .map_err(|_| SessionPersistenceError::Unavailable)?
        })
    }
}

#[cfg(target_family = "wasm")]
struct OriginSessionStorage(web_sys::Storage);

#[cfg(target_family = "wasm")]
impl BrowserSessionStorage for OriginSessionStorage {
    fn load(&self, key: &str) -> Result<Option<String>, SessionPersistenceError> {
        self.0
            .get_item(key)
            .map_err(|_| SessionPersistenceError::Unavailable)
    }

    fn save(&self, key: &str, value: &str) -> Result<(), SessionPersistenceError> {
        self.0
            .set_item(key, value)
            .map_err(|_| SessionPersistenceError::Unavailable)
    }

    fn remove(&self, key: &str) -> Result<(), SessionPersistenceError> {
        self.0
            .remove_item(key)
            .map_err(|_| SessionPersistenceError::Unavailable)
    }

    fn keys_with_prefix(&self, prefix: &str) -> Result<Vec<String>, SessionPersistenceError> {
        // A tab can add or remove storage entries while another enumerates them.
        // Take a snapshot before looking up values for the matching keys.
        Ok(js_sys::Object::keys(self.0.as_ref())
            .iter()
            .filter_map(|key| key.as_string())
            .filter(|key| key.starts_with(prefix))
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, collections::HashMap, rc::Rc};

    use matrix_sdk::{SessionMeta, SessionTokens, authentication::matrix::MatrixSession};

    use super::retained_stores::matrix_database_names;
    use super::*;
    use crate::session_credential_storage::{LEGACY_SESSION_KEY, SESSION_INDEX_KEY};

    #[tokio::test]
    async fn persists_and_reuses_one_accounts_store() {
        let storage = Rc::new(MemoryStorage::default());
        let persistence =
            BrowserSessionPersistence::new(storage, Rc::new(MemoryDatabaseDeleter::default()));
        let first = SessionRecord::for_account(
            "https://matrix.example.org".into(),
            session("@alice:example.org", "ALICEDEVICE"),
            None,
        )
        .expect("create browser record");
        let first_store = first.store_id().to_owned();
        let first_id = first.account_id().to_owned();
        persistence.save(first).await.expect("save browser record");
        let loaded = persistence
            .find(first_id.clone())
            .await
            .expect("load browser record")
            .expect("saved browser record should exist");
        let updated = SessionRecord::for_account(
            "https://matrix.example.org".into(),
            session("@alice:example.org", "ALICEDEVICE"),
            Some(loaded),
        )
        .expect("update browser record");

        assert_eq!(updated.store_id(), first_store);
        assert_eq!(updated.homeserver(), "https://matrix.example.org");
        assert_eq!(updated.store_passphrase().len(), 64);
        assert_eq!(
            updated.session().meta.user_id.as_str(),
            "@alice:example.org"
        );
        let rolled = SessionTokens {
            access_token: "rotated-test-access".into(),
            refresh_token: Some("rotated-test-refresh".into()),
        };
        assert!(
            persistence
                .update_credentials(&first_id, |current| {
                    if current.store_id() != first_store {
                        return false;
                    }
                    current.replace_tokens(rolled.clone());
                    true
                })
                .unwrap()
        );
        let record = persistence.load_credentials(&first_id).unwrap().unwrap();
        assert_eq!(record.store_id(), first_store);
        assert!(record.session().tokens == rolled);
        persistence
            .remove_credentials(first_id.clone())
            .await
            .expect("remove browser credentials");
        assert!(
            !persistence
                .update_credentials(&first_id, |_| panic!(
                    "missing credentials cannot be updated"
                ))
                .unwrap()
        );
        assert!(
            persistence
                .load()
                .await
                .expect("storage remains available")
                .is_none()
        );
    }

    #[tokio::test]
    async fn accounts_stay_isolated_even_with_the_same_matrix_id() {
        let persistence = BrowserSessionPersistence::new(
            Rc::new(MemoryStorage::default()),
            Rc::new(MemoryDatabaseDeleter::default()),
        );
        let user = "@alice:example.org";
        let first = persistence
            .save(
                SessionRecord::for_account(
                    "https://matrix.example.org/".into(),
                    session(user, "ALICEDEVICE"),
                    None,
                )
                .unwrap(),
            )
            .await
            .unwrap();
        let other = persistence
            .save(
                SessionRecord::for_account(
                    "https://matrix.other.org/".into(),
                    session(user, "OTHERDEVICE"),
                    None,
                )
                .unwrap(),
            )
            .await
            .unwrap();

        assert_ne!(other.store_id(), first.store_id());
        assert_eq!(
            persistence.load().await.unwrap().unwrap().account(),
            other.account()
        );
        assert_eq!(
            persistence.accounts().await.unwrap(),
            vec![first.account(), other.account()]
        );
        persistence.select(first.account_id().into()).await.unwrap();
        persistence
            .remove_credentials(other.account_id().into())
            .await
            .unwrap();
        assert_eq!(
            persistence.load().await.unwrap().unwrap().account(),
            first.account()
        );
    }

    #[tokio::test]
    async fn a_failed_index_write_keeps_the_existing_account_selected() {
        let storage = Rc::new(MemoryStorage::default());
        let persistence = BrowserSessionPersistence::new(
            storage.clone(),
            Rc::new(MemoryDatabaseDeleter::default()),
        );
        let first = persistence
            .save(
                SessionRecord::for_account(
                    "https://matrix.example.org/".into(),
                    session("@alice:example.org", "ALICEDEVICE"),
                    None,
                )
                .unwrap(),
            )
            .await
            .unwrap();
        let second = SessionRecord::for_account(
            "https://matrix.other.org/".into(),
            session("@bob:example.org", "BOBDEVICE"),
            None,
        )
        .unwrap();
        let second_id = second.account_id().to_owned();

        *storage.fail_write_at.borrow_mut() = Some(browser_key(SESSION_INDEX_KEY));
        assert!(matches!(
            persistence.save(second).await,
            Err(SessionPersistenceError::Unavailable)
        ));
        assert!(persistence.load_credentials(&second_id).unwrap().is_none());
        assert_eq!(
            persistence.load().await.unwrap().unwrap().account(),
            first.account()
        );
        assert_eq!(persistence.accounts().await.unwrap(), vec![first.account()]);
    }

    #[tokio::test]
    async fn keeps_the_prior_device_until_its_replacement_is_saved_and_selected() {
        let storage = Rc::new(MemoryStorage::default());
        let persistence = BrowserSessionPersistence::new(
            storage.clone(),
            Rc::new(MemoryDatabaseDeleter::default()),
        );
        let homeserver = "https://matrix.example.org/";
        let original = SessionRecord::for_account(
            homeserver.into(),
            session("@alice:example.org", "FIRSTDEVICE"),
            None,
        )
        .unwrap();
        let replacement = || {
            SessionRecord::for_account(
                homeserver.into(),
                session("@alice:example.org", "NEWDEVICE"),
                None,
            )
            .unwrap()
        };
        let original = persistence.save(original).await.unwrap();
        let other = SessionRecord::for_account(
            homeserver.into(),
            session("@bob:example.org", "OTHERDEVICE"),
            None,
        )
        .unwrap();
        let other = persistence.save(other).await.unwrap();

        *storage.fail_write_at.borrow_mut() = Some(browser_key(SESSION_INDEX_KEY));
        assert!(matches!(
            persistence.save(replacement()).await,
            Err(SessionPersistenceError::Unavailable)
        ));
        let saved = persistence
            .load_credentials(original.account_id())
            .unwrap()
            .unwrap();
        assert_eq!(saved.store_id(), original.store_id());
        assert_eq!(
            persistence.load().await.unwrap().unwrap().account(),
            other.account()
        );
        assert!(persistence.retained_accounts().unwrap().is_empty());

        let new = persistence.save(replacement()).await.unwrap();
        assert_eq!(
            persistence.load().await.unwrap().unwrap().store_id(),
            new.store_id()
        );
        let retained = persistence.retained_accounts().unwrap();
        assert_eq!(retained.len(), 1);
        assert_eq!(retained[0].identity(), Some(&original.account()));
    }

    #[tokio::test]
    async fn resumes_an_interrupted_legacy_migration() {
        let storage = Rc::new(MemoryStorage::default());
        let persistence = BrowserSessionPersistence::new(
            storage.clone(),
            Rc::new(MemoryDatabaseDeleter::default()),
        );
        let legacy = SessionRecord::for_account(
            "https://matrix.example.org/".into(),
            session("@alice:example.org", "ALICEDEVICE"),
            None,
        )
        .unwrap();
        let legacy_key = browser_key(LEGACY_SESSION_KEY);
        let serialized = Zeroizing::new(serde_json::to_string(&legacy).unwrap());
        storage.save(&legacy_key, &serialized).unwrap();
        *storage.fail_remove_at.borrow_mut() = Some(legacy_key.clone());

        assert!(matches!(
            persistence.load().await,
            Err(SessionPersistenceError::Unavailable)
        ));
        let migrated = persistence.load().await.unwrap().unwrap();
        assert_eq!(migrated.account(), legacy.account());
        assert_eq!(migrated.store_id(), legacy.store_id());
        assert_eq!(migrated.session().meta, legacy.session().meta);
        assert!(migrated.store_passphrase() == legacy.store_passphrase());
        assert!(storage.load(&legacy_key).unwrap().is_none());
    }

    #[tokio::test]
    async fn reports_missing_corrupt_and_unavailable_storage_safely() {
        let storage = Rc::new(MemoryStorage::default());
        let persistence = BrowserSessionPersistence::new(
            storage.clone(),
            Rc::new(MemoryDatabaseDeleter::default()),
        );
        assert!(
            persistence
                .load()
                .await
                .expect("empty storage is available")
                .is_none()
        );

        storage
            .save(&browser_key(LEGACY_SESSION_KEY), "not a session record")
            .expect("write corrupt session record");
        assert!(matches!(
            persistence.load().await,
            Err(SessionPersistenceError::Corrupt)
        ));

        let unavailable = BrowserSessionPersistence::new(
            Rc::new(UnavailableStorage),
            Rc::new(MemoryDatabaseDeleter::default()),
        );
        assert!(matches!(
            unavailable.load().await,
            Err(SessionPersistenceError::Unavailable)
        ));
    }

    #[tokio::test]
    async fn rejects_a_store_identity_for_another_session() {
        let storage = Rc::new(MemoryStorage::default());
        let persistence = BrowserSessionPersistence::new(
            storage.clone(),
            Rc::new(MemoryDatabaseDeleter::default()),
        );
        let mut record = SessionRecord::for_account(
            "https://matrix.example.org".into(),
            session("@alice:example.org", "ALICEDEVICE"),
            None,
        )
        .expect("create browser record");
        record.replace_session(session("@bob:example.org", "BOBDEVICE"));
        storage
            .save(
                &browser_key(LEGACY_SESSION_KEY),
                &serde_json::to_string(&record).unwrap(),
            )
            .unwrap();

        assert!(matches!(
            persistence.load().await,
            Err(SessionPersistenceError::Corrupt)
        ));
    }

    #[tokio::test]
    async fn restores_a_thumbnail_on_reopen_and_rejects_writes_after_removal() {
        let storage = Rc::new(MemoryStorage::default());
        let persistence = BrowserSessionPersistence::new(
            storage.clone(),
            Rc::new(MemoryDatabaseDeleter::default()),
        );
        let original = SessionRecord::for_account(
            "https://matrix.example.org/".into(),
            session("@alice:example.org", "ALICEDEVICE"),
            None,
        )
        .unwrap();
        let other = SessionRecord::for_account(
            "https://other.example.org/".into(),
            session("@alice:example.org", "OTHERDEVICE"),
            None,
        )
        .unwrap();
        let original = persistence.save(original).await.unwrap();
        let other = persistence.save(other).await.unwrap();
        let artifact = AccountArtifact::WorkspaceThumbnail;
        persistence
            .write_account_artifact(&original, artifact, Some(vec![1, 2]), || true)
            .await
            .unwrap();
        persistence
            .write_account_artifact(&other, artifact, Some(vec![3, 4]), || true)
            .await
            .unwrap();
        persistence
            .write_account_artifact(&original, artifact, None, || false)
            .await
            .unwrap();
        let reopened = BrowserSessionPersistence::new(
            storage.clone(),
            Rc::new(MemoryDatabaseDeleter::default()),
        );
        assert_eq!(
            reopened
                .read_account_artifact(original.store_id(), artifact)
                .await
                .unwrap(),
            Some(vec![1, 2])
        );
        reopened.retain_store(&original).unwrap();
        reopened
            .remove_credentials(original.account_id().into())
            .await
            .unwrap();
        reopened
            .remove_local_store(original.account_id().into())
            .await
            .unwrap();
        assert_eq!(
            reopened
                .read_account_artifact(original.store_id(), artifact)
                .await
                .unwrap(),
            None
        );
        assert_eq!(
            reopened
                .read_account_artifact(other.store_id(), artifact)
                .await
                .unwrap(),
            Some(vec![3, 4])
        );
        assert!(
            reopened
                .write_account_artifact(&original, artifact, Some(vec![1, 2]), || true)
                .await
                .is_err()
        );
        // Simulate interruption after the stale writer's set_item, before its
        // post-write cleanup could run. Account enumeration reaps that artifact.
        storage
            .save(&artifact_key(original.store_id(), artifact), "0102")
            .unwrap();
        assert_eq!(reopened.accounts().await.unwrap(), vec![other.account()]);
        assert_eq!(
            reopened
                .read_account_artifact(original.store_id(), artifact)
                .await
                .unwrap(),
            None
        );
        assert_eq!(
            reopened
                .read_account_artifact(other.store_id(), artifact)
                .await
                .unwrap(),
            Some(vec![3, 4])
        );
    }

    #[tokio::test]
    async fn removes_only_the_validated_sdk_database_names() {
        let storage = Rc::new(MemoryStorage::default());
        let database_deleter = Rc::new(MemoryDatabaseDeleter::default());
        let persistence = BrowserSessionPersistence::new(storage, database_deleter.clone());
        let record = SessionRecord::for_account(
            "https://matrix.example.org".into(),
            session("@alice:example.org", "ALICEDEVICE"),
            None,
        )
        .expect("create browser record");
        let expected_names = matrix_database_names(record.store_id());
        persistence
            .retain_store(&record)
            .expect("retain browser store locator");
        let draft_room = "!studio:example.org";
        let draft = matrix_workspace_core::ConversationDraft::new(
            "Synthetic browser draft".into(),
            Some("$parent".into()),
        );
        let sealed = crate::draft_cipher::seal_draft(
            record.store_passphrase(),
            record.store_id(),
            draft_room,
            &draft,
        )
        .unwrap();
        let other = SessionRecord::for_account(
            "https://different.example.org".into(),
            session("@alice:example.org", "OTHERDEVICE"),
            None,
        )
        .unwrap();
        let record = persistence.save(record).await.unwrap();
        let other = persistence.save(other).await.unwrap();
        for owner in [&record, &other] {
            persistence
                .write_draft_bytes(owner, draft_room, Some(sealed.clone()))
                .await
                .unwrap();
        }
        let stored = persistence
            .read_draft_bytes(record.store_id(), draft_room)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(stored, sealed);
        assert_eq!(
            crate::draft_cipher::open_draft(
                record.store_passphrase(),
                record.store_id(),
                draft_room,
                &stored
            )
            .unwrap(),
            draft
        );

        assert!(persistence.retained_accounts().unwrap().is_empty());
        assert_eq!(
            persistence
                .remove_local_store(record.account_id().into())
                .await,
            Err(SessionPersistenceError::StoreInUse)
        );
        persistence
            .remove_credentials(record.account_id().into())
            .await
            .unwrap();
        persistence
            .remove_local_store(record.account_id().into())
            .await
            .expect("delete validated browser databases");

        assert_eq!(&*database_deleter.deleted.borrow(), &expected_names);
        assert!(persistence.retained_accounts().unwrap().is_empty());
        assert!(
            persistence
                .read_draft_bytes(record.store_id(), draft_room)
                .await
                .unwrap()
                .is_none()
        );
        assert_eq!(
            persistence
                .read_draft_bytes(other.store_id(), draft_room)
                .await
                .unwrap(),
            Some(sealed.clone())
        );
        assert_eq!(
            persistence
                .write_draft_bytes(&record, draft_room, Some(sealed))
                .await,
            Err(DraftStorageError::Unavailable)
        );
        persistence
            .write_draft_bytes(&other, draft_room, None)
            .await
            .unwrap();
        assert!(
            persistence
                .read_draft_bytes(other.store_id(), draft_room)
                .await
                .unwrap()
                .is_none()
        );
    }

    #[tokio::test]
    async fn browser_bookmarks_survive_other_writes_and_leave_with_the_account() {
        let persistence = BrowserSessionPersistence::new(
            Rc::new(MemoryStorage::default()),
            Rc::new(MemoryDatabaseDeleter::default()),
        );
        let owner = SessionRecord::for_account(
            "https://matrix.example.org".into(),
            session("@alice:example.org", "ALICEDEVICE"),
            None,
        )
        .unwrap();
        let other = SessionRecord::for_account(
            "https://matrix.example.org".into(),
            session("@bob:example.org", "BOBDEVICE"),
            None,
        )
        .unwrap();
        let owner = persistence.save(owner).await.unwrap();
        let other = persistence.save(other).await.unwrap();
        let room = "!room:example.org";
        let first = AccountArtifact::Bookmark {
            room,
            event: "$first",
        };
        let second = AccountArtifact::Bookmark {
            room,
            event: "$second",
        };
        for (account, key, value) in [
            (&owner, first, b"$first".as_slice()),
            (&owner, second, b"$second"),
            (&other, first, b"$first"),
        ] {
            persistence
                .write_account_artifact(account, key, Some(value.to_vec()), || true)
                .await
                .unwrap();
        }
        let reflected = persistence.clone();
        let saved = reflected
            .read_bookmark_records(owner.store_id(), room)
            .await
            .unwrap();
        assert_eq!(saved.len(), 2);
        reflected
            .write_account_artifact(&owner, first, None, || true)
            .await
            .unwrap();
        assert_eq!(
            persistence
                .read_bookmark_records(owner.store_id(), room)
                .await
                .unwrap(),
            vec![(second.file_name(), b"$second".to_vec())]
        );
        persistence.retain_store(&owner).unwrap();
        persistence
            .remove_credentials(owner.account_id().into())
            .await
            .unwrap();
        persistence
            .remove_local_store(owner.account_id().into())
            .await
            .unwrap();
        assert!(
            persistence
                .read_bookmark_records(owner.store_id(), room)
                .await
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            persistence
                .read_bookmark_records(other.store_id(), room)
                .await
                .unwrap(),
            vec![(first.file_name(), b"$first".to_vec())]
        );
    }

    #[tokio::test]
    async fn missing_browser_store_is_an_idempotent_success() {
        let database_deleter = Rc::new(MemoryDatabaseDeleter::default());
        let persistence = BrowserSessionPersistence::new(
            Rc::new(MemoryStorage::default()),
            database_deleter.clone(),
        );

        persistence
            .remove_local_store("synthetic-missing-account".into())
            .await
            .expect("missing locator should already be removed");

        assert!(database_deleter.deleted.borrow().is_empty());
    }

    #[tokio::test]
    async fn corrupt_browser_locator_never_selects_a_database() {
        let storage = Rc::new(MemoryStorage::default());
        storage
            .save(
                "matrix-workspace-client.retained-store.v1",
                r#"{"version":1,"account_id":"invalid","store_id":"other-database"}"#,
            )
            .expect("write corrupt locator");
        let database_deleter = Rc::new(MemoryDatabaseDeleter::default());
        let persistence = BrowserSessionPersistence::new(storage, database_deleter.clone());

        assert_eq!(
            persistence
                .remove_local_store("synthetic-missing-account".into())
                .await,
            Err(SessionPersistenceError::Corrupt),
        );
        assert!(database_deleter.deleted.borrow().is_empty());
    }

    #[tokio::test]
    async fn retains_browser_locator_after_partial_failure_and_retries() {
        let storage = Rc::new(MemoryStorage::default());
        let database_deleter = Rc::new(MemoryDatabaseDeleter::default());
        let persistence = BrowserSessionPersistence::new(storage, database_deleter.clone());
        let record = SessionRecord::for_account(
            "https://matrix.example.org".into(),
            session("@alice:example.org", "ALICEDEVICE"),
            None,
        )
        .expect("create browser record");
        let database_names = matrix_database_names(record.store_id());
        database_deleter
            .fail_once_at
            .replace(Some(database_names[2].clone()));
        persistence
            .retain_store(&record)
            .expect("retain browser store locator");

        assert_eq!(
            persistence
                .remove_local_store(record.account_id().into())
                .await,
            Err(SessionPersistenceError::Unavailable),
        );
        assert_eq!(persistence.retained_accounts().unwrap().len(), 1);
        persistence
            .remove_local_store(record.account_id().into())
            .await
            .expect("retry remaining browser databases");

        assert!(persistence.retained_accounts().unwrap().is_empty());
        assert_eq!(
            database_deleter
                .deleted
                .borrow()
                .iter()
                .filter(|name| *name == &database_names[2])
                .count(),
            2,
        );
    }

    #[derive(Default)]
    struct MemoryStorage {
        values: RefCell<HashMap<String, String>>,
        fail_write_at: RefCell<Option<String>>,
        fail_remove_at: RefCell<Option<String>>,
    }

    impl BrowserSessionStorage for MemoryStorage {
        fn load(&self, key: &str) -> Result<Option<String>, SessionPersistenceError> {
            Ok(self.values.borrow().get(key).cloned())
        }

        fn save(&self, key: &str, value: &str) -> Result<(), SessionPersistenceError> {
            if self.fail_write_at.borrow().as_deref() == Some(key) {
                self.fail_write_at.take();
                return Err(SessionPersistenceError::Unavailable);
            }
            self.values.borrow_mut().insert(key.into(), value.into());
            Ok(())
        }

        fn remove(&self, key: &str) -> Result<(), SessionPersistenceError> {
            if self.fail_remove_at.borrow().as_deref() == Some(key) {
                self.fail_remove_at.take();
                return Err(SessionPersistenceError::Unavailable);
            }
            self.values.borrow_mut().remove(key);
            Ok(())
        }

        fn keys_with_prefix(&self, prefix: &str) -> Result<Vec<String>, SessionPersistenceError> {
            Ok(self
                .values
                .borrow()
                .keys()
                .filter(|key| key.starts_with(prefix))
                .cloned()
                .collect())
        }
    }

    #[derive(Default)]
    struct MemoryDatabaseDeleter {
        deleted: RefCell<Vec<String>>,
        fail_once_at: RefCell<Option<String>>,
    }

    impl BrowserDatabaseDeleter for MemoryDatabaseDeleter {
        fn delete(&self, name: String) -> BrowserDatabaseDeletionFuture {
            self.deleted.borrow_mut().push(name.clone());
            let should_fail = self.fail_once_at.borrow().as_ref() == Some(&name);
            if should_fail {
                self.fail_once_at.take();
            }
            Box::pin(async move {
                if should_fail {
                    Err(SessionPersistenceError::Unavailable)
                } else {
                    Ok(())
                }
            })
        }
    }

    struct UnavailableStorage;

    impl BrowserSessionStorage for UnavailableStorage {
        fn load(&self, _: &str) -> Result<Option<String>, SessionPersistenceError> {
            Err(SessionPersistenceError::Unavailable)
        }

        fn save(&self, _: &str, _: &str) -> Result<(), SessionPersistenceError> {
            Err(SessionPersistenceError::Unavailable)
        }

        fn remove(&self, _: &str) -> Result<(), SessionPersistenceError> {
            Err(SessionPersistenceError::Unavailable)
        }

        fn keys_with_prefix(&self, _: &str) -> Result<Vec<String>, SessionPersistenceError> {
            Err(SessionPersistenceError::Unavailable)
        }
    }

    fn session(user_id: &str, device_id: &str) -> MatrixSession {
        MatrixSession {
            meta: SessionMeta {
                user_id: user_id.try_into().expect("valid synthetic user id"),
                device_id: device_id.into(),
            },
            tokens: SessionTokens {
                access_token: "synthetic-access-token".into(),
                refresh_token: Some("synthetic-refresh-token".into()),
            },
        }
    }
}
