/// Owns the platform playback session and stops it when the call alert ends.
pub struct RingtonePlayback(Option<Box<dyn FnOnce()>>);

impl RingtonePlayback {
    pub fn new(stop: impl FnOnce() + 'static) -> Self {
        Self(Some(Box::new(stop)))
    }
}

impl Drop for RingtonePlayback {
    fn drop(&mut self) {
        if let Some(stop) = self.0.take() {
            stop();
        }
    }
}
