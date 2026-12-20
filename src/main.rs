#![cfg_attr(windows, windows_subsystem = "windows")]
mod art;
mod atlas;
mod auto;
mod bindings;
mod builds;
use bindings::Command::*;
mod catalog;
mod character;
mod engine;
mod hover;
mod import;
mod items;
mod library;
mod pob;
mod quick;
mod simulate;
mod translate;
mod ui;
mod web;
mod zone;

use builds::*;
use rune::{AppSpec, CpuFirst, TextEdit, Tx, Waker, WindowHandle, WindowOptions, WindowSpec};
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Duration,
};

pub const WINDOW_TITLE: &str = "Compass · Path of Exile 2";
pub const WIN_W: f32 = 1080.;
pub const WIN_H: f32 = 700.;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Screen {
    #[default]
    Build,
    Discover,
    Browser,
    Hero,
    Settings,
}

#[derive(Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Prefs {
    #[serde(default)]
    pub pob: pob::Source,
    #[serde(default)]
    pub pob_watch: bool,
    #[serde(default)]
    pub pob_hero: String,
    #[serde(default)]
    pub hero: character::Hero,
    #[serde(default = "auto::enabled")]
    pub auto_sync: bool,
    #[serde(default)]
    pub online: bool,
    #[serde(default)]
    pub active_guide: Option<String>,
    #[serde(default)]
    pub gear: items::Gear,
    #[serde(default)]
    pub mouse: quick::Mode,
    #[serde(default)]
    pub bindings: Option<bindings::Map>,
    #[serde(default = "auto::enabled")]
    pub hover: bool,
    #[serde(default = "auto::enabled")]
    pub zone_hints: bool,
    #[serde(default)]
    pub dps_skill: String,
    #[serde(default)]
    pub index: usize,
    #[serde(default)]
    pub steps: [usize; BUILDS.len()],
}
impl Default for Prefs {
    fn default() -> Self {
        Self {
            pob: Default::default(),
            pob_watch: false,
            pob_hero: String::new(),
            hero: Default::default(),
            auto_sync: true,
            online: false,
            active_guide: None,
            gear: Default::default(),
            mouse: Default::default(),
            bindings: None,
            hover: true,
            zone_hints: true,
            dps_skill: String::new(),
            index: 5,
            steps: [0, 0, 0, 0, 0, 18],
        }
    }
}

pub fn prefs_path() -> PathBuf {
    web::folder().join("progress.json")
}

#[derive(Default, Clone, PartialEq)]
pub struct Model {
    pub editor: bindings::Editor,
    pub pob_info: String,
    pub auto_notice: Option<std::time::Instant>,
    pub auto_text: String,
    pub zone_hint: Option<zone::CampaignReward>,
    pub zone_until: Option<std::time::Instant>,
    pub checked_at: String,
    pub sim: simulate::State,
    pub auto_retry: Option<std::time::Instant>,
    pub auto_login: bool,
    pub sync_hero: character::Sync,
    pub pob_refresh: bool,
    pub ranks: catalog::Ranking,
    pub guides: Arc<Vec<(String, String)>>,
    pub feed: String,
    pub category: String,
    pub list_page: usize,
    pub filter_query: String,
    pub refresh: u64,
    pub sync: String,
    pub cmd: String,
    pub notice: String,
    pub fetching: Option<String>,
    pub import_failed_url: Option<String>,
    pub picking_file: bool,
    pub confirm_delete: Option<String>,
    pub library: library::Library,
    pub prefs: Prefs,
    pub screen: Screen,
    pub build_tab: usize,    // 0 = Дерево, 1 = Экипировка, 2 = Камни
    pub discover_tab: usize, // 0 = Тир-лист 1.0, 1 = Билды Mobalytics
    pub hero_tab: usize,     // 0 = Экипировка, 1 = Расчёт PoB, 2 = Умения
    // Legacy numeric tab mirror kept for web.rs WebView visibility check (4 = Browser, 6 = Guides)
    pub tab: usize,
    pub hud_tab: usize,
    pub hidden: bool,
    pub active: bool,
    pub item: String,
    pub right: bool,
    pub status: String,
    pub preview: bool,
}

