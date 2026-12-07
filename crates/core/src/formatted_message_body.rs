use std::sync::LazyLock;

use ruma_html::{
    ElementAttributesSchemes, Html, ListBehavior, NodeRef, PropertiesNames, SanitizerConfig,
};

use crate::message_excerpt::message_excerpt;

static SANITIZER: LazyLock<SanitizerConfig> = LazyLock::new(|| {
    SanitizerConfig::strict()
        .allow_elements(
            [
                "a",
                "b",
                "blockquote",
                "br",
                "code",
                "del",
                "div",
                "em",
                "h1",
                "h2",
                "h3",
                "h4",
                "h5",
                "h6",
                "hr",
                "i",
                "li",
                "ol",
                "p",
                "pre",
                "s",
                "strong",
                "table",
                "tbody",
                "td",
                "th",
                "thead",
                "tr",
                "u",
                "ul",
            ],
            ListBehavior::Override,
        )
        .remove_elements([
            "audio", "embed", "form", "iframe", "img", "input", "link", "math", "meta", "object",
            "script", "source", "style", "svg", "video",
        ])
        .remove_reply_fallback()
        .allow_attributes(
            [
                PropertiesNames {
                    parent: "a",
                    properties: &["href"],
                },
                PropertiesNames {
                    parent: "code",
                    properties: &["class"],
                },
                PropertiesNames {
                    parent: "ol",
                    properties: &["start"],
                },
            ],
            ListBehavior::Override,
        )
        .allow_schemes(
            [ElementAttributesSchemes {
                element: "a",
                attr_schemes: &[PropertiesNames {
                    parent: "href",
                    properties: &["https", "http"],
                }],
            }],
            ListBehavior::Override,
        )
});

/// Matrix formatted text restricted to the application's supported markup.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FormattedMessageBody {
    html: String,
    text: String,
    line_list_depths: Vec<usize>,
    links: Vec<String>,
    excerpt: Option<String>,
    code_line_count: usize,
    block_count: usize,
    list_item_gaps: usize,
    code_block_count: usize,
}

impl FormattedMessageBody {
    pub fn from_html(html: &str) -> Option<Self> {
        let parsed = Html::parse(html);
        parsed.sanitize_with(&SANITIZER);
        let mut layout = MarkupLayout::default();
        for node in parsed.children() {
            layout.visit(node, false, 0);
        }
        let visible = layout.text.trim();
        if visible.is_empty() && layout.code.trim().is_empty() {
            return None;
        }
        let excerpt = message_excerpt(if visible.is_empty() {
            &layout.code
        } else {
            visible
        });
        layout.finish_line(false);
        Some(Self {
            html: parsed.to_string(),
            text: layout.text,
            line_list_depths: layout.line_list_depths,
            links: layout.links,
            excerpt,
            code_line_count: layout.code.lines().count(),
            block_count: layout.block_count,
            list_item_gaps: layout.list_item_gaps,
            code_block_count: layout.code_block_count,
        })
    }

    pub fn html(&self) -> &str {
        &self.html
    }

    /// Visible HTML text and its list nesting before visual line wrapping.
    pub fn text_lines(&self) -> impl Iterator<Item = (&str, usize)> {
        self.text.lines().zip(self.line_list_depths.iter().copied())
    }

    pub fn links(&self) -> &[String] {
        &self.links
    }

    pub(crate) fn excerpt(&self) -> Option<&str> {
        self.excerpt.as_deref()
    }

    pub fn code_line_count(&self) -> usize {
        self.code_line_count
    }

    pub fn block_count(&self) -> usize {
        self.block_count
    }

    pub fn list_item_gaps(&self) -> usize {
        self.list_item_gaps
    }

    pub fn code_block_count(&self) -> usize {
        self.code_block_count
    }
}

pub fn is_message_link(url: &str) -> bool {
    url::Url::parse(url).is_ok_and(|url| {
        matches!(url.scheme(), "http" | "https")
            && url.has_host()
            && url.username().is_empty()
            && url.password().is_none()
    })
}

#[derive(Default)]
struct MarkupLayout {
    text: String,
    line_list_depths: Vec<usize>,
    list_depth: usize,
    code: String,
    links: Vec<String>,
    block_count: usize,
    list_item_gaps: usize,
    code_block_count: usize,
}

impl MarkupLayout {
    fn visit(&mut self, node: NodeRef, in_code: bool, list_depth: usize) {
        if let Some(text) = node.as_text() {
            let text = text.borrow();
            if in_code {
                self.code.push_str(&text);
            } else {
                // HTML source indentation is collapsed by the rich-text renderer.
                // Only block boundaries and <br> introduce visible line breaks.
                for character in text.chars() {
                    if matches!(character, ' ' | '\t' | '\r' | '\n' | '\x0c') {
                        if !self.text.is_empty() && !self.text.ends_with([' ', '\n']) {
                            self.text.push(' ');
                        }
                    } else {
                        if self.text.is_empty() || self.text.ends_with('\n') {
                            self.list_depth = list_depth;
                        }
                        self.text.push(character);
                    }
                }
            }
            return;
        }
        let Some(element) = node.as_element() else {
            return;
        };
        let tag = element.name.local.as_ref();
        let in_code = in_code || tag == "pre";
        self.code_block_count += usize::from(tag == "pre");
        if tag == "a" {
            element.attrs.borrow_mut().retain(|attribute| {
                if attribute.name.local.as_ref() != "href" {
                    return true;
                }
                let url = attribute.value.as_ref();
                if !is_message_link(url) {
                    return false;
                }
                if !in_code && !self.links.iter().any(|link| link == url) {
                    self.links.push(url.to_owned());
                }
                true
            });
        }
        let is_block = matches!(
            tag,
            "blockquote"
                | "div"
                | "h1"
                | "h2"
                | "h3"
                | "h4"
                | "h5"
                | "h6"
                | "hr"
                | "li"
                | "ol"
                | "p"
                | "pre"
                | "tr"
                | "ul"
        );
        let list = matches!(tag, "ul" | "ol");
        if tag == "br" {
            self.line_break(in_code);
        } else if is_block {
            // A list is one block. Its items use the smaller list-item gap.
            self.block_count += usize::from(list_depth == 0);
            self.finish_line(in_code);
        }
        let mut list_items = 0usize;
        for child in node.children() {
            if list
                && child
                    .as_element()
                    .is_some_and(|element| element.name.local.as_ref() == "li")
            {
                list_items += 1;
            }
            self.visit(child, in_code, list_depth + usize::from(list));
        }
        self.list_item_gaps += list_items.saturating_sub(1);
        if is_block {
            self.finish_line(in_code);
        }
    }

