//! Wii Remotes held sideways as digital pads.
//!
//! gilrs ignores them because they have no axes, so their event devices are
//! read directly. The kernel (`hid_wiimote`) reports the D-pad for an upright
//! remote; held sideways, with the D-pad under the left thumb, its "up" points
//! left.

use std::collections::HashSet;
use std::fs::{self, File, OpenOptions};
use std::io::Read;
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;

use gilrs::Button;
use spacewar_core::{CW_CCW, CW_CW, CW_FIRE, CW_THRUST};

use crate::hyperspace::HyperspaceButton;
use crate::pads::PadEvent;

/// Exact name: motion sensors and extensions are separate devices whose
/// names only start like this.
const NAME: &str = "Nintendo Wii Remote";
/// Pad numbers from here on are Wii Remotes; gilrs counts from zero.
const FIRST_ID: usize = 1 << 16;
/// Look for new remotes about once a second.
const SCAN_FRAMES: u32 = 26;

const O_NONBLOCK: i32 = 0o4000;
/// `struct input_event` on 64-bit Linux: time, then type, code and value.
const EVENT_SIZE: usize = 24;
const EV_SYN: u16 = 0;
const SYN_DROPPED: u16 = 3;
const EV_KEY: u16 = 1;

const KEY_UP: u16 = 103;
const KEY_LEFT: u16 = 105;
const KEY_RIGHT: u16 = 106;
const KEY_DOWN: u16 = 108;
const BTN_1: u16 = 0x101;
const BTN_2: u16 = 0x102;
const BTN_A: u16 = 0x130;
const BTN_B: u16 = 0x131;
const BTN_HOME: u16 = 0x13c;
const KEY_PLUS: u16 = 0x197;
const KEY_MINUS: u16 = 0x19c;

/// The equivalent button of a PlayStation-style pad.
fn button(code: u16) -> Option<Button> {
    Some(match code {
        KEY_UP => Button::DPadLeft,
        KEY_DOWN => Button::DPadRight,
        KEY_RIGHT => Button::DPadUp,
        KEY_LEFT => Button::DPadDown,
        BTN_2 => Button::South,
        BTN_1 => Button::RightTrigger2,
        BTN_A | BTN_B => Button::North,
        KEY_PLUS => Button::Start,
        KEY_MINUS => Button::Select,
        BTN_HOME => Button::Mode,
        _ => return None,
    })
}

struct Remote {
    id: usize,
    path: PathBuf,
    file: File,
    held: HashSet<u16>,
    hyperspace: HyperspaceButton,
    word: u8,
}

impl Remote {
    fn holds(&self, button_wanted: Button) -> bool {
        self.held.iter().any(|&code| button(code) == Some(button_wanted))
    }

