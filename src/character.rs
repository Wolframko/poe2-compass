//! One-shot export jobs in our portable copy of Path of Building.
//! There is no API client in Compass. PoB owns the entire login and import.
use super::{Model, Shared, change, items::Gear, pob};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
};

#[derive(Default, Clone, PartialEq, Deserialize, Serialize)]
pub struct Hero {
    pub name: String,
    pub class: String,
    pub level: u8,
    pub league: String,
    #[serde(default)]
    pub skills: Vec<Skill>,
    #[serde(default)]
    pub nodes: Vec<u32>,
}
#[derive(Clone, PartialEq, Deserialize, Serialize)]
pub struct Skill {
    pub name: String,
    pub supports: Vec<String>,
}
#[derive(Default, Clone, PartialEq)]
pub struct Sync {
    pub pending: Option<bool>,
    pub automatic: bool,
    pub logout: bool,
    pub busy: bool,
    pub cancel: bool,
    pub heroes: Vec<Hero>,
    pub selected: Option<usize>,
    pub page: usize,
    pub details: bool,
}
impl Hero {
    pub fn display(&self) -> String {
        let class = match self.class.as_str() {
            "Druid" => "Друид",
            "Huntress" => "Охотница",
            "Ranger" => "Лучница",
            "Witch" => "Ведьма",
            "Warrior" => "Воин",
            "Mercenary" => "Наёмник",
            "Monk" => "Монах",
            "Sorceress" => "Волшебница",
            "Shadow" => "Бандит",
            "Duelist" => "Дуэлянт",
            other => other,
        };
        format!("{class} · ур. {}", self.level)
    }
}
pub fn request(m: &mut Model, choose: bool) {
    if m.sync_hero.busy {
        return;
    }
    m.sync_hero = Sync {
        pending: Some(choose),
        busy: true,
        ..Default::default()
    };
    m.pob_info = "Запускаю Path of Building в фоне…".into();
}
pub fn logout(m: &mut Model) {
    if m.sync_hero.busy {
        return;
    }
    request(m, false);
    m.sync_hero.logout = true;
    m.pob_info = "Завершаю сеанс в Path of Building…".into();
}
fn disconnect(m: &mut Model) {
    m.checked_at.clear();
    m.sim.invalidate();
    m.prefs.dps_skill.clear();
    m.prefs.hero = Hero::default();
    m.prefs.pob_hero.clear();
    m.prefs.pob = Default::default();
    m.prefs.pob_watch = false;
    m.auto_notice = None;
    m.auto_retry = None;
    m.auto_login = false;
    m.item.clear();
    m.hero_tab = 0;
    m.pob_info = "Вы вышли из PoB. Автообновление приостановлено.".into();
}
fn decode(s: &str) -> Result<(Hero, Gear), &'static str> {
    let mut hero: Hero =
        serde_json::from_str(s).map_err(|_| "PoB вернул неполные данные героя.")?;
    if hero.name.is_empty() || hero.level == 0 || hero.level > 100 || hero.class.is_empty() {
        return Err("Проверь выбранного персонажа в PoB.");
    }
    hero.nodes.sort_unstable();
    hero.nodes.dedup();
    Ok((hero, pob::json_gear(s)?))
}
struct Job(PathBuf);
impl Drop for Job {
    fn drop(&mut self) {
        for file in [
            "logout",
            "target",
            "state",
            "select",
            "cancel",
            "list.json",
            "character.json",
        ] {
            let _ = fs::remove_file(self.0.join(file));
        }
        let _ = fs::remove_dir(&self.0);
    }
}
#[cfg(windows)]
fn read(dir: &Path, file: &str) -> Option<String> {
    let path = dir.join(file);
    let meta = path.symlink_metadata().ok()?;
    if !meta.is_file() || meta.len() > 8 * 1024 * 1024 {
        return None;
    }
    fs::read_to_string(path).ok()
}
fn message(phase: &str) -> &'static str {
    match phase {
        "signedout" => "Сеанс PoB завершён.",
        "browser" => "Подтверди вход Path of Building на сайте PoE в браузере.",
        "list" => "Получаю список персонажей…",
        "choose" => "Выбери персонажа для импорта.",
        "character" => "Загружаю экипировку, умения и пассивки…",
        "auth" => "Вход не завершён. Повтори попытку и подтверди доступ в браузере.",
        "missing" => "Герой недоступен. Нажми «Выбрать героя».",
        "network" => "PoB не получил данные. Проверь подключение и доступ к персонажу.",
        "empty" => "В PoB нет доступных персонажей Path of Exile 2.",
        "rate" => "Слишком много запросов. Повтори попытку позже.",
        "timeout" => "PoB не успел завершить импорт. Попробуй снова.",
        "cancelled" => "Импорт отменён. Текущие вещи сохранены.",
        "invalid" => "PoB не смог экспортировать героя. Проверь версию модуля.",
        "saved" | "done" => "Проверяю данные персонажа…",
        _ => "Не удалось завершить импорт. Текущий комплект сохранён.",
    }
}

