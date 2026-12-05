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
        query
            .split(|character: char| !character.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .all(|word| {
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
        name: "Wait, what?",
        file_name: "wait-what.gif",
        tags: "surprised surprise shock huh confused cat kat verbaasd verrassing huh wat serieus oeps",
        bytes: include_bytes!("../../assets/gifs/wait-what.gif"),
    },
    CatalogueGif {
        name: "Nope",
        file_name: "nope.gif",
        tags: "no never hide awkward bird facepalm nee echt niet verstoppen gênant vogel",
        bytes: include_bytes!("../../assets/gifs/nope.gif"),
    },
    CatalogueGif {
        name: "I’m done",
        file_name: "im-done.gif",
        tags: "flop dead laughing lol facepalm tired cat kat lachen grappig dood moe ik kan niet meer klaar",
        bytes: include_bytes!("../../assets/gifs/im-done.gif"),
    },
    CatalogueGif {
        name: "Seriously?",
        file_name: "seriously.gif",
        tags: "side eye skeptical unimpressed really cat facepalm echt serieus twijfel kat",
        bytes: include_bytes!("../../assets/gifs/seriously.gif"),
    },
    CatalogueGif {
        name: "I’m out",
        file_name: "im-out.gif",
        tags: "bye walk away brb peace capybara doei weg zo terug capibara",
        bytes: include_bytes!("../../assets/gifs/im-out.gif"),
    },
    CatalogueGif {
        name: "On it",
        file_name: "on-it.gif",
        tags: "yes excited ready let’s go cat ja top lekker bezig motivatie gaan kat",
        bytes: include_bytes!("../../assets/gifs/on-it.gif"),
    },
    CatalogueGif {
        name: "Crickets",
        file_name: "crickets.gif",
        tags: "silence awkward waiting anyone grasshopper stilte ongemakkelijk wachten sprinkhaan",
        bytes: include_bytes!("../../assets/gifs/crickets.gif"),
    },
    CatalogueGif {
        name: "Me on Monday",
        file_name: "monday.gif",
        tags: "monday tired sleepy dog monday mood maandag moe slapen hond weekend",
        bytes: include_bytes!("../../assets/gifs/monday.gif"),
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::raster_image::AttachmentImage;

    #[test]
    fn bundled_gifs_have_bounded_still_and_animated_decodes() {
        assert!(GIFS.iter().map(|gif| gif.bytes.len()).sum::<usize>() <= 4 * 1024 * 1024);
        for gif in GIFS {
            assert!(gif.is_gif());
            assert_eq!(
                AttachmentImage::Thumbnail
                    .decode(gif.bytes)
                    .unwrap()
                    .frame_count(),
                1
            );
            let animation = AttachmentImage::Preview.decode(gif.bytes).unwrap();
            assert!(animation.frame_count() > 1, "{}", gif.name);
        }
    }

    #[test]
    fn searches_reactions_in_english_and_dutch() {
        let matches = |query| {
            GIFS.iter()
                .filter(move |gif| gif.matches(query))
                .map(|gif| gif.file_name)
                .collect::<Vec<_>>()
        };
        assert_eq!(matches("WHAT surprise"), ["wait-what.gif"]);
        assert_eq!(matches("wat?!"), ["wait-what.gif"]);
        assert_eq!(matches("VOGEL nee"), ["nope.gif"]);
        assert_eq!(matches("kat lachen"), ["im-done.gif"]);
        assert!(matches("dog capybara").is_empty());
        assert_eq!(matches(" ").len(), GIFS.len());
    }
}
