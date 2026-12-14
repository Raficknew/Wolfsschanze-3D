//! Screens and their transitions (port of `src/ui/screens.ts`).

use super::text;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Screen {
    Title,
    Intro,
    Playing,
    Paused,
    Dead,
    Summary,
    Options,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ScreenEvent {
    NewGame,
    Continue,
    Start,
    Esc,
    Resume,
    Died,
    AnyKey,
    LevelComplete,
    Options,
    Back,
}

/// Where the options screen was opened, and returns to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OptionsFrom {
    Title,
    Paused,
}

/// Whether the title-menu music plays on `screen`: on the title, the options opened from the title and the intro
/// card; off in play, the pause (and options from the pause), death and the summary.
pub fn menu_music_on(screen: Screen, options_from: OptionsFrom) -> bool {
    match screen {
        Screen::Title | Screen::Intro => true,
        Screen::Options => options_from == OptionsFrom::Title,
        Screen::Playing | Screen::Paused | Screen::Dead | Screen::Summary => false,
    }
}

impl OptionsFrom {
    pub fn screen(self) -> Screen {
        match self {
            OptionsFrom::Title => Screen::Title,
            OptionsFrom::Paused => Screen::Paused,
        }
    }
}

/// The screen after `ev`; any pair not listed stays where it is.
pub fn next_screen(s: Screen, ev: ScreenEvent, options_from: Option<OptionsFrom>) -> Screen {
    use ScreenEvent as E;
    match s {
        Screen::Title => match ev {
            E::NewGame => Screen::Intro,
            E::Continue => Screen::Playing,
            E::Options => Screen::Options,
            _ => s,
        },
        Screen::Intro => match ev {
            E::Start | E::AnyKey => Screen::Playing,
            _ => s,
        },
        Screen::Playing => match ev {
            E::Esc => Screen::Paused,
            E::Died => Screen::Dead,
            E::LevelComplete => Screen::Summary,
            _ => s,
        },
        Screen::Paused => match ev {
            E::Resume | E::Esc => Screen::Playing,
            E::Options => Screen::Options,
            E::Back => Screen::Title,
            _ => s,
        },
        Screen::Dead | Screen::Summary => match ev {
            E::AnyKey => Screen::Playing,
            _ => s,
        },
        Screen::Options => match ev {
            E::Back | E::Esc => options_from.map_or(Screen::Title, OptionsFrom::screen),
            _ => s,
        },
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MenuItemId {
    NewGame,
    Continue,
    Options,
    Preview,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuItem {
    pub id: MenuItemId,
    pub label: &'static str,
    pub enabled: bool,
    pub note: Option<&'static str>,
}

/// Title menu: Continue only with a save; Preview is shown disabled.
pub fn menu_items(has_save: bool) -> Vec<MenuItem> {
    let mut items = vec![MenuItem { id: MenuItemId::NewGame, label: text::NEW_GAME, enabled: true, note: None }];
    if has_save {
        items.push(MenuItem { id: MenuItemId::Continue, label: text::CONTINUE, enabled: true, note: None });
    }
    items.push(MenuItem { id: MenuItemId::Options, label: text::OPTIONS, enabled: true, note: None });
    items.push(MenuItem { id: MenuItemId::Preview, label: text::PREVIEW, enabled: false, note: Some(text::COMING_SOON) });
    items
}
