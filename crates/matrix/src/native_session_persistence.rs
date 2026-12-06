mod retained_stores;

use std::{
    fs,
    io::{ErrorKind, Read as _, Write as _},
    path::{Path, PathBuf},
    sync::Arc,
};

use directories::ProjectDirs;
use futures_channel::oneshot;
use matrix_workspace_core::{AuthenticatedAccount, DraftStorageError};
use zeroize::Zeroizing;

use crate::{
    account_artifact::AccountArtifact,
    session_catalog::SessionCatalog,
    session_credential_storage::{LEGACY_SESSION_KEY, SESSION_INDEX_KEY, SessionCredentialStorage},
    session_persistence_error::SessionPersistenceError,
    session_record::SessionRecord,
};

const SESSION_LOCK_FILE: &str = ".matrix-sessions.lock";
const KEYRING_SERVICE: &str = "com.jelsmadevelopment.matrix-workspace-client";
const KEYRING_ACCOUNT: &str = "active-matrix-session";

pub(crate) trait NativeSessionSecretStore: Send + Sync {
    fn load(&self, key: &str) -> Result<Option<Vec<u8>>, SessionPersistenceError>;
    fn save(&self, key: &str, secret: &[u8]) -> Result<(), SessionPersistenceError>;
    fn remove(&self, key: &str) -> Result<(), SessionPersistenceError>;
}

#[derive(Clone)]
pub(crate) struct NativeSessionPersistence {
    data_root: PathBuf,
    secret_store: Arc<dyn NativeSessionSecretStore>,
}

impl NativeSessionPersistence {
    pub(crate) fn system() -> Option<Self> {
        // This predates the Summit name and is part of the persisted
        // identity. Renaming it would hide saved sessions and drafts.
        let project_dirs =
            ProjectDirs::from("com", "Jelsma Development", "Matrix Workspace Client")?;
        Some(Self::new(
            project_dirs.data_dir().to_owned(),
            Arc::new(KeyringSessionSecretStore::active()),
        ))
    }

    pub(crate) fn new(data_root: PathBuf, secret_store: Arc<dyn NativeSessionSecretStore>) -> Self {
        Self {
            data_root,
            secret_store,
        }
    }

    #[cfg(test)]
    pub(crate) fn with_keyring(data_root: PathBuf, service: String, account: String) -> Self {
        Self::new(
            data_root,
            Arc::new(KeyringSessionSecretStore { service, account }),
        )
    }

    pub(crate) async fn load(&self) -> Result<Option<SessionRecord>, SessionPersistenceError> {
        let persistence = self.clone();
        run_blocking(move || persistence.with_catalog(|catalog| catalog.active())).await
    }

    pub(crate) async fn find(
        &self,
        account_id: String,
    ) -> Result<Option<SessionRecord>, SessionPersistenceError> {
        let persistence = self.clone();
        run_blocking(move || persistence.with_catalog(|catalog| catalog.find(&account_id))).await
    }

    pub(crate) async fn accounts(
        &self,
    ) -> Result<Vec<AuthenticatedAccount>, SessionPersistenceError> {
        let persistence = self.clone();
        run_blocking(move || persistence.with_catalog(|catalog| catalog.accounts())).await
    }

    pub(crate) async fn select(&self, account_id: String) -> Result<(), SessionPersistenceError> {
        let persistence = self.clone();
        run_blocking(move || persistence.with_catalog(|catalog| catalog.select(&account_id))).await
    }

    pub(crate) fn load_credentials(
        &self,
        account_id: &str,
    ) -> Result<Option<SessionRecord>, SessionPersistenceError> {
        self.with_catalog(|catalog| catalog.load_credentials(account_id))
    }

    pub(crate) async fn save(
        &self,
        record: SessionRecord,
    ) -> Result<SessionRecord, SessionPersistenceError> {
        let persistence = self.clone();
        run_blocking(move || {
            persistence.with_catalog(|catalog| {
                catalog.save_and_select(&record, |previous| {
                    persistence.write_retained_store(previous)
                })
            })?;
            Ok(record)
        })
        .await
    }

