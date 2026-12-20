//! Translate a single copied item into PoB's game clipboard format.
//! Supports Russian and English items, including Russian uniques (numeric stats translated).
use serde::Deserialize;
use std::{collections::HashMap, sync::LazyLock};

#[derive(Deserialize)]
struct Terms {
    bases: HashMap<String, String>,
    equipment: HashMap<String, usize>,
    stats: HashMap<String, String>,
}
static TERMS: LazyLock<Terms> =
    LazyLock::new(|| serde_json::from_str(include_str!("../data/ru-gear.json")).unwrap());
static EN_BASES: LazyLock<HashMap<String, (&'static str, usize)>> = LazyLock::new(|| {
    let mut map = HashMap::with_capacity(TERMS.equipment.len());
    for (en, &slot) in &TERMS.equipment {
        map.insert(en.to_lowercase(), (en.as_str(), slot));
    }
    map
});

fn modifier(text: &str) -> Option<String> {
    let lower = text.to_lowercase();
    let mut line = lower.as_str();
    let mut tag = "";
    for (from, to) in [
        (" (собственное свойство)", " (implicit)"),
        (" (собственное)", " (implicit)"),
        (" (собственный)", " (implicit)"),
        (" (неявное)", " (implicit)"),
        (" (implicit)", " (implicit)"),
        (" (руна)", " (rune)"),
        (" (rune)", " (rune)"),
        (" (зачарование)", " (enchant)"),
        (" (enchant)", " (enchant)"),
        (" (расколотое)", " (fractured)"),
        (" (fractured)", " (fractured)"),
    ] {
        if let Some(s) = line.strip_suffix(from) {
            line = s;
            tag = to;
            break;
        }
    }
    let mut template = String::new();
    let mut nums = Vec::new();
    while let Some(p) = line.find(|c: char| c.is_ascii_digit()) {
        let start = if line[..p].ends_with(['+', '-']) {
            p - 1
        } else {
            p
        };
        template.push_str(&line[..start]);
        let len = line[p..]
            .find(|c: char| !c.is_ascii_digit() && c != '.' && c != ',')
            .unwrap_or(line.len() - p);
        let num = line[start..p + len].replace(',', ".");
        if !num.parse::<f64>().ok()?.is_finite() {
            return None;
        }
        nums.push(num);
        template.push('#');
        line = &line[p + len..];
    }
    template.push_str(line);
    let mut translated = TERMS.stats.get(&template)?.clone();
    if translated.is_empty() {
        return None;
    }
    for num in nums {
        translated = translated.replacen('#', &num, 1);
    }
    Some(translated + tag)
}

pub struct Candidate {
    pub raw: String,
    pub mods: usize,
}

