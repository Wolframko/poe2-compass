use super::*;
use serde_json::Value;
use std::{
    fs,
    io::{Cursor, Read},
    path::Path,
};

#[derive(Clone, PartialEq, Debug)]
pub struct PlanSkill {
    pub name: String,
    pub supports: Vec<String>,
    pub note: String,
}

#[derive(Clone, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub struct Plan(pub(crate) Value);

fn clean_gem_id(raw: &str) -> String {
    let tail = raw.rsplit('/').next().unwrap_or(raw).trim();
    let trimmed = tail
        .trim_start_matches("SkillGem")
        .trim_start_matches("SupportGem")
        .trim_start_matches("MetaGem")
        .trim_start_matches("Gem");
    if trimmed.is_empty() {
        return tail.to_string();
    }
    let mut out = String::with_capacity(trimmed.len() + 6);
    let chars: Vec<char> = trimmed.chars().collect();
    for (i, &ch) in chars.iter().enumerate() {
        if ch == '_' {
            out.push(' ');
            continue;
        }
        if i > 0 {
            let prev = chars[i - 1];
            let next_lower = chars.get(i + 1).is_some_and(|c| c.is_lowercase());
            let boundary = (prev.is_lowercase() && ch.is_uppercase())
                || (prev.is_uppercase() && ch.is_uppercase() && next_lower)
                || (prev.is_alphabetic() && ch.is_ascii_digit());
            if boundary && !out.ends_with(' ') {
                out.push(' ');
            }
        }
        out.push(ch);
    }
    let mut res = out.trim().to_string();
    for (from, to) in [
        (" Of ", " of "),
        (" The ", " the "),
        (" To ", " to "),
        (" On ", " on "),
        (" In ", " in "),
        (" And ", " and "),
        (" With ", " with "),
    ] {
        res = res.replace(from, to);
    }
    res
}

impl Plan {
    pub fn name(&self) -> &str {
        self.0["name"].as_str().unwrap_or_default()
    }
    pub fn author(&self) -> &str {
        self.0["author"]
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("Mobalytics")
    }
    pub fn description(&self) -> &str {
        self.0["description"].as_str().unwrap_or_default()
    }
    pub fn ascendancy(&self) -> &str {
        self.0["ascendancy"].as_str().unwrap_or_default()
    }
    pub fn url(&self) -> &str {
        self.0["link"]
            .as_str()
            .filter(|s| web::allowed(s))
            .unwrap_or(web::HOME)
    }
    pub fn nodes(&self) -> usize {
        self.0["passives"].as_array().map(Vec::len).unwrap_or(0)
    }
    pub fn passive_ids(&self) -> Vec<&str> {
        self.0["passives"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|n| n.as_str().or_else(|| n["id"].as_str()))
            .collect()
    }
    pub fn slots(&self, slot: &str) -> &str {
        self.0["inventory_slots"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|x| x["inventory_id"] == slot)
            .and_then(|x| x["additional_text"].as_str())
            .unwrap_or_default()
    }
    pub fn skills(&self) -> Vec<String> {
        self.skill_groups().into_iter().map(|s| s.name).collect()
    }
    pub fn skill_groups(&self) -> Vec<PlanSkill> {
        self.0["skills"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|s| {
                let raw_id = s.as_str().or_else(|| s["id"].as_str())?;
                let name = clean_gem_id(raw_id);
                if name.is_empty() {
                    return None;
                }
                let supports = s["support_skills"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|v| v.as_str().or_else(|| v["id"].as_str()))
                    .map(clean_gem_id)
                    .filter(|x| !x.is_empty())
                    .collect();
                let note = s["additional_text"]
                    .as_str()
                    .unwrap_or_default()
                    .trim()
                    .to_string();
                Some(PlanSkill {
                    name,
                    supports,
                    note,
                })
            })
            .collect()
    }
    pub(crate) fn parse(bytes: &[u8]) -> Option<Self> {
        let p = Self(
            serde_json::from_slice(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes)).ok()?,
        );
        if p.name().trim().is_empty()
            || p.name().chars().count() > 180
            || !(1..=3000).contains(&p.nodes())
        {
            return None;
        }
        for node in p.0["passives"].as_array()? {
            let id = node.as_str().or_else(|| node["id"].as_str())?;
            if id.is_empty() || id.len() > 300 || id.chars().any(char::is_control) {
                return None;
            }
        }
        Some(p)
    }
    fn encoded_named(&self, planner_name: &str) -> Vec<u8> {
        let mut v = self.0.clone();
        v["name"] = planner_name.into();
        let desc = v["description"].as_str().unwrap_or("");
        if !desc.starts_with(self.name()) {
            v["description"] = if desc.is_empty() {
                self.name().into()
            } else {
                format!("{}\n{desc}", self.name()).into()
            };
        }
        serde_json::to_vec(&v).unwrap()
    }
    pub fn install_named(
        &self,
        dir: &Path,
        cache: &Path,
        file_stem: &str,
        planner_name: &str,
    ) -> Result<(), String> {
        let fail = |_: std::io::Error| {
            "Не удалось сохранить план. Проверь папку BuildPlanner.".to_string()
        };
        let installed_cache = cache.join("installed");
        fs::create_dir_all(dir).map_err(fail)?;
        fs::create_dir_all(&installed_cache).map_err(fail)?;
        let dest = dir.join(format!("{file_stem}.build"));
        let last = installed_cache.join(format!("{file_stem}.last"));
        let data = self.encoded_named(planner_name);
        if dest.exists() {
            let old = fs::read(&dest).map_err(fail)?;
            let matches_last = fs::read(&last).is_ok_and(|prev| prev == old);
            let matches_legacy = file_stem == "Compass-Mobalytics"
                && load_active(cache).is_some_and(|p| p.encoded_named(planner_name) == old);
            if old != data && !matches_last && !matches_legacy {
                return Err(format!(
                    "{file_stem}.build изменён вручную. Сначала переименуй его."
                ));
            }
        }
        replace(&dest, &data).map_err(fail)?;
        replace(&last, &data).map_err(fail)?;
        Ok(())
    }
    #[cfg(test)]
    pub fn install(&self, dir: &Path, cache: &Path) -> Result<(), String> {
        self.install_named(dir, cache, "Compass-Mobalytics", "Compass • Mobalytics")
    }
}