    pub(crate) fn update_credentials(
        &self,
        account_id: &str,
        update: impl FnOnce(&mut SessionRecord) -> bool,
    ) -> Result<bool, SessionPersistenceError> {
        self.with_catalog(|catalog| catalog.update_credentials(account_id, update))
    }

    pub(crate) async fn remove_credentials(
        &self,
        account_id: String,
    ) -> Result<(), SessionPersistenceError> {
        let persistence = self.clone();
        run_blocking(move || persistence.with_catalog(|catalog| catalog.remove(&account_id))).await
    }

    fn with_catalog<T>(
        &self,
        operation: impl FnOnce(&SessionCatalog<'_>) -> Result<T, SessionPersistenceError>,
    ) -> Result<T, SessionPersistenceError> {
        self.with_credential_lock(|store| operation(&SessionCatalog::new(store)))
    }

    pub(crate) fn with_credential_lock<T>(
        &self,
        operation: impl FnOnce(&Self) -> Result<T, SessionPersistenceError>,
    ) -> Result<T, SessionPersistenceError> {
        fs::create_dir_all(&self.data_root).map_err(|_| SessionPersistenceError::Unavailable)?;
        // Serialize credential updates across app instances. Callers
        // access the keyring from workers, including the SDK refresh callback.
        let lock = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(self.data_root.join(SESSION_LOCK_FILE))
            .map_err(|_| SessionPersistenceError::Unavailable)?;
        lock.lock()
            .map_err(|_| SessionPersistenceError::Unavailable)?;
        operation(self)
    }

    pub(crate) fn store_path(
        &self,
        record: &SessionRecord,
    ) -> Result<PathBuf, SessionPersistenceError> {
        if !record.is_valid() {
            return Err(SessionPersistenceError::Corrupt);
        }
        Ok(self.data_root.join("matrix-sdk").join(record.store_id()))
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
        let path = draft_directory(&self.data_root, store_id).join(artifact.file_name());
        let byte_limit = artifact.byte_limit();
        run_blocking(move || read_account_file(&path, byte_limit)).await
    }

    pub(crate) async fn read_bookmark_records(
        &self,
        store_id: &str,
        room_id: &str,
    ) -> Result<Vec<(String, Vec<u8>)>, SessionPersistenceError> {
        let directory = draft_directory(&self.data_root, store_id);
        let prefix = AccountArtifact::bookmark_prefix(room_id);
        run_blocking(move || {
            let entries = match fs::read_dir(directory) {
                Ok(entries) => entries,
                Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
                Err(_) => return Err(SessionPersistenceError::Unavailable),
            };
            let mut records = Vec::new();
            for entry in entries {
                let entry = entry.map_err(|_| SessionPersistenceError::Unavailable)?;
                let Ok(name) = entry.file_name().into_string() else {
                    continue;
                };
                if name.starts_with(&prefix)
                    && AccountArtifact::matches_bookmark_filename(&name)
                    && let Some(bytes) =
                        read_account_file(&entry.path(), AccountArtifact::BOOKMARK_RECORD_LIMIT)?
                {
                    records.push((name, bytes));
                }
            }
            Ok(records)
        })
        .await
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
        is_current: impl FnOnce() -> bool + Send + 'static,
    ) -> Result<(), SessionPersistenceError> {
        let persistence = self.clone();
        let account_id = record.account_id().to_owned();
        let store_id = record.store_id().to_owned();
        let directory = draft_directory(&self.data_root, &store_id);
        let name = artifact.file_name();
        run_blocking(move || {
            persistence.with_catalog(|catalog| {
                if !is_current() {
                    return Ok(());
                }
                // Serialize with sign-out so an old write cannot recreate files
                // after the user removes that account's retained local data.
                if catalog
                    .find(&account_id)?
                    .is_none_or(|current| current.store_id() != store_id)
                {
                    return Err(SessionPersistenceError::Unavailable);
                }
                if let Some(bytes) = bytes {
                    fs::create_dir_all(&directory)
                        .map_err(|_| SessionPersistenceError::Unavailable)?;
                    return write_private_file(&directory, &name, &bytes);
                }
                match fs::remove_file(directory.join(name)) {
                    Ok(()) => Ok(()),
                    Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
                    Err(_) => Err(SessionPersistenceError::Unavailable),
                }
            })
        })
        .await
    }
}

fn read_account_file(
    path: &Path,
    byte_limit: usize,
) -> Result<Option<Vec<u8>>, SessionPersistenceError> {
    let file = match fs::File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(SessionPersistenceError::Unavailable),
    };
    let mut bytes = Vec::new();
    file.take(byte_limit as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| SessionPersistenceError::Unavailable)?;
    if bytes.len() > byte_limit {
        return Err(SessionPersistenceError::Corrupt);
    }
    Ok(Some(bytes))
}

