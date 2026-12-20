//! One deliberate shortcut, one Copy command, one read of the new item.
#[derive(Debug, Clone, Copy, PartialEq, Default, serde::Serialize, serde::Deserialize)]
pub enum Mode {
    #[default]
    Side,
    Wheel,
    Off,
}

#[cfg(windows)]
mod imp {
    use crate::bindings::Command as Action;
    use crate::{Shared, change, items};
    use std::sync::Mutex;
    use std::time::{Duration, Instant};
    use windows_sys::Win32::{
        Foundation::{HWND, POINT},
        System::DataExchange::{GetClipboardOwner, GetClipboardSequenceNumber},
        UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    };

    fn pressed(key: u16) -> bool {
        unsafe { GetAsyncKeyState(key as i32) < 0 }
    }
    fn process(w: HWND) -> u32 {
        let mut pid = 0;
        if !w.is_null() {
            unsafe {
                GetWindowThreadProcessId(w, &mut pid);
            }
        }
        pid
    }
    fn game_at_cursor(game: HWND) -> bool {
        unsafe {
            let mut pt = POINT::default();
            !game.is_null()
                && GetForegroundWindow() == game
                && crate::in_game()
                && GetCursorPos(&mut pt) != 0
                && GetAncestor(WindowFromPoint(pt), GA_ROOT) == game
        }
    }
    fn key(vk: u16, up: bool) -> INPUT {
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    dwFlags: if up { KEYEVENTF_KEYUP } else { 0 },
                    ..Default::default()
                },
            },
        }
    }
    fn copy(game: HWND, ctrl: bool) -> bool {
        let keys = [
            key(VK_CONTROL, false),
            key(VK_C, false),
            key(VK_C, true),
            key(VK_CONTROL, true),
        ];
        let batch = if ctrl { &keys[1..3] } else { &keys[..] };
        if !game_at_cursor(game)
            || pressed(VK_CONTROL) != ctrl
            || [VK_C, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN]
                .into_iter()
                .any(pressed)
        {
            return false;
        }
        unsafe {
            SendInput(
                batch.len() as u32,
                batch.as_ptr(),
                std::mem::size_of::<INPUT>() as i32,
            ) == batch.len() as u32
        }
    }

    struct Pending {
        game: HWND,
        seq: u32,
        action: Action,
        when: Instant,
    }
    #[derive(PartialEq, Debug)]
    enum State {
        Waiting,
        Skip,
        Timeout,
        Read,
    }
    impl Pending {
        fn state(&self, window: HWND, now: Instant, sequence: u32) -> State {
            if window != self.game {
                return State::Skip;
            }
            if now.duration_since(self.when) >= Duration::from_millis(650) {
                return State::Timeout;
            }
            if sequence == 0 || sequence == self.seq {
                return State::Waiting;
            }
            State::Read
        }
    }
    #[derive(Default)]
    pub struct Quick {
        deferred: Option<(HWND, Action, Instant)>,
        pending: Option<Pending>,
        restore: Option<(Instant, usize)>,
    }
    impl Quick {
        pub fn reset(&mut self, sh: &Mutex<Shared>) {
            self.deferred = None;
            self.pending = None;
            if let Some((_, tab)) = self.restore.take() {
                change(sh, |m| {
                    m.hud_tab = tab;
                    m.item.clear()
                })
            }
        }
        fn show(&mut self, sh: &Mutex<Shared>, text: impl FnOnce(&mut crate::Model) -> String) {
            change(sh, |m| {
                let tab = self.restore.map_or(m.hud_tab, |r| r.1);
                self.restore = Some((Instant::now() + Duration::from_secs(6), tab));
                m.sim.cancel();
                m.item = text(m);
                m.hud_tab = 1;
            })
        }
        pub fn tick(&mut self, sh: &Mutex<Shared>, event: Option<Action>) {
            let now = Instant::now();
            if let Some((expiry, tab)) = self.restore
                && now >= expiry
            {
                let until = sh.lock().unwrap().model.sim.until;
                if let Some(t) = until.filter(|&t| t > now) {
                    self.restore = Some((t.min(now + Duration::from_millis(150)), tab));
                } else {
                    self.restore = None;
                    change(sh, |m| {
                        m.hud_tab = tab;
                        m.item.clear()
                    });
                }
            }
            if let Some(p) = self.pending.take() {
                let seq = unsafe { GetClipboardSequenceNumber() };
                match p.state(unsafe { GetForegroundWindow() }, now, seq) {
                    State::Skip => return,
                    State::Waiting => {
                        self.pending = Some(p);
                        return;
                    }
                    State::Timeout => self.show(sh, |_| {
                        "Нет описания вещи\nНаведи на предмет и нажми ещё раз.".into()
                    }),
                    State::Read => {
                        let owner = unsafe { GetClipboardOwner() };
                        if !owner.is_null() && process(owner) != process(p.game) {
                            return;
                        }
                        self.show(sh, |m| {
                            items::read_fresh(m, p.action == Action::Pin, seq, p.game)
                        });
                    }
                }
            }
            if let Some(action) = event {
                let game = unsafe { GetForegroundWindow() };
                self.deferred = game_at_cursor(game).then_some((game, action, now));
            }
            if let Some((game, action, start)) = self.deferred.take() {
                if now.duration_since(start) > Duration::from_millis(1200) || !game_at_cursor(game)
                {
                    return;
                }
                if pressed(VK_SHIFT) || pressed(VK_MENU) || pressed(VK_C) {
                    self.deferred = Some((game, action, start));
                    return;
                }
                let ctrl = pressed(VK_CONTROL);
                let seq = unsafe { GetClipboardSequenceNumber() };
                if copy(game, ctrl) {
                    self.pending = Some(Pending {
                        game,
                        seq,
                        action,
                        when: now,
                    })
                }
            }
        }
    }
    #[cfg(test)]
    mod tests {
        use super::*;
        #[test]
        fn never_consume_stale_or_late_data() {
            let when = Instant::now();
            let game = std::ptr::dangling_mut();
            let p = Pending {
                game,
                seq: 22,
                action: Action::Pin,
                when,
            };
            assert_eq!(p.state(game, when, 22), State::Waiting);
            assert_eq!(p.state(game, when, 23), State::Read);
            assert_eq!(
                p.state(game, when + Duration::from_secs(1), 23),
                State::Timeout
            );
            assert_eq!(p.state(std::ptr::null_mut(), when, 23), State::Skip);
        }
        #[test]
        fn restore_prior_tab() {
            let sh = Mutex::new(Shared::default());
            let mut q = Quick::default();
            q.show(&sh, |_| "Обувь".into());
            q.show(&sh, |_| "Оружие".into());
            assert_eq!(sh.lock().unwrap().model.hud_tab, 1);
            q.reset(&sh);
            assert_eq!(sh.lock().unwrap().model.hud_tab, 0)
        }
    }
}

#[cfg(windows)]
pub use imp::Quick;

#[cfg(not(windows))]
#[derive(Default)]
pub struct Quick;
#[cfg(not(windows))]
impl Quick {
    pub fn reset(&mut self, _sh: &std::sync::Mutex<crate::Shared>) {}
    pub fn tick(
        &mut self,
        _sh: &std::sync::Mutex<crate::Shared>,
        _event: Option<crate::bindings::Command>,
    ) {
    }
}