    /// Read everything that has arrived. False once the remote is gone.
    fn read(&mut self, events: &mut Vec<PadEvent>) -> bool {
        let mut buffer = [0u8; 64 * EVENT_SIZE];
        loop {
            let length = match self.file.read(&mut buffer) {
                Ok(0) => return true,
                Ok(length) => length,
                Err(error) => return error.kind() == std::io::ErrorKind::WouldBlock,
            };
            for event in buffer[..length].chunks_exact(EVENT_SIZE) {
                let kind = u16::from_ne_bytes([event[16], event[17]]);
                let code = u16::from_ne_bytes([event[18], event[19]]);
                let value = i32::from_ne_bytes([event[20], event[21], event[22], event[23]]);
                match (kind, value) {
                    // Releases may have been lost.
                    (EV_SYN, _) if code == SYN_DROPPED => self.held.clear(),
                    (EV_KEY, 0) => {
                        self.held.remove(&code);
                    }
                    (EV_KEY, 1) => {
                        self.held.insert(code);
                        if let Some(button) = button(code) {
                            events.push(PadEvent::Pressed { pad: self.id, button });
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    fn update_word(&mut self) {
        let mut word = 0;
        for (button, bit) in [
            (Button::DPadLeft, CW_CCW),
            (Button::DPadRight, CW_CW),
            (Button::DPadUp, CW_THRUST),
            (Button::RightTrigger2, CW_THRUST),
            (Button::South, CW_FIRE),
        ] {
            if self.holds(button) {
                word |= bit;
            }
        }
        self.word = self.hyperspace.apply(self.holds(Button::North), word);
    }
}

pub struct Wiimotes {
    devices: PathBuf,
    classes: PathBuf,
    remotes: Vec<Remote>,
    next_id: usize,
    until_scan: u32,
}

impl Default for Wiimotes {
    fn default() -> Self {
        Self::in_directories("/dev/input".into(), "/sys/class/input".into())
    }
}

impl Wiimotes {
    fn in_directories(devices: PathBuf, classes: PathBuf) -> Self {
        Self { devices, classes, remotes: Vec::new(), next_id: FIRST_ID, until_scan: 0 }
    }

    pub fn poll(&mut self, events: &mut Vec<PadEvent>) {
        if self.until_scan == 0 {
            self.until_scan = SCAN_FRAMES;
            self.scan();
        }
        self.until_scan -= 1;

        self.remotes.retain_mut(|remote| {
            let connected = remote.read(events);
            if connected {
                remote.update_word();
            } else {
                events.push(PadEvent::Disconnected { pad: remote.id });
            }
            connected
        });
    }

    fn scan(&mut self) {
        let Ok(entries) = fs::read_dir(&self.devices) else { return };
        for entry in entries.flatten() {
            let path = entry.path();
            let node = entry.file_name();
            if !node.to_string_lossy().starts_with("event")
                || self.remotes.iter().any(|remote| remote.path == path)
            {
                continue;
            }
            let name = fs::read_to_string(self.classes.join(&node).join("device/name"));
            if !name.is_ok_and(|name| name.trim_end() == NAME) {
                continue;
            }
            // Permissions may arrive a moment after the device; try again.
            let Ok(file) = OpenOptions::new().read(true).custom_flags(O_NONBLOCK).open(&path)
            else { continue };
            self.remotes.push(Remote {
                id: self.next_id,
                path,
                file,
                held: HashSet::new(),
                hyperspace: HyperspaceButton::default(),
                word: 0,
            });
            self.next_id += 1;
        }
    }

    pub fn count(&self) -> usize {
        self.remotes.len()
    }

    /// Control word, or `None` if this pad is not a Wii Remote.
    pub fn word(&self, pad: usize) -> Option<u8> {
        self.remotes.iter().find(|remote| remote.id == pad).map(|remote| remote.word)
    }

    /// The desktop may also see the D-pad as the arrow keys. True while a
    /// remote holds the given arrow (`Key` names, unrotated).
    pub fn holds_arrow(&self, arrow: Arrow) -> bool {
        let code = match arrow {
            Arrow::Up => KEY_UP,
            Arrow::Down => KEY_DOWN,
            Arrow::Left => KEY_LEFT,
            Arrow::Right => KEY_RIGHT,
        };
        self.remotes.iter().any(|remote| remote.held.contains(&code))
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Arrow {
    Up,
    Down,
    Left,
    Right,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    /// Fake `/dev/input` and `/sys/class/input` with one device in each.
    struct Fixture {
        root: PathBuf,
        wiimotes: Wiimotes,
    }

    impl Fixture {
        fn new(test: &str, name: &str) -> Self {
            let root = std::env::temp_dir()
                .join(format!("spacewar-wiimote-{test}-{}", std::process::id()));
            let (devices, classes) = (root.join("dev"), root.join("sys"));
            fs::create_dir_all(classes.join("event5/device")).unwrap();
            fs::create_dir_all(&devices).unwrap();
            fs::write(classes.join("event5/device/name"), format!("{name}\n")).unwrap();
            fs::write(devices.join("event5"), []).unwrap();
            Self { root, wiimotes: Wiimotes::in_directories(devices, classes) }
        }

        fn send(&mut self, kind: u16, code: u16, value: i32) -> Vec<PadEvent> {
            let mut event = vec![0; 16];
            event.extend(kind.to_ne_bytes());
            event.extend(code.to_ne_bytes());
            event.extend(value.to_ne_bytes());
            let path = self.root.join("dev/event5");
            OpenOptions::new().append(true).open(path).unwrap().write_all(&event).unwrap();
            self.poll()
        }

        fn poll(&mut self) -> Vec<PadEvent> {
            let mut events = Vec::new();
            self.wiimotes.poll(&mut events);
            events
        }

        fn word(&self) -> u8 {
            self.wiimotes.word(FIRST_ID).unwrap()
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    #[test]
    fn sideways_controls() {
        let mut remote = Fixture::new("controls", NAME);
        remote.poll();
        for (code, word) in [
            (KEY_UP, CW_CCW),
            (KEY_DOWN, CW_CW),
            (KEY_RIGHT, CW_THRUST),
            (KEY_LEFT, 0),
            (BTN_1, CW_THRUST),
            (BTN_2, CW_FIRE),
            (BTN_A, CW_CCW | CW_CW),
            (BTN_B, CW_CCW | CW_CW),
            (BTN_HOME, 0),
        ] {
            assert_eq!(remote.send(EV_KEY, code, 1).len(), 1);
            assert_eq!(remote.word(), word, "{code}");
            assert!(remote.send(EV_KEY, code, 0).is_empty());
            assert_eq!(remote.word(), 0, "{code}");
        }
    }

    #[test]
    fn plus_and_minus_are_start_and_select() {
        let mut remote = Fixture::new("menu", NAME);
        remote.poll();
        for (code, button) in [(KEY_PLUS, Button::Start), (KEY_MINUS, Button::Select)] {
            let events = remote.send(EV_KEY, code, 1);
            assert_eq!(events, [PadEvent::Pressed { pad: FIRST_ID, button }]);
        }
    }

    #[test]
    fn lost_events_release_everything() {
        let mut remote = Fixture::new("dropped", NAME);
        remote.poll();
        remote.send(EV_KEY, KEY_UP, 1);
        assert!(remote.wiimotes.holds_arrow(Arrow::Up));
        remote.send(EV_SYN, SYN_DROPPED, 0);
        assert_eq!(remote.word(), 0);
        assert!(!remote.wiimotes.holds_arrow(Arrow::Up));
    }

    #[test]
    fn sensors_and_other_devices_are_not_opened() {
        for name in ["Nintendo Wii Remote Accelerometer", "Some Keyboard"] {
            let mut other = Fixture::new(&name.len().to_string(), name);
            other.poll();
            assert_eq!(other.wiimotes.count(), 0);
        }
    }
}
