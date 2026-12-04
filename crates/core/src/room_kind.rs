#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RoomKind {
    Channel,
    Direct,
    Group,
}
