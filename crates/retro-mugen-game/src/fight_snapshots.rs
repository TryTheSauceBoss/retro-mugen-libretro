//! Fight snapshots for a host's save states and rewind (fork addition).
//!
//! A snapshot is the whole [`GameState`] taken during a fight, with a key naming the fight's
//! loaded resources. It goes back only into the same fight, as the state names characters,
//! sprites and sounds only those resources hold. Outside a fight there is nothing to take.

use std::sync::Arc;

use crate::{GameState, RetroMugenGame, Screen};

/// One fight's state as it was, and the fight it belongs to.
#[derive(Clone)]
pub struct FightSnapshot {
    state: GameState,
    fight_key: usize,
}

impl RetroMugenGame {
    /// What names the loaded fight: its characters' and sprites' addresses, and the match
    /// number. Two fights loaded one after the other don't share them.
    fn fight_key(&self) -> Option<usize> {
        let fight = self.fight.as_ref()?;
        let mut key = Arc::as_ptr(&fight.stage_sprites) as usize;
        key = key.rotate_left(7) ^ Arc::as_ptr(&fight.fight_sprites) as usize;
        for character in &fight.characters {
            key = key.rotate_left(7) ^ Arc::as_ptr(character) as usize;
        }
        Some(key ^ fight.match_number as usize)
    }

    /// The state now, while a fight is shown and loaded.
    pub fn fight_snapshot(&self) -> Option<FightSnapshot> {
        if !matches!(self.state.screen, Screen::Fight(_)) || self.state.online.is_some() {
            return None;
        }
        Some(FightSnapshot {
            state: self.state.clone(),
            fight_key: self.fight_key()?,
        })
    }

    /// Puts `snapshot` back, if it was taken in the fight loaded now. `false` changes nothing.
    pub fn restore_fight_snapshot(&mut self, snapshot: &FightSnapshot) -> bool {
        if !matches!(self.state.screen, Screen::Fight(_)) || self.fight_key() != Some(snapshot.fight_key) {
            return false;
        }
        self.state = snapshot.state.clone();
        true
    }
}
