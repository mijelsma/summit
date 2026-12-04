use std::ops::Range;

#[derive(Clone, Copy)]
pub(super) enum ComposerFormat {
    Bold,
    Italic,
    Strike,
    Link,
    Bullets,
    Numbered,
    Quote,
    Code,
    CodeBlock,
}

pub(super) struct FormatEdit {
    pub(super) range: Range<usize>,
    pub(super) text: String,
    pub(super) selection: Range<usize>,
}

impl FormatEdit {
    fn new(range: Range<usize>, text: String, selection: Range<usize>) -> Self {
        let start = range.start;
        Self {
            range,
            text,
            selection: start + selection.start..start + selection.end,
        }
    }

    fn selected(range: Range<usize>, text: String) -> Self {
        let length = text.len();
        Self::new(range, text, 0..length)
    }
}

impl ComposerFormat {
    pub(super) fn edit(self, source: &str, selection: Range<usize>) -> FormatEdit {
        match self {
            Self::Bold => emphasis(source, selection, "**"),
            Self::Italic => emphasis(source, selection, "_"),
            Self::Strike => emphasis(source, selection, "~~"),
            Self::Link => link(source, selection),
            Self::Code => inline_code(source, selection),
            Self::CodeBlock => code_block(source, selection),
            Self::Bullets | Self::Numbered | Self::Quote => self.block_lines(source, selection),
        }
    }

    fn block_lines(self, source: &str, selection: Range<usize>) -> FormatEdit {
        let range = touched_lines(source, &selection);
        let lines = &source[range.clone()];
        let mut contents = lines.split('\n').filter(|line| !line.trim().is_empty());
        let remove = contents
            .next()
            .is_some_and(|line| self.prefix(line).is_some())
            && contents.all(|line| self.prefix(line).is_some());
        let mut item = 0;
        let mut text = String::new();
        for (index, line) in lines.split('\n').enumerate() {
            if index != 0 {
                text.push('\n');
            }
            if line.trim().is_empty() && !selection.is_empty() {
                text.push_str(line);
                continue;
            }
            if let Some(prefix) = self.prefix(line) {
                if remove {
                    text.push_str(&line[prefix..]);
                } else {
                    item += 1;
                    text.push_str(line);
                }
            } else {
                item += 1;
                match self {
                    Self::Bullets => text.push_str("- "),
                    Self::Quote => text.push_str("> "),
                    Self::Numbered => text.push_str(&format!("{item}. ")),
                    _ => unreachable!("only line-prefix formats call this helper"),
                }
                text.push_str(line);
            }
        }
        if selection.is_empty() {
            // These edits only add or remove a prefix on the caret's line.
            let caret = (selection.start - range.start)
                .saturating_add(text.len())
                .saturating_sub(lines.len());
            FormatEdit::new(range, text, caret..caret)
        } else {
            FormatEdit::selected(range, text)
        }
    }

    fn prefix(self, line: &str) -> Option<usize> {
        match self {
            Self::Bullets => ["- ", "* ", "+ "]
                .into_iter()
                .find(|prefix| line.starts_with(prefix))
                .map(str::len),
            Self::Quote => line.starts_with("> ").then_some(2),
            Self::Numbered => {
                let digits = line.bytes().take_while(u8::is_ascii_digit).count();
                (digits > 0 && digits <= 9 && line[digits..].starts_with(". "))
                    .then_some(digits + 2)
            }
            _ => None,
        }
    }
}

