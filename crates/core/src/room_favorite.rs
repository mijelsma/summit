use std::cmp::Ordering;

/// The account's favorite tag and optional server-supplied position.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RoomFavorite {
    order: Option<f64>,
}

// Construction accepts only finite values, so equality is reflexive.
impl Eq for RoomFavorite {}

impl RoomFavorite {
    pub fn new(order: Option<f64>) -> Self {
        Self {
            order: order.filter(|order| (0.0..=1.0).contains(order)),
        }
    }

    pub fn compare_positions(self, other: Self) -> Ordering {
        match (self.order, other.order) {
            (Some(left), Some(right)) => left.partial_cmp(&right).unwrap_or(Ordering::Equal),
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            (None, None) => Ordering::Equal,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orders_explicit_positions_before_unordered_favorites() {
        let early = RoomFavorite::new(Some(0.1));
        let late = RoomFavorite::new(Some(0.9));
        assert_eq!(early.compare_positions(late), Ordering::Less);
        assert_eq!(
            late.compare_positions(RoomFavorite::default()),
            Ordering::Less
        );
        assert_eq!(RoomFavorite::new(Some(f64::NAN)), RoomFavorite::default());
        assert_eq!(RoomFavorite::new(Some(1.1)), RoomFavorite::default());
    }
}
