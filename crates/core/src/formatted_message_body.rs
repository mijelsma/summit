use std::sync::{Arc, LazyLock};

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
    html: Arc<str>,
    links: Vec<String>,
    excerpt: Option<String>,
}

impl FormattedMessageBody {
    pub fn from_html(html: &str) -> Option<Self> {
        let parsed = Html::parse(html);
        parsed.sanitize_with(&SANITIZER);
        let mut layout = MarkupText::default();
        for node in parsed.children() {
            layout.visit(node, false);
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
        Some(Self {
            html: parsed.to_string().into(),
            links: layout.links,
            excerpt,
        })
    }

    pub fn html(&self) -> &str {
        &self.html
    }

    pub fn links(&self) -> &[String] {
        &self.links
    }

    pub(crate) fn excerpt(&self) -> Option<&str> {
        self.excerpt.as_deref()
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
struct MarkupText {
    text: String,
    code: String,
    links: Vec<String>,
}

impl MarkupText {
    fn visit(&mut self, node: NodeRef, in_code: bool) {
        if let Some(text) = node.as_text() {
            self.visible(in_code).push_str(&text.borrow());
            return;
        }
        let Some(element) = node.as_element() else {
            return;
        };
        let tag = element.name.local.as_ref();
        let in_code = in_code || tag == "pre";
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
        if tag == "br" || is_block {
            self.finish_line(in_code);
        }
        for child in node.children() {
            self.visit(child, in_code);
        }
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

    fn finish_line(&mut self, in_code: bool) {
        let visible = self.visible(in_code);
        if !visible.is_empty() && !visible.ends_with('\n') {
            visible.push('\n');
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
    fn separates_blocks_and_explicit_breaks_in_the_excerpt() {
        let formatted = FormattedMessageBody::from_html(
            "<h2>Notes</h2><ul><li>One <b>two</b></li><li>Next<br>line</li></ul><pre><code>not part of the text excerpt</code></pre>",
        )
        .unwrap();
        assert_eq!(formatted.excerpt(), Some("Notes One two Next line"));
    }
}
