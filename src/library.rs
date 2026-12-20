//! Persistent user guide library: stores imported Mobalytics / .build / .zip
//! guides as first-class builds alongside the built-in starter routes.
use crate::{catalog, import, web};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct StageEntry {
    pub label: String,
    pub plan: import::Plan,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct SavedGuide {
    pub id: String,
    pub title: String,
    pub author: String,
    pub ascendancy: String,
    #[serde(default)]
    pub source_url: String,
    pub stages: Vec<StageEntry>,
    #[serde(default)]
    pub active_stage: usize,
    #[serde(default)]
    pub installed_stage: Option<usize>,
    #[serde(default)]
    pub added_at: u64,
}

#[derive(Default, Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Library {
    pub guides: Vec<SavedGuide>,
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn strip_leading_decor(s: &str) -> &str {
    let trimmed = s.trim();
    let idx = trimmed
        .char_indices()
        .find(|&(_, ch)| ch.is_alphanumeric())
        .map(|(i, _)| i)
        .unwrap_or(trimmed.len());
    trimmed[idx..].trim()
}

fn split_stage_prefix(raw: &str) -> Option<(String, String)> {
    let clean = strip_leading_decor(raw);
    for sep in [" - ", " – ", " — ", " | ", ": "] {
        if let Some((left, right)) = clean.split_once(sep) {
            let l = left.trim();
            let r = right.trim();
            if !l.is_empty() && !r.is_empty() && l.chars().count() <= 28 {
                return Some((l.to_string(), r.to_string()));
            }
        }
    }
    None
}

fn normalize_stage_label(raw: &str) -> String {
    let s = strip_leading_decor(raw).trim();
    let lower = s.to_ascii_lowercase();
    if lower == "act 1" || lower == "act1" {
        return "Акт 1".into();
    }
    if lower == "act 2" || lower == "act2" {
        return "Акт 2".into();
    }
    if lower == "act 3" || lower == "act3" {
        return "Акт 3".into();
    }
    if lower == "act 4" || lower == "act4" {
        return "Акт 4".into();
    }
    if lower == "act 2-3" || lower == "act 2 - 3" || lower == "acts 2-3" {
        return "Акты 2–3".into();
    }
    if lower == "act 1-3" || lower == "acts 1-3" {
        return "Акты 1–3".into();
    }
    if lower == "act 4-6" || lower == "act 4 - 6" || lower == "acts 4-6" {
        return "Акты 4–6".into();
    }
    if lower == "cruel" || lower == "cruel acts" {
        return "Жестокий".into();
    }
    if lower == "maps" || lower == "mapping" {
        return "Карты".into();
    }
    if lower == "early maps" {
        return "Ранние карты".into();
    }
    if lower == "late maps" || lower == "t15+" || lower == "pinnacle" {
        return "Эндгейм".into();
    }
    if lower == "endgame" || lower == "end game" {
        return "Эндгейм".into();
    }
    if lower == "leveling" || lower == "campaign" {
        return "Кампания".into();
    }
    if lower == "budget" || lower == "starter" {
        return "Бюджет".into();
    }
    if let Some(rest) = lower.strip_prefix("act ") {
        let rest = rest.trim().replace('-', "–");
        if rest.chars().all(|c| c.is_ascii_digit() || c == '–') && !rest.is_empty() {
            return if rest.contains('–') {
                format!("Акты {rest}")
            } else {
                format!("Акт {rest}")
            };
        }
    }
    s.chars().take(26).collect()
}

fn stage_sort_rank(label: &str, nodes: usize) -> (u8, usize) {
    let l = label.to_lowercase();
    let bucket = if l.contains("акт 1") || l.contains("act 1") || l.contains("кампания")
    {
        1
    } else if l.contains("акт 2") || l.contains("акты 2") || l.contains("act 2") {
        2
    } else if l.contains("акт 3") || l.contains("act 3") {
        3
    } else if l.contains("акт 4")
        || l.contains("акты 4")
        || l.contains("act 4")
        || l.contains("жестокий")
        || l.contains("cruel")
    {
        4
    } else if l.contains("ранние карты") || l.contains("early map") {
        5
    } else if l.contains("карты") || l.contains("map") {
        6
    } else if l.contains("эндгейм") || l.contains("endgame") || l.contains("boss") {
        7
    } else {
        8
    };
    (bucket, nodes)
}

fn clean_title(raw: &str) -> String {
    let mut s = strip_leading_decor(raw).to_string();
    for suffix in [
        " Build League Starter",
        " League Starter",
        " Build Guide",
        " PoE 2 Build",
        " POE 2 Build",
        " Build",
    ] {
        if let Some(base) = s.strip_suffix(suffix)
            && base.chars().count() >= 5
        {
            s = base.trim().to_string();
        }
    }
    let trimmed: String = s.chars().take(48).collect();
    trimmed.trim().to_string()
}

pub fn detect_ascendancy(raw_asc: &str, title: &str, url: &str) -> String {
    let mapped = match raw_asc.trim() {
        "Druid1" => "Oracle",
        "Druid2" => "Shaman",
        "Ranger1" => "Deadeye",
        "Ranger3" => "Pathfinder",
        "Shadow1" => "Assassin",
        "Shadow2" => "Infiltrator",
        "Duelist1" => "Master at Arms",
        "Duelist2" => "Knight",
        "Witch1" => "Infernalist",
        "Witch2" => "Blood Mage",
        "Witch3" => "Lich",
        "Witch3b" => "Abyssal Lich",
        "Mercenary1" => "Tactician",
        "Mercenary2" => "Witchhunter",
        "Mercenary3" => "Gemling Legionnaire",
        "Warrior1" => "Titan",
        "Warrior2" => "Warbringer",
        "Warrior3" => "Smith of Kitava",
        "Monk1" => "Martial Artist",
        "Monk2" => "Invoker",
        "Monk3" => "Acolyte of Chayula",
        "Sorceress1" => "Stormweaver",
        "Sorceress2" => "Chronomancer",
        "Sorceress3" => "Disciple of Varashta",
        "Huntress1" => "Amazon",
        "Huntress2" => "Spirit Walker",
        "Huntress3" => "Ritualist",
        other if !other.is_empty() => other,
        _ => "",
    };
    if !mapped.is_empty() && catalog::avatar_for_ascendancy(mapped).is_some() {
        return mapped.to_string();
    }
    let hay = format!("{} {}", title.to_lowercase(), url.to_lowercase());
    for name in catalog::all_ascendancies() {
        let lower = name.to_lowercase();
        let slug = lower.replace(' ', "-");
        if hay.contains(&lower) || hay.contains(&slug) {
            return name.to_string();
        }
    }
    mapped.to_string()
}

fn stable_id(title: &str, source_url: &str) -> String {
    let seed = if !source_url.is_empty() {
        source_url.trim_end_matches('/').to_lowercase()
    } else {
        title.to_lowercase()
    };
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in seed.bytes() {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    let slug: String = title
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == ' ' || *c == '-')
        .collect::<String>()
        .split_whitespace()
        .take(4)
        .collect::<Vec<_>>()
        .join("-")
        .to_lowercase();
    let slug = slug.trim_matches('-');
    if slug.is_empty() {
        format!("guide-{hash:08x}")
    } else {
        format!("{}-{:06x}", &slug[..slug.len().min(28)], hash & 0xffffff)
    }
}

impl SavedGuide {
    pub fn is_bundled(&self) -> bool {
        self.id == SPIRIT_ID
    }

    pub fn from_plans(plans: Vec<import::Plan>, source_url: Option<&str>) -> Option<Self> {
        if plans.is_empty() {
            return None;
        }
        let author = plans[0].author().to_string();
        let resolved_url = source_url
            .filter(|u| web::allowed(u))
            .map(str::to_string)
            .or_else(|| {
                plans
                    .iter()
                    .map(import::Plan::url)
                    .find(|u| *u != web::HOME && web::allowed(u))
                    .map(str::to_string)
            })
            .unwrap_or_default();

        let (title, mut stages) = if plans.len() == 1 {
            let p = plans.into_iter().next()?;
            let raw = p.name().to_string();
            let title = clean_title(&raw);
            let stages = vec![StageEntry {
                label: "Основной".into(),
                plan: p,
            }];
            (title, stages)
        } else {
            let parsed: Vec<Option<(String, String)>> =
                plans.iter().map(|p| split_stage_prefix(p.name())).collect();
            let shared_right = parsed
                .iter()
                .all(|x| x.is_some())
                .then(|| {
                    let first = parsed[0].as_ref().unwrap().1.as_str();
                    let first_prefix: String = first.chars().take(12).collect();
                    let min_prefix_match = parsed.iter().all(|x| {
                        let r = x.as_ref().unwrap().1.as_str();
                        let r_prefix: String = r.chars().take(12).collect();
                        r.eq_ignore_ascii_case(first)
                            || first_prefix.eq_ignore_ascii_case(&r_prefix)
                    });
                    min_prefix_match.then(|| clean_title(first))
                })
                .flatten();

            let title = shared_right.unwrap_or_else(|| clean_title(plans[0].name()));
            let stages: Vec<StageEntry> = plans
                .into_iter()
                .enumerate()
                .map(|(i, p)| {
                    let label = parsed[i]
                        .as_ref()
                        .map(|(l, _)| normalize_stage_label(l))
                        .unwrap_or_else(|| {
                            let stripped = strip_leading_decor(p.name());
                            if stripped.len() > 26 {
                                format!("Этап {}", i + 1)
                            } else {
                                normalize_stage_label(stripped)
                            }
                        });
                    StageEntry { label, plan: p }
                })
                .collect();
            (title, stages)
        };

        stages.sort_by_key(|s| stage_sort_rank(&s.label, s.plan.nodes()));

        let asc = detect_ascendancy(stages[0].plan.ascendancy(), &title, &resolved_url);
        let id = stable_id(&title, &resolved_url);

        Some(Self {
            id,
            title,
            author,
            ascendancy: asc,
            source_url: resolved_url,
            stages,
            active_stage: 0,
            installed_stage: None,
            added_at: now_secs(),
        })
    }

    pub fn current(&self) -> &StageEntry {
        &self.stages[self.active_stage.min(self.stages.len() - 1)]
    }

    pub fn plan(&self) -> &import::Plan {
        &self.current().plan
    }

    pub fn file_stem(&self) -> String {
        format!("Compass-{}", self.id)
    }

    pub fn planner_name(&self) -> String {
        if self.stages.len() > 1 {
            format!("Compass • {}", self.title)
        } else {
            format!("Compass • {}", self.title)
        }
    }

    pub fn install_active(&mut self, dir: &Path, cache: &Path) -> Result<String, String> {
        let idx = self.active_stage.min(self.stages.len() - 1);
        let stem = self.file_stem();
        let name = self.planner_name();
        self.stages[idx]
            .plan
            .install_named(dir, cache, &stem, &name)?;
        self.installed_stage = Some(idx);
        Ok(format!(
            "В PoE 2 нажми P и выбери «{name}» ({}).",
            self.stages[idx].label
        ))
    }

    pub fn is_active_installed(&self) -> bool {
        self.installed_stage == Some(self.active_stage.min(self.stages.len().saturating_sub(1)))
    }

    pub fn recommended_stage(&self, hero_level: u8) -> Option<usize> {
        // The companion route advances by allocated passives and trials, not level.
        if self.is_bundled() || self.stages.len() <= 1 || hero_level == 0 {
            return None;
        }
        let target = if hero_level < 17 {
            1
        } else if hero_level < 33 {
            2
        } else if hero_level < 46 {
            3
        } else if hero_level < 65 {
            4
        } else if hero_level < 78 {
            6
        } else {
            7
        };
        let best = self
            .stages
            .iter()
            .enumerate()
            .filter_map(|(i, s)| {
                let rank = stage_sort_rank(&s.label, s.plan.nodes()).0;
                (rank <= 7).then_some((i, rank))
            })
            .min_by_key(|&(_, r)| r.abs_diff(target))
            .map(|(i, _)| i)?;
        (best != self.active_stage).then_some(best)
    }
}

pub const SPIRIT_ID: &str = "starter-spirit-walker";
// poe2.wolframko.dev/spirit/ uses numeric node hashes. The embedded route
// stores the matching PoB 2 v0.27.0 string IDs required by the game planner.
fn spirit_walker() -> SavedGuide {
    use serde_json::{Value, json};
    let data: Value = serde_json::from_str(include_str!("../data/spirit-walker.json")).unwrap();
    let mut passives = Vec::new();
    let mut stages = Vec::new();
    for row in data["stages"].as_array().unwrap() {
        let label = row["label"].as_str().unwrap();
        for id in row["add"].as_array().unwrap() {
            let note = format!("{} · Шаг {}", label, passives.len() + 1);
            passives.push(json!({"id": id, "additional_text": note}));
        }
        let plan = import::Plan(json!({
            "name": format!("{label} - Spirit Walker"),
            "description": row["note"],
            "author": "Compass",
            "ascendancy": "Huntress2",
            "passives": passives,
            "skills": data["skills"][row["skills"].as_str().unwrap()],
            "inventory_slots": data["gear"][row["gear"].as_str().unwrap()]
        }));
        stages.push(StageEntry {
            label: label.to_string(),
            plan,
        });
    }
    SavedGuide {
        id: SPIRIT_ID.into(),
        title: "Spirit Walker".into(),
        author: "Копейщица · Компаньоны".into(),
        ascendancy: "Spirit Walker".into(),
        source_url: "https://poe2.wolframko.dev/spirit/".into(),
        stages,
        active_stage: 0,
        installed_stage: None,
        added_at: 0,
    }
}

impl Library {
    pub fn add_starters(&mut self) {
        let mut guide = spirit_walker();
        if let Some(old) = self.get_mut(SPIRIT_ID) {
            guide.active_stage = old.active_stage.min(guide.stages.len() - 1);
            guide.installed_stage = old.installed_stage.filter(|&i| i < guide.stages.len());
            *old = guide;
        } else {
            self.guides.push(guide);
        }
    }

    pub fn path() -> PathBuf {
        web::folder().join("library.json")
    }

    pub fn load() -> Self {
        let path = Self::path();
        if let Ok(bytes) = fs::read(&path)
            && let Ok(mut lib) = serde_json::from_slice::<Self>(&bytes)
        {
            lib.guides.retain(|g| !g.stages.is_empty());
            for g in &mut lib.guides {
                g.active_stage = g.active_stage.min(g.stages.len() - 1);
            }
            return lib;
        }
        // Seamless one-time migration from v0.1.0 variants.bin / active.json
        let mut lib = Self::default();
        if let Ok(bytes) = fs::read(web::folder().join("variants.bin"))
            && let Ok(plans) = import::decode(&bytes)
            && let Some(mut g) = SavedGuide::from_plans(plans, None)
        {
            if let Some(active) = import::load_active(&web::folder())
                && let Some(pos) = g.stages.iter().position(|s| s.plan.name() == active.name())
            {
                g.active_stage = pos;
                g.installed_stage = Some(pos);
            }
            lib.guides.push(g);
            lib.save();
        }
        lib
    }

    pub fn save(&self) {
        if cfg!(test) {
            return;
        }
        let path = Self::path();
        if let Ok(data) = serde_json::to_vec(self) {
            let _ = import::replace(&path, &data);
        }
    }

    pub fn upsert(&mut self, mut guide: SavedGuide) -> String {
        if let Some(existing) = self.guides.iter_mut().find(|g| {
            g.id == guide.id || (!guide.source_url.is_empty() && g.source_url == guide.source_url)
        }) {
            let keep_stage = existing
                .active_stage
                .min(guide.stages.len().saturating_sub(1));
            guide.active_stage = keep_stage;
            let id = existing.id.clone();
            guide.id = id.clone();
            *existing = guide;
            self.save();
            return id;
        }
        let id = guide.id.clone();
        self.guides.insert(0, guide);
        self.save();
        id
    }

    pub fn get(&self, id: &str) -> Option<&SavedGuide> {
        self.guides.iter().find(|g| g.id == id)
    }

    pub fn get_mut(&mut self, id: &str) -> Option<&mut SavedGuide> {
        self.guides.iter_mut().find(|g| g.id == id)
    }

    pub fn remove(&mut self, id: &str) -> bool {
        if id == SPIRIT_ID {
            return false;
        }
        let before = self.guides.len();
        self.guides.retain(|g| g.id != id);
        if self.guides.len() != before {
            self.save();
            true
        } else {
            false
        }
    }
}

pub fn normalize_mobalytics_url(input: &str) -> Option<String> {
    let trimmed = input
        .trim()
        .trim_matches(|c| c == '"' || c == '\'' || c == '<' || c == '>');
    let candidate = if let Some(rest) = trimmed.strip_prefix("mobalytics.gg/") {
        format!("https://mobalytics.gg/{rest}")
    } else if let Some(rest) = trimmed.strip_prefix("www.mobalytics.gg/") {
        format!("https://mobalytics.gg/{rest}")
    } else if let Some(rest) = trimmed.strip_prefix("https://www.mobalytics.gg/") {
        format!("https://mobalytics.gg/{rest}")
    } else {
        trimmed.to_string()
    };
    let clean = candidate.split('#').next().unwrap_or(&candidate);
    web::allowed(clean).then(|| clean.to_string())
}

pub fn import_bytes(bytes: &[u8], source_url: Option<&str>) -> Result<SavedGuide, String> {
    let plans = import::decode(bytes)?;
    SavedGuide::from_plans(plans, source_url)
        .ok_or_else(|| "Не удалось разобрать гайд.".to_string())
}

pub fn import_file(path: &Path) -> Result<SavedGuide, String> {
    let meta = fs::metadata(path).map_err(|_| "Файл не найден или недоступен.".to_string())?;
    if !meta.is_file() || meta.len() > 2_097_152 {
        return Err("Нужен файл .build или .zip размером до 2 МБ.".into());
    }
    let bytes = fs::read(path).map_err(|_| "Не удалось прочитать файл.".to_string())?;
    import_bytes(&bytes, None)
}

#[cfg(windows)]
pub fn pick_build_file() -> Option<PathBuf> {
    use crate::planner_dir;
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use windows_sys::Win32::UI::Controls::Dialogs::{
        GetOpenFileNameW, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OFN_PATHMUSTEXIST, OPENFILENAMEW,
    };

    let filter: Vec<u16> =
        "Файлы билда PoE 2 (*.build;*.zip)\0*.build;*.zip\0Все файлы (*.*)\0*.*\0\0"
            .encode_utf16()
            .collect();
    let title: Vec<u16> = "Выбери файл .build или .zip\0".encode_utf16().collect();
    let initial: Vec<u16> = planner_dir().as_os_str().encode_wide().chain([0]).collect();
    let mut buf = vec![0u16; 4096];
    let mut ofn = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        lpstrFilter: filter.as_ptr(),
        lpstrFile: buf.as_mut_ptr(),
        nMaxFile: buf.len() as u32,
        lpstrInitialDir: initial.as_ptr(),
        lpstrTitle: title.as_ptr(),
        Flags: OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR,
        ..Default::default()
    };
    let ok = unsafe { GetOpenFileNameW(&mut ofn) };
    if ok == 0 {
        return None;
    }
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    if end == 0 {
        return None;
    }
    Some(PathBuf::from(std::ffi::OsString::from_wide(&buf[..end])))
}

