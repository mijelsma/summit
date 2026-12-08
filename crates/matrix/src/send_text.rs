use std::borrow::Cow;

use matrix_sdk::{
    Client, Room,
    room::reply::{EnforceThread, Reply, ReplyError},
    ruma::{
        EventId, MilliSecondsSinceUnixEpoch, UserId,
        events::{
            Mentions,
            relation::Thread,
            room::{
                member::MembershipState,
                message::{
                    AddMentions, FormattedBody, Relation, RoomMessageEventContent,
                    RoomMessageEventContentWithoutRelation,
                },
            },
        },
    },
};
use matrix_workspace_core::{
    AuthenticatedAccount, FormattedMessageBody, MentionTarget, Message, MessageMention,
    OutgoingText, SendTextError,
};

use crate::{
    message_authors::apply_message_author, room_directory::joined_room,
    room_history::message_timestamp, room_mention_targets::can_mention_room,
};

pub(crate) async fn send_text(
    client: Client,
    account: &AuthenticatedAccount,
    request: OutgoingText,
) -> Result<Message, SendTextError> {
    let room = joined_room(&client, request.room_id()).ok_or(SendTextError::RoomUnavailable)?;
    let (content, formatted) = outgoing_message_content(&room, request.body()).await;
    let thread_root = request.thread().map(|target| target.root_id.clone());
    let content = if let Some(thread) = request.thread() {
        let root = EventId::parse(&thread.root_id).map_err(|_| SendTextError::ReplyUnavailable)?;
        let latest =
            EventId::parse(&thread.latest_id).map_err(|_| SendTextError::ReplyUnavailable)?;
        content.with_relation(Some(Relation::Thread(Thread::plain(root, latest))))
    } else if let Some(target) = &request.draft().reply_to {
        let event_id = EventId::parse(target).map_err(|_| SendTextError::ReplyUnavailable)?;
        room.make_reply_event(
            content,
            Reply {
                event_id,
                enforce_thread: EnforceThread::Unthreaded,
                add_mentions: AddMentions::No,
            },
        )
        .await
        .map_err(|error| match error {
            ReplyError::Fetch(_) => SendTextError::RequestFailed,
            _ => SendTextError::ReplyUnavailable,
        })?
    } else {
        content.into()
    };
    let result = room
        .send(content)
        .with_transaction_id(request.transaction_id().into())
        .await
        .map_err(|error| {
            if error
                .as_client_api_error()
                .is_some_and(|response| response.status_code.as_u16() == 403)
            {
                SendTextError::PermissionDenied
            } else {
                SendTextError::RequestFailed
            }
        })?;
    let draft = request.into_draft();
    let mut message = Message::new(
        result.response.event_id.to_string(),
        account.user_id(),
        message_timestamp(MilliSecondsSinceUnixEpoch::now()),
        draft.text,
    )
    .with_formatted_body(formatted)
    .replying_to(draft.reply_to)
    .in_thread(thread_root);
    apply_message_author(&room, &mut message).await;
    Ok(message)
}

pub(crate) async fn outgoing_message_content(
    room: &Room,
    body: &str,
) -> (
    RoomMessageEventContentWithoutRelation,
    Option<FormattedMessageBody>,
) {
    let markdown = markdown_with_first_heading_space(body);
    let formatted = FormattedBody::markdown(&markdown)
        .and_then(|formatted| FormattedMessageBody::from_html(&formatted.body));
    let content = match &formatted {
        Some(formatted) => RoomMessageEventContent::text_html(body, formatted.html()),
        None => RoomMessageEventContent::text_plain(body),
    };
    let mut mentions = Mentions::new();
    let mut room_mention_requested = false;
    for mention in MessageMention::in_markdown(&markdown) {
        match mention.target {
            MentionTarget::Room(room_id) => {
                room_mention_requested |= room_id == room.room_id().as_str();
            }
            MentionTarget::User(user_id) => {
                let Ok(user) = UserId::parse(user_id) else {
                    continue;
                };
                if user.as_str() != room.own_user_id().as_str()
                    && !mentions.user_ids.contains(&user)
                    && room
                        .get_member_no_sync(&user)
                        .await
                        .ok()
                        .flatten()
                        .is_some_and(|member| member.membership() == &MembershipState::Join)
                {
                    mentions.user_ids.insert(user);
                }
            }
        }
    }
    mentions.room = room_mention_requested && can_mention_room(room).await;
    // An empty intentional-mentions object suppresses legacy matching against
    // ordinary text, including pasted Matrix IDs and code samples.
    (
        RoomMessageEventContentWithoutRelation::from(content).add_mentions(mentions),
        formatted,
    )
}

// Pasted headings can contain a non-breaking space after the marker.
// CommonMark needs an ASCII separator. Keep the Matrix plain body verbatim.
fn markdown_with_first_heading_space(body: &str) -> Cow<'_, str> {
    let after_marker = body.trim_start_matches('#');
    let marker_len = body.len() - after_marker.len();
    if (1..=6).contains(&marker_len)
        && let Some(title) = after_marker.strip_prefix(['\u{00a0}', '\u{202f}'])
    {
        return Cow::Owned(format!("{} {title}", &body[..marker_len]));
    }
    Cow::Borrowed(body)
}