pub(crate) fn replace(path: &Path, data: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension(format!(
        "{}-{}.tmp",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    let mut f = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&tmp)?;
    let result = (|| {
        f.write_all(data)?;
        f.sync_all()?;
        drop(f);
        fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}

pub fn load_active(dir: &Path) -> Option<Plan> {
    Plan::parse(&fs::read(dir.join("active.json")).ok()?)
}

pub fn decode(bytes: &[u8]) -> Result<Vec<Plan>, String> {
    let mut list = Vec::new();
    if bytes.len() > 2_097_152 {
        return Err("Файл больше 2 МБ".into());
    }
    if bytes.starts_with(b"PK") {
        let mut zip =
            zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| "Не удалось открыть ZIP")?;
        if zip.len() > 100 {
            return Err("В архиве слишком много файлов".into());
        }
        let mut left = 8 * 1024 * 1024usize;
        for i in 0..zip.len() {
            let f = zip
                .by_index(i)
                .map_err(|_| "Не удалось прочитать файл из архива")?;
            if !f
                .name()
                .map_err(|_| "Неверное имя в архиве")?
                .to_ascii_lowercase()
                .ends_with(".build")
                || !f.is_file()
            {
                continue;
            }
            let mut buf = Vec::new();
            let limit = left.min(2_097_152);
            f.take(limit as u64 + 1)
                .read_to_end(&mut buf)
                .map_err(|_| "Повреждённый архив")?;
            if buf.len() > limit {
                return Err("Превышен размер данных планировщика".into());
            }
            left -= buf.len();
            if let Some(p) = Plan::parse(&buf) {
                list.push(p)
            }
        }
    } else if let Some(p) = Plan::parse(bytes) {
        list.push(p)
    }
    if list.is_empty() {
        return Err("В файле нет готового дерева пассивок. Выбери другой гайд.".into());
    }
    Ok(list)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn zip_variants_and_skills() {
        use std::io::Write;
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for i in [0, 5] {
            zip.start_file(
                format!("nested/{i}.build"),
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
            zip.write_all(&serde_json::to_vec(&BUILDS[i].planner()).unwrap())
                .unwrap();
        }
        let data = zip.finish().unwrap().into_inner();
        let plans = decode(&data).unwrap();
        assert_eq!(plans.len(), 2);
        assert_eq!(plans[1].nodes(), 77);
        assert!(plans[1].slots("Weapon1").contains("Талисман"));
        let groups = plans[1].skill_groups();
        assert_eq!(groups.len(), 4);
        assert_eq!(groups[0].supports, vec!["Martial Tempo"]);
        assert_eq!(groups[1].supports, vec!["Fist of War"]);
    }
    #[test]
    fn clean_gem_names() {
        assert_eq!(
            clean_gem_id("Metadata/Items/Gems/SkillGemLunarAssault"),
            "Lunar Assault"
        );
        assert_eq!(
            clean_gem_id("Metadata/Items/Gems/SupportGemMartialTempo"),
            "Martial Tempo"
        );
        assert_eq!(clean_gem_id("Gem/SupportGemTireless"), "Tireless");
    }
    #[test]
    fn reject_empty() {
        assert!(decode(br#"{"name":"bad","passives":[]}"#).is_err());
        assert!(decode(b"PKboom").is_err());
    }
    #[test]
    fn preserve_edited() {
        let data = serde_json::to_vec(&BUILDS[5].planner()).unwrap();
        let p = decode(&data).unwrap().pop().unwrap();
        let dir = std::env::temp_dir().join(format!(
            "compass-slot-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        p.install(&dir, &dir).unwrap();
        let next = Plan(BUILDS[0].planner());
        next.install(&dir, &dir).unwrap();
        let path = dir.join("Compass-Mobalytics.build");
        fs::write(&path, "custom").unwrap();
        assert!(p.install(&dir, &dir).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "custom");
        let _ = fs::remove_dir_all(dir);
    }
}
