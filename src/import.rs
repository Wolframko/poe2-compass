use super::*;
use serde_json::Value;
use std::{
    fs,
    io::{Cursor, Read},
    path::Path,
};

#[derive(Clone, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub struct Plan(Value);
impl Plan {
    pub fn name(&self) -> &str {
        self.0["name"].as_str().unwrap_or_default()
    }
    pub fn author(&self) -> &str {
        self.0["author"].as_str().unwrap_or("Mobalytics")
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
        self.0["skills"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|s| s.as_str().or_else(|| s["id"].as_str()))
            .map(|s| {
                s.rsplit('/')
                    .next()
                    .unwrap_or(s)
                    .trim_start_matches("SkillGem")
                    .to_string()
            })
            .collect()
    }
    fn parse(bytes: &[u8]) -> Option<Self> {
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
    fn encoded(&self) -> Vec<u8> {
        let mut v = self.0.clone();
        v["name"] = "Compass • Mobalytics".into();
        v["description"] = format!(
            "{}\n{}",
            self.name(),
            v["description"].as_str().unwrap_or("")
        )
        .into();
        serde_json::to_vec(&v).unwrap()
    }
    pub fn install(&self, dir: &Path, cache: &Path) -> Result<(), String> {
        let fail = |_: std::io::Error| {
            "Не удалось сохранить план. Проверь папку BuildPlanner.".to_string()
        };
        fs::create_dir_all(dir).map_err(fail)?;
        fs::create_dir_all(cache).map_err(fail)?;
        let dest = dir.join("Compass-Mobalytics.build");
        let last = cache.join("active.json");
        let data = self.encoded();
        if dest.exists() {
            let old = fs::read(&dest).map_err(fail)?;
            if old != data && !load_active(cache).is_some_and(|p| p.encoded() == old) {
                return Err(
                    "Compass-Mobalytics.build изменён вручную. Сначала переименуй его.".into(),
                );
            }
        }
        replace(&dest, &data).map_err(fail)?;
        replace(&last, &serde_json::to_vec(&self).unwrap()).map_err(fail)?;
        Ok(())
    }
}
fn replace(path: &Path, data: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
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
        return Err("В экспорте нет готового дерева. Выбери другой гайд.".into());
    }
    Ok(list)
}
impl Model {
    pub fn choose(&mut self, i: usize) {
        let Some(p) = self.variants.get(i).cloned() else {
            return;
        };
        match p.install(&planner_dir(), &web::folder()) {
            Ok(()) => {
                self.imported = Some(Arc::new(p));
                self.prefs.online = true;
                self.hud_tab = 0;
                self.item.clear();
                self.hidden = false;
                self.notice = "Готово. В игре нажми P и выбери «Compass • Mobalytics».".into()
            }
            Err(e) => self.notice = e,
        }
    }
    pub fn online(&self) -> Option<&Plan> {
        self.imported.as_deref().filter(|_| self.prefs.online)
    }
    pub fn accept(&mut self, bytes: Vec<u8>) {
        match decode(&bytes) {
            Ok(list) => {
                let _ = replace(&web::folder().join("variants.bin"), &bytes);
                self.variants = Arc::new(list);
                self.page = 0;
                self.tab = 5;
                self.notice = "Выбери этап, чтобы передать дерево в PoE 2.".into();
                if self.variants.len() == 1 {
                    self.choose(0)
                }
            }
            Err(e) => self.notice = e,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn zip_variants() {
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
    }
    #[test]
    #[ignore = "requires local Mobalytics exports"]
    fn real_exports() {
        let dir = std::env::temp_dir().join(format!("compass-real-{}", std::process::id()));
        for (i, count) in [4, 5].into_iter().enumerate() {
            let bytes = fs::read(format!("scratch/example{i}.build")).unwrap();
            let plans = decode(&bytes).unwrap();
            assert_eq!(plans.len(), count);
            for p in plans {
                p.install(&dir, &dir).unwrap();
                let file = fs::read(dir.join("Compass-Mobalytics.build")).unwrap();
                let disk = Plan::parse(&file).unwrap();
                for key in ["passives", "inventory_slots", "skills", "ascendancy"] {
                    assert_eq!(p.0[key], disk.0[key])
                }
            }
        }
        fs::remove_file(dir.join("Compass-Mobalytics.build")).unwrap();
        fs::remove_file(dir.join("active.json")).unwrap();
        fs::remove_dir(dir).unwrap();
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
        let dir = std::env::temp_dir().join(format!("compass-slot-{}", std::process::id()));
        p.install(&dir, &dir).unwrap();
        let next = Plan(BUILDS[0].planner());
        next.install(&dir, &dir).unwrap();
        let path = dir.join("Compass-Mobalytics.build");
        fs::write(&path, "custom").unwrap();
        assert!(p.install(&dir, &dir).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "custom");
        fs::remove_file(path).unwrap();
        fs::remove_file(dir.join("active.json")).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
