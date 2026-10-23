//! Real input through the HID event tap, as if from the mouse and keyboard.

use std::{thread::sleep, time::Duration};

use objc2_core_foundation::CGPoint;
use objc2_core_graphics::{
    CGEvent, CGEventField, CGEventFlags, CGEventTapLocation, CGEventType, CGMouseButton,
};

use super::{Point, point};

// Virtual key codes of the ANSI layout (`kVK_ANSI_*`, `kVK_DownArrow`).
pub const KEY_0: u16 = 0x1d;
pub const KEY_B: u16 = 0x0b;
pub const KEY_E: u16 = 0x0e;
pub const KEY_H: u16 = 0x04;
pub const KEY_L: u16 = 0x25;
pub const KEY_N: u16 = 0x2d;
pub const KEY_O: u16 = 0x1f;
pub const KEY_W: u16 = 0x0d;
pub const KEY_EQUAL: u16 = 0x18;
pub const KEY_MINUS: u16 = 0x1b;
pub const KEY_DOWN: u16 = 0x7d;
pub const COMMAND: CGEventFlags = CGEventFlags::MaskCommand;
pub const SHIFT: CGEventFlags = CGEventFlags::MaskShift;
pub const NO_FLAGS: CGEventFlags = CGEventFlags::empty();

fn mouse(kind: CGEventType, at: Point, button: CGMouseButton, click_state: i64) {
    let event = CGEvent::new_mouse_event(None, kind, CGPoint { x: at.x, y: at.y }, button)
        .expect("create a mouse event");
    if click_state > 0 {
        CGEvent::set_integer_value_field(
            Some(&event),
            CGEventField::MouseEventClickState,
            click_state,
        );
    }
    CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&event));
    sleep(Duration::from_millis(16));
}

pub fn move_to(at: Point) {
    mouse(CGEventType::MouseMoved, at, CGMouseButton::Left, 0);
}

fn press(at: Point, click_state: i64) {
    mouse(
        CGEventType::LeftMouseDown,
        at,
        CGMouseButton::Left,
        click_state,
    );
    mouse(
        CGEventType::LeftMouseUp,
        at,
        CGMouseButton::Left,
        click_state,
    );
}

pub fn click(at: Point) {
    move_to(at);
    sleep(Duration::from_millis(50));
    press(at, 1);
}

pub fn double_click(at: Point) {
    move_to(at);
    sleep(Duration::from_millis(50));
    press(at, 1);
    press(at, 2);
}

pub fn middle_click(at: Point) {
    move_to(at);
    sleep(Duration::from_millis(50));
    mouse(CGEventType::OtherMouseDown, at, CGMouseButton::Center, 1);
    mouse(CGEventType::OtherMouseUp, at, CGMouseButton::Center, 1);
}

/// Presses at `from`, moves to `to` in steps and releases there.
pub fn drag(from: Point, to: Point) {
    move_to(from);
    sleep(Duration::from_millis(80));
    mouse(CGEventType::LeftMouseDown, from, CGMouseButton::Left, 1);
    sleep(Duration::from_millis(80));
    let steps = 20;
    for step in 1..=steps {
        let t = f64::from(step) / f64::from(steps);
        let at = point(from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t);
        mouse(CGEventType::LeftMouseDragged, at, CGMouseButton::Left, 1);
    }
    sleep(Duration::from_millis(150));
    mouse(CGEventType::LeftMouseUp, to, CGMouseButton::Left, 1);
}

/// Presses and releases a key with `flags` held, such as cmd-w.
pub fn key(code: u16, flags: CGEventFlags) {
    for down in [true, false] {
        let event = CGEvent::new_keyboard_event(None, code, down).expect("create a key event");
        CGEvent::set_flags(Some(&event), flags);
        CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&event));
        sleep(Duration::from_millis(20));
    }
}