impl SessionCredentialStorage for NativeSessionPersistence {
    fn read(&self, key: &str) -> Result<Option<Zeroizing<Vec<u8>>>, SessionPersistenceError> {
        let bytes = if key == SESSION_INDEX_KEY {
            match fs::read(self.data_root.join(SESSION_INDEX_KEY)) {
                Ok(bytes) => Some(bytes),
                Err(error) if error.kind() == ErrorKind::NotFound => None,
                Err(_) => return Err(SessionPersistenceError::Unavailable),
            }
        } else {
            self.secret_store.load(key)?
        };
        Ok(bytes.map(Zeroizing::new))
    }

    fn write(&self, key: &str, bytes: &[u8]) -> Result<(), SessionPersistenceError> {
        if key == SESSION_INDEX_KEY {
            write_private_file(&self.data_root, SESSION_INDEX_KEY, bytes)
        } else {
            self.secret_store.save(key, bytes)
        }
    }

    fn delete(&self, key: &str) -> Result<(), SessionPersistenceError> {
        self.secret_store.remove(key)
    }
}

fn write_private_file(
    data_root: &Path,
    name: &str,
    bytes: &[u8],
) -> Result<(), SessionPersistenceError> {
    let mut temporary = tempfile::NamedTempFile::new_in(data_root)
        .map_err(|_| SessionPersistenceError::Unavailable)?;
    temporary
        .write_all(bytes)
        .map_err(|_| SessionPersistenceError::Unavailable)?;
    temporary
        .as_file()
        .sync_all()
        .map_err(|_| SessionPersistenceError::Unavailable)?;
    temporary
        .persist(data_root.join(name))
        .map_err(|_| SessionPersistenceError::Unavailable)?;
    Ok(())
}

fn draft_directory(data_root: &Path, store_id: &str) -> PathBuf {
    data_root.join("drafts").join(store_id)
}

struct KeyringSessionSecretStore {
    service: String,
    account: String,
}

impl KeyringSessionSecretStore {
    fn active() -> Self {
        Self {
            service: KEYRING_SERVICE.into(),
            account: KEYRING_ACCOUNT.into(),
        }
    }

    fn entry(&self, key: &str) -> Result<keyring::Entry, SessionPersistenceError> {
        let account = if key == LEGACY_SESSION_KEY {
            self.account.clone()
        } else {
            format!("{}.{key}", self.account)
        };
        keyring::Entry::new(&self.service, &account)
            .map_err(|_| SessionPersistenceError::Unavailable)
    }
}

impl NativeSessionSecretStore for KeyringSessionSecretStore {
    fn load(&self, key: &str) -> Result<Option<Vec<u8>>, SessionPersistenceError> {
        let entry = self.entry(key)?;
        match entry.get_secret() {
            Ok(secret) => Ok(Some(secret)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(_) => Err(SessionPersistenceError::Unavailable),
        }
    }

    fn save(&self, key: &str, secret: &[u8]) -> Result<(), SessionPersistenceError> {
        let entry = self.entry(key)?;
        entry
            .set_secret(secret)
            .map_err(|_| SessionPersistenceError::Unavailable)
    }

    fn remove(&self, key: &str) -> Result<(), SessionPersistenceError> {
        let entry = self.entry(key)?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(_) => Err(SessionPersistenceError::Unavailable),
        }
    }
}

pub(crate) async fn run_blocking<T: Send + 'static>(
    operation: impl FnOnce() -> Result<T, SessionPersistenceError> + Send + 'static,
) -> Result<T, SessionPersistenceError> {
    let (sender, receiver) = oneshot::channel();
    std::thread::Builder::new()
        .name("matrix-session-storage".into())
        .spawn(move || {
            let _ = sender.send(operation());
        })
        .map_err(|_| SessionPersistenceError::Unavailable)?;
    receiver
        .await
        .map_err(|_| SessionPersistenceError::Unavailable)?
}

