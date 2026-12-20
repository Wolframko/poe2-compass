use crate::builds::Build;

#[cfg(windows)]
use windows_sys::Win32::{
    Foundation::HWND,
    System::{DataExchange::*, Memory::*},
    UI::WindowsAndMessaging::GetForegroundWindow,
};

#[cfg(not(windows))]
pub type HWND = *mut std::ffi::c_void;

// One manual read. The candidate goes only to the local, offline PoB worker.
pub fn read_item(m: &mut crate::Model, pin: bool) -> String {
    read_fresh(m, pin, 0, std::ptr::null_mut())
}
pub fn read_fresh(m: &mut crate::Model, pin: bool, sequence: u32, game: HWND) -> String {
    match clipboard(sequence, game, 32768) {
        Ok(raw) => {
            let estimate = report(m, &raw, pin);
            if !pin && !m.prefs.hero.name.is_empty() {
                if let Ok((slot, _)) = parse(&raw) {
                    return crate::simulate::request(m, slot, &raw, estimate);
                }
            }
            estimate
        }
        Err(e) => e.to_string(),
    }
}
#[cfg(windows)]
pub fn clipboard(sequence: u32, game: HWND, limit: usize) -> Result<String, &'static str> {
    unsafe {
        if OpenClipboard(std::ptr::null_mut()) == 0 {
            return Err("Буфер занят. Повтори нажатие.");
        }
        if sequence != 0
            && (sequence != GetClipboardSequenceNumber() || GetForegroundWindow() != game)
        {
            CloseClipboard();
            return Err("Предмет изменился. Повтори нажатие.");
        }
        let h = GetClipboardData(13); // CF_UNICODETEXT
        let mut result = Err("Нет подходящего текста в буфере.");
        if !h.is_null() {
            let len = GlobalSize(h) / 2;
            if (1..=limit).contains(&len) {
                let ptr = GlobalLock(h) as *const u16;
                if !ptr.is_null() {
                    let data = std::slice::from_raw_parts(ptr, len);
                    let end = data.iter().position(|v| *v == 0).unwrap_or(len);
                    if let Ok(item) = String::from_utf16(&data[..end]) {
                        result = Ok(item);
                    }
                    GlobalUnlock(h);
                }
            }
        }
        CloseClipboard();
        result
    }
}
#[cfg(not(windows))]
pub fn clipboard(_sequence: u32, _game: HWND, _limit: usize) -> Result<String, &'static str> {
    Err("Буфер обмена доступен только на Windows.")
}

