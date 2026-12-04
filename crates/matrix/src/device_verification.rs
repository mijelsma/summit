use std::{future::ready, pin::pin};

use futures_util::StreamExt as _;
use matrix_sdk::{
    Client,
    encryption::verification::{
        AcceptSettings, SasState, SasVerification, VerificationRequest, VerificationRequestState,
    },
    ruma::{
        DeviceId,
        events::key::verification::{
            ShortAuthenticationString, VerificationMethod, cancel::CancelCode,
        },
    },
};
use matrix_workspace_core::{
    AuthenticatedAccount, DeviceVerificationAttempt, DeviceVerificationDecision as Decision,
    DeviceVerificationError as Error, DeviceVerificationProgress as Progress, VerificationEmoji,
};

pub(crate) async fn start_device_verification(
    client: Client,
    account: AuthenticatedAccount,
    peer_device: String,
) -> Result<DeviceVerificationAttempt, Error> {
    let user_id = client.user_id().ok_or(Error::AccountUnavailable)?;
    let local_device = client.device_id().ok_or(Error::AccountUnavailable)?;
    let peer = <&DeviceId>::from(peer_device.as_str());
    if peer == local_device {
        return Err(Error::DeviceUnavailable);
    }
    let encryption = client.encryption();
    encryption
        .request_user_identity(user_id)
        .await
        .map_err(|_| Error::RequestFailed)?;
    let device = encryption
        .get_device(user_id, peer)
        .await
        .map_err(|_| Error::VerificationUnavailable)?
        .filter(|device| !device.is_deleted())
        .ok_or(Error::DeviceUnavailable)?;
    let request = device
        .request_verification_with_methods(vec![VerificationMethod::SasV1])
        .await
        .map_err(|_| Error::RequestFailed)?;
    Ok(DeviceVerificationAttempt {
        account,
        local_device: local_device.to_string(),
        peer_device,
        flow_id: request.flow_id().to_owned(),
    })
}

pub(crate) async fn device_verification_progress(
    client: Client,
    attempt: DeviceVerificationAttempt,
    previous: Option<Progress>,
) -> Result<Progress, Error> {
    let request = current_request(&client, &attempt).await?;
    let changes = request.changes();
    // The SDK stream starts with the next change. Subscribe before taking the
    // snapshot so a change between consecutive app reads cannot be missed.
    let mut changes = pin!(futures_util::stream::once(ready(request.state())).chain(changes));
    while let Some(state) = changes.next().await {
        let progress = match state {
            VerificationRequestState::Created { .. }
            | VerificationRequestState::Requested { .. } => Progress::WaitingForDevice,
            VerificationRequestState::Ready {
                their_methods,
                other_device_data,
                ..
            } => {
                if other_device_data.device_id().as_str() != attempt.peer_device {
                    return Err(Error::DeviceUnavailable);
                }
                if !their_methods.contains(&VerificationMethod::SasV1) {
                    return Err(Error::UnsupportedMethod);
                }
                // Initiators begin SAS after the other device has explicitly accepted.
                if request.we_started()
                    && let Some(sas) = request
                        .start_sas()
                        .await
                        .map_err(|_| Error::RequestFailed)?
                {
                    return wait_for_sas(sas, &attempt, previous).await;
                }
                Progress::WaitingForDevice
            }
            VerificationRequestState::Transitioned { verification } => {
                let sas = verification.sas().ok_or(Error::UnsupportedMethod)?;
                return wait_for_sas(sas, &attempt, previous).await;
            }
            VerificationRequestState::Done => Progress::Completed,
            VerificationRequestState::Cancelled(info) => cancelled(info.cancel_code()),
        };
        if previous.as_ref() != Some(&progress) || progress.is_terminal() {
            return Ok(progress);
        }
    }
    Err(Error::VerificationUnavailable)
}

