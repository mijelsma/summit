use matrix_workspace_core::ATTACHMENT_BUFFER_LIMIT;

pub(super) struct CatalogueGif {
    pub(super) name: &'static str,
    pub(super) file_name: &'static str,
    pub(super) tags: &'static str,
    pub(super) bytes: &'static [u8],
}

impl CatalogueGif {
    pub(super) fn matches(&self, query: &str) -> bool {
        let name = self.name.to_lowercase();
        query.split_whitespace().all(|word| {
            let word = word.to_lowercase();
            name.contains(&word) || self.tags.contains(&word)
        })
    }

    pub(super) fn is_gif(&self) -> bool {
        self.bytes.len() <= ATTACHMENT_BUFFER_LIMIT
            && self.file_name.ends_with(".gif")
            && matches!(self.bytes.get(..6), Some(b"GIF87a" | b"GIF89a"))
    }
}

pub(super) const GIFS: &[CatalogueGif] = &[
    CatalogueGif {
        name: "Celebrate",
        file_name: "celebrate.gif",
        tags: "party congratulations confetti star cheers",
        bytes: include_bytes!("../../assets/gifs/celebrate.gif"),
    },
    CatalogueGif {
        name: "Nice work",
        file_name: "nice-work.gif",
        tags: "check success approval done great",
        bytes: include_bytes!("../../assets/gifs/nice-work.gif"),
    },
    CatalogueGif {
        name: "Good morning",
        file_name: "good-morning.gif",
        tags: "sun sunrise hello hey",
        bytes: include_bytes!("../../assets/gifs/good-morning.gif"),
    },
    CatalogueGif {
        name: "Coffee break",
        file_name: "coffee-break.gif",
        tags: "coffee tea mug drink pause",
        bytes: include_bytes!("../../assets/gifs/coffee-break.gif"),
    },
    CatalogueGif {
        name: "Thank you",
        file_name: "thank-you.gif",
        tags: "thanks gratitude appreciate heart love",
        bytes: include_bytes!("../../assets/gifs/thank-you.gif"),
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::raster_image::AttachmentImage;

    #[test]
    fn bundled_gifs_have_bounded_still_and_animated_decodes() {
        for gif in GIFS {
            assert!(gif.is_gif());
            assert!(AttachmentImage::Thumbnail.decode(gif.bytes).is_ok());
            let animation = AttachmentImage::Preview.decode(gif.bytes).unwrap();
            assert!(animation.frame_count() > 1, "{}", gif.name);
        }
    }

    #[test]
    fn matches_names_and_tags_without_case_or_word_order() {
        assert!(GIFS[2].matches("SUN good"));
        assert!(GIFS[4].matches("HEART thank"));
        assert!(!GIFS[4].matches("heart sunrise"));
        assert!(GIFS.iter().all(|gif| gif.matches(" ")));
    }
}
