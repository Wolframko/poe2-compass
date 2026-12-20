use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    fs,
    io::{self, Write},
    path::PathBuf,
    sync::LazyLock,
};

#[derive(Deserialize)]
pub struct Step {
    pub id: String,
    pub hash: u32,
    pub name: String,
    pub xy: [f32; 2],
    pub parent: usize,
    pub major: bool,
    pub texture: i32,
}
#[derive(Deserialize)]
pub struct Route {
    pub start: [f32; 2],
    pub steps: Vec<Step>,
    pub skills: Vec<String>,
}
static ROUTES: LazyLock<HashMap<String, Route>> =
    LazyLock::new(|| serde_json::from_str(include_str!("../data/routes.json")).unwrap());
pub struct Build {
    pub id: &'static str,
    pub name: &'static str,
    pub class: &'static str,
    pub asc: &'static str,
    pub color: u32,
    pub guide: &'static str,
    pub gems: [&'static str; 4],
    pub plan: &'static str,
    pub gear: [&'static str; 6],
}
pub const SLOTS: [(&str, &str); 9] = [
    ("Weapon1", "Оружие"),
    ("BodyArmour1", "Доспех"),
    ("Helm1", "Шлем"),
    ("Gloves1", "Перчатки"),
    ("Boots1", "Обувь"),
    ("Amulet1", "Амулет"),
    ("Ring1", "Кольцо"),
    ("Ring2", "Кольцо"),
    ("Belt1", "Пояс"),
];
pub const BUILDS: [Build; 6] = [
    Build {
        id: "Ranger1",
        name: "Ice Shot",
        class: "Лучница",
        asc: "Deadeye",
        color: 0x78dfd6,
        guide: "ice-shot",
        gems: [
            "Ice Shot",
            "Herald of Ice",
            "Lightning Arrow",
            "Lightning Rod",
        ],
        plan: "Начни с Lightning Arrow и Lightning Rod. Позже перейди на Ice Shot и Herald of Ice.",
        gear: [
            "Лук • физический урон, скорость атак, урон холодом",
            "Уклонение, максимум здоровья и сопротивления",
            "Здоровье, уклонение, недостающие сопротивления",
            "Скорость атак, добавленный урон атакам",
            "Скорость передвижения, здоровье, сопротивления",
            "Уровни снарядов, ловкость, здоровье",
        ],
    },
    Build {
        id: "Shadow2",
        name: "Concussive Trap",
        class: "Бандит",
        asc: "Infiltrator",
        color: 0xc2a0ff,
        guide: "shadow",
        gems: [
            "Concussive Trap",
            "Freezing Trap",
            "Cluster Trap",
            "Null Trap",
        ],
        plan: "Контролируй группы через Freezing Trap. На боссах сочетай Concussive Trap и Cluster Trap.",
        gear: [
            "Ловушка • высокий урон, уровни навыков ловушек",
            "Уклонение, энергетический щит, сопротивления",
            "Щит, здоровье и сопротивления стихиям",
            "Урон атакам, меткость и здоровье",
            "Скорость передвижения, уклонение, здоровье",
            "Уровни навыков, ловкость и интеллект",
        ],
    },
    Build {
        id: "Duelist1",
        name: "Cyclone",
        class: "Дуэлянт",
        asc: "Master at Arms",
        color: 0xff9f79,
        guide: "duelist",
        gems: ["Cyclone", "Charged Slash", "Bloodied Blade", "Engage"],
        plan: "Начни с Bloodied Blade. Используй Charged Slash против боссов и Cyclone для зачистки.",
        gear: [
            "Меч • физический урон и скорость атак",
            "Броня, здоровье и сопротивления стихиям",
            "Броня, здоровье, сила",
            "Скорость атак, физический урон атакам",
            "Скорость передвижения, здоровье, броня",
            "Уровни ближнего боя, сила, ловкость",
        ],
    },
    Build {
        id: "Witch1",
        name: "Skeletal Arsonist",
        class: "Ведьма",
        asc: "Infernalist",
        color: 0xef92b4,
        guide: "witch",
        gems: [
            "Skeletal Arsonist",
            "Skeletal Sniper",
            "Pain Offering",
            "Skeletal Cleric",
        ],
        plan: "Собери отряд скелетов. Усиливай его через Pain Offering, добавь лекаря по запасу духа.",
        gear: [
            "Скипетр • дух, уровни умений приспешников",
            "Дух, энергетический щит и сопротивления",
            "Уровни приспешников, энергетический щит",
            "Здоровье, сопротивления и энергетический щит",
            "Скорость передвижения, щит и здоровье",
            "Дух, уровни умений приспешников",
        ],
    },
    Build {
        id: "Mercenary3",
        name: "Explosive Grenade",
        class: "Наёмник",
        asc: "Gemling Legionnaire",
        color: 0xf1c36c,
        guide: "mercenary",
        gems: [
            "Explosive Grenade",
            "Flash Grenade",
            "Oil Grenade",
            "Explosive Shot",
        ],
        plan: "Открывай бой с Flash Grenade. Используй Oil Grenade и подрывай гранаты через Explosive Shot.",
        gear: [
            "Арбалет • физический урон и уровни снарядов",
            "Броня, уклонение, здоровье, сопротивления",
            "Броня, здоровье и сопротивления",
            "Скорость атак, добавленный урон атакам",
            "Скорость передвижения, здоровье, сопротивления",
            "Уровни снарядов, сила и ловкость",
        ],
    },
    Build {
        id: "Druid1",
        name: "Ледяная стая",
        class: "Друид",
        asc: "Oracle",
        color: 0x8dd3ff,
        guide: "druid",
        gems: [
            "Лунное нападение",
            "Бросок",
            "Арктический вой",
            "Раздирание",
        ],
        plan: "Бросок на слабую цель. Убей её под меткой для призыва волка. Вой усилит стаю. Заморозь врагов Лунным нападением и бей Раздиранием.",
        gear: [
            "Талисман • физический урон, скорость, холод атакам",
            "Броня, максимум здоровья и сопротивления стихиям",
            "Здоровье, сопротивления, уровни приспешников для стаи",
            "Скорость атак, добавленный урон холодом, здоровье",
            "Скорость передвижения, здоровье, сопротивления",
            "Сила и интеллект под камни, здоровье и сопротивления",
        ],
    },
];
impl Build {
    pub fn route(&self) -> &'static Route {
        &ROUTES[self.id]
    }
    pub fn gear_hint(&self, i: usize) -> &'static str {
        match i {
            0..=5 => self.gear[i],
            6 | 7 if self.id == "Witch1" => "Сопротивления, здоровье и мана",
            6 | 7 => "Добавленный урон атакам, здоровье, сопротивления",
            _ => "Здоровье, сопротивления и нужные характеристики",
        }
    }
    pub fn url(&self) -> String {
        format!("https://pathofexile2guide.com/{}-build/", self.guide)
    }
    pub fn planner(&self) -> Value {
        let r = self.route();
        let passives:Vec<_>=r.steps.iter().enumerate().map(|(i,s)|json!({"id":s.id,"additional_text":format!("<gold>{{Шаг {} из {}}}  {}",i+1,r.steps.len(),if self.id=="Druid1" {hint(s)} else {standard_hint(s)})})).collect();
        let mut skills: Vec<_> = r
            .skills
            .iter()
            .zip(self.gems)
            .map(|(id, name)| json!({"id":id,"additional_text":format!("{} • {}",name,self.plan)}))
            .collect();
        if self.id == "Druid1" {
            for (i,(support,note)) in [
 ("Gems/SupportGemMartialTempo","Скорость атак. Несколько ударов для заморозки."),
 ("Gems/SupportGemFistOfWar","Меть слабую цель и убей до истечения метки. Бросок — мета-камень, планировщик может его скрыть."),
 ("Gem/SupportGemTireless","От 14 уровня. Вой добавляет холод к атакам союзников."),
 ("Gems/SupportGemCrescendo","Бей замороженные цели, чтобы вызвать осколки льда.")
 ].iter().enumerate(){
 skills[i]["additional_text"]=json!(note);
 skills[i]["support_skills"]=json!([format!("Metadata/Items/{support}")]);
 }
        }
        let gear: Vec<_> = SLOTS
            .iter()
            .enumerate()
            .map(|(i, (key, _))| json!({"inventory_id":key,"additional_text":self.gear_hint(i)}))
            .collect();
        json!({"name":format!("Compass • {} • {}",self.name,self.asc),"author":"Compass","description":self.plan,"ascendancy":self.id,"passives":passives,"skills":skills,"inventory_slots":gear})
    }
    pub fn install(&self, dir: PathBuf) -> io::Result<()> {
        fs::create_dir_all(&dir)?;
        let path = dir.join(format!("Compass-1.0-{}.build", self.id));
        let bytes = serde_json::to_vec_pretty(&self.planner())?;
        if fs::read(&path).is_ok_and(|old| old == bytes) {
            return Ok(());
        }
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)?;
        if let Err(e) = file.write_all(&bytes).and_then(|_| file.sync_all()) {
            drop(file);
            let _ = fs::remove_file(path);
            return Err(e);
        }
        Ok(())
    }
}
pub fn planner_dir() -> PathBuf {
    #[cfg(windows)]
    {
        PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default())
            .join(r"Documents\My Games\Path of Exile 2\BuildPlanner")
    }
    #[cfg(not(windows))]
    {
        std::env::temp_dir().join("PoE2Compass-BuildPlanner")
    }
}
pub fn hint(s: &Step) -> &str {
    match s.name.trim() {
        "Spell and Attack Damage" => "Урон чар и атак",
        "Life Regeneration" => "Регенерация здоровья",
        "Guardian of the Wilds" => "Урон и прибавка к силе и интеллекту",
        "Life Regeneration and Damage" => "Регенерация здоровья и урон",
        "Skill Speed while Shapeshifted" | "Shapeshifted Skill Speed" | "Swift Claw" => {
            "Скорость умений в звериной форме"
        }
        "Primal Spirit" => "В форме зверя • физический урон и скорость умений",
        "Chill Magnitude" => "Сила охлаждения",
        "Perpetual Freeze" => "Быстрее замораживаешь, дольше держишь холод",
        "Bastion of the Forest" => "Броня защищает и от части стихийного урона",
        "Damage" => "Урон",
        "Harbinger of Disaster" => "Урон и урон по области",
        "Shapeshifting Armour applies to Elemental Damage Hits" => {
            "Броня от стихийных ударов в форме зверя"
        }
        "Energy Shield Delay while Shapeshifted" => "Перезарядка щита в форме зверя",
        "Area of Effect" => "Область действия",
        "Damage and Companion Damage" => "Урон героя и спутника",
        "Pack Encouragement" => "+5% урона атак за приспешника рядом, до 80%",
        "Licking Wounds" => "Здоровье стаи и регенерация за приспешников",
        "Life and Mana Regeneration Rate" => "Регенерация здоровья и маны",
        "Shapeshifted Damage" => "Урон в форме зверя",
        "Shapeshifted Physical Damage" | "Sharpened Claw" => "Физический урон в форме зверя",
        "Shapeshifted Elemental Penetration" | "Piercing Claw" => {
            "Пробитие сопротивлений стихиям в форме зверя"
        }
        "Resilient Soul" => "Возврат части урона в виде здоровья",
        "Shapeshifted Life Regeneration" => "Регенерация здоровья в форме зверя",
        "Shapeshifted Life Leech" => "Похищение здоровья в форме зверя",
        "Frozen Claw" => "В форме зверя • 8% урона дополнительно холодом",
        "Spirit of the Wolf" => "Пробитие сопротивлений и скорость умений",
        "Blood of the Wolf" => "Похищение здоровья и сопротивление холоду",
        "Attack Damage with Ally" => "Урон атак рядом с союзником",
        "Ally Attack Damage" => "Урон атак союзников",
        "Warlord Leader" => "+40% урона союзников в вашем присутствии",
        _ => standard_hint(s),
    }
}
fn standard_hint(s: &Step) -> &str {
    match s.name.trim() {
        "Attribute" => "Характеристика под требования вещей и камней",
        "Projectile Damage" => "Урон снарядов",
        "Attack Speed" => "Скорость атак",
        "Evasion" => "Уклонение",
        "Attack Damage" => "Урон атак",
        "Minion Damage" => "Урон приспешников",
        "Spell and Minion Damage" => "Урон чар и приспешников",
        "Armour and Evasion" => "Броня и уклонение",
        "Melee Damage" => "Урон ближнего боя",
        "Minion Life" => "Здоровье приспешников",
        "Quiver Effect" => "Эффект колчана",
        "Skill Speed" => "Скорость умений",
        "Cast Speed" => "Скорость сотворения чар",
        "Grenade Damage" => "Урон гранат",
        other => other,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validate_routes() {
        for b in BUILDS {
            let r = b.route();
            let mut ids = std::collections::HashSet::new();
            for (i, n) in r.steps.iter().enumerate() {
                assert!(n.parent <= i && ids.insert(&n.id) && !n.id.is_empty())
            }
            assert_eq!(r.skills.len(), 4);
            assert_eq!(b.planner()["inventory_slots"].as_array().unwrap().len(), 9);
            assert_eq!(
                b.planner()["passives"].as_array().unwrap().len(),
                r.steps.len()
            );
        }
    }
    #[test]
    fn preserve_custom_files() {
        let dir = std::env::temp_dir().join(format!("compass-test-{}", std::process::id()));
        let b = &BUILDS[0];
        b.install(dir.clone()).unwrap();
        b.install(dir.clone()).unwrap();
        let p = dir.join("Compass-1.0-Ranger1.build");
        fs::write(&p, "edited").unwrap();
        assert!(b.install(dir.clone()).is_err());
        assert_eq!(fs::read_to_string(&p).unwrap(), "edited");
        fs::remove_file(p).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
