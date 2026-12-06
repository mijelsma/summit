use crate::SidebarDestination;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NavigationPreferences {
    order: [SidebarDestination; 3],
    pub show_direct_messages: bool,
    pub icons_only: bool,
}

impl Default for NavigationPreferences {
    fn default() -> Self {
        Self {
            order: SidebarDestination::ALL,
            show_direct_messages: true,
            icons_only: false,
        }
    }
}

impl NavigationPreferences {
    pub fn order(self) -> [SidebarDestination; 3] {
        self.order
    }

    pub fn shows(self, destination: SidebarDestination) -> bool {
        destination != SidebarDestination::DirectMessages || self.show_direct_messages
    }

    pub fn move_to(&mut self, destination: SidebarDestination, index: usize) {
        let Some(old) = self.order.iter().position(|tab| *tab == destination) else {
            return;
        };
        if index >= self.order.len() {
            return;
        }
        if index < old {
            self.order[index..=old].rotate_right(1);
        } else {
            self.order[old..=index].rotate_left(1);
        }
    }

    pub fn from_storage(value: Option<&str>) -> Self {
        value.and_then(Self::decode).unwrap_or_default()
    }

    fn decode(value: &str) -> Option<Self> {
        let mut parts = value.split(':');
        let mut ids = parts.next()?.split(',');
        let mut order = SidebarDestination::ALL;
        for tab in &mut order {
            let id = ids.next()?;
            *tab = SidebarDestination::ALL
                .into_iter()
                .find(|tab| tab.id() == id)?;
        }
        if ids.next().is_some()
            || !SidebarDestination::ALL
                .iter()
                .all(|tab| order.contains(tab))
        {
            return None;
        }
        let show_direct_messages = parts.next()?.parse().ok()?;
        let icons_only = parts.next()?.parse().ok()?;
        parts.next().is_none().then_some(Self {
            order,
            show_direct_messages,
            icons_only,
        })
    }

    pub fn storage_value(self) -> String {
        format!(
            "{}:{}:{}",
            self.order.map(SidebarDestination::id).join(","),
            self.show_direct_messages,
            self.icons_only
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reordering_shifts_neighbors_and_round_trips() {
        use SidebarDestination::{Activity, DirectMessages, Home};
        let mut prefs = NavigationPreferences::default();
        prefs.move_to(Activity, 0);
        prefs.move_to(Home, 2);
        prefs.show_direct_messages = false;
        prefs.icons_only = true;
        assert_eq!(prefs.order(), [Activity, DirectMessages, Home]);
        assert!(prefs.shows(Home) && prefs.shows(Activity));
        assert!(!prefs.shows(DirectMessages));
        assert_eq!(
            NavigationPreferences::from_storage(Some(&prefs.storage_value())),
            prefs
        );
    }

    #[test]
    fn invalid_or_missing_records_restore_all_destinations() {
        for value in [
            None,
            Some("home,dms,dms:true:false"),
            Some("activity,unknown,home:false:true"),
            Some("home,dms,activity:maybe:true"),
        ] {
            assert_eq!(
                NavigationPreferences::from_storage(value),
                NavigationPreferences::default()
            );
        }
    }
}