impl Model {
    pub fn set_screen(&mut self, screen: Screen) {
        self.screen = screen;
        self.tab = match screen {
            Screen::Build => self.build_tab,
            Screen::Discover => {
                if self.discover_tab == 1 {
                    6
                } else {
                    3
                }
            }
            Screen::Browser => 4,
            Screen::Hero => 7,
            Screen::Settings => 8,
        };
        if screen != Screen::Settings {
            self.editor = Default::default();
        }
        self.confirm_delete = None;
    }

    pub fn build(&self) -> &'static Build {
        &BUILDS[self.prefs.index.min(BUILDS.len() - 1)]
    }

    pub fn active_saved_guide(&self) -> Option<&library::SavedGuide> {
        let id = self.prefs.active_guide.as_deref()?;
        self.library.get(id)
    }

    pub fn online(&self) -> Option<&import::Plan> {
        self.active_saved_guide().map(library::SavedGuide::plan)
    }

    pub fn select_builtin(&mut self, i: usize) {
        self.prefs.active_guide = None;
        self.prefs.online = false;
        self.prefs.index = i.min(BUILDS.len() - 1);
        self.build_tab = 0;
        self.hud_tab = 0;
        self.status.clear();
        self.item.clear();
        self.set_screen(Screen::Build);
    }

    pub fn select_saved_guide(&mut self, id: String) {
        if self.library.get(&id).is_some() {
            self.prefs.active_guide = Some(id);
            self.prefs.online = true;
            self.build_tab = 0;
            self.hud_tab = 0;
            self.status.clear();
            self.item.clear();
            self.set_screen(Screen::Build);
        }
    }

    pub fn select_stage(&mut self, stage_idx: usize) {
        let Some(id) = self.prefs.active_guide.clone() else {
            return;
        };
        if let Some(g) = self.library.get_mut(&id) {
            let clamped = stage_idx.min(g.stages.len().saturating_sub(1));
            g.active_stage = clamped;
            self.library.save();
            self.status.clear();
        }
    }

    pub fn install_active(&mut self) {
        if let Some(id) = self.prefs.active_guide.clone() {
            let result = self
                .library
                .get_mut(&id)
                .map(|g| g.install_active(&planner_dir(), &web::folder()));
            match result {
                Some(Ok(msg)) => {
                    self.library.save();
                    self.status = msg;
                }
                Some(Err(e)) => self.status = e,
                None => {}
            }
            return;
        }
        self.install_builtin();
    }

    fn install_builtin(&mut self) {
        self.status = match self.build().install(planner_dir()) {
            Ok(_) => format!(
                "Готово. В PoE 2 нажми P и выбери «Compass • {}».",
                self.build().name
            ),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                "Файл изменён вручную. Сохранён без перезаписи.".into()
            }
            Err(_) => "Не удалось записать файл в BuildPlanner.".into(),
        }
    }

    pub fn accept_guide_bytes(&mut self, bytes: Vec<u8>, source_url: Option<&str>) {
        match library::import_bytes(&bytes, source_url) {
            Ok(guide) => {
                let stage_count = guide.stages.len();
                let title = guide.title.clone();
                let id = self.library.upsert(guide);
                self.prefs.active_guide = Some(id.clone());
                self.prefs.online = true;
                self.build_tab = 0;
                self.hud_tab = 0;
                self.notice.clear();
                self.import_failed_url = None;
                self.set_screen(Screen::Build);
                if stage_count == 1 {
                    self.install_active();
                } else {
                    self.status = format!(
                        "Гайд «{title}» добавлен ({stage_count} этапов). Выбери этап и нажми «В планировщик PoE 2»."
                    );
                }
            }
            Err(e) => {
                self.notice = e;
            }
        }
    }

    pub fn delete_active_guide(&mut self) {
        let Some(id) = self.prefs.active_guide.clone() else {
            return;
        };
        if self.confirm_delete.as_deref() != Some(id.as_str()) {
            self.confirm_delete = Some(id);
            return;
        }
        self.confirm_delete = None;
        if self.library.remove(&id) {
            if let Some(next) = self.library.guides.first() {
                self.prefs.active_guide = Some(next.id.clone());
                self.prefs.online = true;
            } else {
                self.prefs.active_guide = None;
                self.prefs.online = false;
            }
            self.status = "Гайд удалён из списка.".into();
        }
    }

    pub fn step(&self) -> usize {
        self.prefs.steps[self.prefs.index]
    }

    pub fn advance(&mut self, delta: isize) {
        let p = self
            .step()
            .saturating_add_signed(delta)
            .min(self.build().route().steps.len() - 1);
        self.prefs.steps[self.prefs.index] = p;
    }

    pub fn handle(&mut self, command: bindings::Command) {
        self.sim.end_hover();
        match command {
            Side => {
                self.right = !self.right;
                self.hidden = false;
            }
            Panel => {
                self.hidden = !self.hidden;
                self.preview = false;
            }
            Tab => {
                self.hud_tab = (self.hud_tab + 1) % 4;
                self.hidden = false;
                self.item.clear();
            }
            Next | Prev => {
                if self.online().is_some() {
                    if let Some(id) = self.prefs.active_guide.clone()
                        && let Some(g) = self.library.get_mut(&id)
                        && g.stages.len() > 1
                    {
                        let next = g
                            .active_stage
                            .saturating_add_signed(if command == Prev { -1 } else { 1 })
                            .min(g.stages.len() - 1);
                        g.active_stage = next;
                        self.library.save();
                    }
                    self.hud_tab = 0;
                    self.item.clear();
                    self.hidden = false;
                    return;
                }
                self.advance(if command == Prev { -1 } else { 1 });
                self.hud_tab = 0;
                self.hidden = false;
                self.item.clear();
            }
            Paste | Save => {
                self.item = items::read_item(self, command == Save);
                self.hidden = false;
                self.hud_tab = 1;
            }
            CycleBuild => {
                // Cycle through saved guides first, then built-in routes seamlessly.
                let total_saved = self.library.guides.len();
                if let Some(cur_id) = &self.prefs.active_guide
                    && let Some(pos) = self.library.guides.iter().position(|g| &g.id == cur_id)
                {
                    if pos + 1 < total_saved {
                        self.prefs.active_guide = Some(self.library.guides[pos + 1].id.clone());
                        self.prefs.online = true;
                    } else {
                        self.prefs.active_guide = None;
                        self.prefs.online = false;
                        self.prefs.index = 0;
                    }
                } else {
                    let next = self.prefs.index + 1;
                    if next < BUILDS.len() {
                        self.prefs.index = next;
                        self.prefs.active_guide = None;
                        self.prefs.online = false;
                    } else if total_saved > 0 {
                        self.prefs.active_guide = Some(self.library.guides[0].id.clone());
                        self.prefs.online = true;
                    } else {
                        self.prefs.index = 0;
                    }
                }
                self.item.clear();
                self.hidden = false;
                self.status.clear();
                if self.hud_tab != 3 {
                    self.hud_tab = 0;
                }
            }
            Inventory | Compare | Pin => (),
        }
    }
}

