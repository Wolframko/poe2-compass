//! Read only the saved character build from the separate PoB 2 portable installation.
//! Authentication, character selection and account requests stay entirely with PoB.
use super::{
    Model, Shared, change,
    items::{self, Gear, Stats},
};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::{Arc, LazyLock, Mutex},
    time::{Duration, UNIX_EPOCH},
};
type Base = (String, String, f32, f32, f32);
static WEAPONS: LazyLock<BTreeMap<String, Base>> =
    LazyLock::new(|| serde_json::from_str(include_str!("../data/weapons.json")).unwrap());
const SLOTS: [&str; 10] = [
    "Weapon 1",
    "Body Armour",
    "Helmet",
    "Gloves",
    "Boots",
    "Amulet",
    "Ring 1",
    "Ring 2",
    "Belt",
    "Weapon 2",
];
pub const LABELS: [&str; 10] = [
    "Оружие",
    "Доспех",
    "Шлем",
    "Перчатки",
    "Обувь",
    "Амулет",
    "Кольцо 1",
    "Кольцо 2",
    "Пояс",
    "Вторая рука",
];
pub(crate) fn root() -> PathBuf {
    let Ok(exe) = std::env::current_exe() else {
        return PathBuf::new();
    };
    let Some(mut dir) = exe.parent() else {
        return PathBuf::new();
    };
    if matches!(
        dir.file_name().and_then(|v| v.to_str()),
        Some("debug" | "release")
    ) && let Some(target) = dir.parent()
        && target.ends_with("target")
        && let Some(project) = target.parent()
    {
        dir = project;
    }
    dir.join(".deps/PoB2")
}
// PoB stores many rolled modifiers as a fraction of a range, even on imported gear.
fn rolled(mut line: &str) -> Option<String> {
    let mut ranges = Vec::new();
    while let Some(tail) = line.strip_prefix('{') {
        let (tag, rest) = tail.split_once('}')?;
        if let Some(raw) = tag.strip_prefix("range:") {
            for part in raw.split(',') {
                let fraction = part.trim().parse::<f64>().ok()?;
                if !(0.0..=1.0).contains(&fraction) {
                    return None;
                }
                ranges.push(fraction);
            }
        }
        line = rest;
    }
    if ranges.is_empty() {
        return Some(line.to_owned());
    }
    let mut out = String::new();
    let mut k = 0;
    while let Some((before, tail)) = line.split_once('(') {
        out.push_str(before);
        let (inside, rest) = tail.split_once(')')?;
        line = rest;
        let Some(idx) = inside.get(1..).and_then(|v| v.find('-')).map(|v| v + 1) else {
            out.push_str(&format!("({inside})"));
            continue;
        };
        let (a, b) = (&inside[..idx], &inside[idx + 1..]);
        let decimals = |x: &str| x.split_once('.').map_or(0, |t| t.1.len());
        let d = decimals(a).max(decimals(b)).min(6);
        let (lo, hi) = (a.parse::<f64>().ok()?, b.parse::<f64>().ok()?);
        let factor = if ranges.len() == 1 {
            ranges[0]
        } else {
            *ranges.get(k)?
        };
        let val = lo + (hi - lo) * factor;
        if !val.is_finite() {
            return None;
        }
        let scale = 10f64.powi(d as i32);
        out.push_str(&format!("{:.*}", d, (val * scale).round() / scale));
        k += 1;
    }
    out.push_str(line);
    Some(out)
}
fn item(slot: usize, raw: &str) -> Result<Stats, &'static str> {
    let mut lines = raw.lines().map(str::trim).filter(|s| !s.is_empty());
    let rarity = lines
        .next()
        .filter(|s| s.starts_with("Rarity:"))
        .ok_or("У предмета нет редкости.")?;
    let title = lines.next().ok_or("У предмета нет названия.")?;
    let base_name = if matches!(rarity, "Rarity: RARE" | "Rarity: UNIQUE" | "Rarity: RELIC") {
        lines.next().unwrap_or(title)
    } else {
        title
    };
    let mut uncertain = false;
    let mut mods = Vec::new();
    for line in lines {
        if line.contains("{disabled}")
            || ["Prefix:", "Suffix:", "Unique ID:", "Rune:", "Sockets:"]
                .iter()
                .any(|key| line.starts_with(key))
        {
            continue;
        }
        if !line.contains("{variant:")
            && let Some(text) = rolled(line)
        {
            mods.push(text)
        } else {
            uncertain = true;
        }
    }
    let mut class = SLOTS[slot];
    let mut weapon = None;
    if slot == 0 || slot == 9 {
        let base_id = mods.iter().find_map(|s| s.strip_prefix("Base Type Id: "));
        weapon = base_id.and_then(|id| WEAPONS.get(id)).or_else(|| {
            WEAPONS
                .values()
                .filter(|b| base_name.contains(&b.0))
                .max_by_key(|b| b.0.len())
        });
        class =
            weapon
                .map(|b| b.1.as_str())
                .unwrap_or(if slot == 9 { "Shield" } else { "Unknown" });
        if weapon.is_none() {
            uncertain = true
        }
    }
    let rendered = format!(
        "Item Class: {class}\n{rarity}\n--------\n{}",
        mods.join("\n")
    );
    let mut stat = match items::parse(&rendered) {
        Ok((_, s)) => s,
        Err(_) if uncertain => Stats::default(),
        Err(e) => return Err(e),
    };
    stat.name = title.chars().take(70).collect();
    // Saved PoB text includes final armour but usually omits the physical DPS line.
    if let Some((_, _, min, max, aps)) = weapon
        && *aps > 0.
        && stat.v[0] == 0.
    {
        let (mut lo, mut hi, mut inc, mut speed) = (*min, *max, 0.0f32, 0.0f32);
        for line in &mods {
            let s = line.to_lowercase();
            let ns = items::numbers(&s);
            if let Some(&v) = ns.first() {
                if s.starts_with("adds ") && s.ends_with(" physical damage") && ns.len() == 2 {
                    lo += v;
                    hi += ns[1]
                }
                if s.ends_with("% increased physical damage") {
                    inc += v
                }
                if s.ends_with("% reduced physical damage") {
                    inc -= v
                }
                if s.ends_with("% increased attack speed") {
                    speed += v
                }
                if s.ends_with("% reduced attack speed") {
                    speed -= v
                }
            }
        }
        let factor = (1. + inc / 100.) * (1. + stat.quality / 100.);
        let rate = (aps * (100. + speed)).round() / 100.;
        stat.v[0] = ((lo * factor).round() + (hi * factor).round()) * rate * 0.5;
    }
    stat.approximate = uncertain;
    Ok(stat)
}
fn parse(xml: &str) -> Result<Gear, &'static str> {
    parse_character(xml).map(|p| p.0)
}
fn parse_character(xml: &str) -> Result<(Gear, String), &'static str> {
    if xml.len() > 8 * 1024 * 1024 {
        return Err("Сохранение больше 8 МБ.");
    }
    let doc = roxmltree::Document::parse_with_options(
        xml,
        roxmltree::ParsingOptions {
            nodes_limit: 80000,
            ..Default::default()
        },
    )
    .map_err(|_| "Не удалось прочитать XML из PoB.")?;
    let root = doc.root_element();
    if !root.has_tag_name("PathOfBuilding2") {
        return Err("Нужен файл из Path of Building 2.");
    }
    let inv = root
        .children()
        .find(|n| n.has_tag_name("Items"))
        .ok_or("Сначала импортируй вещи в PoB.")?;
    let id = inv.attribute("activeItemSet").unwrap_or("1");
    let set = inv
        .children()
        .find(|n| n.has_tag_name("ItemSet") && n.attribute("id") == Some(id))
        .ok_or("Нет активного набора вещей.")?;
    let weapon = match set
        .attribute("weaponSet")
        .or_else(|| inv.attribute("weaponSet"))
        .unwrap_or("1")
    {
        "1" => "",
        "2" => " Swap",
        "3" => " Set 3",
        _ => return Err("Неизвестный набор оружия."),
    };
    let mut gear = Gear::default();
    let mut slots: Vec<_> = (1..9).map(|i| (i, i, SLOTS[i].to_owned())).collect();
    for (idx, suffix) in std::iter::once(weapon)
        .chain(["", " Swap", " Set 3"].into_iter().filter(|s| *s != weapon))
        .enumerate()
    {
        for i in [0, 9] {
            let storage = if idx == 0 {
                i
            } else {
                8 + idx * 2 + usize::from(i == 9)
            };
            slots.push((storage, i, format!("{}{suffix}", SLOTS[i])));
        }
    }
    for (storage, i, key) in slots {
        let Some(s) = set
            .children()
            .find(|n| n.has_tag_name("Slot") && n.attribute("name") == Some(&key))
        else {
            continue;
        };
        let Some(id) = s.attribute("itemId").filter(|v| *v != "0" && !v.is_empty()) else {
            continue;
        };
        let node = inv
            .children()
            .find(|n| n.has_tag_name("Item") && n.attribute("id") == Some(id))
            .ok_or("Неполный комплект. Сохрани PoB ещё раз.")?;
        let raw = node
            .children()
            .filter(|n| n.is_text())
            .filter_map(|n| n.text())
            .collect::<String>();
        gear.0.insert(storage, item(i, &raw)?);
    }
    if gear.0.is_empty() {
        return Err("Жду экипировку. В PoB нажми Items and Skills и Save.");
    }
    let hero = root
        .children()
        .find(|n| n.has_tag_name("Build"))
        .and_then(|b| {
            let class = b.attribute("className")?;
            let level = b.attribute("level")?.parse::<u8>().ok()?;
            let class = if class == "Druid" {
                "Друид"
            } else {
                class
            };
            Some(format!(
                "{}   ·   ур. {level}",
                class.chars().take(24).collect::<String>()
            ))
        })
        .unwrap_or_default();
    Ok((gear, hero))
}
#[derive(Clone, PartialEq, serde::Serialize, serde::Deserialize, Default)]
pub struct Source {
    pub file: String,
    pub changed: u64,
    pub len: u64,
    #[serde(default)]
    format_version: u8,
}
fn latest(dir: &Path, chosen: &str) -> Option<Source> {
    fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter_map(|f| {
            let file = f.file_name().to_str()?.to_owned();
            if !file.to_lowercase().ends_with(".xml")
                || file.starts_with("~~")
                || (!chosen.is_empty() && file != chosen)
            {
                return None;
            }
            let meta = f.metadata().ok()?;
            if !meta.is_file() || meta.is_symlink() || meta.len() > 8 * 1024 * 1024 {
                return None;
            }
            Some(Source {
                file,
                len: meta.len(),
                format_version: 1,
                changed: meta
                    .modified()
                    .ok()?
                    .duration_since(UNIX_EPOCH)
                    .ok()?
                    .as_millis() as u64,
            })
        })
        .max_by_key(|s| s.changed)
}
pub fn spawn(sh: Arc<Mutex<Shared>>) {
    std::thread::spawn(move || {
        let dir = root();
        if dir.as_os_str().is_empty() {
            return;
        }
        let base = dir;
        let dir = base.join("Builds");
        let mut last_attempt = None;
        loop {
            let (job, manual, source, watch) = {
                let mut s = sh.lock().unwrap();
                if s.stop {
                    return;
                }
                let manual = std::mem::take(&mut s.model.pob_refresh);
                (
                    s.model.sync_hero.pending.take(),
                    manual,
                    s.model.prefs.pob.clone(),
                    s.model.prefs.pob_watch,
                )
            };
            if let Some(choose) = job {
                crate::character::sync(&sh, &base, choose);
                continue;
            }
            if (manual || watch)
                && let Some(f) = latest(&dir, if manual { "" } else { &source.file })
                && (manual || (source != f && last_attempt.as_ref() != Some(&f)))
            {
                std::thread::sleep(Duration::from_millis(220));
                if latest(&dir, &f.file).as_ref() != Some(&f) {
                    continue;
                }
                let result = fs::read_to_string(dir.join(&f.file))
                    .map_err(|_| "PoB ещё сохраняет данные.")
                    .and_then(|s| parse_character(&s));
                last_attempt = Some(f.clone());
                change(&sh, |m| {
                    if m.sync_hero.busy || m.prefs.pob != source || (!manual && !m.prefs.pob_watch)
                    {
                        return;
                    }
                    match result {
                        Ok((gear, hero)) => {
                            m.prefs.pob_hero = hero;
                            m.sim.invalidate();
                            m.prefs.hero = Default::default();
                            m.sync_hero = Default::default();
                            m.pob_info = format!(
                                "Загружено предметов — {}. {}",
                                gear.0.len(),
                                m.prefs.keys().hint()
                            );
                            m.prefs.gear = gear;
                            m.prefs.pob = f;
                            m.item.clear()
                        }
                        Err(e) => m.pob_info = e.into(),
                    }
                });
            } else if manual {
                change(&sh, |m| {
                    m.pob_info = "Нет сохранения. Нажми Save в Path of Building 2.".into()
                });
            }
            std::thread::sleep(Duration::from_millis(430));
        }
    });
}

