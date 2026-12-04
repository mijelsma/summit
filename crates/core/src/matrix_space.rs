/// A joined Matrix Space and its ordered links to joined rooms and subspaces.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MatrixSpace {
    pub id: String,
    pub name: String,
    pub child_ids: Vec<String>,
}