#[derive(Default)]
pub struct Shared {
    pub model: Model,
    pub wakers: Vec<Waker>,
    pub hud: Option<WindowHandle>,
    pub positions: [(i32, i32); 2],
    pub stop: bool,
}

#[derive(Default)]
pub struct State {
    pub shared: Arc<Mutex<Shared>>,
    pub hud: bool,
    pub view: Model,
    pub live: bool,
    pub url_edit: TextEdit,
    pub search_edit: TextEdit,
}

impl Drop for State {
    fn drop(&mut self) {
        if !self.hud {
            let mut sh = self.shared.lock().unwrap();
            sh.stop = true;
            if let Some(h) = sh.hud.take() {
                drop(sh);
                h.close()
            }
        }
    }
}

pub fn change(shared: &Mutex<Shared>, f: impl FnOnce(&mut Model)) {
    let mut sh = shared.lock().unwrap();
    let old = sh.model.clone();
    f(&mut sh.model);
    if sh.model.screen != Screen::Settings {
        sh.model.editor = Default::default();
    }
    if sh.model == old {
        return;
    }
    if !cfg!(test) && std::env::args_os().len() == 1 && old.prefs != sh.model.prefs {
        let path = prefs_path();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(path, serde_json::to_vec(&sh.model.prefs).unwrap());
    }
    if old.right != sh.model.right
        && let Some(h) = &sh.hud
    {
        h.set_position(sh.positions[sh.model.right as usize]);
    }
    let wakes = sh.wakers.clone();
    drop(sh);
    for w in wakes {
        w()
    }
}