pub fn convert(raw: &str) -> Result<Candidate, &'static str> {
    const UNKNOWN: &str = "Не все свойства распознаны";
    const BASE: &str = "Не распознана база предмета";
    if raw.len() > 20000 || raw.contains(['\0', '{', '}']) {
        return Err(UNKNOWN);
    }
    let lines = raw
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>();
    let sep = lines.iter().position(|&s| s == "--------").ok_or(BASE)?;
    let header = &lines[..sep];
    let ru = header.iter().any(|s| s.starts_with("Редкость:"));
    let mut is_ru_unique = false;
    let mut out = Vec::new();
    if ru {
        let rarity = header
            .iter()
            .find(|s| s.starts_with("Редкость:"))
            .ok_or(BASE)?
            .to_lowercase();
        let rarity = rarity.split_once(':').ok_or(BASE)?.1.trim();
        let kind = if rarity.starts_with("редк") {
            "Rare"
        } else if rarity.contains("волшеб") || rarity.contains("магичес") {
            "Magic"
        } else if rarity.contains("обыч") {
            "Normal"
        } else if rarity.contains("уникал") {
            is_ru_unique = true;
            "Unique"
        } else {
            return Err(BASE);
        };
        let name = header.last().ok_or(BASE)?.to_lowercase();
        let base = TERMS
            .bases
            .get(&name)
            .or_else(|| {
                if kind != "Magic" {
                    return None;
                }
                let padded = format!(" {name} ");
                TERMS
                    .bases
                    .iter()
                    .filter(|(k, _)| padded.contains(&format!(" {k} ")))
                    .max_by_key(|(k, _)| k.len())
                    .map(|(_, v)| v)
            })
            .ok_or(BASE)?;
        out.push(format!("Rarity: {kind}"));
        if matches!(kind, "Rare" | "Unique") {
            if header.len() < 3 {
                return Err(BASE);
            }
            out.push("Compass".into());
        }
        out.push(base.clone());
    } else {
        if !header.iter().any(|s| s.starts_with("Rarity:")) {
            return Err(BASE);
        }
        out.extend(header.iter().map(|s| s.to_string()));
    }
    let mut item_level = false;
    let mut mods = 0;
    for &line in &lines[sep..] {
        if line == "--------" {
            out.push(line.into());
            continue;
        }
        if let Some(level) = line
            .strip_prefix("Уровень предмета:")
            .or_else(|| line.strip_prefix("Item Level:"))
        {
            out.push(format!(
                "Item Level: {}",
                level.trim().parse::<u16>().map_err(|_| UNKNOWN)?
            ));
            item_level = true;
            continue;
        }
        if !item_level {
            if !ru {
                out.push(line.into());
                continue;
            }
            if let Some((key, value)) = line.split_once(':') {
                let en = match key.to_lowercase().as_str() {
                    "качество" => "Quality",
                    "броня" => "Armour",
                    "уклонение" | "рейтинг уклонения" => "Evasion Rating",
                    "энергетический щит" => "Energy Shield",
                    "физический урон" => "Physical Damage",
                    "атак в секунду" | "атаки в секунду" | "количество атак в секунду" => {
                        "Attacks per Second"
                    }
                    "шанс крит. попадания" | "шанс критического удара" => {
                        "Critical Hit Chance"
                    }
                    "шанс блока" => "Chance to Block",
                    "рунический барьер" => "Runic Ward",
                    "уровень талисмана" => "Talisman Tier",
                    "гнезда" | "гнёзда" => "Sockets",
                    "уровень" => "Level",
                    "требования"
                    | "требуется"
                    | "интеллект"
                    | "сила"
                    | "ловкость"
                    | "урон от молнии"
                    | "урон от огня"
                    | "урон от холода"
                    | "урон от хаоса"
                    | "урон от стихий"
                    | "стихийный урон"
                    | "дальность оружия"
                    | "скорость атаки"
                    | "урон холодом"
                    | "урон огнем"
                    | "урон огнём"
                    | "урон молнией"
                    | "урон хаосом" => continue,
                    _ => return Err(UNKNOWN),
                };
                let value = value
                    .trim()
                    .split(" (")
                    .next()
                    .unwrap_or("")
                    .replace(',', ".");
                out.push(format!("{en}: {value}"));
            } else if line.starts_with("Требуется ")
                || line.starts_with("Требует ")
                || !line.contains(|c: char| c.is_ascii_digit())
            {
                continue;
            } else {
                return Err(UNKNOWN);
            }
            continue;
        }
        match line {
            "Осквернено" | "Осквернён" | "Осквернен" | "Corrupted" => {
                out.push("Corrupted".into())
            }
            "Отражено" | "Mirrored" => out.push("Mirrored".into()),
            _ => {
                if ru {
                    if let Some(text) = modifier(line) {
                        out.push(text);
                        mods += 1;
                    } else if is_ru_unique {
                        // Russian uniques often have bespoke flavor text / unique-only mechanics.
                        // Keep all translated numeric stats so PoB still computes real DPS/EHP/resists;
                        // advice.rs flags Rarity: Unique to verify unique mechanics manually.
                        continue;
                    } else {
                        return Err(UNKNOWN);
                    }
                } else {
                    out.push(line.to_string());
                    mods += 1;
                }
            }
        }
    }
    if !item_level {
        return Err("Нет уровня предмета");
    }
    Ok(Candidate {
        raw: out.join("\n"),
        mods,
    })
}

// Tooltip text is already laid out on the screen (supports both RU and EN PoE 2 clients).
pub(crate) fn screen_base(text: &str) -> Option<(&'static str, usize)> {
    let line = text.to_lowercase();
    let words = line
        .split_whitespace()
        .map(|s| s.trim_matches(|c: char| !c.is_alphabetic() && c != '-'))
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>();
    let mut found = None;
    for n in (1..=words.len().min(7)).rev() {
        for slice in words.windows(n) {
            let needle = slice.join(" ");
            let hit = TERMS
                .bases
                .get(&needle)
                .and_then(|base| Some((base.as_str(), *TERMS.equipment.get(base)?)))
                .or_else(|| EN_BASES.get(&needle).copied());
            if let Some(hit) = hit {
                if found.is_some_and(|(b, _)| b != hit.0) {
                    return None;
                }
                found = Some(hit);
            }
        }
        if found.is_some() {
            break;
        }
    }
    found
}

