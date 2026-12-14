//! The frame loop's timing without requestAnimationFrame (port of `src/platform/loop.ts`): fixed 60 Hz sim steps per
//! animation frame, input consumed lazily, one-shot command parts on the first step only.

use wolfs_sim::core::{DT, FixedStep, MAX_STEPS_PER_FRAME};
use wolfs_sim::sim::Command;

/// One-shot parts of a frame's command (turn, use, firePressed, select, cycle, tactics) apply to the first sim step
/// only; extra sub-steps in the same frame keep movement and fire.
pub fn split_frame_command(cmd: &Command, step_index: u32) -> Command {
    if step_index == 0 {
        return cmd.clone();
    }
    Command { forward: cmd.forward, strafe: cmd.strafe, turn: 0.0, fire: cmd.fire, ..Command::default() }
}

/// Drives the fixed step from animation-frame timestamps.
#[derive(Clone, Debug)]
pub struct FrameClock {
    fixed: FixedStep,
    last: f64,
    was_paused: bool,
}

impl FrameClock {
    /// Starts the clock at `now_ms` (`performance.now()`).
    pub fn new(now_ms: f64) -> Self {
        Self { fixed: FixedStep::new(DT, MAX_STEPS_PER_FRAME), last: now_ms, was_paused: false }
    }

    /// One animation frame at `now_ms`. Unless `paused`, runs the sim steps due: `read_command` is called once, on the
    /// first step (so frames with zero steps leave input accumulating), and `step` gets the split command of each step.
    /// The first frame after a pause carries no time. Returns the interpolation alpha for rendering.
    pub fn frame(
        &mut self,
        now_ms: f64,
        paused: bool,
        mut read_command: impl FnMut() -> Command,
        mut step: impl FnMut(Command),
    ) -> f64 {
        let dt = ((now_ms - self.last) / 1000.0).max(0.0);
        self.last = now_ms;
        if !paused {
            let mut cmd: Option<Command> = None;
            let mut i = 0;
            self.fixed.advance(if self.was_paused { 0.0 } else { dt }, || {
                let c = cmd.get_or_insert_with(&mut read_command);
                step(split_frame_command(c, i));
                i += 1;
            });
        }
        self.was_paused = paused;
        self.fixed.alpha()
    }
}
