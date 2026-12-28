//! Fork additions the libretro core offers: the game's settings as core options, and save states
//! and rewind during fights.
//!
//! Save states are kept in memory. What RetroArch stores is a short ticket naming a snapshot
//! this process holds, so a state loads while the core stays loaded, and a state saved before
//! RetroArch closed doesn't load after. Snapshots go back only into the fight they were taken in.

use std::collections::VecDeque;

use engine::{host_option, take_host_options_changed, HostOption};
use mugen_config::SettingsOverrides;
use retro_mugen_game::{FightSnapshot, RetroMugenGame};

const GAME: &str = "game";

const DIFFICULTY: &str = "retro_mugen_difficulty";
const LIFE: &str = "retro_mugen_life";
const TIME: &str = "retro_mugen_time";
const GAME_SPEED: &str = "retro_mugen_game_speed";
const SINGLE_LIFE: &str = "retro_mugen_1vs2_life";
const PARTNER: &str = "retro_mugen_partner_fights_on";
const REWIND_KEPT: &str = "retro_mugen_rewind_snapshots";

/// The core options the game declares, in menu order.
pub(crate) fn host_options() -> Vec<HostOption> {
    vec![
        HostOption {
            key: DIFFICULTY,
            label: "Difficulty",
            info: "How well the computer fights, 1 to 8. Game uses mugen.cfg and the in-game options.",
            default: GAME,
            values: &[
                (GAME, "Game"),
                ("1", "1"),
                ("2", "2"),
                ("3", "3"),
                ("4", "4"),
                ("5", "5"),
                ("6", "6"),
                ("7", "7"),
                ("8", "8"),
            ],
        },
        HostOption {
            key: LIFE,
            label: "Life",
            info: "Each fighter's life, in percent of the character's own. Game uses mugen.cfg and the in-game options.",
            default: GAME,
            values: &[
                (GAME, "Game"),
                ("30", "30%"),
                ("50", "50%"),
                ("75", "75%"),
                ("100", "100%"),
                ("125", "125%"),
                ("150", "150%"),
                ("200", "200%"),
                ("300", "300%"),
            ],
        },
        HostOption {
            key: TIME,
            label: "Round Time",
            info: "How long a round lasts, in counts of its timer. Game uses mugen.cfg and the in-game options.",
            default: GAME,
            values: &[
                (GAME, "Game"),
                ("30", "30"),
                ("45", "45"),
                ("60", "60"),
                ("99", "99"),
                ("-1", "No limit"),
            ],
        },
        HostOption {
            key: GAME_SPEED,
            label: "Game Speed",
            info: "How much slower or faster fights run, -9 to 9; each step is 5 ticks a second. Game uses mugen.cfg and the in-game options.",
            default: GAME,
            values: &[
                (GAME, "Game"),
                ("-9", "-9"),
                ("-6", "-6"),
                ("-3", "-3"),
                ("-2", "-2"),
                ("-1", "-1"),
                ("0", "0 (normal)"),
                ("1", "+1"),
                ("2", "+2"),
                ("3", "+3"),
                ("6", "+6"),
                ("9", "+9"),
            ],
        },
        HostOption {
            key: SINGLE_LIFE,
            label: "1 vs 2 Life",
            info: "A lone fighter's life against a team of two, in percent. Game uses mugen.cfg and the in-game options.",
            default: GAME,
            values: &[
                (GAME, "Game"),
                ("100", "100%"),
                ("150", "150%"),
                ("200", "200%"),
                ("250", "250%"),
                ("300", "300%"),
            ],
        },
        HostOption {
            key: PARTNER,
            label: "Computer Partner Fights On",
            info: "In team co-op, whether a computer partner keeps the round going after its person is knocked out. Game uses mugen.cfg.",
            default: GAME,
            values: &[(GAME, "Game"), ("on", "On"), ("off", "Off")],
        },
        HostOption {
            key: REWIND_KEPT,
            label: "Save State and Rewind Memory",
            info: "How many fight snapshots the core keeps for rewind and save states. More rewinds further back and uses more memory. Save states load only while the core stays loaded, and only in the fight they were saved in.",
            default: "300",
            values: &[
                ("60", "60"),
                ("120", "120"),
                ("300", "300"),
                ("600", "600"),
                ("1200", "1200"),
            ],
        },
    ]
}