fn emphasis(source: &str, range: Range<usize>, marker: &str) -> FormatEdit {
    let selected = &source[range.clone()];
    if selected.is_empty() {
        if source[range.start..].starts_with(marker) && source[..range.start].ends_with(marker) {
            let surrounding = range.start - marker.len()..range.end + marker.len();
            return FormatEdit::selected(surrounding, String::new());
        }
        return surround(range, selected, marker, marker);
    }

    // Whitespace next to an emphasis delimiter prevents it from opening or
    // closing. Leave boundaries and empty lines outside the markers.
    let start = range.start + selected.len() - selected.trim_start().len();
    let end = range.start + selected.trim_end().len();
    if start >= end {
        return surround(range.start..range.start, "", marker, marker);
    }
    let range = start..end;
    let selected = &source[range.clone()];
    if !selected.contains('\n') {
        if let Some(inner) = unwrap_emphasis(selected, marker) {
            return FormatEdit::selected(range, inner.to_owned());
        }
        if source[..start].ends_with(marker) && source[end..].starts_with(marker) {
            return FormatEdit::selected(
                start - marker.len()..end + marker.len(),
                selected.to_owned(),
            );
        }
        return surround(range, selected, marker, marker);
    }

    let remove = selected
        .split('\n')
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .all(|line| unwrap_emphasis(line, marker).is_some());
    let mut formatted = String::new();
    for (index, line) in selected.split('\n').enumerate() {
        if index != 0 {
            formatted.push('\n');
        }
        let inner = line.trim();
        if inner.is_empty() {
            formatted.push_str(line);
        } else {
            let leading_len = line.len() - line.trim_start().len();
            formatted.push_str(&line[..leading_len]);
            match unwrap_emphasis(inner, marker) {
                Some(unwrapped) if remove => formatted.push_str(unwrapped),
                Some(_) => formatted.push_str(inner),
                None => {
                    formatted.push_str(marker);
                    formatted.push_str(inner);
                    formatted.push_str(marker);
                }
            }
            formatted.push_str(&line[leading_len + inner.len()..]);
        }
    }
    FormatEdit::selected(range, formatted)
}

fn unwrap_emphasis<'a>(line: &'a str, marker: &str) -> Option<&'a str> {
    line.strip_prefix(marker)?.strip_suffix(marker)
}

fn link(source: &str, range: Range<usize>) -> FormatEdit {
    let label = &source[range.clone()];
    let mut text = String::from("[");
    for ch in label.chars() {
        match ch {
            '[' | ']' | '\\' => {
                text.push('\\');
                text.push(ch);
            }
            '\n' => text.push(' '),
            _ => text.push(ch),
        }
    }
    text.push_str("](");
    let caret = if label.is_empty() { 1 } else { text.len() };
    text.push(')');
    FormatEdit::new(range, text, caret..caret)
}

fn inline_code(source: &str, range: Range<usize>) -> FormatEdit {
    let selected = &source[range.clone()];
    if selected.is_empty()
        && source[..range.start].ends_with('`')
        && source[range.end..].starts_with('`')
    {
        return FormatEdit::selected(range.start - 1..range.end + 1, String::new());
    }
    let delimiter = "`".repeat(longest_backticks(selected) + 1);
    let padded = selected.starts_with(['`', ' ']) || selected.ends_with(['`', ' ']);
    if padded {
        surround(
            range,
            selected,
            &format!("{delimiter} "),
            &format!(" {delimiter}"),
        )
    } else {
        surround(range, selected, &delimiter, &delimiter)
    }
}

fn code_block(source: &str, selection: Range<usize>) -> FormatEdit {
    // Insert at line boundaries; a fence in the middle of prose is inline
    // backticks, not a code block. When there's no selection, wrap the line.
    let range = touched_lines(source, &selection);
    let selected = &source[range.clone()];
    let fence = "`".repeat(3.max(longest_backticks(selected) + 1));
    let mut edit = surround(
        range.clone(),
        selected,
        &format!("{fence}\n"),
        &format!("\n{fence}"),
    );
    if selection.is_empty() {
        let caret = edit.selection.start + selection.start - range.start;
        edit.selection = caret..caret;
    }
    edit
}

fn surround(range: Range<usize>, selected: &str, open: &str, close: &str) -> FormatEdit {
    FormatEdit::new(
        range,
        format!("{open}{selected}{close}"),
        open.len()..open.len() + selected.len(),
    )
}

