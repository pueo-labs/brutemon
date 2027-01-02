//! A pad press is addressed to the control surface that saw it. A held
//! button cannot cross a panel, focus, owner, or generation change.
use super::{App, State, gamepad};
use pokebrute::control::Owner;
use slint::Model;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Surface {
    #[default]
    Inactive,
    Play,
    Tasks,
    Setup,
    Preserved,
    BackOnly,
}

pub(super) fn available(state: &State) -> bool {
    !(state.owner != Owner::Manual
        || state.failed
        || state.recovering
        || state.closed
        || state.close_failed
        || state.task_running
        || state.choosing
        || state.reviewing
        || state.hunting
        || state.episode_running
        || state.starting.is_some()
        || state.queued()
        || state.panel.is_some())
}

impl Surface {
    pub(super) fn current(app: &App, state: &State) -> Self {
        if app.get_menu_focus()
            && app.get_panel() == "result"
            && state.reviewing
            && !state.choosing
            && !state.task_running
            && state.owner == Owner::Manual
            && !state.closed
            && !state.failed
            && !state.recovering
            && state.panel.is_none()
        {
            return Self::Preserved;
        }
        if app.get_menu_focus()
            && matches!(app.get_panel().as_str(), "tasks" | "search-setup")
            && matches!(state.owner, Owner::Manual | Owner::Paused)
            && !state.failed
            && !state.closed
            && !state.task_running
            && (state.queued() || state.starting.is_some() || state.owner == Owner::Paused)
        {
            return Self::BackOnly;
        }
        if !app.get_menu_focus() || !available(state) {
            return Self::Inactive;
        }
        match app.get_panel().as_str() {
            "play" => Self::Play,
            "tasks" => Self::Tasks,
            "search-setup" => Self::Setup,
            _ => Self::Inactive,
        }
    }
}

// Remember what was highlighted at the last presentation, including
// the exact budget and optional nickname. A queued button may never
// select a different row or a changed batch on the following UI tick.
#[derive(Default, PartialEq, Eq)]
struct Selection {
    row: i32,
    settings: [i32; 7],
    available: bool,
    nickname: String,
}

impl Selection {
    fn read(app: &App, surface: Surface) -> Self {
        match surface {
            Surface::Tasks => Self {
                row: app.get_task_cursor(),
                available: app
                    .get_tasks()
                    .row_data(app.get_task_cursor() as usize)
                    .is_some_and(|task| task.available),
                ..Self::default()
            },
            Surface::Setup => Self {
                row: app.get_setup_row(),
                settings: [
                    app.get_hunt_target(),
                    app.get_hunt_starter(),
                    app.get_hunt_budget(),
                    app.get_batch_size(),
                    app.get_hunt_mode(),
                    app.get_hunt_limit(),
                    app.get_hunt_workers(),
                ],
                nickname: app.get_hunt_nickname().to_string(),
                available: app.get_choose_starter(),
            },
            _ => Self::default(),
        }
    }
}

#[derive(Default)]
pub(super) struct MenuPad {
    selection: Selection,
    surface: Surface,
    generation: u64,
    armed: bool,
    connected: usize,
    pending: Option<i32>,
}

impl MenuPad {
    pub(super) fn clear(&mut self) {
        *self = Self::default();
    }

    pub(super) fn show(&mut self, surface: Surface, generation: u64) {
        if (self.surface, self.generation) != (surface, generation) {
            self.clear();
            self.surface = surface;
            self.generation = generation;
        }
    }

    pub(super) fn present(&mut self, surface: Surface, generation: u64, app: &App) {
        self.show(surface, generation);
        self.bind(Selection::read(app, surface));
    }

    fn bind(&mut self, selection: Selection) {
        if self.selection != selection {
            self.pending = None;
            self.armed = false;
            self.selection = selection;
        }
    }

    pub(super) fn suppress(&mut self) {
        self.armed = false;
        if self.pending != Some(5) {
            self.pending = None;
        }
    }

