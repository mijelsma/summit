pub(crate) fn is_visible_label_character(character: char) -> bool {
    !character.is_control()
        && !matches!(character, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

pub(crate) fn bounded_label(value: &str, max_characters: usize) -> Option<String> {
    let bounded: String = value
        .chars()
        .filter(|character| is_visible_label_character(*character))
        .take(max_characters)
        .collect();
    let trimmed = bounded.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_owned())
}

pub(crate) const MEMBER_LABEL_LIMIT: usize = 80;

pub(crate) fn user_local_name(user_id: &str) -> &str {
    user_id
        .strip_prefix('@')
        .and_then(|id| id.split_once(':'))
        .map_or(user_id, |(localpart, _)| localpart)
}

pub fn member_label(user_id: &str, display_name: Option<&str>) -> String {
    display_name
        .and_then(|name| bounded_label(name, MEMBER_LABEL_LIMIT))
        .unwrap_or_else(|| {
            bounded_label(user_local_name(user_id), MEMBER_LABEL_LIMIT)
                .unwrap_or_else(|| "Matrix member".into())
        })
}