    fn visible(&mut self, in_code: bool) -> &mut String {
        if in_code {
            &mut self.code
        } else {
            &mut self.text
        }
    }

    fn line_break(&mut self, in_code: bool) {
        if !in_code {
            self.line_list_depths.push(self.list_depth);
            self.list_depth = 0;
        }
        self.visible(in_code).push('\n');
    }

    fn finish_line(&mut self, in_code: bool) {
        let visible = self.visible(in_code);
        if !in_code && visible.ends_with(' ') {
            visible.pop();
        }
        if !visible.is_empty() && !visible.ends_with('\n') {
            self.line_break(in_code);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_supported_markup_and_discards_active_content_and_unsafe_links() {
        let formatted = FormattedMessageBody::from_html(
            r#"<mx-reply>Quoted fallback</mx-reply>
            <p onclick="unused">This is <strong>bold</strong>.
            <a href="https://example.org/docs" target="_self">documentation</a>
            <a href="java&#115;cript:ignored">unsafe link text</a>
            <a href="//example.org/relative">relative link text</a>
            <a href="https://user@example.org/path">embedded user</a>
            <img src="https://example.org/tracker"><script>ignored script</script>
            <video><source src="https://example.org/media"></video></p>
            <pre><code class="language-rust">let answer = 42;</code></pre>"#,
        )
        .expect("formatted message with visible content");
        let html = formatted.html();
        assert_eq!(formatted.links(), ["https://example.org/docs"]);
        assert!(html.contains("<strong>bold</strong>"));
        assert!(html.contains(r#"<a href="https://example.org/docs">documentation</a>"#));
        assert!(html.contains("unsafe link text"));
        assert!(html.contains("relative link text"));
        assert!(html.contains("embedded user"));
        assert!(html.contains(r#"<pre><code class="language-rust">let answer = 42;</code></pre>"#));
        for removed in [
            "mx-reply",
            "Quoted fallback",
            "onclick",
            "target=",
            "javascript:",
            "//example.org/relative",
            "user@example.org",
            "<img",
            "tracker",
            "ignored script",
            "<video",
            "<source",
        ] {
            assert!(!html.contains(removed), "{removed}");
        }
    }

    #[test]
    fn external_links_require_an_absolute_web_address() {
        for url in ["https://example.org/guide", "http://example.org/guide"] {
            assert!(is_message_link(url));
        }
        for url in [
            "/local",
            "//example.org",
            "file:///tmp/report",
            "data:text/html,test",
            "https://user:password@example.org",
            "javascript:ignored",
        ] {
            assert!(!is_message_link(url), "{url}");
        }
    }

    #[test]
    fn erased_markup_falls_back_to_the_plain_message() {
        assert!(
            FormattedMessageBody::from_html(
                r#"<p><img src="https://example.org/tracker"></p><script>hidden</script>"#
            )
            .is_none()
        );
    }

    #[test]
    fn measures_list_content_independently_of_html_indentation_and_wrappers() {
        let compact = FormattedMessageBody::from_html(
            "<ul><li>One <b>two</b><ul><li>Inner</li><li>item</li></ul></li><li>Next<br><br>line</li></ul><p>After</p>",
        )
        .unwrap();
        let indented = FormattedMessageBody::from_html(
            "<ul>\n  <li><p>One\n   <b>two</b></p>\n    <ul>\n      <li><p>Inner</p></li>\n      <li>item</li>\n    </ul>\n  </li>\n  <li><p>Next<br><br>line</p></li>\n</ul>\n<p>After</p>",
        )
        .unwrap();
        for formatted in [compact, indented] {
            assert_eq!(
                formatted.text_lines().collect::<Vec<_>>(),
                [
                    ("One two", 1),
                    ("Inner", 2),
                    ("item", 2),
                    ("Next", 1),
                    ("", 0),
                    ("line", 1),
                    ("After", 0)
                ]
            );
            assert_eq!(formatted.block_count(), 2);
            assert_eq!(formatted.list_item_gaps(), 2);
        }
    }

    #[test]
    fn records_visible_lines_for_paragraphs_and_code() {
        let formatted = FormattedMessageBody::from_html(
            "<p>Fix <code>this</code><br>today.</p><pre><code>one\ntwo</code></pre>",
        )
        .expect("formatted message");
        assert_eq!(
            formatted.text_lines().collect::<Vec<_>>(),
            [("Fix this", 0), ("today.", 0)]
        );
        assert_eq!(formatted.code_line_count(), 2);
        assert_eq!(formatted.block_count(), 2);
        assert_eq!(formatted.code_block_count(), 1);
    }
}
