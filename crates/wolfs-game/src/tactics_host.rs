//! The advisor as the game drives it (port of `src/game/tactics.ts`).

use wolfs_sim::sim::{Command, SquadAdvice, World};

use crate::tactics::TacticsStatus;

/// What the game needs of the tactics advisor; tests pass a fake.
pub trait AdvisorPort {
    fn status(&self) -> TacticsStatus;
    fn enable(&mut self, on: bool);
    fn start_level(&mut self, epoch: u32);
    fn tick(&mut self, world: &World);
    fn take(&mut self, world: &World) -> Vec<SquadAdvice>;
}

/// Calls the advisor from the Tactical AI option, on level changes and around each sim step.
#[derive(Debug)]
pub struct TacticsHost<A: AdvisorPort> {
    pub advisor: A,
    enabled: bool,
    epoch: u32,
}

impl<A: AdvisorPort> TacticsHost<A> {
    pub fn new(advisor: A) -> Self {
        Self { advisor, enabled: false, epoch: 0 }
    }

    /// The option's current value, on every options change and at boot. Calls `enable` only when it differs from the
    /// last value passed; the advisor starts off, so an option that stays Off never reaches it.
    pub fn set_enabled(&mut self, on: bool) {
        if on == self.enabled {
            return;
        }
        self.enabled = on;
        self.advisor.enable(on);
    }

    /// A level change: the advisor starts epoch 1, 2, 3...
    pub fn level_changed(&mut self) {
        self.epoch += 1;
        self.advisor.start_level(self.epoch);
    }

    /// `cmd` with the ready squad advice attached (unchanged when there is none).
    pub fn with_advice(&mut self, mut cmd: Command, world: &World) -> Command {
        let tactics = self.advisor.take(world);
        if !tactics.is_empty() {
            cmd.tactics = tactics;
        }
        cmd
    }

    /// After a sim step: lets the advisor send the requests that are due.
    pub fn after_step(&mut self, world: &World) {
        self.advisor.tick(world);
    }

    pub fn status(&self) -> TacticsStatus {
        self.advisor.status()
    }
}
