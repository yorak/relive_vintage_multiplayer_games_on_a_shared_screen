use spacewar_core::MAX_PLAYERS;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Binding {
    Keyboard(usize),
    Gamepad(usize),
}

#[derive(Clone, Debug)]
pub struct Player {
    pub binding: Binding,
    pub label: String,
}

/// Ordered lobby roster. Player indices never change during a match.
#[derive(Default)]
pub struct Roster {
    pub players: Vec<Player>,
}

impl Roster {
    /// Join once per physical/logical input source. Axes never call this.
    pub fn join(&mut self, binding: Binding, label: String) -> bool {
        if self.players.len() >= MAX_PLAYERS
            || self.players.iter().any(|player| player.binding == binding)
        {
            return false;
        }
        self.players.push(Player { binding, label });
        true
    }

    pub fn contains(&self, binding: Binding) -> bool {
        self.players.iter().any(|player| player.binding == binding)
    }

    pub fn disconnect(&mut self, id: usize) {
        self.players.retain(|player| player.binding != Binding::Gamepad(id));
    }

    pub fn clear(&mut self) {
        self.players.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pad(index: usize) -> Binding {
        Binding::Gamepad(index)
    }

    #[test]
    fn duplicate_join_does_not_create_a_second_ship() {
        let mut roster = Roster::default();
        assert!(roster.join(pad(0), "first".into()));
        assert!(!roster.join(pad(0), "duplicate".into()));
        assert_eq!(roster.players.len(), 1);
        assert_eq!(roster.players[0].label, "first");
    }

    #[test]
    fn supports_eight_independent_devices_and_enforces_cap() {
        let mut roster = Roster::default();
        for index in 0..MAX_PLAYERS {
            assert!(roster.join(pad(index), format!("pad {index}")));
        }
        assert_eq!(roster.players.len(), MAX_PLAYERS);
        assert!(!roster.join(pad(MAX_PLAYERS), "overflow".into()));
        for index in 0..MAX_PLAYERS {
            assert_eq!(roster.players[index].binding, pad(index));
        }
    }

    #[test]
    fn disconnect_removes_only_that_device() {
        let mut roster = Roster::default();
        roster.join(pad(10), "one".into());
        roster.join(pad(20), "two".into());
        roster.disconnect(10);
        assert_eq!(roster.players.len(), 1);
        assert_eq!(roster.players[0].binding, pad(20));
    }

    #[test]
    fn returning_to_lobby_requires_fresh_activation() {
        let mut roster = Roster::default();
        roster.join(pad(0), "one".into());
        roster.join(Binding::Keyboard(0), "keyboard".into());
        roster.clear();
        assert!(roster.players.is_empty());
        assert!(roster.join(pad(0), "rejoined".into()));
    }
}
