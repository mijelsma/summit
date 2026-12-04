use matrix_sdk::{
    Account, Client, Error,
    config::RequestConfig,
    media::{MediaFormat, MediaRequestParameters, MediaThumbnailSettings},
    ruma::{
        OwnedMxcUri,
        api::{client::profile::get_display_name, error::ErrorKind},
        events::room::MediaSource,
    },
};
use matrix_workspace_core::{
    DisplayNameEdit, PROFILE_PICTURE_EDGE, PROFILE_PICTURE_FILE_LIMIT, ProfileError,
    ProfilePicture, ProfilePictureEdit,
};

pub(crate) async fn load_display_name(client: Client) -> Result<Option<String>, ProfileError> {
    let user_id = client.user_id().ok_or(ProfileError::AccountUnavailable)?;
    // Synapse returns `displayname: null` for a cleared name. The dedicated
    // response accepts that shape, unlike the SDK's generic profile-field read.
    #[allow(deprecated)]
    let request = get_display_name::v3::Request::new(user_id.to_owned());
    let result = client
        .send(request)
        .with_request_config(RequestConfig::short_retry().force_auth())
        .await
        .map_err(Error::from);
    match result {
        Ok(profile) => Ok(profile
            .displayname
            .as_deref()
            .and_then(DisplayNameEdit::existing_name)),
        Err(error) if status_code(&error) == Some(404) => Ok(None),
        Err(error) => Err(profile_error(error)),
    }
}

pub(crate) async fn save_display_name(
    client: Client,
    update: DisplayNameEdit,
) -> Result<(), ProfileError> {
    let account = client.account();
    set_display_name(&account, update.value())
        .await
        .map_err(profile_error)
}

pub(crate) async fn load_profile_picture(client: Client) -> Result<ProfilePicture, ProfileError> {
    let url = match client.account().get_avatar_url().await {
        Ok(url) => url,
        Err(error) if status_code(&error) == Some(404) => None,
        Err(error) => return Err(profile_error(error)),
    };
    let Some(uri) = url.filter(|uri| !uri.as_str().is_empty()) else {
        return Ok(ProfilePicture::Unset);
    };
    Ok(download_profile_thumbnail(&client, uri).await)
}

pub(crate) async fn download_profile_thumbnail(
    client: &Client,
    uri: OwnedMxcUri,
) -> ProfilePicture {
    if !uri.is_valid() {
        return ProfilePicture::PreviewUnavailable;
    }
    let edge = PROFILE_PICTURE_EDGE.into();
    let request = MediaRequestParameters {
        source: MediaSource::Plain(uri),
        format: MediaFormat::Thumbnail(MediaThumbnailSettings::new(edge, edge)),
    };
    // Account media comes through the Matrix SDK's MXC path, even when the
    // profile picture originated with the identity provider.
    match client.media().get_media_content(&request, false).await {
        Ok(bytes) if bytes.len() <= PROFILE_PICTURE_FILE_LIMIT => ProfilePicture::Thumbnail(bytes),
        _ => ProfilePicture::PreviewUnavailable,
    }
}

pub(crate) async fn save_profile_picture(
    client: Client,
    edit: ProfilePictureEdit,
) -> Result<(), ProfileError> {
    let account = client.account();
    match edit {
        ProfilePictureEdit::Clear => account.set_avatar_url(None).await.map_err(profile_error),
        ProfilePictureEdit::ReplacePng(bytes) => {
            if bytes.len() > PROFILE_PICTURE_FILE_LIMIT || !bytes.starts_with(b"\x89PNG\r\n\x1a\n")
            {
                return Err(ProfileError::RequestFailed);
            }
            account
                .upload_avatar(&mime_guess::mime::IMAGE_PNG, bytes)
                .await
                .map(|_| ())
                .map_err(profile_error)
        }
    }
}

async fn set_display_name(account: &Account, name: Option<&str>) -> Result<(), Error> {
    let result = account.set_display_name(name).await;
    if name.is_none()
        && result.as_ref().is_err_and(|error| {
            matches!(
                error
                    .as_client_api_error()
                    .and_then(|http| http.error_kind()),
                Some(ErrorKind::BadJson | ErrorKind::MissingParam)
            )
        })
    {
        // Older homeservers can require a string on the legacy endpoint even
        // when the user explicitly requested to clear the field.
        return account.set_display_name(Some("")).await;
    }
    result
}

fn status_code(error: &Error) -> Option<u16> {
    error
        .as_client_api_error()
        .map(|http| http.status_code.as_u16())
}

fn profile_error(error: Error) -> ProfileError {
    match status_code(&error) {
        Some(401) => ProfileError::AccountUnavailable,
        Some(403) => ProfileError::PermissionDenied,
        _ => ProfileError::RequestFailed,
    }
}