#[cfg(windows)]
fn hide_child(pid: u32) {
    use windows_sys::Win32::{Foundation::HWND, UI::WindowsAndMessaging::*};
    unsafe extern "system" fn visit(hwnd: HWND, p: isize) -> i32 {
        let mut owner = 0;
        unsafe {
            GetWindowThreadProcessId(hwnd, &mut owner);
            if owner == p as u32 && IsWindowVisible(hwnd) != 0 {
                ShowWindowAsync(hwnd, SW_HIDE);
            }
        }
        1
    }
    unsafe {
        EnumWindows(Some(visit), pid as isize);
    }
}

#[cfg(windows)]
fn run(
    sh: &Mutex<Shared>,
    base: &Path,
    choose: bool,
    automatic: bool,
    logout: bool,
) -> Result<Option<(Hero, Gear, Option<std::sync::Arc<str>>)>, &'static str> {
    use std::{
        os::windows::process::CommandExt,
        process::Command,
        thread,
        time::{Duration, Instant, SystemTime, UNIX_EPOCH},
    };
    enum Planner {
        Manual(std::process::Child),
        Auto(crate::auto::Worker),
    }

    let exe = base.join("Path of Building-PoE2.exe");
    if !exe.is_file()
        || !base.join("Modules/CompassExport.lua").is_file()
        || !read(base, "Modules/Main.lua").is_some_and(|s| s.contains("COMPASS_POB_EXPORT"))
    {
        return Err("Модуль импорта PoB 2 не установлен. См. START.txt.");
    }
    if sh.lock().unwrap().model.sync_hero.cancel {
        return Err(message("cancelled"));
    }
    let id = format!(
        "{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis()
    );
    let path = base.join(format!("compass-{id}"));
    let io_err = "Нет доступа к папке экспорта PoB.";
    fs::create_dir(&path).map_err(|_| io_err)?;
    let dir = Job(path);
    let target = if choose {
        "*".into()
    } else {
        sh.lock().unwrap().model.prefs.hero.name.clone()
    };
    if !target.is_empty() {
        fs::write(dir.0.join("target"), &target).map_err(|_| io_err)?;
    }
    if logout {
        if automatic
            || !read(base, "Modules/CompassExport.lua")
                .is_some_and(|s| s.contains("logoutApiButton.onClick"))
        {
            return Err("Обнови модуль PoB для выхода.");
        }
        fs::write(dir.0.join("logout"), "1").map_err(|_| io_err)?;
    }
    let mut child = if automatic || logout {
        if !read(base, "Modules/CompassExport.lua")
            .is_some_and(|s| s.contains("COMPASS_POB_SILENT"))
        {
            return Err(message("invalid"));
        }
        if !logout && (target.is_empty() || choose) {
            return Err(message("missing"));
        }
        Planner::Auto(crate::auto::Worker::spawn(&exe, base, &id)?)
    } else {
        Planner::Manual(
            Command::new(exe)
                .current_dir(base)
                .env("COMPASS_POB_EXPORT", id)
                .show_window(0)
                .spawn()
                .map_err(|_| "Не удалось запустить PoB 2.")?,
        )
    };
    let start = Instant::now();
    let mut state = String::new();
    let mut cancelling = None;
    let mut finished = None;
    let mut expected = target;
    loop {
        let exited = match &mut child {
            Planner::Manual(p) => {
                if matches!(p.try_wait(), Ok(Some(_))) {
                    true
                } else {
                    hide_child(p.id());
                    false
                }
            }
            Planner::Auto(p) => p.exited(),
        };
        let (cancel, pick) = {
            let mut s = sh.lock().unwrap();
            (
                s.stop || s.model.sync_hero.cancel,
                s.model.sync_hero.selected.take(),
            )
        };
        if let Some(i) = pick {
            change(sh, |m| {
                if let Some(hero) = m.sync_hero.heroes.get(i) {
                    expected = hero.name.clone();
                }
                m.sync_hero.heroes.clear();
            });
            let _ = fs::write(dir.0.join("select"), (i + 1).to_string());
        }
        if let Some(next) = read(&dir.0, "state").filter(|s| !s.is_empty() && *s != state) {
            state = next;
            let heroes = if state == "choose" {
                read(&dir.0, "list.json")
                    .and_then(|s| serde_json::from_str::<Vec<Hero>>(&s).ok())
                    .unwrap_or_default()
            } else {
                Vec::new()
            };
            change(sh, |m| {
                m.pob_info = message(&state).into();
                m.sync_hero.heroes = heroes;
            });
            if !matches!(
                state.as_str(),
                "browser" | "list" | "choose" | "character" | "saved"
            ) {
                finished = Some(Instant::now());
            }
        }
        let expired = (automatic && start.elapsed().as_secs() > 45)
            || start.elapsed().as_secs() > 270
            || (state.is_empty() && start.elapsed().as_secs() > 45);
        if (cancel || expired) && cancelling.is_none() {
            cancelling = Some(Instant::now());
            let _ = fs::write(dir.0.join("cancel"), "1");
        }
        if exited {
            break;
        }
        if cancelling
            .or(finished)
            .is_some_and(|t| t.elapsed() > Duration::from_secs(6))
        {
            match &mut child {
                Planner::Manual(p) => {
                    let _ = p.kill();
                    let _ = p.wait();
                }
                Planner::Auto(p) => p.stop(),
            }
            break;
        }
        thread::sleep(Duration::from_millis(if start.elapsed().as_secs() < 2 {
            20
        } else {
            130
        }));
    }
    if cancelling.is_some() {
        return Err(message("timeout"));
    }
    if matches!(
        state.as_str(),
        "browser" | "list" | "choose" | "character" | "saved"
    ) {
        return Err("PoB закрылся до завершения импорта.");
    }
    if logout && state == "signedout" {
        return Ok(None);
    }
    if logout || state != "done" {
        return Err(message(&state));
    }
    let raw = read(&dir.0, "character.json").ok_or(io_err)?;
    let result = decode(&raw)?;
    if !expected.is_empty() && expected != result.0.name {
        return Err("Персонаж изменился. Выбери героя заново.");
    }
    let snapshot = serde_json::from_str::<serde_json::Value>(&raw)
        .ok()
        .and_then(|v| {
            v.get("simulation")
                .filter(|c| {
                    c["name"] == result.0.name
                        && c["passives"].is_object()
                        && c["equipment"].is_array()
                })
                .map(|c| std::sync::Arc::<str>::from(c.to_string()))
        });
    Ok(Some((result.0, result.1, snapshot)))
}