fn physical_dps(item: &str) -> Option<f32> {
    let mut damage = None;
    let mut speed = None;
    for row in item.lines() {
        let Some((key, value)) = row.split_once(':') else {
            continue;
        };
        let value = value
            .trim()
            .split_whitespace()
            .next()
            .unwrap_or_default()
            .replace(',', ".")
            .replace('–', "-");
        match key.trim() {
            "physical damage" | "физический урон" => {
                let (lo, hi) = value.split_once('-')?;
                let (lo, hi) = (lo.parse::<f32>().ok()?, hi.parse::<f32>().ok()?);
                if lo > 0. && hi >= lo && hi <= 1_000_000. {
                    damage = Some((lo + hi) * 0.5)
                }
            }
            "attacks per second"
            | "атак в секунду"
            | "атаки в секунду"
            | "количество атак в секунду" => {
                let rate = value.parse::<f32>().ok()?;
                if rate > 0. && rate < 100. {
                    speed = Some(rate)
                }
            }
            _ => (),
        }
    }
    Some(damage? * speed?)
}
pub(super) fn parse(raw: &str) -> Result<(usize, Stats), &'static str> {
    let lower = raw.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| lower.contains(w));
    if !has(&[
        "item class:",
        "класс предмет",
        "редкость:",
        "rarity:",
        "категория предмет",
    ]) || !lower.contains("--------")
    {
        return Err("Не вижу описания. Наведи на предмет и повтори.");
    }
    if has(&["unidentified", "неопознан", "не опознан"]) {
        return Err("Сначала опознай предмет.");
    }
    let first = lower
        .lines()
        .find(|line| {
            line.starts_with("item class:")
                || line.starts_with("класс предмет")
                || line.starts_with("категория предмет")
        })
        .unwrap_or("");
    let class = |words: &[&str]| words.iter().any(|w| first.contains(w));
    let slot = if class(&["boots", "сапог", "ботин", "обув"]) {
        4
    } else if class(&["helm", "шлем"]) {
        2
    } else if class(&["gloves", "перчат"]) {
        3
    } else if class(&["body armour", "нагруд", "доспех", "нательн"]) {
        1
    } else if class(&["amulet", "амулет"]) {
        5
    } else if class(&[" rings", " ring", "кольц"]) {
        6
    } else if class(&["belt", "пояс"]) {
        8
    } else if class(&[
        "shield",
        "щит",
        "quiver",
        "колчан",
        "focus",
        "фокус",
        "buckler",
        "баклер",
    ]) {
        9
    } else if class(&[
        "talisman",
        "талисман",
        "bow",
        "trap",
        "sword",
        "sceptre",
        "лук",
        "арбалет",
        "ловуш",
        "меч",
        "скипетр",
        "wand",
        "жезл",
        "mace",
        "булав",
        "dagger",
        "кинжал",
        "staff",
        "посох",
        "spear",
        "копь",
        "claw",
        "когт",
        "flail",
        "цепы",
        "quarterst",
        "боевые посох",
        "staves",
        "axe",
        "топор",
        "дубин",
    ]) {
        0
    } else {
        return Err("Не распознал слот. Сверься со вкладкой «Вещи».");
    };

    let mut s = Stats::default();
    s.kind = kind(first);
    s.locked = has(&[
        "осквернен",
        "осквернён",
        "corrupted",
        "mirrored",
        "отражено",
    ]);
    s.unique = has(&["rarity: unique", "редкость: уникаль"]);
    s.v[0] = physical_dps(&lower).unwrap_or_default();
    for line in lower.lines() {
        let h = |w: &[&str]| w.iter().any(|t| line.contains(t));
        let ns = numbers(line);
        let Some(&n) = ns.first() else { continue };
        let avg = ns.get(1).map(|a| (a.abs() + n) / 2.).unwrap_or(n);
        if h(&["maximum life", "максимуму здоровья", "максимуму жизни"]) && !line.contains('%')
        {
            s.v[1] += n
        }
        if h(&["resistance", "сопротивлен"])
            && !h(&[
                "penetrat",
                "пробив",
                "maximum",
                "максималь",
                "врагов",
                "enemies",
            ])
        {
            let all = h(&[
                "all elemental",
                "всем сопротивлениям стих",
                "сопротивлению всем стих",
                "сопротивлениям всем стих",
                "всем стихиям",
            ]);
            for (i, w) in [
                ["fire", "огн"],
                ["cold", "холод"],
                ["lightning", "молни"],
                ["chaos", "хаос"],
            ]
            .iter()
            .enumerate()
            {
                if all && i != 3 || h(w) {
                    s.v[2 + i] += n
                }
            }
        }
        if h(&[
            "movement speed",
            "скорости передвижения",
            "скорость передвижения",
        ]) {
            s.v[6] += n
        }
        if h(&["attack speed", "скорости атак", "скорость атак"]) {
            s.v[7] += n
        }
        if h(&["spirit:", "to spirit", "к духу", "дух:"]) {
            s.v[8] += n
        }
        if h(&["to level of", "к уровню"]) && h(&["skills", "умений", "навыков"])
        {
            let k = if h(&["minion", "приспешник"]) {
                9
            } else if h(&["spell", "чар"]) {
                10
            } else if h(&["projectile", "снаряд"]) {
                11
            } else if h(&["attack", "атак", "melee", "ближнего боя"]) {
                12
            } else {
                13
            };
            s.v[k] += n
        }
        if h(&["energy shield:", "энергетический щит:"]) {
            s.v[14] = n
        }
        if h(&["armour:", "броня:"]) {
            s.v[15] = n
        }
        if h(&["evasion rating:", "уклонение:", "evasion:"]) {
            s.v[16] = n
        }
        if h(&["adds ", "добавляет "]) && !h(&["spells", "чарам"]) {
            if h(&["cold damage", "урона холодом"]) {
                s.v[17] += avg
            } else if h(&[
                "fire damage",
                "lightning damage",
                "урона огнем",
                "урона огнём",
                "урона молни",
            ]) {
                s.v[18] += avg
            } else if slot != 0 && h(&["physical damage", "физического урона"]) {
                s.v[19] += avg
            }
        }
        if h(&["spell damage", "урона от чар", "урона чарами", "урона чар"]) && line.contains('%')
        {
            s.v[20] += n
        }
        if h(&["damage", "урон"]) && h(&["minion", "приспешник"]) && line.contains('%')
        {
            s.v[21] += n
        }
        if h(&["cast speed", "скорости сотворения чар"]) {
            s.v[22] += n
        }
        if !line.contains('%')
            && (line.starts_with(['+', '-']) || line.starts_with(|c: char| c.is_ascii_digit()))
        {
            if h(&["to maximum mana", "к максимуму маны"]) {
                s.v[23] += n
            }
            let all = h(&[
                "to all attributes",
                "ко всем характеристикам",
                "ко всем атрибутам",
            ]);
            if all || h(&["to strength", "к силе", "and strength", "и силе"]) {
                s.v[24] += n
            }
            if all || h(&["to dexterity", "к ловкости", "and dexterity", "и ловкости"])
            {
                s.v[25] += n
            }
            if all
                || h(&[
                    "to intelligence",
                    "к интеллекту",
                    "and intelligence",
                    "и интеллекту",
                ])
            {
                s.v[26] += n
            }
        }
        if line.contains('%')
            && h(&[
                "mana recovery from flasks",
                "восстановления маны флаконами",
                "восстановления маны от флаконов",
            ])
        {
            s.v[27] += n
        }
        if h(&["quality:", "качество:"]) {
            s.quality = n
        }
    }
    Ok((slot, s))
}
pub(super) fn numbers(s: &str) -> Vec<f32> {
    s.replace(',', ".")
        .split(|c: char| !(c.is_ascii_digit() || matches!(c, '-' | '.' | '+')))
        .flat_map(|x| {
            x.split_inclusive('-')
                .filter_map(|s| s.trim_end_matches('-').parse::<f32>().ok())
                .collect::<Vec<_>>()
        })
        .filter(|n| n.is_finite() && n.abs() < 1e6)
        .map(|x| {
            if s.trim_start().starts_with('-') {
                -x.abs()
            } else {
                x
            }
        })
        .take(2)
        .collect()
}
const KINDS: &[(&str, &str)] = &[
    ("crossbow", "арбалет"),
    ("bow", "лук"),
    ("talisman", "талисман"),
    ("sceptre", "скипетр"),
    ("sword", "меч"),
    ("trap", "ловуш"),
    ("wand", "жезл"),
    ("mace", "булав"),
    ("spear", "копь"),
    ("quiver", "колчан"),
    ("shield", "щит"),
    ("quarterstaff", "боевой посох"),
    ("staff", "посох"),
    ("dagger", "кинжал"),
    ("focus", "фокус"),
    ("axe", "топор"),
];
fn kind(t: &str) -> usize {
    KINDS
        .iter()
        .position(|(a, b)| t.contains(a) || t.contains(b))
        .map_or(0, |i| i + 1)
}
const COUNT: usize = 28;
const LABEL: [&str; COUNT] = [
    "физ. DPS",
    "жизнь",
    "огонь %",
    "холод %",
    "молния %",
    "хаос %",
    "бег %",
    "атака %",
    "дух",
    "ур. призыва",
    "ур. чар",
    "ур. снарядов",
    "ур. атак",
    "ур. умений",
    "щит",
    "броня",
    "уклонение",
    "урон холодом",
    "стих. урон",
    "урон атак",
    "чары %",
    "призыв %",
    "каст %",
    "мана",
    "сила",
    "ловкость",
    "интеллект",
    "мана флаконов %",
];
// Preserve older equipment samples and the rest of the user's preferences.
fn load_stats<'de, D: serde::Deserializer<'de>>(d: D) -> Result<[f32; COUNT], D::Error> {
    use serde::Deserialize;
    let values = Vec::<f32>::deserialize(d)?;
    let mut result = [0.; COUNT];
    let len = values.len().min(COUNT);
    result[..len].copy_from_slice(&values[..len]);
    Ok(result)
}
#[derive(Default, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Stats {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub approximate: bool,
    #[serde(deserialize_with = "load_stats")]
    pub(super) v: [f32; COUNT],
    kind: usize,
    unique: bool,
    locked: bool,
    pub(super) quality: f32,
}
#[derive(Clone, PartialEq, Default, serde::Serialize, serde::Deserialize)]
pub struct Gear(pub std::collections::BTreeMap<usize, Stats>);

