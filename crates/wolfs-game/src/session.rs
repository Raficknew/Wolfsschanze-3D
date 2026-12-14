//! One play-through of a campaign (port of `src/game/session.ts`).

use std::rc::Rc;

use wolfs_sim::core::DT;
use wolfs_sim::level::{LevelSource, ParsedLevel, parse_level};
use wolfs_sim::sim::{Loadout, World, create_world, default_loadout};

use crate::save::{SaveData, clear_save, write_save};
use crate::store::Store;

/// The current level's world and what the player carried into it.
#[derive(Debug)]
pub struct Session {
    levels: Vec<LevelSource>,
    parsed: Vec<Option<Rc<ParsedLevel>>>,
    seed: u32,
    /// Dev only (`?give=all`): replaces the start loadout of the first level, every restart and a new episode.
    dev_loadout: Option<Loadout>,
    pub world: World,
    pub level_index: usize,
    /// The loadout the current level started with; a restart restores it.
    pub start_loadout: Loadout,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoLevels;

impl Session {
    /// Creates a session. It starts at `from` when that names an existing level, otherwise at level 0 with the
    /// default loadout. The autosave is written whenever a level is entered: here and by `next_level`. Each level is
    /// parsed once and the parsed level reused, so per-level caches keyed by it survive restarts.
    pub fn new(
        levels: Vec<LevelSource>,
        store: &mut dyn Store,
        from: Option<&SaveData>,
        seed: u32,
        dev_loadout: Option<Loadout>,
    ) -> Result<Session, NoLevels> {
        if levels.is_empty() {
            return Err(NoLevels);
        }
        let n = levels.len();
        let boot = from.filter(|s| s.level_index < n);
        let level_index = boot.map_or(0, |s| s.level_index);
        let start_loadout = dev_loadout.clone().or_else(|| boot.map(|s| s.loadout.clone())).unwrap_or_else(default_loadout);
        let mut parsed = vec![None; n];
        let level = parsed_at(&levels, &mut parsed, level_index);
        let world = create_world(level, seed, &start_loadout);
        write_save(store, &SaveData { level_index, loadout: start_loadout.clone() });
        Ok(Session { levels, parsed, seed, dev_loadout, world, level_index, start_loadout })
    }

    fn start(&mut self, index: usize, loadout: Loadout) {
        self.level_index = index;
        self.start_loadout = loadout;
        let level = parsed_at(&self.levels, &mut self.parsed, index);
        self.world = create_world(level, self.seed, &self.start_loadout);
    }

    /// The same level again with the start loadout (keys, pickups, enemies and stats as at level start).
    pub fn restart_level(&mut self) {
        let l = self.dev_loadout.clone().unwrap_or_else(|| self.start_loadout.clone());
        self.start(self.level_index, l);
    }

    /// Saves and starts the next level with the player's current loadout; past the last one the save is cleared and a
    /// new episode starts at level 0.
    pub fn next_level(&mut self, store: &mut dyn Store) {
        let next = self.level_index + 1;
        if next >= self.levels.len() {
            clear_save(store);
            let l = self.dev_loadout.clone().unwrap_or_else(default_loadout);
            self.start(0, l);
            return;
        }
        let p = &self.world.player;
        let carried = Loadout { health: p.health, ammo: p.ammo, weapons: p.weapons.clone(), current: p.current };
        write_save(store, &SaveData { level_index: next, loadout: carried.clone() });
        self.start(next, carried);
    }

    /// Seconds played in the current level (its ticks times DT).
    pub fn level_time_sec(&self) -> f64 {
        self.world.tick as f64 * DT
    }

    /// The parsed level `i` (parsing it on first use).
    pub fn parsed_level(&mut self, i: usize) -> Rc<ParsedLevel> {
        parsed_at(&self.levels, &mut self.parsed, i)
    }
}

fn parsed_at(levels: &[LevelSource], parsed: &mut [Option<Rc<ParsedLevel>>], i: usize) -> Rc<ParsedLevel> {
    parsed[i]
        .get_or_insert_with(|| Rc::new(parse_level(levels[i].clone()).expect("campaign levels parse")))
        .clone()
}
