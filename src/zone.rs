//! Read new area generation markers only. No chat, area names or seeds are saved.
use std::{
    fs::File,
    io::{self, Read, Seek, SeekFrom},
    path::PathBuf,
};
use windows_sys::Win32::{
    Foundation::CloseHandle,
    System::Threading::{
        OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
    },
    UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId},
};

fn client_log(pid: u32) -> Option<PathBuf> {
    use std::{ffi::OsString, os::windows::ffi::OsStringExt};
    // Only query the executable path to find the active installation.
    let mut path = [0u16; 4096];
    let mut size = path.len() as u32;
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return None;
        }
        let ok = QueryFullProcessImageNameW(handle, 0, path.as_mut_ptr(), &mut size);
        CloseHandle(handle);
        if ok == 0 {
            return None;
        }
    }
    let exe = PathBuf::from(OsString::from_wide(&path[..size as usize]));
    let name = exe.file_name()?.to_str()?.to_ascii_lowercase();
    if !name.starts_with("pathofexile") || !name.ends_with(".exe") {
        return None;
    }
    Some(exe.parent()?.join("logs").join("Client.txt"))
}

fn generated(line: &[u8]) -> bool {
    let Ok(line) = std::str::from_utf8(line) else {
        return false;
    };
    let Some((head, rest)) = line.split_once('[') else {
        return false;
    };
    if head.split_ascii_whitespace().count() != 4 {
        return false;
    }
    let Some((pid, data)) = rest
        .strip_prefix("DEBUG Client ")
        .and_then(|s| s.split_once("] Generating level "))
    else {
        return false;
    };
    pid.parse::<u32>().is_ok()
        && data
            .split_once(" area \"")
            .is_some_and(|(level, _)| level.parse::<u32>().is_ok())
}

const LIMIT: u64 = 64 * 1024;
#[derive(Default)]
struct Tail(Option<u64>);
impl Tail {
    fn check(&mut self, mut log: impl Read + Seek) -> io::Result<bool> {
        let end = log.seek(SeekFrom::End(0))?;
        let Some(pos) = self.0 else {
            self.0 = Some(end);
            return Ok(false);
        };
        if pos == end {
            return Ok(false);
        }
        let start = if end < pos { 0 } else { pos }.max(end.saturating_sub(LIMIT));
        log.seek(SeekFrom::Start(start))?;
        let mut bytes = Vec::new();
        log.take(end - start).read_to_end(&mut bytes)?;
        // Reread an incomplete line next time, without retaining its contents.
        let Some(i) = bytes.iter().rposition(|b| *b == b'\n') else {
            if bytes.len() as u64 >= LIMIT {
                self.0 = Some(end);
            }
            return Ok(false);
        };
        self.0 = Some(start + i as u64 + 1);
        Ok(bytes[..i].split(|b| *b == b'\n').any(generated))
    }
}

#[derive(Default)]
pub struct Watch {
    next: u64,
    source: Option<(u32, PathBuf, Tail)>,
}
impl Watch {
    pub fn changed(&mut self, now: u64) -> bool {
        if now < self.next {
            return false;
        }
        self.next = now + 1;
        let mut pid = 0;
        unsafe {
            GetWindowThreadProcessId(GetForegroundWindow(), &mut pid);
        }
        if pid == 0 {
            return false;
        }
        if self.source.as_ref().is_none_or(|s| s.0 != pid) {
            self.source = client_log(pid).map(|p| (pid, p, Tail::default()));
        }
        let Some((_, path, tail)) = &mut self.source else {
            self.next = now + 15;
            return false;
        };
        match File::open(path).and_then(|file| tail.check(file)) {
            Ok(event) => event,
            Err(_) => {
                self.next = now + 15;
                false
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    const ZONE: &str = "2026/12/20 19:35:12 23317390 2caa05ff [DEBUG Client 19664] Generating level 16 area \"G2_1\" with seed 123\r\n";
    #[test]
    fn only_new_complete_area_lines() {
        let mut tail = Tail::default();
        let mut data = ZONE.to_string();
        assert!(!tail.check(Cursor::new(&data)).unwrap());
        data.push_str(&format!(
            "2026/12/20 19:40:00 23319000 11111111 [INFO Client 1] #Name: {ZONE}"
        ));
        data.push_str(&ZONE[..70]);
        assert!(!tail.check(Cursor::new(&data)).unwrap());
        data.push_str(&ZONE[70..]);
        assert!(tail.check(Cursor::new(&data)).unwrap());
        assert!(!tail.check(Cursor::new(&data)).unwrap());
        assert!(tail.check(Cursor::new(ZONE)).unwrap());
    }
    #[test]
    #[ignore = "Requires COMPASS_TEST_GAME_PID and a recent area load"]
    fn recent_client_log() {
        let pid = std::env::var("COMPASS_TEST_GAME_PID")
            .unwrap()
            .parse()
            .unwrap();
        let path = client_log(pid).unwrap();
        let file = File::open(path).unwrap();
        let mut tail = Tail(Some(0));
        assert!(tail.check(&file).unwrap());
        assert!(!tail.check(&file).unwrap());
    }
    #[test]
    fn oversized_bursts_coalesce() {
        let mut tail = Tail(Some(0));
        let data = "x".repeat(LIMIT as usize * 2) + "\n" + ZONE + ZONE;
        assert!(tail.check(Cursor::new(&data)).unwrap());
        assert!(!tail.check(Cursor::new(&data)).unwrap());
    }
}
