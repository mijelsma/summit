use std::{error::Error, fmt};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SelectRoomError {
    UnknownRoom(String),
}

impl fmt::Display for SelectRoomError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownRoom(room_id) => write!(formatter, "unknown room: {room_id}"),
        }
    }
}

impl Error for SelectRoomError {}