#[cfg(not(windows))]
fn run(
    _sh: &Mutex<Shared>,
    _base: &Path,
    _choose: bool,
    _automatic: bool,
    _logout: bool,
) -> Result<Option<(Hero, Gear, Option<std::sync::Arc<str>>)>, &'static str> {
    Err("Модуль импорта PoB 2 доступен только на Windows.")
}

fn local_clock() -> String {
    #[cfg(windows)]
    {
        let mut t = windows_sys::Win32::Foundation::SYSTEMTIME::default();
        unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t) };
        format!("{:02}:{:02}", t.wHour, t.wMinute)
    }
    #[cfg(not(windows))]
    {
        "00:00".into()
    }
}

pub fn sync(sh: &Mutex<Shared>, dir: &Path, choose: bool) {
    let (automatic, logout, before) = {
        let guard = sh.lock().unwrap();
        (
            guard.model.sync_hero.automatic,
            guard.model.sync_hero.logout,
            guard.model.prefs.gear.clone(),
        )
    };
    let result = run(sh, dir, choose, automatic, logout);
    change(sh, |m| {
        let cancelled = m.sync_hero.cancel;
        let (page, details) = if automatic {
            (m.sync_hero.page, m.sync_hero.details)
        } else {
            (0, false)
        };
        m.sync_hero = Sync {
            details,
            page,
            ..Sync::default()
        };
        if automatic && (cancelled || !m.prefs.auto_sync || m.prefs.gear != before) {
            m.pob_info = "Фоновое обновление пропущено.".into();
            return;
        }
        match result {
            Ok(None) => disconnect(m),
            _ if cancelled => m.pob_info = message("cancelled").into(),
            Ok(Some((hero, gear, snapshot))) => {
                if m.prefs.hero.name != hero.name {
                    m.prefs.dps_skill.clear();
                }
                let changed_snapshot = m.sim.snapshot != snapshot;
                let reopen = m.hero_tab == 1 && m.prefs.hero.name == hero.name;
                if changed_snapshot {
                    if m.prefs.hero.name != hero.name {
                        m.sim.invalidate()
                    } else {
                        m.sim.forget()
                    }
                    m.sim.snapshot = snapshot;
                }
                m.checked_at = local_clock();
                m.prefs.pob_hero = hero.display();
                m.prefs.pob = Default::default();
                m.prefs.pob_watch = false;
                let different = gear != m.prefs.gear;
                crate::auto::feedback(m, automatic && different, None);
                m.prefs.gear = gear;
                if m.prefs.active_guide.is_none()
                    && (!automatic || m.prefs.hero.nodes != hero.nodes)
                {
                    let route = m.build().route();
                    let matched = route
                        .steps
                        .iter()
                        .take_while(|s| hero.nodes.contains(&s.hash))
                        .count();
                    if matched > 0 {
                        m.prefs.steps[m.prefs.index] = matched.min(route.steps.len() - 1);
                    }
                }
                m.prefs.hero = hero;
                if changed_snapshot && reopen && m.screen == crate::Screen::Hero {
                    crate::simulate::open_panel(m);
                }
                if !automatic || different || changed_snapshot {
                    m.item.clear();
                }
                m.pob_info = if automatic && !different {
                    "Комплект не изменился.".into()
                } else {
                    format!("Герой обновлён · {}", m.prefs.keys().hint())
                };
            }
            Err(e) => {
                let key = ["auth", "missing", "invalid", "rate"]
                    .into_iter()
                    .find(|k| message(k) == e)
                    .unwrap_or("network");
                crate::auto::feedback(m, false, Some(key));
                m.pob_info = if automatic && key == "auth" {
                    "Нужен повторный вход. Нажми «Обновить».".into()
                } else {
                    e.into()
                };
            }
        }
    })
}