#[cfg(windows)]
pub(crate) fn get_async_key_state(vkey: i32) -> i16 {
    unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(vkey) }
}

#[cfg(windows)]
pub fn in_game() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowTextW};
    let mut buf = [0u16; 96];
    let len = unsafe { GetWindowTextW(GetForegroundWindow(), buf.as_mut_ptr(), buf.len() as i32) };
    let title = String::from_utf16_lossy(&buf[..len as usize]);
    matches!(
        title.as_str(),
        "Path of Exile 2" | "Path of Exile 2 (Steam)" | "Path of Exile 2 (Epic)"
    )
}

#[cfg(not(windows))]
pub fn in_game() -> bool {
    false
}

pub fn spawn_file_picker(shared: Arc<Mutex<Shared>>) {
    let already = {
        let mut sh = shared.lock().unwrap();
        if sh.model.picking_file {
            true
        } else {
            sh.model.picking_file = true;
            false
        }
    };
    if already {
        return;
    }
    std::thread::spawn(move || {
        let picked = library::pick_build_file();
        change(&shared, |m| {
            m.picking_file = false;
            if let Some(path) = picked {
                match library::import_file(&path) {
                    Ok(guide) => {
                        let stage_count = guide.stages.len();
                        let title = guide.title.clone();
                        let id = m.library.upsert(guide);
                        m.prefs.active_guide = Some(id);
                        m.prefs.online = true;
                        m.build_tab = 0;
                        m.hud_tab = 0;
                        m.notice.clear();
                        m.set_screen(Screen::Build);
                        if stage_count == 1 {
                            m.install_active();
                        } else {
                            m.status = format!(
                                "Гайд «{title}» добавлен ({stage_count} этапов). Выбери этап и нажми «В планировщик PoE 2»."
                            );
                        }
                    }
                    Err(e) => m.notice = e,
                }
            }
        });
    });
}

fn setup(s: &mut State, wake: Waker) {
    if !s.live {
        return;
    }
    let shared = s.shared.clone();
    shared.lock().unwrap().wakers.push(wake);
    if s.hud {
        return;
    }
    simulate::spawn(shared.clone());
    hover::spawn(shared.clone());
    pob::spawn(shared.clone());
    web::spawn(shared.clone());
    std::thread::spawn(move || {
        let mut quick = quick::Quick::default();
        let mut monitor = auto::Monitor::default();
        let mut edges = bindings::Edges::default();
        let mut prev = false;
        loop {
            if shared.lock().unwrap().stop {
                break;
            }
            let active = in_game();
            if active != prev {
                quick.reset(&shared);
                change(&shared, |m| {
                    m.active = active;
                    if active {
                        m.preview = false;
                        if m.screen == Screen::Browser {
                            m.set_screen(Screen::Discover);
                            m.notice.clear();
                        }
                    }
                    if !active {
                        m.sim.end_hover();
                        m.item.clear();
                    }
                });
                prev = active;
            }
            let mut inventory = false;
            if active {
                let (keys, hidden) = {
                    let s = shared.lock().unwrap();
                    (s.model.prefs.keys(), s.model.hidden)
                };
                let event = edges.poll(keys);
                let mut quick_action = None;
                match event {
                    Some(Inventory) => inventory = true,
                    Some(Compare | Pin) if !hidden => quick_action = event,
                    Some(Compare | Pin) | None => {}
                    Some(command) => {
                        quick.reset(&shared);
                        change(&shared, |m| m.handle(command))
                    }
                }
                quick.tick(&shared, quick_action);
            } else {
                edges = bindings::Edges::default()
            }
            monitor.tick(&shared, active, inventory);
            std::thread::sleep(Duration::from_millis(if active { 12 } else { 150 }));
        }
    });
}

fn poll(s: &mut State, _: f64, tx: &mut Tx) -> bool {
    let sh = s.shared.lock().unwrap();
    if s.view == sh.model {
        return false;
    }
    tx.instant();
    s.view = sh.model.clone();
    true
}

