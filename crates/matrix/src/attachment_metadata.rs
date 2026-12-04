use matrix_sdk::ruma::events::room::{MediaSource, message::MessageType};
use matrix_workspace_core::{AttachmentInfo, AttachmentKind};

pub(crate) fn read_attachment(msgtype: &MessageType) -> Option<(AttachmentInfo, &MediaSource)> {
    let (name, size, source) = match msgtype {
        MessageType::File(file) => (
            file.filename(),
            file.info.as_ref().and_then(|info| info.size),
            &file.source,
        ),
        MessageType::Image(image) => (
            image.filename(),
            image.info.as_ref().and_then(|info| info.size),
            &image.source,
        ),
        MessageType::Audio(audio) => (
            audio.filename(),
            audio.info.as_ref().and_then(|info| info.size),
            &audio.source,
        ),
        MessageType::Video(video) => (
            video.filename(),
            video.info.as_ref().and_then(|info| info.size),
            &video.source,
        ),
        _ => return None,
    };
    let file = AttachmentInfo::new(name, size.map(u64::from));
    let file = if matches!(msgtype, MessageType::Image(_)) {
        file.with_kind(AttachmentKind::Image)
    } else {
        file
    };
    Some((file, source))
}