fn touched_lines(source: &str, selection: &Range<usize>) -> Range<usize> {
    let start = source[..selection.start].rfind('\n').map_or(0, |i| i + 1);
    let end = if !selection.is_empty() && source[..selection.end].ends_with('\n') {
        // A selection ending at column zero doesn't include that next line.
        selection.end - 1
    } else {
        source[selection.end..]
            .find('\n')
            .map_or(source.len(), |i| selection.end + i)
    };
    start..end
}

fn longest_backticks(text: &str) -> usize {
    let mut run = 0;
    let mut longest = 0;
    for byte in text.bytes() {
        if byte == b'`' {
            run += 1;
            longest = longest.max(run);
        } else {
            run = 0;
        }
    }
    longest
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apply(format: ComposerFormat, source: &str, range: Range<usize>) -> (String, Range<usize>) {
        let edit = format.edit(source, range);
        let mut result = source.to_owned();
        result.replace_range(edit.range, &edit.text);
        (result, edit.selection)
    }

    #[test]
    fn wraps_unicode_selection_and_puts_the_caret_inside_empty_markers() {
        let source = "Hi 👩‍💻 test";
        let range = 3..3 + "👩‍💻".len();
        let (bold, selected) = apply(ComposerFormat::Bold, source, range.clone());
        assert_eq!(bold, "Hi **👩‍💻** test");
        assert_eq!(&bold[selected.clone()], "👩‍💻");
        assert_eq!(
            apply(ComposerFormat::Bold, &bold, selected),
            (source.into(), range)
        );
        assert_eq!(
            apply(ComposerFormat::Italic, "hi ", 3..3),
            ("hi __".into(), 4..4)
        );
        assert_eq!(
            apply(ComposerFormat::Italic, "hi __", 4..4),
            ("hi ".into(), 3..3)
        );
    }

    #[test]
    fn emphasis_preserves_outer_whitespace_and_empty_lines() {
        let input = "  alpha \n\n  beta  ";
        let (output, selection) = apply(ComposerFormat::Strike, input, 0..input.len());
        assert_eq!(output, "  ~~alpha~~ \n\n  ~~beta~~  ");
        assert_eq!(apply(ComposerFormat::Strike, &output, selection).0, input);
    }

    #[test]
    fn block_prefixes_cover_touched_lines_without_changing_the_following_line() {
        let (numbered, range) = apply(ComposerFormat::Numbered, "one\ntwo\nthree", 1..8);
        assert_eq!(numbered, "1. one\n2. two\nthree");
        let (plain, _) = apply(ComposerFormat::Numbered, &numbered, range);
        assert_eq!(plain, "one\ntwo\nthree");
        assert_eq!(
            apply(ComposerFormat::Quote, "alpha", 1..1),
            ("> alpha".into(), 3..3)
        );
        assert_eq!(
            apply(ComposerFormat::Bullets, "", 0..0),
            ("- ".into(), 2..2)
        );
    }

    #[test]
    fn links_escape_the_label_and_put_the_caret_in_the_destination() {
        let (text, range) = apply(ComposerFormat::Link, "Hi [name]", 3..9);
        assert_eq!(text, "Hi [\\[name\\]]()");
        assert_eq!(&text[range.start - 1..range.start + 1], "()");
        assert_eq!(apply(ComposerFormat::Link, "", 0..0), ("[]()".into(), 1..1));
    }

    #[test]
    fn code_delimiters_are_longer_than_embedded_backticks() {
        let (span, _) = apply(ComposerFormat::Code, "`hello`", 0..7);
        assert_eq!(span, "`` `hello` ``");
        let (block, selection) = apply(ComposerFormat::CodeBlock, "say ```hello\nafter", 4..12);
        assert_eq!(block, "````\nsay ```hello\n````\nafter");
        assert_eq!(&block[selection], "say ```hello");
        let (empty, caret) = apply(ComposerFormat::CodeBlock, "", 0..0);
        assert_eq!(empty, "```\n\n```");
        assert_eq!(caret, 4..4);
    }
}