#[cfg(not(windows))]
pub fn pick_build_file() -> Option<PathBuf> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn fake_plan(name: &str, nodes: usize, asc: &str) -> import::Plan {
        let passives: Vec<_> = (0..nodes)
            .map(|i| json!({"id": format!("node_{i}")}))
            .collect();
        import::Plan(json!({
            "name": name,
            "author": "Screamheart",
            "ascendancy": asc,
            "passives": passives,
            "skills": [
                {
                    "id": "Metadata/Items/Gems/SkillGemLunarAssault",
                    "support_skills": ["Metadata/Items/Gems/SupportGemMartialTempo"]
                }
            ],
            "inventory_slots": [
                {"inventory_id": "Weapon1", "additional_text": "Talisman with cold & physical damage"}
            ]
        }))
    }

    #[test]
    fn bundled_companion_route_preserves_selected_stage_and_imports() {
        let mut lib = Library::default();
        let other = SavedGuide::from_plans(vec![fake_plan("Other", 2, "Monk1")], None).unwrap();
        lib.guides.push(other.clone());
        lib.add_starters();
        lib.get_mut(SPIRIT_ID).unwrap().active_stage = 2;
        lib.add_starters();
        assert_eq!(lib.guides.len(), 2);
        assert_eq!(lib.guides[0], other);
        assert!(!lib.remove(SPIRIT_ID));
        let guide = lib.get(SPIRIT_ID).unwrap();
        assert_eq!(guide.active_stage, 2);
        assert_eq!(guide.stages.len(), 6);
        let mut prev = Vec::new();
        for (stage, count) in guide.stages.iter().zip([5, 25, 40, 56, 83, 100]) {
            let ids = stage.plan.passive_ids();
            assert_eq!(ids.len(), count);
            assert!(ids.starts_with(&prev));
            assert_eq!(stage.plan.ascendancy(), "Huntress2");
            assert!(!stage.plan.skills().is_empty());
            assert!(!stage.plan.slots("Weapon1").is_empty());
            let bytes = serde_json::to_vec(&stage.plan).unwrap();
            assert_eq!(
                import_bytes(&bytes, None).unwrap().ascendancy,
                "Spirit Walker"
            );
            prev = ids;
        }
    }

    #[test]
    fn planner_ascendancies_match_pob_1_0() {
        // PoB 2 v0.27.0, TreeData/1_0/tree.json, classes[].ascendancies[].internalId.
        for (id, name) in [
            ("Huntress2", "Spirit Walker"),
            ("Huntress3", "Ritualist"),
            ("Monk1", "Martial Artist"),
            ("Monk2", "Invoker"),
            ("Monk3", "Acolyte of Chayula"),
            ("Mercenary1", "Tactician"),
            ("Mercenary2", "Witchhunter"),
            ("Duelist2", "Knight"),
            ("Ranger3", "Pathfinder"),
            ("Witch3b", "Abyssal Lich"),
            ("Sorceress3", "Disciple of Varashta"),
        ] {
            let g = SavedGuide::from_plans(vec![fake_plan("Starter", 5, id)], None).unwrap();
            assert_eq!(g.ascendancy, name);
            assert_eq!(g.plan().ascendancy(), id);
        }
    }

    #[test]
    fn cleans_mobalytics_stages_and_title() {
        let plans = vec![
            fake_plan("🔰 Maps - SHRED Oracle Druid Build League Starter", 142, ""),
            fake_plan("🔰 Act 1 - SHRED Oracle Druid Build League Starter", 30, ""),
            fake_plan(
                "🔰 Act 4-6 - SHRED Oracle Druid Build League Starter",
                113,
                "",
            ),
            fake_plan(
                "🔰 Act 2-3 - SHRED Oracle Druid Build League Starter",
                70,
                "",
            ),
        ];
        let g = SavedGuide::from_plans(
            plans,
            Some("https://mobalytics.gg/poe-2/builds/arctic-wolf-druid-screamheart"),
        )
        .unwrap();
        assert_eq!(g.title, "SHRED Oracle Druid");
        assert_eq!(g.ascendancy, "Oracle");
        assert_eq!(
            g.stages
                .iter()
                .map(|s| s.label.as_str())
                .collect::<Vec<_>>(),
            vec!["Акт 1", "Акты 2–3", "Акты 4–6", "Карты"]
        );
        assert_eq!(g.recommended_stage(12), None);
        assert_eq!(g.recommended_stage(25), Some(1));
        assert_eq!(g.recommended_stage(52), Some(2));
        assert_eq!(g.recommended_stage(72), Some(3));
    }

    #[test]
    fn url_normalization() {
        assert_eq!(
            normalize_mobalytics_url("  mobalytics.gg/poe-2/builds/wolf#skills  ").as_deref(),
            Some("https://mobalytics.gg/poe-2/builds/wolf")
        );
        assert!(normalize_mobalytics_url("https://evil.example/poe-2/builds/x").is_none());
    }

    #[test]
    fn library_upsert_deduplicates_by_url() {
        let mut lib = Library::default();
        let g1 = SavedGuide::from_plans(
            vec![fake_plan("Act 1 - Wolf", 30, "Druid1")],
            Some("https://mobalytics.gg/poe-2/builds/wolf"),
        )
        .unwrap();
        let id1 = lib.upsert(g1);
        let g2 = SavedGuide::from_plans(
            vec![
                fake_plan("Act 1 - Wolf", 30, "Druid1"),
                fake_plan("Maps - Wolf", 120, "Druid1"),
            ],
            Some("https://mobalytics.gg/poe-2/builds/wolf"),
        )
        .unwrap();
        let id2 = lib.upsert(g2);
        assert_eq!(id1, id2);
        assert_eq!(lib.guides.len(), 1);
        assert_eq!(lib.guides[0].stages.len(), 2);
    }
}