fn looks_english_mod(line: &str) -> bool {
    let has_ascii_alpha = line.bytes().any(|b| b.is_ascii_alphabetic());
    let has_cyrillic = line.chars().any(|c| ('\u{0400}'..='\u{04FF}').contains(&c));
    has_ascii_alpha && !has_cyrillic && line.len() >= 6
}

fn screen_stat(line: &str) -> Option<String> {
    let s = line
        .to_lowercase()
        .replace(['−', '–'], "-")
        .replace(" %", "%")
        .replace("+ ", "+")
        .replace("- ", "-");
    if let Some(t) = modifier(s.trim()) {
        return Some(t);
    }
    // English PoE 2 client tooltip line: pass clean ASCII mod lines straight to PoB.
    if looks_english_mod(line.trim()) {
        let cleaned = line
            .trim()
            .replace(['−', '–'], "-")
            .replace(" %", "%")
            .replace("+ ", "+");
        return Some(cleaned);
    }
    // OCR sometimes separates the sign or confuses Latin/Cyrillic letters.
    let s = s
        .replace('o', "о")
        .replace('a', "а")
        .replace('e', "е")
        .replace('c', "с")
        .replace('p', "р")
        .replace('x', "х")
        .replace('y', "у")
        .replace('k', "к");
    modifier(s.trim())
}

pub(crate) fn screen_item(base: &str, quality: Option<u8>, lines: &[String]) -> Option<Candidate> {
    if lines.len() > 16 {
        return None;
    }
    let mut raw = format!("Rarity: Rare\nCompass\n{base}\n");
    if let Some(q) = quality {
        raw.push_str(&format!("Quality: {q}\n"))
    }
    raw.push_str("Implicits: 0");
    let mut mods = 0;
    let mut i = 0;
    while i < lines.len() {
        let mut line = screen_stat(&lines[i]);
        if line.is_none() && i + 1 < lines.len() {
            line = screen_stat(&format!("{} {}", lines[i], lines[i + 1]));
            i += 1;
        }
        raw.push('\n');
        raw.push_str(&line?);
        i += 1;
        mods += 1;
    }
    Some(Candidate { raw, mods })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    pub const RING: &str = "Класс предмета: Кольца\nРедкость: Редкий\nПроба\nКольцо с лазуритом\n--------\nУровень предмета: 14\n--------\n+29 к максимуму маны (собственное)\n--------\n+40 к максимуму здоровья\nДобавляет от 2 до 5 урона от холода к атакам";
    #[test]
    fn ring_and_unknown() {
        let x = convert(RING).unwrap();
        assert_eq!(x.mods, 3);
        assert!(
            x.raw.contains("Lazuli Ring")
                && x.raw.contains("+29 to maximum Mana (implicit)")
                && x.raw.contains("Adds 2 to 5 Cold damage to Attacks"),
            "{}",
            x.raw
        );
        assert!(convert(&format!("{RING}\n+5 к неизвестному свойству")).is_err());
    }
    #[test]
    fn boots() {
        let b = convert("Класс предмета: Сапоги\nРедкость: Волшебный\nЛёгкие Сыромятные сапоги бегуна\n--------\nУклонение: 30\n--------\nУровень предмета: 7\n--------\n20% повышение скорости передвижения").unwrap();
        assert!(b.raw.contains("Rawhide Boots") && b.raw.contains("20% increased Movement Speed"));
    }
    #[test]
    fn russian_unique_translates_known_stats() {
        let u = convert("Класс предмета: Сапоги\nРедкость: Уникальный\nПоступь путника\nСыромятные сапоги\n--------\nУклонение: 40\n--------\nУровень предмета: 12\n--------\n20% повышение скорости передвижения\n+30 к максимуму здоровья\nНеобычный уникальный эффект и художественный текст").unwrap();
        assert!(u.raw.contains("Rarity: Unique"));
        assert!(u.raw.contains("Rawhide Boots"));
        assert!(u.raw.contains("20% increased Movement Speed"));
        assert_eq!(u.mods, 2);
    }
    #[test]
    fn english_screen_base_and_mods() {
        assert_eq!(screen_base("Lazuli Ring"), Some(("Lazuli Ring", 6)));
        assert_eq!(
            screen_base("Sturdy Rawhide Boots of the Fox"),
            Some(("Rawhide Boots", 4))
        );
        let c = screen_item(
            "Rawhide Boots",
            None,
            &[
                "+45 to maximum Life".into(),
                "20% increased Movement Speed".into(),
            ],
        )
        .unwrap();
        assert_eq!(c.mods, 2);
        assert!(c.raw.contains("+45 to maximum Life"));
    }
}