fn demo_saved_guide() -> library::SavedGuide {
    let make = |name: &str, nodes: usize| {
        let passives: Vec<_> = (0..nodes)
            .map(|i| serde_json::json!({"id": format!("node_{i}")}))
            .collect();
        import::Plan(serde_json::json!({
            "name": name,
            "author": "Screamheart",
            "ascendancy": "Druid1",
            "link": "https://mobalytics.gg/poe-2/builds/arctic-wolf-druid-screamheart",
            "passives": passives,
            "skills": [
                {
                    "id": "Metadata/Items/Gems/SkillGemLunarAssault",
                    "additional_text": "Основной скилл зачистки и быстрой заморозки.",
                    "support_skills": [
                        "Metadata/Items/Gems/SupportGemMartialTempo",
                        "Metadata/Items/Gems/SupportGemIceBite",
                        "Metadata/Items/Gems/SupportGemColdPenetration"
                    ]
                },
                {
                    "id": "Metadata/Items/Gems/SkillGemShred",
                    "additional_text": "Вырывает ледяные фрагменты из замороженных врагов.",
                    "support_skills": [
                        "Metadata/Items/Gems/SupportGemElementalFocus",
                        "Metadata/Items/Gems/SupportGemCrescendo"
                    ]
                },
                {
                    "id": "Metadata/Items/Gems/SkillGemPounce",
                    "additional_text": "Мобильность, метка и призыв стаи волков.",
                    "support_skills": [
                        "Metadata/Items/Gems/SupportGemFistOfWar"
                    ]
                },
                {
                    "id": "Metadata/Items/Gems/SkillGemCrossSlash",
                    "additional_text": "Подрыв ледяных фрагментов по боссам.",
                    "support_skills": [
                        "Metadata/Items/Gems/SupportGemConcentratedEffect"
                    ]
                }
            ],
            "inventory_slots": [
                {"inventory_id": "Weapon1", "additional_text": "Талисман · высокий физ. урон, скорость атаки, холод к атакам"},
                {"inventory_id": "BodyArmour1", "additional_text": "Броня/Уклонение, максимум здоровья, сопротивления стихиям"},
                {"inventory_id": "Helm1", "additional_text": "Здоровье, сопротивления, +уровень умений приспешников"},
                {"inventory_id": "Gloves1", "additional_text": "Скорость атаки, добавленный холод, здоровье"},
                {"inventory_id": "Boots1", "additional_text": "Скорость передвижения 25%+, здоровье, сопротивления"},
                {"inventory_id": "Amulet1", "additional_text": "Дух, атрибуты под камни, +уровень умений"},
                {"inventory_id": "Ring1", "additional_text": "Добавленный урон холодом/физ., здоровье, сопротивления"},
                {"inventory_id": "Belt1", "additional_text": "Здоровье, сопротивления, ячейки оберегов"}
            ]
        }))
    };
    let mut g = library::SavedGuide::from_plans(
        vec![
            make("🔰 Act 1 - SHRED Oracle Druid Build League Starter", 30),
            make("🔰 Act 2-3 - SHRED Oracle Druid Build League Starter", 70),
            make("🔰 Act 4-6 - SHRED Oracle Druid Build League Starter", 113),
            make("🔰 Maps - SHRED Oracle Druid Build League Starter", 142),
        ],
        Some("https://mobalytics.gg/poe-2/builds/arctic-wolf-druid-screamheart"),
    )
    .unwrap();
    g.installed_stage = Some(0);
    g
}

