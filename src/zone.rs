//! Read new area generation markers only. No chat, area names or seeds are saved.
use std::io::{self, Read, Seek, SeekFrom};
#[cfg(windows)]
use std::path::PathBuf;

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ZoneEvent {
    pub area_id: String,
    pub level: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct CampaignReward {
    pub zone_ru: &'static str,
    pub reward: &'static str,
    pub how: &'static str,
}

/// Permanent character rewards in PoE 2 campaign zones (keyed by Client.txt area ID).
pub fn campaign_reward(area_id: &str) -> Option<CampaignReward> {
    // Strip Cruel prefix/suffix variations so both Normal and Cruel match cleanly.
    let key = area_id.trim();
    let base = key.strip_suffix("_C").unwrap_or(key);
    match base {
        // Act 1
        "G1_2" => Some(CampaignReward {
            zone_ru: "Чистополье",
            reward: "+10% к сопротивлению холоду",
            how: "Убей Бейру из Гнилой стаи",
        }),
        "G1_4" => Some(CampaignReward {
            zone_ru: "Охотничьи угодья",
            reward: "+2 очка пассивок",
            how: "Убей Ворона-колокольщика (Crowbell)",
        }),
        "G1_5" => Some(CampaignReward {
            zone_ru: "Фрейторн",
            reward: "+30 к духу",
            how: "Победи Короля в тумане",
        }),
        "G1_7" => Some(CampaignReward {
            zone_ru: "Фермерские земли Огама",
            reward: "+2 очка пассивок",
            how: "Найди Лютню Уны и сдай в лагере",
        }),
        "G1_9" => Some(CampaignReward {
            zone_ru: "Поместье Огама",
            reward: "+20 к максимуму здоровья",
            how: "Убей Свечемасса (Candlemass)",
        }),
        // Act 2
        "G2_2" => Some(CampaignReward {
            zone_ru: "Кет",
            reward: "+2 очка пассивок",
            how: "Убей Кабалу, Королеву-душительницу",
        }),
        "G2_3" => Some(CampaignReward {
            zone_ru: "Долина титанов",
            reward: "Бонус реликвии (обереги / флаконы)",
            how: "Вставь реликвии в алтарь",
        }),
        "G2_8" => Some(CampaignReward {
            zone_ru: "Шпили Десхар",
            reward: "+10% к сопротивлению молнии",
            how: "Найди сестёр Гарукхан",
        }),
        "G2_9" => Some(CampaignReward {
            zone_ru: "Десхар",
            reward: "+2 очка пассивок",
            how: "Найди последнее письмо и сдай Шамбрину",
        }),
        // Act 3
        "G3_2" => Some(CampaignReward {
            zone_ru: "Руины джунглей",
            reward: "+2 очка пассивок",
            how: "Убей Могучую серебряную спину",
        }),
        "G3_3" => Some(CampaignReward {
            zone_ru: "Ядовитые склепы",
            reward: "Постоянный эликсир Серви",
            how: "Найди труп-флакон и сдай Серви",
        }),
        "G3_4" => Some(CampaignReward {
            zone_ru: "Болото Азака",
            reward: "+30 к духу",
            how: "Убей Игнагдук, Болотную ведьму",
        }),
        "G3_7" => Some(CampaignReward {
            zone_ru: "Джиквани, Машинариум",
            reward: "+10% к сопротивлению огню",
            how: "Убей Черночелюстного (Blackjaw)",
        }),
        "G3_11" => Some(CampaignReward {
            zone_ru: "Аггорат",
            reward: "+2 очка пассивок",
            how: "Принеси в жертву Жертвенное сердце",
        }),
        _ => None,
    }
}

#[cfg(windows)]
fn client_log(pid: u32) -> Option<PathBuf> {
    use std::{ffi::OsString, os::windows::ffi::OsStringExt};
    use windows_sys::Win32::{
        Foundation::CloseHandle,
        System::Threading::{
            OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
        },
    };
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

fn parse_generated(line: &[u8]) -> Option<ZoneEvent> {
    let line = std::str::from_utf8(line).ok()?;
    let (head, rest) = line.split_once('[')?;
    if head.split_ascii_whitespace().count() != 4 {
        return None;
    }
    let (pid, data) = rest
        .strip_prefix("DEBUG Client ")?
        .split_once("] Generating level ")?;
    pid.parse::<u32>().ok()?;
    let (level_str, after_area) = data.split_once(" area \"")?;
    let level = level_str.parse::<u32>().ok()?;
    let area_id = after_area.split('"').next()?;
    if area_id.is_empty() || area_id.len() > 64 {
        return None;
    }
    Some(ZoneEvent {
        area_id: area_id.to_string(),
        level,
    })
}

const LIMIT: u64 = 64 * 1024;
#[derive(Default)]
struct Tail(Option<u64>);
impl Tail {
    fn check(&mut self, mut log: impl Read + Seek) -> io::Result<Option<ZoneEvent>> {
        let end = log.seek(SeekFrom::End(0))?;
        let Some(pos) = self.0 else {
            self.0 = Some(end);
            return Ok(None);
        };
        if pos == end {
            return Ok(None);
        }
        let start = if end < pos { 0 } else { pos }.max(end.saturating_sub(LIMIT));
        log.seek(SeekFrom::Start(start))?;
        let mut bytes = Vec::new();
        log.take(end - start).read_to_end(&mut bytes)?;
        let Some(i) = bytes.iter().rposition(|b| *b == b'\n') else {
            if bytes.len() as u64 >= LIMIT {
                self.0 = Some(end);
            }
            return Ok(None);
        };
        self.0 = Some(start + i as u64 + 1);
        Ok(bytes[..i]
            .split(|b| *b == b'\n')
            .filter_map(parse_generated)
            .last())
    }
}

#[derive(Default)]
pub struct Watch {
    #[cfg(windows)]
    next: u64,
    #[cfg(windows)]
    source: Option<(u32, PathBuf, Tail)>,
}

impl Watch {
    #[cfg(windows)]
    pub fn poll(&mut self, now: u64) -> Option<ZoneEvent> {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            GetForegroundWindow, GetWindowThreadProcessId,
        };
        if now < self.next {
            return None;
        }
        self.next = now + 1;
        let mut pid = 0;
        unsafe {
            GetWindowThreadProcessId(GetForegroundWindow(), &mut pid);
        }
        if pid == 0 {
            return None;
        }
        if self.source.as_ref().is_none_or(|s| s.0 != pid) {
            self.source = client_log(pid).map(|p| (pid, p, Tail::default()));
        }
        let Some((_, path, tail)) = &mut self.source else {
            self.next = now + 15;
            return None;
        };
        match std::fs::File::open(path).and_then(|file| tail.check(file)) {
            Ok(event) => event,
            Err(_) => {
                self.next = now + 15;
                None
            }
        }
    }

    #[cfg(not(windows))]
    pub fn poll(&mut self, _now: u64) -> Option<ZoneEvent> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    const ZONE: &str = "2026/12/20 19:35:12 23317390 2caa05ff [DEBUG Client 19664] Generating level 16 area \"G1_7\" with seed 123\r\n";

    #[test]
    fn only_new_complete_area_lines() {
        let mut tail = Tail::default();
        let mut data = ZONE.to_string();
        assert!(tail.check(Cursor::new(&data)).unwrap().is_none());
        data.push_str(&format!(
            "2026/12/20 19:40:00 23319000 11111111 [INFO Client 1] #Name: {ZONE}"
        ));
        data.push_str(&ZONE[..70]);
        assert!(tail.check(Cursor::new(&data)).unwrap().is_none());
        data.push_str(&ZONE[70..]);
        let ev = tail.check(Cursor::new(&data)).unwrap().unwrap();
        assert_eq!(ev.area_id, "G1_7");
        assert_eq!(ev.level, 16);
        assert!(campaign_reward(&ev.area_id).unwrap().reward.contains("+2"));
        assert!(tail.check(Cursor::new(&data)).unwrap().is_none());
        assert!(tail.check(Cursor::new(ZONE)).unwrap().is_some());
    }

    #[test]
    fn oversized_bursts_coalesce() {
        let mut tail = Tail(Some(0));
        let data = "x".repeat(LIMIT as usize * 2) + "\n" + ZONE + ZONE;
        assert_eq!(
            tail.check(Cursor::new(&data)).unwrap().unwrap().area_id,
            "G1_7"
        );
        assert!(tail.check(Cursor::new(&data)).unwrap().is_none());
    }
}
