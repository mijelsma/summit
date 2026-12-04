use crate::Message;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct RoomReadState {
    pub unread_count: u32,
    pub marker: Option<String>,
}
impl RoomReadState {
    pub fn first_unread_index(&self, messages: &[Message]) -> Option<usize> {
        if self.unread_count == 0 {
            return None;
        }
        let marker = self.marker.as_deref()?;
        let first = messages.iter().position(|message| message.id == marker)? + 1;
        (first < messages.len()).then_some(first)
    }
}