#[cfg(test)]
mod tests {
    use matrix_sdk::{SessionMeta, SessionTokens, authentication::matrix::MatrixSession};
    use tempfile::TempDir;

    use super::*;
    use crate::test_secret_store::MemorySecretStore;

    #[tokio::test]
    async fn reuses_one_accounts_store_and_separates_a_replacement_account() {
        let directory = TempDir::new().expect("create isolated app data");
        let persistence = NativeSessionPersistence::new(
            directory.path().into(),
            Arc::new(MemorySecretStore::default()),
        );
        let first = SessionRecord::for_account(
            "https://matrix.example.org".into(),
            session("@alice:example.org", "ALICEDEVICE"),
            None,
        )
        .expect("create first account record");
        let first_path = persistence.store_path(&first).expect("valid first path");
        let updated = SessionRecord::for_account(
            "https://matrix.example.org".into(),
            session("@alice:example.org", "ALICEDEVICE"),
            Some(first),
        )
        .expect("reuse first account record");
        assert_eq!(
            persistence.store_path(&updated).expect("valid reused path"),
            first_path,
        );

        let replacement = SessionRecord::for_account(
            "https://matrix.example.org".into(),
            session("@bob:example.org", "BOBDEVICE"),
            Some(updated),
        )
        .expect("create isolated replacement record");
        assert_ne!(
            persistence
                .store_path(&replacement)
                .expect("valid replacement path"),
            first_path,
        );
    }

    #[tokio::test]
    async fn reports_an_unavailable_secure_store_without_exposing_details() {
        let directory = TempDir::new().expect("create isolated app data");
        let persistence = NativeSessionPersistence::new(
            directory.path().into(),
            Arc::new(UnavailableSecretStore),
        );

        assert!(matches!(
            persistence.load().await,
            Err(SessionPersistenceError::Unavailable)
        ));
    }

    #[tokio::test]
    async fn rejects_a_store_identity_for_another_session() {
        let directory = TempDir::new().expect("create isolated app data");
        let persistence = NativeSessionPersistence::new(
            directory.path().into(),
            Arc::new(MemorySecretStore::default()),
        );
        let mut record = SessionRecord::for_account(
            "https://matrix.example.org".into(),
            session("@alice:example.org", "ALICEDEVICE"),
            None,
        )
        .expect("create account record");
        record.replace_session(session("@bob:example.org", "BOBDEVICE"));

        assert!(matches!(
            persistence.store_path(&record),
            Err(SessionPersistenceError::Corrupt)
        ));
    }

