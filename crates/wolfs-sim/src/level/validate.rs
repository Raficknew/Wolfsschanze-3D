//! Port of `src/level/validate.ts`.
use super::ParsedLevel;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IssueCode {
    ExitUnreachable,
    KeyBehindOwnDoor,
    SecretUnreachable,
    NoExit,
    BossArenaInvalid,
    PatrolUnreachable,
    DoorNotFramed,
    LightNotOnWall,
    DecorInvalid,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ValidationIssue {
    pub code: IssueCode,
    pub message: String,
    pub at: Option<(i32, i32)>,
}

pub fn validate_level(level: &ParsedLevel) -> Vec<ValidationIssue> {
    let _ = level;
    todo!()
}
