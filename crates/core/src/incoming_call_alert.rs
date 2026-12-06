/// An incoming MatrixRTC notification or cancellation projected from room sync.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum IncomingCallAlert {
    Ring {
        room_id: String,
        event_id: String,
        expires_at_millis: u64,
    },
    End {
        event_id: String,
    },
}
