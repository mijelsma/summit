use matrix_sdk::ruma::{
    api::client::room::create_room::v3::{Request, RoomPreset},
    events::{InitialStateEvent, room::encryption::RoomEncryptionEventContent},
};

pub(crate) fn private_encrypted_room() -> Request {
    let mut request = Request::new();
    request.preset = Some(RoomPreset::PrivateChat);
    request.initial_state = vec![
        InitialStateEvent::with_empty_state_key(
            RoomEncryptionEventContent::with_recommended_defaults(),
        )
        .to_raw_any(),
    ];
    request
}
