use std::collections::{HashMap, hash_map::Entry};

use matrix_sdk::{Room, room::RoomMember, ruma::UserId};
use matrix_workspace_core::{MemberAvatar, Message, RoomTimeline};

pub(crate) async fn cached_member_display_name(room: &Room, sender: &str) -> Option<String> {
    cached_member(room, sender)
        .await?
        .display_name()
        .map(str::to_owned)
}

pub(crate) async fn cached_member(room: &Room, sender: &str) -> Option<RoomMember> {
    let sender = UserId::parse(sender).ok()?;
    room.get_member_no_sync(&sender).await.ok()?
}

pub(crate) async fn apply_message_author(room: &Room, message: &mut Message) {
    let member = cached_member(room, &message.sender).await;
    apply_author(message, member.as_ref());
}

fn apply_author(message: &mut Message, member: Option<&RoomMember>) {
    message.set_display_name(member.and_then(|member| member.display_name()));
    message.set_author_avatar(member.and_then(member_avatar));
}

pub(crate) fn member_avatar(member: &RoomMember) -> Option<MemberAvatar> {
    let uri = member.avatar_url().filter(|uri| uri.is_valid())?;
    MemberAvatar::from_mxc(uri.as_str())
}

pub(crate) async fn apply_timeline_authors(room: &Room, timeline: &mut RoomTimeline) {
    let mut resolved = HashMap::new();
    // Messages and reactions can share authors. Resolve each member once from
    // the SDK store without requesting a member list or a profile from Matrix.
    for sender in timeline
        .messages
        .iter()
        .map(|message| &message.sender)
        .chain(timeline.reactions.iter().map(|reaction| &reaction.sender))
    {
        if let Entry::Vacant(entry) = resolved.entry(sender.clone()) {
            entry.insert(cached_member(room, sender).await);
        }
    }
    for message in &mut timeline.messages {
        apply_author(message, resolved[&message.sender].as_ref());
    }
    for reaction in &mut timeline.reactions {
        reaction.set_display_name(
            resolved[&reaction.sender]
                .as_ref()
                .and_then(|member| member.display_name()),
        );
    }
}
