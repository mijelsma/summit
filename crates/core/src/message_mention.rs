use std::ops::Range;

use percent_encoding::percent_decode_str;
use pulldown_cmark::{Event, LinkType, Options, Parser, Tag, TagEnd};

use crate::{MentionTarget, RoomParticipant};

const MATRIX_LINK: &str = "https://matrix.to/#/";
// Match the extensions enabled by Ruma's Matrix Markdown renderer.
const MARKDOWN_OPTIONS: Options = Options::ENABLE_TABLES.union(Options::ENABLE_STRIKETHROUGH);

/// An explicit Matrix mention in the composer source. The Markdown text is
/// durable, while the editor may display its byte range as an inline mention.
#[derive(Debug, Eq, PartialEq)]
pub struct MessageMention {
    pub range: Range<usize>,
    pub target: MentionTarget,
    pub label: String,
}

impl MessageMention {
    pub fn user_markdown(participant: &RoomParticipant) -> String {
        Self::markdown(participant.label(), participant.user_id())
    }

    pub fn room_markdown(room_id: &str) -> String {
        Self::markdown("room", room_id)
    }

    fn markdown(label: &str, target: &str) -> String {
        let mut source = String::from("[@");
        for character in label.chars().map(|character| match character {
            '\u{2028}' | '\u{2029}' => ' ',
            character => character,
        }) {
            // Markdown punctuation in a Matrix display name is still literal text.
            if character.is_ascii_punctuation() {
                source.push('\\');
            }
            source.push(character);
        }
        source.push_str("](");
        source.push_str(MATRIX_LINK);
        source.extend(url::form_urlencoded::byte_serialize(target.as_bytes()));
        source.push(')');
        source
    }

    pub fn in_markdown(source: &str) -> Vec<Self> {
        let mut mentions = Vec::new();
        let mut candidate = None;
        let mut quoted = 0;
        // A selected mention has a visible @ label and an explicit Matrix link.
        // Plain IDs, auto-links, copied block quotes and code cannot alert anyone.
        for (event, range) in Parser::new_ext(source, MARKDOWN_OPTIONS).into_offset_iter() {
            match event {
                Event::Start(Tag::BlockQuote(_)) => quoted += 1,
                Event::End(TagEnd::BlockQuote(_)) => quoted -= 1,
                Event::Start(Tag::Link {
                    link_type: LinkType::Inline,
                    dest_url,
                    ..
                }) if quoted == 0 => {
                    candidate = decode_target(&dest_url).map(|target| Self {
                        target,
                        label: String::new(),
                        range,
                    });
                }
                Event::Text(text) => {
                    if let Some(mention) = &mut candidate {
                        mention.label.push_str(&text);
                    }
                }
                Event::End(TagEnd::Link) => {
                    if let Some(mention) = candidate.take()
                        && match &mention.target {
                            MentionTarget::User(_) => {
                                mention.label.starts_with('@') && mention.label.len() > 1
                            }
                            MentionTarget::Room(_) => mention.label == "@room",
                        }
                    {
                        mentions.push(mention);
                    }
                }
                _ => candidate = None,
            }
        }
        mentions
    }
}

fn decode_target(link: &str) -> Option<MentionTarget> {
    let encoded = link.strip_prefix(MATRIX_LINK)?;
    if encoded.contains(['/', '#', '?']) {
        return None;
    }
    let id = percent_decode_str(encoded).decode_utf8().ok()?;
    match id.as_bytes().first()? {
        b'@' => Some(MentionTarget::User(id.into_owned())),
        b'!' => Some(MentionTarget::Room(id.into_owned())),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn connects_safe_markdown_tokens_to_the_original_byte_range() {
        let member = RoomParticipant::new("@peer:example.org".into(), Some("Peer [review] <b> 😊"));
        let link = MessageMention::user_markdown(&member);
        let source = format!("🌿 Hello {link}!");
        let [mention] = MessageMention::in_markdown(&source).try_into().unwrap();
        assert_eq!(&source[mention.range], link);
        assert_eq!(mention.label, "@Peer [review] <b> 😊");
        assert_eq!(
            mention.target,
            MentionTarget::User("@peer:example.org".into())
        );
    }

    #[test]
    fn keeps_ordinary_text_links_quoted_and_code_examples_quiet() {
        let link = "[@Peer](https://matrix.to/#/@peer:example.org)";
        let source = format!(
            "@peer:example.org https://matrix.to/#/@peer:example.org\n\n> {link}\n\n`{link}`\n\n```text\n{link}\n```\n\n[reference](https://matrix.to/#/@peer:example.org)"
        );
        assert!(MessageMention::in_markdown(&source).is_empty());
    }

    #[test]
    fn accepts_the_explicit_room_target_only_with_the_room_mention_label() {
        let link = MessageMention::room_markdown("!verified:example.org");
        let source = format!("@room [#channel](https://matrix.to/#/!verified:example.org) {link}");
        let [mention] = MessageMention::in_markdown(&source).try_into().unwrap();
        assert_eq!(
            mention.target,
            MentionTarget::Room("!verified:example.org".into())
        );
        assert_eq!(&source[mention.range], link);
    }
}
