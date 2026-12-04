use crate::{MatrixDataSource, MatrixSpace, Room, RoomInvitation};

#[derive(Debug, Default, Eq, PartialEq)]
pub struct RoomDirectory {
    pub source: MatrixDataSource,
    pub joined: Vec<Room>,
    pub spaces: Vec<MatrixSpace>,
    pub invitations: Vec<RoomInvitation>,
}
