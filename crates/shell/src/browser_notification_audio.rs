use js_sys::{Array, Promise, Uint8Array};
use matrix_workspace_core::SummitSound;
use wasm_bindgen::JsValue;
use web_sys::{Blob, BlobPropertyBag, HtmlAudioElement, Url};

use crate::notification_sound_assets::NotificationSoundAsset;

pub(crate) struct BrowserNotificationAudio {
    sound: SummitSound,
    url: String,
    element: HtmlAudioElement,
}

impl BrowserNotificationAudio {
    pub(crate) fn new(sound: SummitSound) -> Result<Self, JsValue> {
        let bytes = NotificationSoundAsset::for_sound(sound).bytes;
        let chunks = Array::of1(&Uint8Array::from(bytes));
        let options = BlobPropertyBag::new();
        options.set_type("audio/wav");
        let blob = Blob::new_with_u8_array_sequence_and_options(&chunks, &options)?;
        let url = Url::create_object_url_with_blob(&blob)?;
        let element = match HtmlAudioElement::new_with_src(&url) {
            Ok(element) => element,
            Err(error) => {
                let _ = Url::revoke_object_url(&url);
                return Err(error);
            }
        };
        Ok(Self {
            sound,
            url,
            element,
        })
    }

    pub(crate) fn sound(&self) -> SummitSound {
        self.sound
    }

    pub(crate) fn play(&self, looping: bool) -> Result<Promise, JsValue> {
        self.element.set_loop(looping);
        self.element.set_current_time(0.);
        self.element.play()
    }
}

impl Drop for BrowserNotificationAudio {
    fn drop(&mut self) {
        let _ = self.element.pause();
        let _ = Url::revoke_object_url(&self.url);
    }
}
