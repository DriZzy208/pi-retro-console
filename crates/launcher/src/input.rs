//! Turns any input device into six actions. The rest of the launcher only
//! sees `Action`, so controllers can be swapped without touching the UI.
//!
//! - Keyboard: arrows, Enter/Space (select), Escape/Backspace (back).
//!   A GPIO NES pad or custom buttons exposed through uinput land here too.
//! - Game controllers (USB pad, Wii remote via hid-wiimote): D-pad, left stick,
//!   A/Start (select), B/Back (back).

use sdl2::controller::{Axis, Button};
use sdl2::event::Event;
use sdl2::keyboard::Keycode;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Up,
    Down,
    Left,
    Right,
    Select,
    Back,
}

const STICK_THRESHOLD: i16 = 16_000;

#[derive(Default)]
pub struct InputMapper {
    stick_x: i8,
    stick_y: i8,
}

impl InputMapper {
    pub fn map(&mut self, ev: &Event) -> Option<Action> {
        match ev {
            Event::KeyDown { keycode: Some(k), repeat, .. } => {
                let k = *k;
                let action = if k == Keycode::UP {
                    Action::Up
                } else if k == Keycode::DOWN {
                    Action::Down
                } else if k == Keycode::LEFT {
                    Action::Left
                } else if k == Keycode::RIGHT {
                    Action::Right
                } else if k == Keycode::RETURN || k == Keycode::SPACE || k == Keycode::KP_ENTER {
                    Action::Select
                } else if k == Keycode::ESCAPE || k == Keycode::BACKSPACE {
                    Action::Back
                } else {
                    return None;
                };
                // Key repeat is fine for moving around, not for select/back.
                if *repeat && matches!(action, Action::Select | Action::Back) {
                    return None;
                }
                Some(action)
            }
            Event::ControllerButtonDown { button, .. } => match button {
                Button::DPadUp => Some(Action::Up),
                Button::DPadDown => Some(Action::Down),
                Button::DPadLeft => Some(Action::Left),
                Button::DPadRight => Some(Action::Right),
                Button::A | Button::Start => Some(Action::Select),
                Button::B | Button::Back => Some(Action::Back),
                _ => None,
            },
            Event::ControllerAxisMotion { axis, value, .. } => {
                let dir = if *value > STICK_THRESHOLD {
                    1
                } else if *value < -STICK_THRESHOLD {
                    -1
                } else {
                    0
                };
                // Only fire on the edge from neutral, so holding the stick
                // doesn't flood the menu.
                let (slot, neg, pos) = match axis {
                    Axis::LeftX => (&mut self.stick_x, Action::Left, Action::Right),
                    Axis::LeftY => (&mut self.stick_y, Action::Up, Action::Down),
                    _ => return None,
                };
                let prev = *slot;
                *slot = dir;
                match (prev, dir) {
                    (0, -1) => Some(neg),
                    (0, 1) => Some(pos),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }
}
