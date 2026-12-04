use std::{sync::Arc, time::Duration};

use futures_channel::mpsc::{self, Receiver, Sender};
use futures_util::lock::Mutex;
use matrix_sdk::{
    Client,
    encryption::verification::VerificationRequestState,
    event_handler::EventHandlerDropGuard,
    ruma::{
        MilliSecondsSinceUnixEpoch, UserId,
        events::key::verification::{
            VerificationMethod, cancel::ToDeviceKeyVerificationCancelEvent,
            ready::ToDeviceKeyVerificationReadyEvent, request::ToDeviceKeyVerificationRequestEvent,
        },
    },
};
use matrix_workspace_core::{
    AccountDevice, AuthenticatedAccount, DeviceVerification, DeviceVerificationAttempt,
    DeviceVerificationNotice, IncomingDeviceVerification,
};

type Notices = Arc<Mutex<Receiver<DeviceVerificationNotice>>>;

const REQUEST_LIFETIME_MILLIS: u64 = 10 * 60 * 1000;

pub(crate) struct VerificationInbox {
    notices: Notices,
    // Dropping the active session detaches every handler from the old SDK client.
    _handlers: [EventHandlerDropGuard; 3],
}

impl VerificationInbox {
    pub(crate) fn new(client: &Client) -> Self {
        let (sender, receiver) = mpsc::channel(16);
        let request_sender = sender.clone();
        let request = client.add_event_handler(
            move |event: ToDeviceKeyVerificationRequestEvent, client: Client| {
                let sender = request_sender.clone();
                async move { receive_request(event, client, sender).await }
            },
        );
        let cancel_sender = sender.clone();
        let cancel = client.add_event_handler(
            move |event: ToDeviceKeyVerificationCancelEvent, client: Client| {
                let sender = cancel_sender.clone();
                async move {
                    end_request(
                        &client,
                        &event.sender,
                        event.content.transaction_id.as_str(),
                        sender,
                    )
                    .await
                }
            },
        );
        let ready = client.add_event_handler(
            move |event: ToDeviceKeyVerificationReadyEvent, client: Client| {
                let sender = sender.clone();
                async move {
                    end_request(
                        &client,
                        &event.sender,
                        event.content.transaction_id.as_str(),
                        sender,
                    )
                    .await
                }
            },
        );
        Self {
            notices: Arc::new(Mutex::new(receiver)),
            _handlers: [request, cancel, ready]
                .map(|handler| client.event_handler_drop_guard(handler)),
        }
    }

    pub(crate) fn notices(&self) -> Notices {
        self.notices.clone()
    }
}

async fn receive_request(
    event: ToDeviceKeyVerificationRequestEvent,
    client: Client,
    mut notices: Sender<DeviceVerificationNotice>,
) {
    if client.user_id() != Some(&event.sender)
        || !event.content.methods.contains(&VerificationMethod::SasV1)
    {
        return;
    }
    let Some(local_device) = client.device_id() else {
        return;
    };
    if event.content.from_device == local_device {
        return;
    }
    let flow_id = event.content.transaction_id.as_str();
    let Some(request) = client
        .encryption()
        .get_verification_request(&event.sender, flow_id)
        .await
    else {
        return;
    };
    let VerificationRequestState::Requested {
        other_device_data, ..
    } = request.state()
    else {
        return;
    };
    if other_device_data.device_id() != &*event.content.from_device
        || other_device_data.is_deleted()
    {
        return;
    }
    let remaining_millis = u64::from(event.content.timestamp.0)
        .saturating_add(REQUEST_LIFETIME_MILLIS)
        .saturating_sub(u64::from(MilliSecondsSinceUnixEpoch::now().0))
        .min(REQUEST_LIFETIME_MILLIS);
    if remaining_millis == 0 {
        return;
    }
    let peer = event.content.from_device.as_str();
    let notice = DeviceVerificationNotice::Requested(Box::new(IncomingDeviceVerification {
        attempt: DeviceVerificationAttempt {
            account: AuthenticatedAccount::new(
                event.sender.to_string(),
                client.homeserver().to_string(),
            ),
            local_device: local_device.to_string(),
            peer_device: peer.to_owned(),
            flow_id: flow_id.to_owned(),
        },
        device: AccountDevice::new(
            peer,
            other_device_data.display_name(),
            false,
            DeviceVerification::Unverified,
            None,
        ),
        remaining: Duration::from_millis(remaining_millis),
    }));
    let _ = notices.try_send(notice);
}

async fn end_request(
    client: &Client,
    sender: &UserId,
    flow_id: &str,
    mut notices: Sender<DeviceVerificationNotice>,
) {
    if client.user_id() != Some(sender) {
        return;
    }
    if client
        .encryption()
        .get_verification_request(sender, flow_id)
        .await
        .is_some_and(|request| request.is_cancelled() || request.is_passive())
    {
        let _ = notices.try_send(DeviceVerificationNotice::Finished(flow_id.to_owned()));
    }
}