fn demo_hero(m: &mut Model) {
    m.prefs.hero = character::Hero {
        name: "Wolframko".into(),
        class: "Druid".into(),
        level: 24,
        league: "Dawn of the Hunt".into(),
        skills: vec![
            character::Skill {
                name: "Lunar Assault".into(),
                supports: vec!["Martial Tempo".into(), "Ice Bite".into()],
            },
            character::Skill {
                name: "Shred".into(),
                supports: vec!["Crescendo I".into(), "Elemental Focus".into()],
            },
            character::Skill {
                name: "Pounce".into(),
                supports: vec!["Fist of War".into()],
            },
            character::Skill {
                name: "Arctic Howl".into(),
                supports: vec!["Tireless".into()],
            },
        ],
        nodes: BUILDS[5]
            .route()
            .steps
            .iter()
            .take(22)
            .map(|s| s.hash)
            .collect(),
    };
    m.prefs.pob_hero = m.prefs.hero.display();
    m.checked_at = "21:14".into();
    for (slot, name) in [
        (0, "Fang Changeling Talisman"),
        (2, "Forest Crown"),
        (1, "Fur Plate"),
        (3, "Rope Cuffs"),
        (4, "Rawhide Boots"),
        (5, "Amber Amulet"),
        (6, "Lazuli Ring"),
        (7, "Sapphire Ring"),
        (8, "Rawhide Belt"),
    ] {
        let mut st = items::Stats::default();
        st.name = name.into();
        m.prefs.gear.0.insert(slot, st);
    }
    m.sim.snapshot = Some("{}".into());
}