    #[tokio::test]
    async fn removes_only_the_retained_account_and_preserves_a_legacy_locator() {
        let directory = TempDir::new().expect("create isolated app data");
        let persistence = NativeSessionPersistence::new(
            directory.path().into(),
            Arc::new(MemorySecretStore::default()),
        );
        let record = SessionRecord::for_account(
            "https://matrix.example.org".into(),
            session("@alice:example.org", "ALICEDEVICE"),
            None,
        )
        .unwrap();
        let other = SessionRecord::for_account(
            "https://legacy.example.org".into(),
            session("@alice:example.org", "OTHERDEVICE"),
            None,
        )
        .unwrap();
        let retained_path = persistence.store_path(&record).unwrap();
        let legacy_path = persistence.store_path(&other).unwrap();
        for path in [&retained_path, &legacy_path] {
            fs::create_dir_all(path).unwrap();
        }
        let legacy = serde_json::json!({
            "version": 1, "account_id": other.account_id(), "store_id": other.store_id(),
        });
        fs::write(
            directory.path().join("retained-matrix-store.json"),
            legacy.to_string(),
        )
        .unwrap();
        persistence.retain_store(&record).await.unwrap();

        let accounts = persistence.retained_accounts().await.unwrap();
        assert_eq!(accounts.len(), 2);
        let named = accounts
            .iter()
            .find(|account| account.key() == record.account_id())
            .unwrap();
        assert_eq!(named.identity(), Some(&record.account()));
        let unnamed = accounts
            .iter()
            .find(|account| account.key() == other.account_id())
            .unwrap();
        assert_eq!(unnamed.identity(), None);

        persistence
            .remove_local_store(record.account_id().into())
            .await
            .unwrap();
        assert!(!retained_path.exists());
        assert!(legacy_path.exists());
        assert_eq!(
            persistence.retained_accounts().await.unwrap().as_slice(),
            std::slice::from_ref(unnamed)
        );
        persistence
            .remove_local_store(other.account_id().into())
            .await
            .unwrap();
        assert!(!legacy_path.exists());
        assert!(persistence.retained_accounts().await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn missing_retained_store_is_an_idempotent_success() {
        let directory = TempDir::new().expect("create isolated app data");
        let persistence = NativeSessionPersistence::new(
            directory.path().into(),
            Arc::new(MemorySecretStore::default()),
        );
        let record = SessionRecord::for_account(
            "https://matrix.example.org".into(),
            session("@alice:example.org", "ALICEDEVICE"),
            None,
        )
        .expect("create account record");
        persistence
            .retain_store(&record)
            .await
            .expect("retain validated locator");

        persistence
            .remove_local_store(record.account_id().into())
            .await
            .expect("remove a locator whose store is already absent");

        assert!(persistence.retained_accounts().await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn corrupt_locator_never_removes_a_store() {
        let directory = TempDir::new().expect("create isolated app data");
        let persistence = NativeSessionPersistence::new(
            directory.path().into(),
            Arc::new(MemorySecretStore::default()),
        );
        let protected_path = directory.path().join("matrix-sdk").join("protected");
        fs::create_dir_all(&protected_path).expect("create protected directory");
        fs::write(
            directory.path().join("retained-matrix-store.json"),
            br#"{"version":1,"account_id":"invalid","store_id":"protected"}"#,
        )
        .expect("write corrupt locator");

        assert_eq!(
            persistence
                .remove_local_store("synthetic-missing-account".into())
                .await,
            Err(SessionPersistenceError::Corrupt),
        );
        assert!(protected_path.exists());
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn retains_the_locator_after_partial_failure_and_retries_safely() {
        use std::os::unix::fs::PermissionsExt as _;

        let directory = TempDir::new().expect("create isolated app data");
        let persistence = NativeSessionPersistence::new(
            directory.path().into(),
            Arc::new(MemorySecretStore::default()),
        );
        let record = SessionRecord::for_account(
            "https://matrix.example.org".into(),
            session("@alice:example.org", "ALICEDEVICE"),
            None,
        )
        .expect("create account record");
        let retained_path = persistence
            .store_path(&record)
            .expect("valid retained path");
        fs::create_dir_all(&retained_path).expect("create retained store");
        persistence
            .retain_store(&record)
            .await
            .expect("retain validated locator");
        let locator_parent = directory.path().join("retained-matrix-stores");
        fs::set_permissions(&locator_parent, fs::Permissions::from_mode(0o555))
            .expect("make locator parent read-only");

        let first = persistence
            .remove_local_store(record.account_id().into())
            .await;
        fs::set_permissions(locator_parent, fs::Permissions::from_mode(0o755))
            .expect("restore locator parent permissions");

        assert_eq!(first, Err(SessionPersistenceError::Unavailable));
        assert!(!retained_path.exists(), "store deletion completed first");
        assert!(!persistence.retained_accounts().await.unwrap().is_empty());
        persistence
            .remove_local_store(record.account_id().into())
            .await
            .expect("retry removes the remaining locator");
        assert!(persistence.retained_accounts().await.unwrap().is_empty());
    }

    struct UnavailableSecretStore;

    impl NativeSessionSecretStore for UnavailableSecretStore {
        fn load(&self, _: &str) -> Result<Option<Vec<u8>>, SessionPersistenceError> {
            Err(SessionPersistenceError::Unavailable)
        }

        fn save(&self, _: &str, _: &[u8]) -> Result<(), SessionPersistenceError> {
            Err(SessionPersistenceError::Unavailable)
        }

        fn remove(&self, _: &str) -> Result<(), SessionPersistenceError> {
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
