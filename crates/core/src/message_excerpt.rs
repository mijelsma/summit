use crate::display_label::is_visible_label_character;

const EXCERPT_LIMIT: usize = 140;

/// One line of display text, with remote markup and controls kept out of the
/// quote surface. Formatting is resolved by the caller before this step.
pub(crate) fn message_excerpt(text: &str) -> Option<String> {
    let mut characters = text
        .split_whitespace()
        .filter_map(|word| {
            let mut visible = word
                .chars()
                .filter(|character| is_visible_label_character(*character))
                .peekable();
            visible.peek()?;
            Some(visible.chain(std::iter::once(' ')))
        })
        .flatten();
    let prefix = characters.by_ref().take(EXCERPT_LIMIT).collect::<String>();
    let trimmed = prefix.trim();
    if trimmed.is_empty() {
        return None;
    }
    let mut excerpt = trimmed.to_owned();
    if characters.any(|character| character != ' ') {
        excerpt.push('…');
    }
    Some(excerpt)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_whitespace_and_drops_invisible_controls() {
        assert_eq!(
            message_excerpt("  Synthetic\n preview\t\u{202e} across lines  ").as_deref(),
            Some("Synthetic preview across lines"),
        );
        assert!(message_excerpt(" \u{202e} ").is_none());
    }

    #[test]
    fn long_unicode_excerpt_is_bounded() {
        let text = "é".repeat(EXCERPT_LIMIT + 3);
        assert_eq!(
            message_excerpt(&text),
            Some(format!("{}…", "é".repeat(EXCERPT_LIMIT))),
        );
    }
}
