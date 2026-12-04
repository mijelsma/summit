#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PublicReadReceipt {
    pub event_id: String,
    pub reader_id: String,
    pub reader_label: String,
    pub timestamp_millis: Option<u64>,
}
