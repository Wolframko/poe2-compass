//! Periodic and inventory-triggered refreshes. No input is sent to the game.
use super::{Model, Shared, change, character};
use std::{
    sync::Mutex,
    time::{Duration, Instant},
};
use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

const PERIOD: u64 = 120;
const MIN_INTERVAL: u64 = 30;
#[derive(Default)]
pub struct Schedule {
    due: Option<u64>,
    next: u64,
    possible_inventory: Option<u64>,
    previous: Option<u8>,
    retry_swap: bool,
}
impl Schedule {
    fn area_loaded(&mut self, now: u64) {
        self.possible_inventory = None;
        self.due = Some(self.due.unwrap_or(u64::MAX).min(now + 4));
    }
    // All times are monotonic seconds. A key press is only a hint, never proof of a swap.
    fn ready(&mut self, now: u64, keys: Option<u8>) -> bool {
        let Some(keys) = keys else {
            self.previous = None;
            self.possible_inventory = None;
            return false;
        };
        let old = self.previous.replace(keys).unwrap_or(keys);
        self.due.get_or_insert(now + 15);
        let edge = keys & !old;
        if self.possible_inventory.is_some_and(|t| t <= now) {
            self.possible_inventory = None;
        }
        if edge & 1 != 0 {
            if self.possible_inventory.take().is_none() {
                self.possible_inventory = Some(now + 75);
                self.due = Some(now + 10);
            } else {
                self.due = Some(now + 4)
            }
        } else if self.possible_inventory.is_some() {
            if edge & 2 != 0 {
                self.possible_inventory = None;
                self.due = Some(now + 4)
            } else if old & 4 != 0 && keys & 4 == 0 {
                self.retry_swap = true;
                self.due = Some(now + 3)
            }
        }
        let ready = now >= self.next && self.due.is_some_and(|d| now >= d);
        if ready {
            self.due = Some(
                now + if std::mem::take(&mut self.retry_swap) {
                    35
                } else {
                    PERIOD
                },
            );
            self.next = now + MIN_INTERVAL
        }
        ready
    }
}
pub fn enabled() -> bool {
    true
}
#[derive(Default)]
pub struct Monitor {
    schedule: Schedule,
    zones: crate::zone::Watch,
    start: Option<Instant>,
}
pub(crate) fn ram_ok() -> bool {
    let mut m = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    unsafe { GlobalMemoryStatusEx(&mut m) == 0 || m.ullAvailPhys >= 1800 * 1024 * 1024 }
}
pub fn toggle(m: &mut Model) {
    m.prefs.auto_sync = !m.prefs.auto_sync;
    if !m.prefs.auto_sync && m.sync_hero.automatic {
        m.sync_hero.cancel = true;
    }
    m.pob_info = if m.prefs.auto_sync {
        "Автообновление включено для выбранного героя."
    } else {
        "Автообновление выключено."
    }
    .into();
}
impl Monitor {
    pub fn tick(&mut self, sh: &Mutex<Shared>, active: bool, inventory: bool) {
        let now = Instant::now();
        let elapsed = now.duration_since(*self.start.get_or_insert(now)).as_secs();
        let (enabled, blocked, clear) = {
            let s = sh.lock().unwrap();
            let m = &s.model;
            (
                m.prefs.auto_sync && !m.prefs.hero.name.is_empty() && !m.auto_login,
                m.sync_hero.busy || m.pob_refresh || m.auto_retry.is_some_and(|t| now < t),
                m.auto_notice.is_some_and(|t| now >= t),
            )
        };
        if clear {
            change(sh, |m| m.auto_notice = None)
        }
        if !enabled {
            self.schedule = Schedule::default();
            self.zones = Default::default();
            return;
        }
        if active && self.zones.changed(elapsed) {
            self.schedule.area_loaded(elapsed);
        }
        let keys = active.then(|| {
            // A short tap between samples may set only bit 0. Use it as a
            // scheduling hint only, and discard stale taps on focus changes.
            let mask = if self.schedule.previous.is_some() {
                0x8001u16
            } else {
                0x8000
            };
            let down = |k| unsafe { (super::GetAsyncKeyState(k) as u16 & mask != 0) as u8 };
            inventory as u8 | down(0x1b) << 1 | (down(1) | down(2)) << 2
        });
        if blocked {
            // Preserve a second inventory interaction during an in-flight export.
            let previous_next = self.schedule.next;
            self.schedule.next = u64::MAX;
            self.schedule.ready(elapsed, keys);
            self.schedule.next = previous_next;
            return;
        }
        if !self.schedule.ready(elapsed, keys) {
            return;
        }
        if !ram_ok() {
            self.schedule.due = Some(elapsed + 30);
            change(sh, |m| {
                m.pob_info = "Мало свободной памяти. Следующая проверка через 30 сек.".into()
            });
            return;
        }
        change(sh, |m| {
            if !m.prefs.auto_sync
                || m.sync_hero.busy
                || m.prefs.hero.name.is_empty()
                || !m.active
                || m.pob_refresh
            {
                return;
            }
            let (page, details) = (m.sync_hero.page, m.sync_hero.details);
            character::request(m, false);
            m.sync_hero.page = page;
            m.sync_hero.details = details;
            m.sync_hero.automatic = true;
        })
    }
}
pub fn feedback(m: &mut Model, changed: bool, problem: Option<&str>) {
    let now = Instant::now();
    if let Some(reason) = problem {
        m.auto_login = matches!(reason, "auth" | "missing" | "invalid");
        let delay = if reason == "rate" { 600 } else { 120 };
        m.auto_retry = Some(now + Duration::from_secs(delay));
        if m.auto_login {
            m.auto_text = "Автообновление на паузе · Открой «Мой герой»".into();
            m.auto_notice = Some(now + Duration::from_secs(8));
        }
    } else {
        m.auto_login = false;
        m.auto_retry = None;
        if changed {
            m.auto_text = "Экипировка обновлена".into();
            m.auto_notice = Some(now + Duration::from_secs(5))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn idle_game_and_fallback() {
        let mut s = Schedule::default();
        assert!(!s.ready(0, None));
        assert!(!s.ready(500, Some(0)));
        assert!(s.ready(515, Some(0)));
        assert!(!s.ready(634, Some(0)));
        assert!(!s.ready(635, None));
        assert!(s.ready(900, Some(0)));
        assert!(!s.ready(901, Some(0)));
    }
    #[test]
    fn area_trigger_respects_focus_and_rate_limit() {
        let mut s = Schedule::default();
        assert!(!s.ready(0, Some(0)));
        s.area_loaded(2);
        assert!(!s.ready(5, Some(0)));
        assert!(s.ready(6, Some(0)));
        s.area_loaded(9);
        assert!(!s.ready(14, Some(0)));
        assert!(!s.ready(36, None));
        assert!(s.ready(38, Some(0)));
        assert!(!s.ready(39, Some(0)));
    }
    #[test]
    fn one_extra_check_after_swap() {
        let mut s = Schedule::default();
        for (now, keys) in [(0, 0), (1, 1), (2, 0), (3, 4), (4, 0)] {
            assert!(!s.ready(now, Some(keys)));
        }
        assert!(s.ready(7, Some(0)));
        assert!(!s.ready(41, Some(0)));
        assert!(s.ready(42, Some(0)));
        assert!(!s.ready(77, Some(0)));
        assert!(s.ready(162, Some(0)));
    }
    #[test]
    fn inventory_burst() {
        let mut s = Schedule::default();
        for (t, k) in [
            (0, 0),
            (1, 1),
            (2, 0),
            (3, 4),
            (4, 0),
            (5, 4),
            (6, 0),
            (7, 2),
            (8, 0),
        ] {
            assert!(!s.ready(t, Some(k)));
        }
        assert!(s.ready(11, Some(0)));
        assert!(!s.ready(14, Some(1)));
        assert!(!s.ready(18, Some(0)));
        assert!(!s.ready(35, Some(0)));
        assert!(s.ready(41, Some(0)));
    }
}

// Keep the planner's render window off the interactive desktop during automatic jobs.
// A manual sign-in always runs on the user's regular desktop to allow browser consent.
pub struct Worker {
    process: windows_sys::Win32::Foundation::HANDLE,
    desktop: windows_sys::Win32::System::StationsAndDesktops::HDESK,
}
impl Drop for Worker {
    fn drop(&mut self) {
        unsafe {
            windows_sys::Win32::Foundation::CloseHandle(self.process);
            windows_sys::Win32::System::StationsAndDesktops::CloseDesktop(self.desktop);
        }
    }
}
impl Worker {
    pub fn spawn(
        exe: &std::path::Path,
        base: &std::path::Path,
        id: &str,
    ) -> Result<Self, &'static str> {
        use std::{os::windows::ffi::OsStrExt, ptr::null};
        use windows_sys::Win32::{
            Foundation::CloseHandle,
            System::{StationsAndDesktops::*, Threading::*},
        };
        let wide = |s: &std::ffi::OsStr| s.encode_wide().chain([0]).collect::<Vec<_>>();
        let mut name = wide(std::ffi::OsStr::new(&format!("CompassPoB-{id}")));
        let mut env = Vec::new();
        // Keep only system paths required by the portable planner.
        for key in [
            "APPDATA",
            "COMPASS_POB_EXPORT",
            "COMPASS_POB_SILENT",
            "HOMEDRIVE",
            "HOMEPATH",
            "LOCALAPPDATA",
            "PATH",
            "PROGRAMDATA",
            "SYSTEMDRIVE",
            "SYSTEMROOT",
            "TEMP",
            "TMP",
            "USERPROFILE",
            "WINDIR",
        ] {
            let value = match key {
                "COMPASS_POB_EXPORT" => Some(id.into()),
                "COMPASS_POB_SILENT" => Some("1".into()),
                _ => std::env::var_os(key),
            };
            if let Some(value) = value {
                env.extend(format!("{key}=").encode_utf16());
                env.extend(wide(&value));
            }
        }
        env.push(0);
        let mut cmd = wide(std::ffi::OsStr::new(&format!("\"{}\"", exe.display())));
        let start = STARTUPINFOW {
            cb: std::mem::size_of::<STARTUPINFOW>() as u32,
            lpDesktop: name.as_mut_ptr(),
            dwFlags: STARTF_USESHOWWINDOW,
            wShowWindow: 0,
            ..Default::default()
        };
        let mut pi = PROCESS_INFORMATION::default();
        unsafe {
            let desktop = CreateDesktopW(
                name.as_ptr(),
                null(),
                null(),
                0,
                DESKTOP_CREATEWINDOW | DESKTOP_READOBJECTS | DESKTOP_WRITEOBJECTS,
                null(),
            );
            if desktop.is_null() {
                return Err("Windows не разрешила фоновый запуск PoB.");
            }
            if CreateProcessW(
                wide(exe.as_os_str()).as_ptr(),
                cmd.as_mut_ptr(),
                null(),
                null(),
                0,
                CREATE_UNICODE_ENVIRONMENT | BELOW_NORMAL_PRIORITY_CLASS,
                env.as_ptr().cast(),
                wide(base.as_os_str()).as_ptr(),
                &start,
                &mut pi,
            ) == 0
            {
                CloseDesktop(desktop);
                return Err("Не удалось запустить фоновый импорт PoB.");
            }
            CloseHandle(pi.hThread);
            Ok(Self {
                process: pi.hProcess,
                desktop,
            })
        }
    }
    pub fn exited(&self) -> bool {
        unsafe { windows_sys::Win32::System::Threading::WaitForSingleObject(self.process, 0) == 0 }
    }
    pub fn stop(&self) {
        use windows_sys::Win32::System::Threading::*;
        unsafe {
            TerminateProcess(self.process, 1);
            WaitForSingleObject(self.process, 1500);
        }
    }
}
#[cfg(test)]
mod integration {
    use super::*;
    #[test]
    #[ignore = "Uses your current PoB login when COMPASS_TEST_AUTO=1"]
    fn portable_pob_refresh() {
        if std::env::var("COMPASS_TEST_AUTO").as_deref() != Ok("1") {
            return;
        }
        let mut s = Shared::default();
        s.model.prefs =
            serde_json::from_slice(&std::fs::read(crate::prefs_path()).unwrap()).unwrap();
        assert!(s.model.prefs.auto_sync);
        let expected = s.model.prefs.hero.name.clone();
        let count = s.model.prefs.gear.0.len();
        assert!(!expected.is_empty() && count > 0);
        // Only alter the in-memory fixture, never the saved profile or PoB build.
        s.model.prefs.gear.0.clear();
        s.model.active = true;
        let sh = Mutex::new(s);
        let mut monitor = Monitor::default();
        monitor.schedule.area_loaded(0);
        monitor.start = Some(Instant::now() - Duration::from_secs(5));
        monitor.tick(&sh, true, false);
        let job = sh.lock().unwrap().model.sync_hero.pending.take();
        assert_eq!(job, Some(false));
        character::sync(
            &sh,
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(".deps/PoB2"),
            false,
        );
        let m = &sh.lock().unwrap().model;
        assert!(m.auto_notice.is_some(), "{}", m.pob_info);
        assert_eq!(m.checked_at.len(), 8);
        assert!(m.prefs.hero.name == expected && m.prefs.gear.0.len() == count);
        assert!(!m.sync_hero.busy);
        assert!(m.sim.snapshot.is_some());
        if std::env::var("COMPASS_TEST_ENGINE").as_deref() == Ok("1") {
            crate::simulate::verify_engine(m);
        }
    }
    #[test]
    fn auto_pauses_for_auth() {
        let mut m = Model::default();
        feedback(&mut m, false, Some("auth"));
        assert!(m.auto_login && m.auto_notice.is_some());
        feedback(&mut m, false, None);
        assert!(!m.auto_login);
        feedback(&mut m, false, Some("rate"));
        assert!(
            m.auto_retry
                .unwrap()
                .saturating_duration_since(Instant::now())
                .as_secs()
                >= 590
        );
    }
}
