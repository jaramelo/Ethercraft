//! Xbox-style controllers through Windows' own XInput library, loaded at run
//! time so a machine without it simply has no controller.

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pad {
    pub buttons: u16,
    pub left_trigger: bool,
    pub right_trigger: bool,
    /// Sticks after the dead zone, -1..=1, up and right positive.
    pub left: [f64; 2],
    pub right: [f64; 2],
}

const DEAD: f64 = 0.24;

/// Raw stick to -1..=1, starting from zero at the edge of the dead zone.
fn stick(x: i16, y: i16) -> [f64; 2] {
    let (x, y) = (f64::from(x) / 32767.0, f64::from(y) / 32767.0);
    let length = x.hypot(y);
    if length < DEAD {
        return [0.0; 2];
    }
    let scale = ((length.min(1.0) - DEAD) / (1.0 - DEAD)) / length;
    [x * scale, y * scale]
}

#[cfg(windows)]
mod xinput {
    #[repr(C)]
    #[derive(Default)]
    pub struct State {
        pub packet: u32,
        pub buttons: u16,
        pub triggers: [u8; 2],
        pub sticks: [i16; 4],
    }
    pub type GetState = unsafe extern "system" fn(u32, *mut State) -> u32;

    extern "system" {
        fn LoadLibraryA(name: *const u8) -> isize;
        fn GetProcAddress(module: isize, name: *const u8) -> *const std::ffi::c_void;
    }

    pub fn load() -> Option<GetState> {
        ["xinput1_4.dll\0", "xinput9_1_0.dll\0"].iter().find_map(|name| {
            // SAFETY: both strings end in NUL, and XInputGetState has exactly
            // the signature of `GetState` in every version of the library,
            // which stays loaded until the process exits.
            unsafe {
                let module = LoadLibraryA(name.as_ptr());
                if module == 0 {
                    return None;
                }
                let f = GetProcAddress(module, "XInputGetState\0".as_ptr());
                (!f.is_null()).then(|| std::mem::transmute::<*const std::ffi::c_void, GetState>(f))
            }
        })
    }
}

/// Polls the first connected controller. Asking about empty ports is slow, so
/// while nothing is connected it only looks again every two seconds.
#[derive(Default)]
pub struct Gamepad {
    #[cfg(windows)]
    get_state: Option<Option<xinput::GetState>>,
    port: Option<u32>,
    retry_s: f64,
}

impl Gamepad {
    #[cfg(windows)]
    pub fn poll(&mut self, dt: f64) -> Option<Pad> {
        let get_state = (*self.get_state.get_or_insert_with(xinput::load))?;
        let read = |port: u32| {
            let mut s = xinput::State::default();
            // SAFETY: `s` is a live, writable XINPUT_STATE for the whole call.
            (unsafe { get_state(port, &mut s) } == 0).then(|| Pad {
                buttons: s.buttons,
                left_trigger: s.triggers[0] > 60,
                right_trigger: s.triggers[1] > 60,
                left: stick(s.sticks[0], s.sticks[1]),
                right: stick(s.sticks[2], s.sticks[3]),
            })
        };
        if let Some(port) = self.port {
            let pad = read(port);
            if pad.is_none() {
                self.port = None;
            }
            return pad;
        }
        self.retry_s -= dt;
        if self.retry_s > 0.0 {
            return None;
        }
        self.retry_s = 2.0;
        self.port = (0..4).find(|p| read(*p).is_some());
        self.port.and_then(read)
    }

    #[cfg(not(windows))]
    pub fn poll(&mut self, _dt: f64) -> Option<Pad> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sticks_have_a_dead_zone_and_reach_full_scale_and_polling_is_safe() {
        assert_eq!(stick(5000, -5000), [0.0; 2]);
        assert!((stick(32767, 0)[0] - 1.0).abs() < 1e-9);
        assert!((stick(0, i16::MIN)[1] + 1.0).abs() < 1e-3);
        #[cfg(windows)]
        assert_eq!(std::mem::size_of::<xinput::State>(), 16);
        let _ = Gamepad::default().poll(0.016);
    }
}
