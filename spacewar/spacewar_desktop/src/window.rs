//! Opens the game window, by default covering the whole screen.
//!
//! minifb has no fullscreen mode. `Scale::FitScreen` only picks a power-of-two
//! size (960×960 on a 1080p screen) and pins it with size hints. On X11 the
//! window manager is therefore asked for fullscreen over a second connection;
//! minifb follows the resulting size, and [`Letterbox`](crate::Letterbox) keeps
//! the playfield square and centred.

use minifb::{Scale, ScaleMode, Window, WindowOptions};

pub fn open_window(
    title: &str, width: usize, height: usize, windowed: bool,
) -> minifb::Result<Window> {
    let options = WindowOptions {
        borderless: !windowed,
        title: windowed,
        resize: false,
        scale: if windowed || cfg!(target_os = "linux") { Scale::X1 } else { Scale::FitScreen },
        // Letterbox delivers frames of the window's own size.
        scale_mode: ScaleMode::UpperLeft,
        topmost: !windowed,
        ..WindowOptions::default()
    };
    let mut window = Window::new(title, width, height, options)?;
    window.set_target_fps(0);
    if !windowed {
        window.set_cursor_visibility(false);
        #[cfg(target_os = "linux")]
        {
            if let Err(error) = x11::make_fullscreen(&window) {
                eprintln!("could not switch to fullscreen: {error}");
            }
            // Let minifb see its new size before the first frame is drawn.
            window.update();
        }
    }
    Ok(window)
}

#[cfg(target_os = "linux")]
mod x11 {
    use std::error::Error;
    use std::thread::sleep;
    use std::time::{Duration, Instant};

    use minifb::{HasWindowHandle, Window};
    use raw_window_handle::RawWindowHandle;
    use x11rb::connection::Connection;
    use x11rb::properties::WmSizeHints;
    use x11rb::protocol::xproto::{
        AtomEnum, ClientMessageEvent, ConfigureWindowAux, ConnectionExt, EventMask, StackMode,
    };
    use x11rb::rust_connection::RustConnection;

    type Result<T> = std::result::Result<T, Box<dyn Error>>;

    x11rb::atom_manager! {
        Atoms: AtomsCookie {
            _NET_SUPPORTING_WM_CHECK,
            _NET_WM_STATE,
            _NET_WM_STATE_FULLSCREEN,
        }
    }

    const POLL: Duration = Duration::from_millis(20);
    const RESEND: Duration = Duration::from_millis(200);
    const TIMEOUT: Duration = Duration::from_secs(2);
    /// How long a size other than the full screen must hold to be accepted as
    /// that of one monitor among several.
    const SETTLE: Duration = Duration::from_millis(400);

    const STATE_ADD: u32 = 1;
    const SOURCE_APPLICATION: u32 = 1;

    struct Target {
        conn: RustConnection,
        atoms: Atoms,
        root: u32,
        window: u32,
        screen: (u16, u16),
    }

    pub fn make_fullscreen(window: &Window) -> Result<()> {
        let id = match window.window_handle().map(|handle| handle.as_raw()) {
            Ok(RawWindowHandle::Xlib(handle)) => u32::try_from(handle.window)?,
            // Under Wayland minifb's handle is not an X11 window.
            _ => return Err("not an X11 window".into()),
        };
        let (conn, screen_number) = x11rb::connect(None)?;
        let atoms = Atoms::new(&conn)?.reply()?;
        let screen = &conn.setup().roots[screen_number];
        let (root, screen) =
            (screen.root, (screen.width_in_pixels, screen.height_in_pixels));
        let target = Target { conn, atoms, root, window: id, screen };

        target.relax_size_hints()?;
        if target.window_manager_present()? && target.request_from_window_manager()? {
            return Ok(());
        }
        target.resize_directly()
    }

    impl Target {
        /// Window managers refuse to resize a window whose minimum and
        /// maximum size are equal.
        fn relax_size_hints(&self) -> Result<()> {
            let mut hints = WmSizeHints::get_normal_hints(&self.conn, self.window)?
                .reply()?
                .unwrap_or_default();
            hints.min_size = None;
            hints.max_size = None;
            hints.set_normal_hints(&self.conn, self.window)?.check()?;
            Ok(())
        }

        fn window_manager_present(&self) -> Result<bool> {
            let owner = self.window_property(self.root)?;
            // A window manager that has gone leaves a stale id behind; a live
            // one names its window on that window too.
            Ok(match owner {
                Some(owner) => self.window_property(owner).unwrap_or(None) == Some(owner),
                None => false,
            })
        }

        fn window_property(&self, window: u32) -> Result<Option<u32>> {
            let reply = self.conn
                .get_property(false, window, self.atoms._NET_SUPPORTING_WM_CHECK,
                    AtomEnum::WINDOW, 0, 1)?
                .reply()?;
            let value = reply.value32().and_then(|mut values| values.next());
            Ok(value)
        }

        /// Mapping is asynchronous and a request for a window that is not yet
        /// managed is lost, so repeat it until it has taken effect.
        fn request_from_window_manager(&self) -> Result<bool> {
            let start = Instant::now();
            let mut last_request: Option<Instant> = None;
            let mut size = self.size()?;
            let mut size_since = start;
            while start.elapsed() < TIMEOUT {
                let now_size = self.size()?;
                if now_size != size {
                    size = now_size;
                    size_since = Instant::now();
                }
                if self.is_fullscreen()? {
                    if size == self.screen || size_since.elapsed() >= SETTLE {
                        return Ok(true);
                    }
                } else if last_request.is_none_or(|sent| sent.elapsed() >= RESEND) {
                    self.send_request()?;
                    last_request = Some(Instant::now());
                }
                sleep(POLL);
            }
            Ok(false)
        }

        fn send_request(&self) -> Result<()> {
            let message = ClientMessageEvent::new(32, self.window, self.atoms._NET_WM_STATE,
                [STATE_ADD, self.atoms._NET_WM_STATE_FULLSCREEN, 0, SOURCE_APPLICATION, 0]);
            self.conn
                .send_event(false, self.root,
                    EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY, message)?
                .check()?;
            Ok(())
        }

        fn is_fullscreen(&self) -> Result<bool> {
            let reply = self.conn
                .get_property(false, self.window, self.atoms._NET_WM_STATE, AtomEnum::ATOM, 0, 64)?
                .reply()?;
            let fullscreen = reply
                .value32()
                .is_some_and(|mut atoms| atoms.any(|a| a == self.atoms._NET_WM_STATE_FULLSCREEN));
            Ok(fullscreen)
        }

        fn size(&self) -> Result<(u16, u16)> {
            let geometry = self.conn.get_geometry(self.window)?.reply()?;
            Ok((geometry.width, geometry.height))
        }

        fn resize_directly(&self) -> Result<()> {
            let (width, height) = self.screen;
            self.conn
                .configure_window(self.window, &ConfigureWindowAux::new()
                    .x(0)
                    .y(0)
                    .width(u32::from(width))
                    .height(u32::from(height))
                    .stack_mode(StackMode::ABOVE))?
                .check()?;
            let start = Instant::now();
            while self.size()? != self.screen {
                if start.elapsed() >= TIMEOUT {
                    return Err("the window did not reach the size of the screen".into());
                }
                sleep(POLL);
            }
            Ok(())
        }
    }
}