fn weights(build: &Build, slot: usize, p: Option<&crate::import::Plan>) -> ([f32; COUNT], usize) {
    let target = p
        .map(|p| {
            p.slots(if slot == 9 {
                "Offhand1"
            } else {
                crate::builds::SLOTS[slot].0
            })
            .to_lowercase()
        })
        .unwrap_or_default();
    let weapon = p
        .map(|p| p.slots("Weapon1").to_lowercase())
        .unwrap_or_else(|| build.gear[0].to_lowercase());
    let class = kind(weapon.lines().next().unwrap_or(""));
    let expected = match slot {
        0 => class,
        9 => kind(target.lines().next().unwrap_or("")),
        _ => 0,
    };
    let caster = matches!(class, 4 | 7 | 13) || weapon.contains("spell damage");
    let minion = weapon.contains("minion") || class == 4;
    let mut w: [f32; COUNT] = [
        1., 1., 1.4, 1.4, 1.4, 1., 4., 2., 0.6, 8., 0., 0., 18., 7., 0.38, 0.09, 0.09, 1.7, 1.7,
        2., 0., 0.5, 0., 0.22, 0.65, 0.65, 0.65, 0.1,
    ];
    if slot == 0 {
        w[7] = 0.
    } // Local attack speed is already included in physical DPS.
    if class == 3 {
        w[17] = 2.5;
        w[9] = 16.;
        w[21] = 1.;
    }
    if class == 1 || class == 2 {
        w[11] = 22.
    }
    if caster {
        for i in [0, 7, 9, 12, 17, 18, 19, 21] {
            w[i] = 0.
        }
        w[10] = 22.;
        w[20] = 1.;
        w[22] = 2.;
    }
    if minion {
        w[9] = 28.;
        w[8] = 2.;
        w[21] = 1.4;
    }
    let groups: [(&str, usize); 18] = [
        ("maximum life", 1),
        ("movement speed", 6),
        ("attack speed", 7),
        ("spirit", 8),
        ("minion skills", 9),
        ("spell skills", 10),
        ("projectile skills", 11),
        ("attack skills", 12),
        ("energy shield", 14),
        ("armour", 15),
        ("evasion", 16),
        ("cold damage", 17),
        ("lightning damage", 18),
        ("fire damage", 18),
        ("spell damage", 20),
        ("cast speed", 22),
        ("physical damage", 0),
        ("minion damage", 21),
    ];
    for (term, i) in groups {
        if target.contains(term) {
            w[i] = w[i].max(1.0) * 1.6
        }
    }
    if target.contains("resistance") {
        for v in &mut w[2..6] {
            *v *= 1.35
        }
    }
    (w, expected)
}
fn report(m: &mut crate::Model, raw: &str, pin: bool) -> String {
    let (slot, s) = match parse(raw) {
        Ok(v) => v,
        Err(e) => return e.into(),
    };
    let name = if slot == 9 {
        "Вторая рука"
    } else {
        crate::builds::SLOTS[slot].1
    };
    let (w, expected) = weights(m.build(), slot, m.online());
    if expected != 0 && s.kind != 0 && s.kind != expected {
        let goal = if let Some(p) = m.online() {
            p.slots(if slot == 0 { "Weapon1" } else { "Offhand1" })
                .lines()
                .next()
                .unwrap_or("Смотри гайд")
        } else {
            m.build().gear[0]
        };
        return format!(
            "{name}  ·  другой тип\nДля билда нужен другой предмет.\n{goal}\nНе вкладывай валюту под эту сборку."
        );
    }
    let stored = &m.prefs.gear.0;
    let score = |stat: &Stats| stat.v.iter().zip(w.iter()).map(|(a, b)| a * b).sum::<f32>();
    let slot = if slot == 6
        && !pin
        && stored.get(&7).is_some_and(|b| {
            stored.get(&6).is_none_or(|a| {
                (!b.unique && a.unique) || (a.unique == b.unique && score(b) < score(a))
            })
        }) {
        7
    } else {
        slot
    };
    let name = if slot == 7 {
        "Кольцо 2"
    } else if slot == 6 && stored.contains_key(&7) {
        "Кольцо 1"
    } else {
        name
    };
    let key = if matches!(slot, 0 | 9) && s.kind != 0 {
        let off = usize::from(slot == 9);
        [slot, 10 + off, 12 + off]
            .into_iter()
            .find(|idx| stored.get(idx).is_some_and(|x| x.kind == s.kind))
            .unwrap_or(slot)
    } else {
        slot
    };
    let prev = stored.get(&key);
    let name = if key >= 10 { "Резерв" } else { name };
    let comparing = prev.is_some() && !pin;
    let mut changes = vec![];
    let mut total = 0.;
    let mut base = 0.;
    for i in 0..LABEL.len() {
        let old = if comparing { prev.unwrap().v[i] } else { 0. };
        let d = s.v[i] - old;
        let diff = d * w[i];
        if d.abs() >= 0.05 {
            changes.push((i, d, diff))
        }
        total += diff;
        base += old * w[i];
    }
    changes.sort_by(|a, b| b.2.abs().total_cmp(&a.2.abs()));
    let details = changes
        .iter()
        .take(4)
        .map(|&(i, d, _)| {
            let val = if d.fract() == 0. {
                format!("{d:+.0}")
            } else {
                format!("{d:+.1}")
            };
            if let Some(label) = LABEL[i].strip_suffix(" %") {
                format!("{label} {val}%")
            } else {
                format!("{} {val}", LABEL[i])
            }
        })
        .collect::<Vec<_>>()
        .join("  ·  ");
    let note = if details.is_empty() {
        if comparing {
            "По учтённым свойствам разницы нет"
        } else {
            "Нет распознанных бонусов"
        }
    } else {
        &details
    };
    if pin {
        m.prefs.gear.0.insert(key, s);
        return format!("{name}  ·  запомнил как надетое\n{note}\nТеперь сравни с находкой.");
    }
    let mixed = changes.iter().any(|x| x.2 < 0.) && changes.iter().any(|x| x.2 > 0.);
    let lost_attribute = changes
        .iter()
        .any(|&(i, d, _)| d < 0. && matches!(i, 24..=26));
    let sensitive = s.unique
        || lost_attribute
        || prev.is_some_and(|a| a.unique || a.kind != s.kind || a.approximate)
        || (slot == 0 && s.v[0] == 0. && w[0] > 0.)
        || changes
            .iter()
            .any(|&(i, d, _)| d < 0. && matches!(i, 8..=13));
    let eps = (base * 0.07).max(4.);
    let verdict = if !comparing {
        "Без сравнения"
    } else if sensitive {
        "Проверь вручную"
    } else if total > eps {
        if mixed {
            "Скорее лучше"
        } else {
            "Лучше"
        }
    } else if total < -eps {
        if mixed {
            "Скорее хуже"
        } else {
            "Хуже"
        }
    } else {
        "Близко"
    };
    let risk = if lost_attribute {
        "Проверь требования камней и вещей."
    } else if prev.is_some_and(|a| a.approximate) {
        "Часть свойств не распознана. Сверь в игре."
    } else if changes
        .iter()
        .any(|&(i, d, _)| (2..=5).contains(&i) && d < 0.)
    {
        "Проверь потерю резистов."
    } else if sensitive {
        "Сверь требования и особые эффекты."
    } else {
        ""
    };
    let upgrade = if s.locked {
        "Осквернение или копия. Не крафти."
    } else if !comparing {
        if s.unique {
            "Уникальная вещь. Проверь её эффекты."
        } else if slot == 4 && s.v[6] == 0. {
            "Ищи скорость бега. Пока не улучшай."
        } else if slot != 0 && s.v[1] == 0. && s.v[14] == 0. && s.v[2..6].iter().sum::<f32>() < 10.
        {
            "Мало защиты. Не трать дорогие сферы."
        } else {
            "Запомни надетую вещь для сравнения."
        }
    } else if sensitive {
        "Не трать валюту до проверки."
    } else if total <= eps {
        "Оставь текущую. Не трать валюту."
    } else if slot == 4 && s.v[6] == 0. {
        "Ищи пару со скоростью бега."
    } else if slot == 0 && w[0] > 0. && s.quality < 20. {
        "Кандидат на повышение качества."
    } else if slot != 0 && s.v[1] == 0. && s.v[14] == 0. {
        "Ищи такую же с жизнью или щитом."
    } else if slot != 0 && s.v[2..6].iter().sum::<f32>() < 15. {
        "Примерь, если хватит сопротивлений."
    } else {
        "Примерь. Дорогой крафт пока отложи."
    };
    format!(
        "{name}  ·  {verdict}\n{note}\n{upgrade}{}{}",
        if risk.is_empty() { "" } else { "\n" },
        risk
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    fn wolf() -> crate::Model {
        let mut m = crate::Model::default();
        m.prefs.index = 5;
        m
    }
    const BOOTS: &str = "Класс предмета: Сапоги\nРедкость: Редкий\n--------\n+63 к максимуму здоровья\n20% повышение скорости передвижения\n+25% к сопротивлению огню";
    const TALISMAN: &str = "Класс предмета: Талисманы\n--------\nФизический урон: 20-40 (augmented)\nАтак в секунду: 1,50";
    #[test]
    fn equipment_stats() {
        let mut m = wolf();
        report(
            &mut m,
            &format!("{BOOTS}\n+9 to Strength\n+21 to maximum Mana"),
            true,
        );
        let t = report(&mut m, BOOTS, false);
        assert!(
            t.contains("сила -9") && t.contains("мана -21") && t.contains("камней"),
            "{t}"
        );
        let mut old = serde_json::to_value(&m.prefs).unwrap();
        old["gear"]["4"]["v"].as_array_mut().unwrap().truncate(23);
        let p: crate::Prefs = serde_json::from_value(old).unwrap();
        assert_eq!(p.gear.0[&4].v[1], 63.);
        assert_eq!(p.gear.0[&4].v[23], 0.);
    }
    #[test]
    fn russian_boots() {
        let mut m = wolf();
        assert!(report(&mut m, BOOTS, false).contains("Без сравнения"));
        assert!(report(&mut m, BOOTS, true).contains("запомнил"));
        let text = report(
            &mut m,
            "Item Class: Boots\n--------\n+80 to maximum Life\n10% increased Movement Speed",
            false,
        );
        assert!(
            text.contains("хуже") && text.contains("бег -10%") && text.contains("резист"),
            "{text}"
        );
        assert!(report(&mut m, BOOTS, false).contains("Близко"));
    }
    #[test]
    fn talisman_dps() {
        let mut m = wolf();
        assert!(report(&mut m, TALISMAN, true).contains("DPS +45"));
        let x = report(
            &mut m,
            "Item Class: Talismans\n--------\nPhysical Damage: 40-80\nAttacks per Second: 1.50",
            false,
        );
        assert!(
            x.contains("Лучше") && x.contains("DPS +45") && x.contains("качества"),
            "{x}"
        );
    }
    #[test]
    fn reserve_weapon_comparison() {
        let mut m = wolf();
        let spear =
            parse("Item Class: Spears\n--------\nPhysical Damage: 1-3\nAttacks per Second: 1.0")
                .unwrap()
                .1;
        m.prefs.gear.0.insert(0, spear);
        m.prefs.gear.0.insert(10, parse(TALISMAN).unwrap().1);
        let t = report(&mut m, TALISMAN, false);
        assert!(t.contains("Резерв") && t.contains("Близко"), "{t}");
        report(&mut m, TALISMAN, true);
        assert_eq!(m.prefs.gear.0[&0].v[0], 2.);
    }
    #[test]
    fn guard_rare_items() {
        let mut m = wolf();
        report(&mut m, TALISMAN, true);
        let txt = report(
            &mut m,
            &format!("{TALISMAN}\nРедкость: Уникальный\nОсквернено"),
            false,
        );
        assert!(txt.contains("вручную") && txt.contains("Не крафти"));
        assert!(
            report(
                &mut m,
                "Item Class: Crossbows\n--------\nPhysical Damage: 1-3",
                false
            )
            .contains("другой тип")
        );
        assert!(
            report(
                &mut m,
                "Item Class: Talismans\n--------\nUnidentified",
                false
            )
            .contains("опознай")
        );
        assert!(!report(&mut m, "private", true).contains("private"));
    }
    #[test]
    fn slot_independence() {
        let mut m = wolf();
        report(&mut m, TALISMAN, true);
        assert!(report(&mut m, BOOTS, false).contains("Без сравнения"));
        let v=parse("Item Class: Rings\n--------\n+10% to all Elemental Resistances\n+1 to Level of all Minion Skills\nAdds 5 to 9 Cold Damage to Attacks").unwrap().1.v;
        assert_eq!(&v[2..6], &[10., 10., 10., 0.]);
        assert_eq!(v[9], 1.);
        assert_eq!(v[17], 7.);
    }
}

#[allow(dead_code)]
pub fn sample(m: &mut crate::Model) -> String {
    report(
        m,
        "Класс предмета: Сапоги\n--------\n+45 к максимуму здоровья\n10% повышение скорости передвижения\n+18% к сопротивлению огню",
        true,
    );
    report(
        m,
        "Класс предмета: Сапоги\n--------\n+62 к максимуму здоровья\n20% повышение скорости передвижения\n+8% к сопротивлению огню",
        false,
    )
}