pub(super) fn json_gear(raw: &str) -> Result<Gear, &'static str> {
    let v: serde_json::Value =
        serde_json::from_str(raw).map_err(|_| "Ошибка JSON. Нужен экспорт персонажа.")?;
    let c = v.get("character").unwrap_or(&v);
    let equipped = c["equipment"]
        .as_array()
        .ok_or("В JSON нет экипировки персонажа.")?;
    let mut gear = Gear::default();
    let ids = [
        "Weapon",
        "BodyArmour",
        "Helm",
        "Gloves",
        "Boots",
        "Amulet",
        "Ring",
        "Ring2",
        "Belt",
        "Offhand",
        "Weapon2",
        "Offhand2",
        "Weapon3",
        "Offhand3",
    ];
    for obj in equipped {
        let Some(slot) = ids.iter().position(|key| obj["inventoryId"] == *key) else {
            continue;
        };
        let Some(base) = obj["typeLine"].as_str().filter(|s| !s.is_empty()) else {
            return Err("В JSON отсутствует тип предмета.");
        };
        let unique = obj["frameType"] == 3 || obj["rarity"] == "Unique";
        let name = obj["name"]
            .as_str()
            .filter(|s| !s.is_empty())
            .unwrap_or(base);
        let mut raw = format!(
            "Rarity: {}\n{name}\n{base}\n",
            if unique { "UNIQUE" } else { "RARE" }
        );
        for p in obj["properties"].as_array().into_iter().flatten() {
            if let (Some(k), Some(v)) = (p["name"].as_str(), p["values"][0][0].as_str()) {
                raw += &format!("{k}: {v}\n")
            }
        }
        for key in [
            "runeMods",
            "implicitMods",
            "explicitMods",
            "enchantMods",
            "fracturedMods",
            "craftedMods",
            "desecratedMods",
        ] {
            for m in obj[key]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|v| v.as_str())
            {
                raw += m;
                raw += "\n";
            }
        }
        if obj["corrupted"] == true {
            raw += "Corrupted\n"
        }
        if obj["duplicated"] == true {
            raw += "Mirrored\n"
        }
        gear.0.insert(
            slot,
            item(if slot >= 10 { (slot % 2) * 9 } else { slot }, &raw)?,
        );
    }
    if gear.0.is_empty() {
        return Err("Пустой комплект. Старые вещи оставлены.");
    }
    Ok(gear)
}
fn decode(s: &str) -> Result<Gear, &'static str> {
    use base64::{
        Engine,
        engine::general_purpose::{URL_SAFE, URL_SAFE_NO_PAD},
    };
    use std::io::Read;
    let s = s.trim().trim_start_matches('\u{feff}');
    if s.starts_with('{') {
        return json_gear(s);
    }
    if s.starts_with('<') {
        return parse(s);
    }
    if s.starts_with("http") {
        return Err("Скопируй код через Copy PoB Code, а не адрес страницы.");
    }
    let clean = s
        .split_whitespace()
        .collect::<String>()
        .replace('+', "-")
        .replace('/', "_");
    let data = URL_SAFE
        .decode(&clean)
        .or_else(|_| URL_SAFE_NO_PAD.decode(&clean))
        .map_err(|_| "Нужен код персонажа, XML или JSON.")?;
    let mut xml = String::new();
    flate2::read::ZlibDecoder::new(data.as_slice())
        .take(8 * 1024 * 1024 + 1)
        .read_to_string(&mut xml)
        .map_err(|_| "Не удалось прочитать код. Скопируй его целиком.")?;
    parse(&xml)
}
fn paste(m: &mut Model) {
    if m.sync_hero.busy {
        return;
    }
    let result = items::clipboard(0, std::ptr::null_mut(), 1_048_576).and_then(|s| decode(&s));
    m.pob_info = match result {
        Ok(gear) => {
            let count = gear.0.len();
            m.prefs.gear = gear;
            m.item.clear();
            m.prefs.pob_watch = false;
            m.prefs.pob = Source::default();
            m.prefs.pob_hero.clear();
            m.sim.invalidate();
            m.prefs.hero = Default::default();
            m.sync_hero = Default::default();
            format!("Загружено предметов — {count}. Можно сравнивать находки.")
        }
        Err(e) => e.to_string(),
    }
}
pub fn view(m: &Model) -> rune::El {
    use super::ui::*;
    use rune::el;
    let gear = &m.prefs.gear.0;
    use super::character;
    let hero = &m.prefs.hero;
    let auto = !hero.name.is_empty();
    let linked = auto || !m.prefs.pob.file.is_empty();
    let busy = m.sync_hero.busy && !m.sync_hero.automatic;
    let heading = if m.prefs.pob_hero.is_empty() {
        "Экипировка"
    } else {
        &m.prefs.pob_hero
    };
    let mut e = el()
        .size(744., 686.)
        .fill(c(BG))
        .child(eyebrow("МОЙ ГЕРОЙ     /     PATH OF BUILDING  2", GOLD).absolute(28., 24.))
        .child(
            head(heading, if auto { 27. } else { 30. })
                .w(if auto { 240. } else { 317. })
                .max_lines(1)
                .absolute(28., 46.),
        )
        .child(
            button(
                if m.sync_hero.logout {
                    "Выход…"
                } else if busy {
                    "Отменить"
                } else {
                    "Выбрать героя"
                },
                157.,
                "select-hero",
                |m| {
                    if m.sync_hero.logout {
                        return;
                    }
                    if m.sync_hero.busy {
                        m.sync_hero.cancel = true;
                        m.pob_info = "Отменяю импорт…".into()
                    } else {
                        character::request(m, true)
                    }
                },
            )
            .absolute(346., 47.),
        )
        .child(
            action(
                el().size(201., 36.)
                    .radius(4.)
                    .center()
                    .fill(c(if busy { 0x382f25 } else { 0x5d462b }))
                    .child(txt(
                        if m.sync_hero.logout {
                            "Завершение сеанса"
                        } else if busy {
                            "Импорт…"
                        } else if auto {
                            "Обновить героя"
                        } else {
                            "Войти через PoB"
                        },
                        14.,
                        600.,
                        INK,
                    )),
                "launch-pob",
                |m| character::request(m, false),
            )
            .absolute(513., 47.),
        );
    if auto
        && m.sim.snapshot.is_some()
        && let Some(skill) = crate::simulate::skill(m)
    {
        e = e.child(
            txt(format!("DPS · {skill}"), 12., 550., 0x92c9b2)
                .w(205.)
                .max_lines(1)
                .absolute(293., 22.),
        );
    }
    if auto && !m.checked_at.is_empty() {
        e = e.child(label(format!("PoB проверен в {}", m.checked_at)).absolute(514., 22.));
    }
    if busy {
        return character::progress(e, m);
    }
    if auto && !m.sync_hero.busy {
        e = e.child(button("Выйти", 72., "hero-logout", character::logout).absolute(265., 47.));
    }
    let summary = if auto {
        format!("{}   ·   Предметов — {}", hero.name, gear.len())
    } else if linked {
        format!(
            "Файл PoB  ·  {}     /     Предметов — {}",
            m.prefs.pob.file,
            gear.len()
        )
    } else if gear.is_empty() {
        "Войди через PoB, чтобы загрузить героя и сравнивать находки.".into()
    } else {
        format!("Локальный комплект     /     Предметов — {}", gear.len())
    };
    e = e.child(
        txt(summary, 14., 600., if linked { 0x92c9b2 } else { GOLD })
            .w(if auto { 300. } else { 477. })
            .max_lines(1)
            .absolute(29., 99.),
    );
    if auto {
        e = e
            .child(
                label(format!(
                    "Умений {}   ·   Узлов {}   ·   {}",
                    hero.skills.len(),
                    hero.nodes.len(),
                    if m.sync_hero.automatic {
                        "Проверка…"
                    } else if m.auto_login {
                        "Нужен вход"
                    } else if m.prefs.auto_sync {
                        "Авто в игре"
                    } else {
                        "Вручную"
                    }
                ))
                .absolute(29., 124.),
            )
            .child(
                button(
                    if m.sim.open {
                        "Экипировка"
                    } else {
                        "Расчёт PoB"
                    },
                    142.,
                    "open-calc",
                    |m| {
                        if m.sim.open {
                            m.sim.open = false;
                            m.sync_hero.details = false;
                        } else {
                            crate::simulate::open_panel(m);
                        }
                    },
                )
                .absolute(346., 101.),
            )
            .child(
                button(
                    if m.sync_hero.details && !m.sim.open {
                        "Экипировка"
                    } else {
                        "Камни и пассивки"
                    },
                    201.,
                    "hero-details",
                    |m| {
                        m.sync_hero.details = m.sim.open || !m.sync_hero.details;
                        m.sim.open = false;
                        m.sync_hero.page = 0
                    },
                )
                .absolute(513., 101.),
            );
        if m.sim.open {
            return crate::simulate::panel(e, m);
        }
        if m.sync_hero.details {
            return character::details(e, m);
        }
    } else {
        e = e.child(
            label("PoB загрузит героя в фоне. При первом входе подтверди доступ в браузере.")
                .absolute(29., 123.),
        );
    }
    let mut slots = vec![0, 9];
    for key in [10, 12] {
        if gear.contains_key(&key) || gear.contains_key(&(key + 1)) {
            slots.extend([key, key + 1]);
        }
    }
    slots.extend([2, 1, 3, 4, 5, 8, 6, 7]);
    let row = 395. / (slots.len() / 2) as f32;
    for (i, slot) in slots.into_iter().enumerate() {
        let s = gear.get(&slot);
        let title = match slot {
            10 => "Оружие · резерв",
            11 => "Вторая рука · резерв",
            12 => "Оружие · резерв 2",
            13 => "Вторая рука · резерв 2",
            _ => LABELS[slot],
        };
        let name = match s {
            Some(st) if st.name.is_empty() => "Сохранено вручную",
            Some(st) => st.name.as_str(),
            None if linked => "Свободно",
            None => "Нет образца",
        };
        let card = el()
            .size(337., row - 7.)
            .radius(5.)
            .fill(c(PANEL))
            .child(
                eyebrow(
                    &title.to_uppercase(),
                    if s.is_some() { GOLD } else { 0x87919b },
                )
                .absolute(14., row * 0.5 - 23.),
            )
            .child(
                txt(name, 14., 550., if s.is_some() { INK } else { 0x8a959f })
                    .w(309.)
                    .max_lines(1)
                    .absolute(14., row * 0.5 - 6.),
            );
        e = e.child(card.absolute(28. + (i % 2) as f32 * 350., 154. + (i / 2) as f32 * row));
    }
    e.child(
        txt(
            if m.pob_info.is_empty() {
                m.prefs.keys().hint()
            } else {
                m.pob_info.clone()
            },
            13.,
            550.,
            GOLD,
        )
        .w(685.)
        .wrap()
        .max_lines(2)
        .absolute(29., 553.),
    )
    .child(
        button(
            if m.prefs.auto_sync {
                "Автообновление  ·  вкл."
            } else {
                "Автообновление  ·  выкл."
            },
            202.,
            "auto-hero",
            super::auto::toggle,
        )
        .absolute(28., 599.),
    )
    .child(
        button("Последний XML", 149., "load-pob", |m| {
            if m.sync_hero.busy {
                return;
            }
            m.pob_refresh = true;
            m.pob_info = "Читаю последнее сохранение…".into()
        })
        .absolute(240., 599.),
    )
    .child(
        button("poe.ninja  ↗", 123., "account", |_| {
            open("https://poe.ninja/account")
        })
        .absolute(399., 599.),
    )
    .child(button("Вставить комплект", 182., "gear-paste", paste).absolute(532., 599.))
    .child(
        label(if auto {
            m.prefs.keys().inventory()
        } else {
            "Для импорта из poe.ninja скопируй Copy PoB Code. Новый комплект заменит текущий."
                .to_owned()
        })
        .absolute(29., 647.),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    const XML: &str = r#"<PathOfBuilding2>
 <Items activeItemSet="2">
 <Item id="1">Rarity: RARE
 Frost Fang
 Changeling Talisman
 Quality: 10
 Implicits: 1
 {rune}20% increased Physical Damage
 Adds 2 to 7 Physical Damage
 20% increased Attack Speed
 </Item>
 <Item id="2">Rarity: MAGIC
 Sturdy Boots
 Armour: 56
 15% increased Movement Speed
 +42 to maximum Life
 {disabled}+300 to maximum Life
 </Item>
 <Item id="3">Rarity: NORMAL
 Iron Ring
 +32 to maximum Life
 </Item>
 <Item id="4">Rarity: MAGIC
 Sapphire Ring
 +10% to Cold Resistance
 </Item>
 <ItemSet id="1"><Slot name="Boots" itemId="3"/></ItemSet>
 <ItemSet id="2" weaponSet="2">
 <Slot name="Weapon 1" itemId="3"/><Slot name="Weapon 1 Swap" itemId="1"/>
 <Slot name="Boots" itemId="2"/><Slot name="Ring 1" itemId="3"/><Slot name="Ring 2" itemId="4"/>
 <Slot name="Belt" itemId="0"/><Slot name="Jewel 44" itemId="4"/>
 </ItemSet></Items></PathOfBuilding2>"#;
    #[test]
    fn character_export() {
        use base64::Engine;
        use std::io::Write;
        let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        z.write_all(XML.as_bytes()).unwrap();
        let code = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(z.finish().unwrap());
        let g = decode(&code).unwrap().0;
        assert_eq!(g.len(), 5);
        assert_eq!(g[&10].name, "Iron Ring");
        assert_eq!(g[&0].name, "Frost Fang");
        assert_eq!(g[&0].v[0], 29.25);
        assert_eq!(g[&4].v[6], 15.);
        assert_eq!(g[&4].v[1], 42.);
        assert_eq!(g[&6].v[1], 32.);
        assert_eq!(g[&7].v[3], 10.);
    }
    #[test]
    fn account_export() {
        let s = r#"{"character":{"equipment":[{"inventoryId":"Weapon","typeLine":"Changeling Talisman","properties":[{"name":"Physical Damage","values":[["15-25",1]]},{"name":"Attacks per Second","values":[["1.50",1]]}]},{"inventoryId":"Helm","typeLine":"Iron Hat","explicitMods":["+55 to maximum Life"]},{"inventoryId":"Weapon2","typeLine":"Bow"}]}}"#;
        let g = decode(s).unwrap().0;
        assert_eq!(g.len(), 3);
        assert_eq!(g[&10].name, "Bow");
        assert_eq!(g[&0].v[0], 30.);
        assert_eq!(g[&2].v[1], 55.);
    }
    #[test]
    fn ranged_affixes() {
        assert_eq!(
            rolled("{prefix}{range:0.333333}+(10-19) to maximum Life").unwrap(),
            "+13 to maximum Life"
        );
        assert_eq!(
            rolled("{range:1}Adds (3-5) to (6-9) Fire").unwrap(),
            "Adds 5 to 9 Fire"
        );
        assert_eq!(
            rolled("{range:0,1}Adds (3-5) to (6-9)").unwrap(),
            "Adds 3 to 9"
        );
        let s=item(0,"Rarity: RARE\nFang\nNettle Talisman\nPrefix: {range:0}\n{fractured}{range:0}(20-24)% increased Physical Damage\nAdds 7 to 11 Physical Damage\n{range:0.5}(5-7)% increased Attack Speed").unwrap();
        assert_eq!(s.v[7], 6.);
        assert!((s.v[0] - 39.9).abs() < 0.01, "{}", s.v[0]);
        assert!(!s.approximate);
    }
    #[test]
    fn rejects_incomplete() {
        for invalid in [
            "",
            "not a code",
            "https://poe.ninja/account",
            "<PathOfBuilding2><Items/></PathOfBuilding2>",
            &XML.replace("itemId=\"2\"", "itemId=\"1234\""),
            r#"{"equipment":[]}"#,
        ] {
            assert!(decode(invalid).is_err());
        }
    }
}