pub fn progress(m: &Model) -> rune::El {
    use crate::ui::*;
    use rune::{ScrollSpec, col, el, row};

    let s = &m.sync_hero;
    let mut body = col().w_full().grow(1.).min_h(0.).gap(12.).child(
        row()
            .w_full()
            .px(14.)
            .py(12.)
            .radius(6.)
            .fill(c(SURFACE))
            .border(1., c(ACTIVE_BORDER))
            .child(txt(&m.pob_info, 13.5, 550., GOLD)),
    );

    if s.logout {
        return body;
    }
    if s.heroes.is_empty() {
        return body.child(
            txt(
                "Если PoB открыл браузер, подтверди вход на сайте Path of Exile.",
                13.,
                450.,
                SUB,
            )
            .w(680.)
            .wrap(),
        );
    }

    let mut list = col()
        .w_full()
        .grow(1.)
        .min_h(0.)
        .gap(8.)
        .scroll(ScrollSpec::default());
    for (i, h) in s.heroes.iter().enumerate() {
        let card = action(
            row()
                .w_full()
                .h(52.)
                .px(16.)
                .items_center()
                .justify_between()
                .radius(6.)
                .fill(c(SURFACE))
                .border(1., c(LINE))
                .child(
                    row()
                        .gap(12.)
                        .items_center()
                        .child(txt(&h.name, 14., 600., INK))
                        .child(txt(h.display(), 13., 500., SUB)),
                )
                .child(
                    row()
                        .gap(12.)
                        .items_center()
                        .child(txt(&h.league, 12., 500., MUTED))
                        .child(txt("Выбрать", 12.5, 600., GOLD)),
                ),
            format!("choose-{i}"),
            move |m| m.sync_hero.selected = Some(i),
        );
        list = list.child(card);
    }
    body = body.child(list);
    let _ = el();
    body
}

