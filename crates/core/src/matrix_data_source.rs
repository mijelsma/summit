#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum MatrixDataSource {
    #[default]
    Homeserver,
    DeviceCache,
}