pub(crate) async fn accept_device_verification(
    client: Client,
    attempt: DeviceVerificationAttempt,
) -> Result<DeviceVerificationAttempt, Error> {
    let request = current_request(&client, &attempt).await?;
    let VerificationRequestState::Requested {
        other_device_data,
        their_methods,
    } = request.state()
    else {
        return Err(Error::VerificationUnavailable);
    };
    if request.we_started() || other_device_data.device_id().as_str() != attempt.peer_device {
        return Err(Error::DeviceUnavailable);
    }
    if !their_methods.contains(&VerificationMethod::SasV1) {
        return Err(Error::UnsupportedMethod);
    }
    request
        .accept_with_methods(vec![VerificationMethod::SasV1])
        .await
        .map_err(|_| Error::RequestFailed)?;
    Ok(attempt)
}

async fn wait_for_sas(
    sas: SasVerification,
    attempt: &DeviceVerificationAttempt,
    previous: Option<Progress>,
) -> Result<Progress, Error> {
    verify_peer(&sas, attempt)?;
    if matches!(sas.state(), SasState::Started { .. }) {
        sas.accept_with_settings(AcceptSettings::with_allowed_methods(vec![
            ShortAuthenticationString::Emoji,
        ]))
        .await
        .map_err(|_| Error::RequestFailed)?;
    }
    let changes = sas.changes();
    let mut changes = pin!(futures_util::stream::once(ready(sas.state())).chain(changes));
    while let Some(state) = changes.next().await {
        let progress = match state {
            SasState::Created { .. } | SasState::Started { .. } | SasState::Accepted { .. } => {
                Progress::WaitingForDevice
            }
            SasState::KeysExchanged { .. } => {
                let emojis = sas.emoji().ok_or(Error::UnsupportedMethod)?;
                Progress::CompareEmoji(Box::new(emojis.map(|emoji| VerificationEmoji {
                    symbol: emoji.symbol,
                    description: emoji.description,
                })))
            }
            SasState::Confirmed => Progress::WaitingForConfirmation,
            SasState::Done { .. } => Progress::Completed,
            SasState::Cancelled(info) => cancelled(info.cancel_code()),
        };
        if previous.as_ref() != Some(&progress) || progress.is_terminal() {
            return Ok(progress);
        }
    }
    Err(Error::VerificationUnavailable)
}

pub(crate) async fn decide_device_verification(
    client: Client,
    attempt: DeviceVerificationAttempt,
    decision: Decision,
) -> Result<(), Error> {
    let request = current_request(&client, &attempt).await?;
    let matching = match decision {
        Decision::Cancel => return request.cancel().await.map_err(|_| Error::RequestFailed),
        Decision::Match => true,
        Decision::Mismatch => false,
    };
    let VerificationRequestState::Transitioned { verification } = request.state() else {
        return Err(Error::VerificationUnavailable);
    };
    let sas = verification.sas().ok_or(Error::UnsupportedMethod)?;
    verify_peer(&sas, &attempt)?;
    if !matches!(
        sas.state(),
        SasState::KeysExchanged {
            emojis: Some(_),
            ..
        }
    ) {
        return Err(Error::VerificationUnavailable);
    }
    if matching {
        sas.confirm().await
    } else {
        sas.mismatch().await
    }
    .map_err(|_| Error::RequestFailed)
}

async fn current_request(
    client: &Client,
    attempt: &DeviceVerificationAttempt,
) -> Result<VerificationRequest, Error> {
    let user = client.user_id().ok_or(Error::AccountUnavailable)?;
    if client.device_id().map(DeviceId::as_str) != Some(&attempt.local_device) {
        return Err(Error::AccountUnavailable);
    }
    let request = client
        .encryption()
        .get_verification_request(user, &attempt.flow_id)
        .await
        .ok_or(Error::VerificationUnavailable)?;
    if !request.is_self_verification() {
        return Err(Error::DeviceUnavailable);
    }
    Ok(request)
}

fn verify_peer(sas: &SasVerification, attempt: &DeviceVerificationAttempt) -> Result<(), Error> {
    if sas.is_self_verification() && sas.other_device().device_id().as_str() == attempt.peer_device
    {
        Ok(())
    } else {
        Err(Error::DeviceUnavailable)
    }
}

fn cancelled(code: &CancelCode) -> Progress {
    if code == &CancelCode::Timeout {
        Progress::Expired
    } else {
        Progress::Cancelled
    }
}