fn spec(title: &'static str, size: (f32, f32)) -> AppSpec<State> {
    AppSpec {
        poll: Some(poll),
        setup: Some(setup),
        scenes: &[
            ("ui", |s| {
                let mut sh = s.shared.lock().unwrap();
                sh.model.library.guides = vec![demo_saved_guide()];
                sh.model.prefs.index = 5;
                sh.model.prefs.active_guide = None;
                sh.model.prefs.steps[5] = 18;
                sh.model.set_screen(Screen::Build);
                s.view = sh.model.clone();
            }),
            ("spirit", |s| {
                let mut sh = s.shared.lock().unwrap();
                sh.model.library.add_starters();
                sh.model.select_saved_guide(library::SPIRIT_ID.into());
                s.view = sh.model.clone();
            }),
            ("guide_saved", |s| {
                let mut sh = s.shared.lock().unwrap();
                let g = demo_saved_guide();
                let id = g.id.clone();
                sh.model.library.guides = vec![g];
                demo_hero(&mut sh.model);
                sh.model.prefs.active_guide = Some(id);
                sh.model.prefs.online = true;
                sh.model.build_tab = 0;
                sh.model.set_screen(Screen::Build);
                s.view = sh.model.clone();
            }),
            ("guide_gems", |s| {
                let mut sh = s.shared.lock().unwrap();
                let g = demo_saved_guide();
                let id = g.id.clone();
                sh.model.library.guides = vec![g];
                sh.model.prefs.active_guide = Some(id);
                sh.model.prefs.online = true;
                sh.model.build_tab = 2;
                sh.model.set_screen(Screen::Build);
                s.view = sh.model.clone();
            }),
            ("discover_tiers", |s| {
                let mut sh = s.shared.lock().unwrap();
                sh.model.library.guides = vec![demo_saved_guide()];
                sh.model.discover_tab = 0;
                sh.model.set_screen(Screen::Discover);
                s.view = sh.model.clone();
            }),
            ("discover_builds", |s| {
                let mut sh = s.shared.lock().unwrap();
                sh.model.library.guides = vec![demo_saved_guide()];
                sh.model.discover_tab = 1;
                sh.model.category = "Oracle".into();
                sh.model.guides = Arc::new(vec![
                    (
                        "https://mobalytics.gg/poe-2/builds/arctic-wolf-druid-screamheart".into(),
                        "SHRED Oracle Druid: Cold Werewolf League Starter (Screamheart)".into(),
                    ),
                    (
                        "https://mobalytics.gg/poe-2/builds/lunar-assault-wolf".into(),
                        "Lunar Assault Pack Oracle: Freeze & Boss Shredder".into(),
                    ),
                    (
                        "https://mobalytics.gg/poe-2/builds/pounce-crit-oracle".into(),
                        "Crit Pounce Werewolf Oracle: T15 Maps & Pinnacle".into(),
                    ),
                    (
                        "https://mobalytics.gg/poe-2/builds/spirit-wolf-summoner".into(),
                        "Winter Wolf Pack Summoner: Pure Minion Oracle".into(),
                    ),
                ]);
                sh.model.set_screen(Screen::Discover);
                s.view = sh.model.clone();
            }),
            ("hero_empty", |s| {
                let mut sh = s.shared.lock().unwrap();
                sh.model.set_screen(Screen::Hero);
                s.view = sh.model.clone();
            }),
            ("hero_gear", |s| {
                let mut sh = s.shared.lock().unwrap();
                sh.model.library.guides = vec![demo_saved_guide()];
                demo_hero(&mut sh.model);
                sh.model.hero_tab = 0;
                sh.model.set_screen(Screen::Hero);
                s.view = sh.model.clone();
            }),
            ("hero_calc", |s| {
                let mut sh = s.shared.lock().unwrap();
                sh.model.library.guides = vec![demo_saved_guide()];
                demo_hero(&mut sh.model);
                simulate::seed_demo(&mut sh.model);
                sh.model.hero_tab = 1;
                sh.model.set_screen(Screen::Hero);
                s.view = sh.model.clone();
            }),
            ("hero_skills", |s| {
                let mut sh = s.shared.lock().unwrap();
                demo_hero(&mut sh.model);
                sh.model.hero_tab = 2;
                sh.model.set_screen(Screen::Hero);
                s.view = sh.model.clone();
            }),
            ("settings", |s| {
                let mut sh = s.shared.lock().unwrap();
                bindings::open(&mut sh.model);
                s.view = sh.model.clone();
            }),
            ("hud_tree", |s| {
                let mut sh = s.shared.lock().unwrap();
                sh.model.prefs.index = 5;
                sh.model.prefs.steps[5] = 18;
                sh.model.preview = true;
                sh.model.hud_tab = 0;
                sh.model.zone_hint = zone::campaign_reward("G1_7");
                s.hud = true;
                s.view = sh.model.clone();
            }),
            ("hud_compare", |s| {
                let mut sh = s.shared.lock().unwrap();
                sh.model.active = true;
                sh.model.preview = true;
                sh.model.hud_tab = 1;
                sh.model.sim.hover_text = "PoB · Лунное нападение · набор 1\nСтоит надеть\nКачество 20% даст ещё +6.4% DPS\nΣ DPS   1420 → 1648   +16.1%\nГерой   890 → 1052   +18.2%\nВолки ×4   530 → 596   +12.5%\nEHP   4250 → 4410   +3.8%\nМакс. физ. удар   1680 → 1740".into();
                s.hud = true;
                s.view = sh.model.clone();
            }),
            ("gear", |s| {
                let mut sh = s.shared.lock().unwrap();
                sh.model.prefs.index = 5;
                sh.model.build_tab = 1;
                sh.model.set_screen(Screen::Build);
                s.view = sh.model.clone();
            }),
            ("skills", |s| {
                let mut sh = s.shared.lock().unwrap();
                sh.model.prefs.index = 5;
                sh.model.build_tab = 2;
                sh.model.set_screen(Screen::Build);
                s.view = sh.model.clone();
            }),
        ],
        ..AppSpec::new(title, size, State::default, ui::view)
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("--pob-engine") {
        if let Err(e) = engine::run() {
            eprintln!("{e}");
            std::process::exit(1)
        }
        return;
    }
    if args.get(1).map(String::as_str) == Some("--export") {
        let mut failed = false;
        for b in BUILDS {
            if let Err(e) = b.install(planner_dir()) {
                eprintln!("{} • {}", b.id, e);
                failed = true;
            }
        }
        if failed {
            std::process::exit(1)
        }
        return;
    }
    let live = args.len() == 1;
    let is_hud_scene = args
        .windows(2)
        .any(|w| w[0] == "--scene" && w[1].starts_with("hud_"));
    if !live {
        let (win_name, win_title, win_size) = if is_hud_scene {
            ("hud", "Compass HUD", (368., 340.))
        } else {
            ("compass", WINDOW_TITLE, (WIN_W, WIN_H))
        };
        rune::run_windows_with_cpu_first(rune::RunOptions::default(), CpuFirst::Only, move |_| {
            vec![
                WindowSpec::new(win_name, spec(win_title, win_size))
                    .state(State::default())
                    .options(WindowOptions::default().resizable(false))
                    .cpu_first(CpuFirst::Only),
            ]
        });
        return;
    }
    rune::run_windows_with_cpu_first(
        rune::RunOptions::default(),
        CpuFirst::Only,
        move |displays| {
            let mut shared = Shared::default();
            if let Ok(data) = std::fs::read(prefs_path())
                && let Ok(mut p) = serde_json::from_slice::<Prefs>(&data)
            {
                p.index = p.index.min(BUILDS.len() - 1);
                for (i, step) in p.steps.iter_mut().enumerate() {
                    *step = (*step).min(BUILDS[i].route().steps.len() - 1)
                }
                shared.model.prefs = p;
            }
            {
                let m = &mut shared.model;
                m.ranks = catalog::Ranking::load();
                m.library = library::Library::load();
                if m.prefs.active_guide.is_none() && m.prefs.online {
                    if let Some(first) = m.library.guides.first() {
                        m.prefs.active_guide = Some(first.id.clone());
                    } else {
                        m.prefs.online = false;
                    }
                }
                m.library.add_starters();
                if let Some(id) = &m.prefs.active_guide
                    && m.library.get(id).is_none()
                {
                    m.prefs.active_guide = None;
                    m.prefs.online = false;
                }
                m.set_screen(Screen::Build);
            }
            let initial = shared.model.clone();
            let sh = Arc::new(Mutex::new(shared));
            let state = |hud| State {
                hud,
                shared: sh.clone(),
                view: initial.clone(),
                live,
                url_edit: TextEdit::default(),
                search_edit: TextEdit::default(),
            };
            let mut windows = vec![
                WindowSpec::new("compass", spec(WINDOW_TITLE, (WIN_W, WIN_H)))
                    .state(state(false))
                    .on_window_event(bindings::capture)
                    .options(WindowOptions::default().resizable(false))
                    .cpu_first(CpuFirst::Only),
            ];
            if let Some(d) = displays
                .iter()
                .find(|d| d.primary)
                .or_else(|| displays.first())
            {
                let mut opts = WindowOptions::overlay(d);
                let k = d.scale;
                opts.position = Some((
                    d.position.0 + (24. * k) as i32,
                    d.position.1 + ((d.size.1 as f64 / k * 0.28).clamp(150., 400.) * k) as i32,
                ));
                opts.physical_size = Some(((368. * k) as u32, (340. * k) as u32));
                let left = opts.position.unwrap();
                sh.lock().unwrap().positions = [
                    left,
                    (d.position.0 + d.size.0 as i32 - (392. * k) as i32, left.1),
                ];
                let handles = sh.clone();
                windows.push(
                    WindowSpec::new("hud", spec("Compass HUD", (368., 340.)))
                        .state(state(true))
                        .options(opts)
                        .cpu_first(CpuFirst::Only)
                        .on_created(move |h| handles.lock().unwrap().hud = Some(h)),
                );
            }
            windows
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn overlay_shortcuts() {
        let mut m = Model::default();
        m.prefs.index = 0;
        m.prefs.steps = [0; BUILDS.len()];
        m.handle(Panel);
        assert!(m.hidden);
        m.handle(Tab);
        assert!(!m.hidden);
        assert_eq!(m.hud_tab, 1);
        m.handle(Prev);
        assert_eq!(m.step(), 0);
        m.handle(Next);
        assert_eq!(m.step(), 1);
        m.handle(CycleBuild);
        assert_eq!(m.prefs.index, 1);
        assert_eq!(m.step(), 0);
        for _ in 1..BUILDS.len() {
            m.handle(CycleBuild);
        }
        assert_eq!(m.step(), 1);
        for _ in 0..100 {
            m.handle(Next);
        }
        assert_eq!(m.step(), m.build().route().steps.len() - 1);
    }
    #[test]
    fn cycle_includes_saved_guides() {
        let mut m = Model::default();
        let g = demo_saved_guide();
        let id = g.id.clone();
        m.library.guides.push(g);
        m.select_saved_guide(id.clone());
        assert_eq!(m.prefs.active_guide.as_deref(), Some(id.as_str()));
        // Next/Prev switches stages on saved multi-stage guide!
        m.handle(Next);
        assert_eq!(m.library.guides[0].active_stage, 1);
        m.handle(Prev);
        assert_eq!(m.library.guides[0].active_stage, 0);
        // CycleBuild moves from last saved guide to built-in 0
        m.handle(CycleBuild);
        assert!(m.prefs.active_guide.is_none());
        assert_eq!(m.prefs.index, 0);
    }
}
