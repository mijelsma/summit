use matrix_workspace_core::WorkspaceThumbnail;

const MAX_AGE_SECONDS: u64 = 14 * 24 * 60 * 60;
const TIMESTAMP_BYTES: usize = size_of::<u64>();
pub(crate) const THUMBNAIL_RECORD_LIMIT: usize = WorkspaceThumbnail::BYTE_LIMIT + TIMESTAMP_BYTES;

pub(crate) fn store(thumb: WorkspaceThumbnail, now: u64) -> Vec<u8> {
    let mut record = now.to_be_bytes().to_vec();
    record.extend(thumb.into_bytes());
    record
}

pub(crate) fn restore(record: Vec<u8>, now: u64) -> Option<WorkspaceThumbnail> {
    let (timestamp, thumbnail) = read(record)?;
    let age = now.checked_sub(timestamp)?;
    (age < MAX_AGE_SECONDS).then_some(thumbnail)
}

pub(crate) fn read(record: Vec<u8>) -> Option<(u64, WorkspaceThumbnail)> {
    let (timestamp, bytes) = record.split_first_chunk::<TIMESTAMP_BYTES>()?;
    let thumbnail = WorkspaceThumbnail::from_png(bytes.to_vec())?;
    Some((u64::from_be_bytes(*timestamp), thumbnail))
}

#[cfg(not(target_family = "wasm"))]
pub(crate) fn unix_seconds() -> u64 {
    std::time::UNIX_EPOCH
        .elapsed()
        .unwrap_or_default()
        .as_secs()
}

#[cfg(target_family = "wasm")]
pub(crate) fn unix_seconds() -> u64 {
    (js_sys::Date::now() / 1000.) as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignores_expired_future_and_malformed_records() {
        let thumbnail = WorkspaceThumbnail::from_png(b"\x89PNG\r\n\x1a\nfixture".to_vec()).unwrap();
        let stored = store(thumbnail.clone(), 100);
        assert_eq!(restore(stored.clone(), 101), Some(thumbnail.clone()));
        assert_eq!(restore(stored.clone(), 99), None);
        assert_eq!(restore(stored.clone(), 100 + MAX_AGE_SECONDS), None);
        assert_eq!(read(stored), Some((100, thumbnail)));
        assert_eq!(restore(vec![1; 16], 101), None);
    }
}
