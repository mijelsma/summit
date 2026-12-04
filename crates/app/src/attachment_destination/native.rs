use std::{io::Write, path::PathBuf};

use directories::UserDirs;
use gpui_kit::{App, BackgroundExecutor};
use tempfile::NamedTempFile;

use super::{ChooseAttachmentDestination, SaveAttachmentFailed};

pub(crate) struct AttachmentDestination {
    path: PathBuf,
    background: BackgroundExecutor,
}

impl AttachmentDestination {
    pub(super) fn choose(name: &str, cx: &App) -> ChooseAttachmentDestination {
        let Some(user_dirs) = UserDirs::new() else {
            return Box::pin(async { Err(SaveAttachmentFailed) });
        };
        let initial_folder = user_dirs.download_dir().unwrap_or(user_dirs.home_dir());
        let prompt = cx.prompt_for_new_path(initial_folder, Some(name));
        let background = cx.background_executor().clone();
        Box::pin(async move {
            let path = prompt
                .await
                .map_err(|_| SaveAttachmentFailed)?
                .map_err(|_| SaveAttachmentFailed)?;
            Ok(path.map(|path| Self { path, background }))
        })
    }

    pub(crate) async fn save(self, data: Vec<u8>) -> Result<(), SaveAttachmentFailed> {
        self.background
            .spawn(async move {
                let folder = self.path.parent().ok_or(SaveAttachmentFailed)?;
                // Write privately in the target directory and replace only after
                // all bytes are written. A failed transfer leaves no partial file.
                let mut file = NamedTempFile::new_in(folder).map_err(|_| SaveAttachmentFailed)?;
                file.write_all(&data).map_err(|_| SaveAttachmentFailed)?;
                file.as_file()
                    .sync_all()
                    .map_err(|_| SaveAttachmentFailed)?;
                file.persist(&self.path).map_err(|_| SaveAttachmentFailed)?;
                Ok(())
            })
            .await
    }
}