    // Filter the session controller locally. Never put navigation in the
    // worker's button mask. The West shortcut is wired only on spare buttons.
    pub(super) fn poll(&mut self, generation: u64, keys: u16, connected: usize, west: bool) -> u16 {
        use gamepad::{A, B, DOWN, L, LEFT, R, RIGHT, UP};
        if self.generation != generation || self.surface == Surface::Inactive {
            self.clear();
            return 0;
        }
        if self.connected != connected {
            self.pending = None;
            self.armed = false;
            self.connected = connected;
        }
        if keys == 0 && !west {
            self.armed = true;
            return 0;
        }
        if !self.armed || self.pending.is_some() {
            return 0;
        }
        if self.surface == Surface::Play && !west {
            return keys;
        }
        self.armed = false;
        if connected != 1 {
            return 0;
        }
        self.pending = match (self.surface, west, keys) {
            (Surface::Play, true, 0) => Some(5),
            (Surface::Preserved | Surface::BackOnly, false, B) => Some(2),
            (Surface::Preserved | Surface::BackOnly, _, _) => None,
            (_, false, A) => Some(0),
            (_, false, B) => Some(2),
            (_, false, LEFT) => Some(-3),
            (_, false, RIGHT) => Some(3),
            (_, false, UP) => Some(-1),
            (_, false, DOWN) => Some(1),
            (Surface::Setup, false, L) => Some(-4),
            (Surface::Setup, false, R) => Some(4),
            _ => None,
        };
        0
    }

    pub(super) fn next(&mut self) -> Option<i32> {
        self.pending.take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gamepad::{A, B, DOWN, RIGHT};

    #[test]
    fn selection_and_chords_cannot_retarget_queued_confirm() {
        let mut pad = MenuPad::default();
        pad.show(Surface::Setup, 2);
        for row in [6, 7] {
            pad.bind(Selection {
                row,
                ..Selection::default()
            });
            pad.poll(2, 0, 1, false);
            pad.poll(2, A, 1, false);
            let mut changed = Selection {
                row,
                ..Selection::default()
            };
            if row == 6 {
                changed.row = 7;
            } else {
                changed.settings[5] = 100;
            }
            pad.bind(changed);
            assert_eq!(pad.next(), None);
            pad.poll(2, A, 1, false);
            assert_eq!(pad.next(), None);
        }
        pad.poll(2, 0, 1, false);
        pad.suppress();
        pad.poll(2, A, 1, false);
        assert_eq!(pad.next(), None);
        pad.show(Surface::Tasks, 2);
        pad.poll(2, 0, 1, false);
        pad.poll(2, A, 1, false);
        pad.bind(Selection {
            available: true,
            ..Selection::default()
        });
        assert_eq!(pad.next(), None);
        for surface in [Surface::Preserved, Surface::BackOnly] {
            pad.show(surface, 2);
            for key in [A, RIGHT, DOWN, B] {
                pad.poll(2, 0, 1, false);
                pad.poll(2, key, 1, false);
                assert_eq!(pad.next(), (key == B).then_some(2));
            }
        }
    }

    #[test]
    fn transitions_discard_queued_intent_and_suppress_held_buttons() {
        let mut pad = MenuPad::default();
        pad.show(Surface::Play, 4);
        assert_eq!(pad.poll(4, A, 1, false), 0);
        pad.poll(4, 0, 1, false);
        assert_eq!(pad.poll(4, A, 1, false), A);
        assert_eq!(pad.poll(4, 0, 1, true), 0);
        assert_eq!(pad.next(), Some(5));
        pad.show(Surface::Tasks, 4);
        assert_eq!(pad.poll(4, A, 1, false), 0);
        assert_eq!(pad.next(), None);
        pad.poll(4, 0, 1, false);
        assert_eq!(pad.poll(4, DOWN, 1, false), 0);
        assert_eq!(pad.next(), Some(1));
        assert_eq!(pad.poll(4, DOWN, 1, false), 0);
        assert_eq!(pad.next(), None);
        pad.poll(4, 0, 1, false);
        pad.poll(4, A, 1, false);
        pad.show(Surface::Setup, 4);
        assert_eq!(pad.next(), None);
        pad.poll(4, 0, 1, false);
        pad.poll(4, B, 1, false);
        assert_eq!(pad.next(), Some(2));
        pad.show(Surface::Play, 4);
        assert_eq!(pad.poll(4, B, 1, false), 0);
        pad.poll(4, 0, 1, false);
        assert_eq!(pad.poll(4, B, 1, false), B);
    }

    #[test]
    fn a_modal_or_stale_menu_and_two_pads_cannot_act() {
        let mut pad = MenuPad::default();
        for surface in [Surface::Tasks, Surface::Setup] {
            pad.show(surface, 7);
            for (keys, count) in [(0, 1), (RIGHT | A, 1), (0, 2), (A, 2), (A, 1)] {
                assert_eq!(pad.poll(7, keys, count, false), 0);
                assert_eq!(pad.next(), None);
            }
            pad.poll(7, 0, 1, false);
            pad.poll(7, A, 1, false);
            pad.show(Surface::Inactive, 7);
            assert_eq!(pad.next(), None);
            pad.show(surface, 7);
            pad.poll(7, 0, 1, false);
            pad.poll(7, A, 1, false);
            assert_eq!(pad.poll(8, 0, 1, false), 0);
            assert_eq!(pad.next(), None);
        }
    }
}