pub fn details(m: &Model) -> rune::El {
    use crate::ui::*;
    use rune::{ScrollSpec, col, row};

    let h = &m.prefs.hero;
    let mut list = col()
        .w_full()
        .grow(1.)
        .min_h(0.)
        .gap(8.)
        .scroll(ScrollSpec::default());

    for (i, g) in h.skills.iter().enumerate() {
        let selected = crate::simulate::skill(m) == Some(g.name.as_str());
        let supports = if g.supports.is_empty() {
            "Без камней поддержки".to_owned()
        } else {
            g.supports.join(" · ")
        };
        let card =
            action(
                row()
                    .w_full()
                    .min_h(50.)
                    .px(14.)
                    .py(10.)
                    .gap(16.)
                    .items_center()
                    .justify_between()
                    .radius(6.)
                    .fill(c(if selected { ACTIVE_BG } else { SURFACE }))
                    .border(1., c(if selected { ACTIVE_BORDER } else { LINE }))
                    .child(col().w(210.).gap(2.).child(
                        txt(&g.name, 14., 600., if selected { GOLD } else { INK }).max_lines(1),
                    ))
                    .child(txt(supports, 12.5, 450., SUB).grow(1.).wrap().max_lines(2))
                    .child(txt(
                        if selected {
                            "Для DPS ✓"
                        } else {
                            "Выбрать"
                        },
                        12.5,
                        600.,
                        if selected { GOOD } else { MUTED },
                    )),
                format!("skill-calc-{i}"),
                move |m| {
                    if let Some(g) = m.prefs.hero.skills.get(i) {
                        m.prefs.dps_skill = g.name.clone();
                        m.sim.forget();
                        m.item.clear();
                    }
                },
            );
        list = list.child(card);
    }

    let passive_summary = if let Some(saved) = m.active_saved_guide() {
        format!(
            "В дереве героя {} узлов · в «{}» ({}): {} пассивок",
            h.nodes.len(),
            saved.title,
            saved.current().label,
            saved.plan().nodes()
        )
    } else {
        let count = m
            .build()
            .route()
            .steps
            .iter()
            .filter(|s| h.nodes.contains(&s.hash))
            .count();
        format!(
            "По маршруту «{}» взято {} из {} узлов · всего у героя {}",
            m.build().name,
            count,
            m.build().route().steps.len(),
            h.nodes.len()
        )
    };

    col()
        .w_full()
        .grow(1.)
        .min_h(0.)
        .gap(12.)
        .child(list)
        .child(rule(768.))
        .child(
            row()
                .w_full()
                .items_center()
                .justify_between()
                .child(txt(passive_summary, 12.5, 500., SUB))
                .child(txt("Нажми на умение для расчёта DPS", 12., 450., MUTED)),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn character_snapshot() {
        let raw = r#"{"name":"Frost","class":"Druid","level":15,"league":"Standard","nodes":[28446,50084,28446],"skills":[{"name":"Shred","supports":["Crescendo I"]}],"equipment":[{"inventoryId":"Weapon2","typeLine":"Nettle Talisman","name":"Fang","properties":[{"name":"Physical Damage","values":[["23-37",1]]},{"name":"Attacks per Second","values":[["1.33",1]]}]},{"inventoryId":"Ring2","typeLine":"Sapphire Ring","implicitMods":["+27% to Cold Resistance"]}]}"#;
        let (h, g) = decode(raw).unwrap();
        assert_eq!(h.skills[0].supports[0], "Crescendo I");
        assert_eq!(h.nodes, vec![28446, 50084]);
        assert_eq!(
            crate::BUILDS[5]
                .route()
                .steps
                .iter()
                .take_while(|s| h.nodes.contains(&s.hash))
                .count(),
            2
        );
        assert_eq!(g.0[&7].v[3], 27.);
        assert!((g.0[&10].v[0] - 39.9).abs() < 0.01);
        assert!(decode(&raw.replace("\"level\":15", "\"level\":0")).is_err());
    }
    #[test]
    fn one_job_at_a_time() {
        let mut m = Model::default();
        request(&mut m, true);
        request(&mut m, false);
        assert!(m.sync_hero.busy);
        assert_eq!(m.sync_hero.pending, Some(true));
    }
    #[test]
    fn failed_job_keeps_snapshot() {
        let s = Mutex::new(Shared::default());
        let mut guard = s.lock().unwrap();
        guard.model.prefs.hero.name = "Previous".into();
        request(&mut guard.model, false);
        drop(guard);
        sync(&s, Path::new("missing-pob-dir"), false);
        let guard = s.lock().unwrap();
        assert!(!guard.model.sync_hero.busy);
        assert_eq!(guard.model.prefs.hero.name, "Previous");
    }
}
