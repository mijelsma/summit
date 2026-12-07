use std::ops::Range;

use crate::is_message_link;

/// Byte ranges of safe HTTP(S) links in a plain-text message.
pub fn plain_web_links(text: &str) -> impl Iterator<Item = Range<usize>> + '_ {
    let separator = |ch: char| ch.is_whitespace() || matches!(ch, '<' | '>' | '"' | '“' | '”');
    text.split_inclusive(separator)
        .scan(0, move |offset, token| {
            let start = *offset;
            *offset += token.len();
            Some((start, token.trim_end_matches(separator)))
        })
        .filter_map(|(start, token)| {
            let candidate = token.trim_start_matches(['(', '[', '{', '\'', '‘']);
            let link = trim_sentence_end(candidate);
            let (scheme, _) = link.split_once("://")?;
            if !(scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https"))
                || !is_message_link(link)
            {
                return None;
            }
            let start = start + token.len() - candidate.len();
            Some(start..start + link.len())
        })
}

fn trim_sentence_end(link: &str) -> &str {
    let link = link.trim_end_matches(is_sentence_punctuation);
    if !link.ends_with([')', ']', '}']) {
        return link;
    }

    // Brackets can be part of the destination, for example in a Wikipedia
    // title or an IPv6 host. Strip only unmatched closing punctuation.
    let mut balance = [0_i32; 3];
    for ch in link.chars() {
        match ch {
            '(' => balance[0] += 1,
            ')' => balance[0] -= 1,
            '[' => balance[1] += 1,
            ']' => balance[1] -= 1,
            '{' => balance[2] += 1,
            '}' => balance[2] -= 1,
            _ => {}
        }
    }

    let mut end = link.len();
    for ch in link.chars().rev() {
        match ch {
            ')' if balance[0] < 0 => balance[0] += 1,
            ']' if balance[1] < 0 => balance[1] += 1,
            '}' if balance[2] < 0 => balance[2] += 1,
            ch if is_sentence_punctuation(ch) => {}
            _ => break,
        }
        end -= ch.len_utf8();
    }
    &link[..end]
}

fn is_sentence_punctuation(ch: char) -> bool {
    matches!(ch, '.' | ',' | ';' | '!' | '?' | ':' | '\'' | '’')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_destinations_and_leaves_wrapping_punctuation_in_the_message() {
        let body = concat!(
            "Lezen “HTTPS://example.test/a?x=1&y=2#part”, (https://example.test/Topic_(A)), ",
            "[http://[::1]:8008/one], https://example.test/repeated! ",
            "https://example.test/repeated. <https://example.test/angle>.",
        );
        let links: Vec<_> = plain_web_links(body).map(|range| &body[range]).collect();
        assert_eq!(
            links,
            [
                "HTTPS://example.test/a?x=1&y=2#part",
                "https://example.test/Topic_(A)",
                "http://[::1]:8008/one",
                "https://example.test/repeated",
                "https://example.test/repeated",
                "https://example.test/angle",
            ]
        );
    }

    #[test]
    fn skips_other_schemes_userinfo_and_invalid_hosts() {
        let body =
            "javascript:alert(1) ftp://example.test/file https://user@example.test/ http://[";
        assert!(plain_web_links(body).next().is_none());
    }
}