fn number(key: &str) -> Option<i32> {
    host_option(key).filter(|value| value != GAME)?.parse().ok()
}

/// The settings the core options fix.
fn overrides() -> SettingsOverrides {
    SettingsOverrides {
        difficulty: number(DIFFICULTY),
        life_percent: number(LIFE),
        round_time: number(TIME),
        game_speed: number(GAME_SPEED),
        single_against_simul_life: number(SINGLE_LIFE),
        ai_partner_keeps_fighting: match host_option(PARTNER).as_deref() {
            Some("on") => Some(true),
            Some("off") => Some(false),
            _ => None,
        },
    }
}

/// What a state RetroArch keeps starts with.
const TICKET_MAGIC: &[u8; 8] = b"RMUGSNAP";
const TICKET_LENGTH: usize = 24;
/// States saved by hand that rewind's stream doesn't push out.
const PINNED_KEPT: usize = 16;

/// The snapshots behind the tickets handed out, and what the core options say.
pub(crate) struct HostExtras {
    /// Different in each process, so a ticket from an earlier run is never taken for one now.
    nonce: u64,
    next_id: u64,
    /// Saved on consecutive frames: rewind's.
    stream: VecDeque<(u64, FightSnapshot)>,
    /// Saved apart from the others: a save state slot's.
    pinned: VecDeque<(u64, FightSnapshot)>,
    stream_kept: usize,
    frame: u64,
    last_save_frame: Option<u64>,
    started: bool,
}

impl HostExtras {
    pub(crate) fn new(nonce: u64) -> Self {
        Self {
            nonce: nonce | 1,
            next_id: 1,
            stream: VecDeque::new(),
            pinned: VecDeque::new(),
            stream_kept: 300,
            frame: 0,
            last_save_frame: None,
            started: false,
        }
    }

    /// Each frame, before the game runs: gives the game the options when they changed.
    pub(crate) fn before_frame(&mut self, game: &mut RetroMugenGame) {
        self.frame = self.frame.wrapping_add(1);
        if take_host_options_changed() || !self.started {
            self.started = true;
            game.set_settings_overrides(overrides());
            self.stream_kept = number(REWIND_KEPT).map_or(300, |kept| kept.clamp(10, 5000) as usize);
            while self.stream.len() > self.stream_kept {
                self.stream.pop_front();
            }
        }
    }

    pub(crate) fn save(&mut self, game: &RetroMugenGame) -> Option<Vec<u8>> {
        let snapshot = game.fight_snapshot()?;
        let id = self.next_id;
        self.next_id += 1;
        let consecutive = self
            .last_save_frame
            .is_some_and(|last| self.frame <= last.wrapping_add(1));
        self.last_save_frame = Some(self.frame);
        if consecutive {
            self.stream.push_back((id, snapshot));
            while self.stream.len() > self.stream_kept {
                self.stream.pop_front();
            }
        } else {
            self.pinned.push_back((id, snapshot));
            while self.pinned.len() > PINNED_KEPT {
                self.pinned.pop_front();
            }
        }
        let mut ticket = Vec::with_capacity(TICKET_LENGTH);
        ticket.extend_from_slice(TICKET_MAGIC);
        ticket.extend_from_slice(&self.nonce.to_le_bytes());
        ticket.extend_from_slice(&id.to_le_bytes());
        Some(ticket)
    }

    pub(crate) fn load(&mut self, game: &mut RetroMugenGame, data: &[u8]) -> bool {
        if data.len() < TICKET_LENGTH || &data[..8] != TICKET_MAGIC {
            return false;
        }
        let nonce = u64::from_le_bytes(data[8..16].try_into().expect("8 bytes"));
        let id = u64::from_le_bytes(data[16..24].try_into().expect("8 bytes"));
        if nonce != self.nonce {
            return false;
        }
        let found = self
            .stream
            .iter()
            .chain(self.pinned.iter())
            .find(|(kept, _)| *kept == id)
            .map(|(_, snapshot)| snapshot.clone());
        match found {
            Some(snapshot) => game.restore_fight_snapshot(&snapshot),
            None => false,
        }
    }
}
