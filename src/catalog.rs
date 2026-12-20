use super::ui::*;
use super::*;
use rune::{El, TextStyle, el, text};

const GROUPS: &[(&str, u32, &[(usize, &str)])] = &[
    (
        "S",
        0xf1ba6d,
        &[
            (26, "Infiltrator"),
            (31, "Tactician"),
            (9, "Gemling Legionnaire"),
            (1, "Acolyte of Chayula"),
            (36, "Master at Arms"),
            (17, "Martial Artist"),
            (33, "Titan"),
            (21, "Pathfinder"),
        ],
    ),
    (
        "A",
        0x9bd5bb,
        &[
            (5, "Deadeye"),
            (2, "Amazon"),
            (11, "Infernalist"),
            (34, "Warbringer"),
            (37, "Spirit Walker"),
            (27, "Shaman"),
        ],
    ),
    (
        "B",
        0x95c6ee,
        &[
            (24, "Assassin"),
            (15, "Lich"),
            (30, "Stormweaver"),
            (20, "Oracle"),
            (4, "Chronomancer"),
            (6, "Disciple of Varashta"),
        ],
    ),
    (
        "C",
        0xc1b3d5,
        &[
            (13, "Knight"),
            (12, "Invoker"),
            (28, "Smith of Kitava"),
            (39, "Witchhunter"),
        ],
    ),
    ("D", 0xa5abb4, &[(3, "Blood Mage")]),
    ("—", 0x9d9793, &[(14, "Abyssal Lich"), (22, "Ritualist")]),
];

#[derive(Default, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Ranking {
    ranks: std::collections::BTreeMap<usize, usize>,
    pub at: u64,
}
fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
impl Ranking {
    pub fn parse(text: &str) -> Option<Self> {
        let mut r = Self::default();
        let mut group = None;
        for l in text.lines().map(str::trim) {
            if l == "Methodology" {
                break;
            }
            if let Some(t) = l
                .strip_suffix("-Tier")
                .and_then(|v| GROUPS.iter().position(|g| g.0 == v))
            {
                group = Some(t);
                continue;
            }
            if l == "Abyssal Lich Tier" {
                group = Some(5);
                r.ranks.insert(14, 5);
                continue;
            }
            if let Some(t) = group
                && let Some(&(pic, _)) = GROUPS
                    .iter()
                    .flat_map(|g| g.2)
                    .find(|(_, n)| n.eq_ignore_ascii_case(&l.replace('-', " ")))
            {
                if r.ranks.insert(pic, t).is_some() {
                    return None;
                }
            }
        }
        r.at = now();
        r.valid().then_some(r)
    }
    fn valid(&self) -> bool {
        GROUPS
            .iter()
            .flat_map(|g| g.2)
            .all(|(p, _)| self.ranks.get(p).is_some_and(|&t| t < GROUPS.len()))
            && self.ranks.values().any(|&v| v == 0)
            && self.ranks.values().any(|&v| v == 1)
    }
    pub fn load() -> Self {
        std::fs::read(web::folder().join("tiers.json"))
            .ok()
            .and_then(|data| serde_json::from_slice::<Self>(&data).ok())
            .filter(Self::valid)
            .unwrap_or_default()
    }
    pub fn save(&self) {
        let _ = std::fs::write(
            web::folder().join("tiers.json"),
            serde_json::to_vec(self).unwrap(),
        );
    }
    fn group(&self, pic: usize) -> usize {
        self.ranks.get(&pic).copied().unwrap_or_else(|| {
            GROUPS
                .iter()
                .position(|g| g.2.iter().any(|x| x.0 == pic))
                .unwrap_or(5)
        })
    }
    pub fn tier(&self, asc: &str) -> &'static str {
        GROUPS
            .iter()
            .flat_map(|g| g.2)
            .find(|x| x.1 == asc)
            .map(|x| GROUPS[self.group(x.0)].0)
            .unwrap_or("—")
    }
    fn age(&self) -> String {
        if self.at == 0 {
            "СНИМОК 20 ДЕК 2026".into()
        } else {
            let minutes = now().saturating_sub(self.at) / 60;
            if minutes < 60 {
                format!("ОБНОВЛЕНО {minutes} МИН НАЗАД")
            } else {
                format!("ОБНОВЛЕНО {} Ч НАЗАД", minutes / 60)
            }
        }
    }
}
pub fn view(m: &Model) -> El {
    let mut e = el()
        .size(744., 686.)
        .fill(c(BG))
        .child(eyebrow(&format!("MOBALYTICS     /     {}", m.ranks.age()), GOLD).absolute(28., 24.))
        .child(head("Тир-лист для старта", 32.).absolute(28., 45.))
        .child(
            label("Оценка восхождений в торговой лиге. Нажми на класс, чтобы открыть его сборки.")
                .absolute(28., 93.),
        )
        .child(
            button("Источник", 124., "tier-url", |m| {
                m.browse(web::TIER)
            })
            .absolute(594., 40.),
        );
    e = e.child(
        button("Обновить", 110., "force-sync", |m| {
            m.refresh += 1;
            m.sync = "Обновляем рейтинг…".into()
        })
        .absolute(472., 40.),
    );
    let all: Vec<_> = GROUPS.iter().flat_map(|g| g.2).copied().collect();
    let rows: Vec<Vec<_>> = (0..GROUPS.len())
        .map(|i| {
            all.iter()
                .copied()
                .filter(|x| m.ranks.group(x.0) == i)
                .collect()
        })
        .collect();
    let dy = (462. / rows.iter().map(|r| r.len().div_ceil(3)).sum::<usize>() as f32).min(42.);
    let mut y = 127.;
    for (i, &(tier, tint, _)) in GROUPS.iter().enumerate() {
        let entries = &rows[i];
        if entries.is_empty() {
            continue;
        }
        let h = entries.len().div_ceil(3) as f32 * dy;
        e = e.child(
            el().size(48., h - 4.)
                .fill(c(tint).alpha(0.10))
                .radius(4.)
                .center()
                .child(text(tier).font(TextStyle::new(22., 700.)).color(c(tint)))
                .absolute(28., y),
        );
        for (j, &(pic, name)) in entries.iter().enumerate() {
            let slug = match pic {
                3 => "bloodmage".to_string(),
                39 => "witch-hunter".to_string(),
                _ => name.to_lowercase().replace(" ", "-"),
            };
            let card = el()
                .size(205., dy - 4.)
                .fill(c(PANEL))
                .radius(4.)
                .child(art::avatar(pic, dy - 6.).absolute(2., 1.))
                .child(txt(name, 13., 550., INK).absolute(47., 10.));
            e = e.child(
                action(card, format!("asc-{pic}"), move |m| {
                    m.list(&format!("https://mobalytics.gg/poe-2/{slug}-builds"), name)
                })
                .absolute(86. + 212. * (j % 3) as f32, y + dy * (j / 3) as f32),
            );
        }
        y += h + 5.;
    }
    e.child(
        label(if m.sync.is_empty() {
            "Автообновление раз в 6 часов."
        } else {
            &m.sync
        })
        .absolute(28., 626.),
    )
    .child(label("Оценки классов не определяют силу конкретной сборки.").absolute(28., 648.))
}

pub fn guides(m: &Model) -> El {
    let mut e = el()
        .size(744., 686.)
        .fill(c(BG))
        .child(eyebrow("MOBALYTICS   /   ПОДБОРКА БИЛДОВ", GOLD).absolute(28., 24.))
        .child(head(&m.category, 28.).absolute(28., 51.))
        .child(
            button("Все классы", 114., "all", |m| {
                m.list(web::HOME, "Все классы")
            })
            .absolute(334., 50.),
        )
        .child(
            button("Обновить", 106., "list-refresh", |m| {
                m.list(&m.feed.clone(), &m.category.clone())
            })
            .absolute(456., 50.),
        )
        .child(
            button("Все фильтры", 145., "full", |m| {
                m.browse(&m.feed.clone())
            })
            .absolute(571., 50.),
        )
        .child(
            txt(
                if m.notice.is_empty() {
                    "Нажми на название для просмотра гайда или «Дерево» для выбора этапа."
                } else {
                    &m.notice
                },
                13.,
                500.,
                GOLD,
            )
            .absolute(29., 104.),
        );
    for (j, (url, title)) in m.guides.iter().enumerate().skip(m.list_page * 7).take(7) {
        let y = 143. + (j % 7) as f32 * 63.;
        let link = url.clone();
        let key = url.clone();
        let card = el()
            .size(562., 57.)
            .radius(4.)
            .fill(c(PANEL))
            .child(txt(format!("{:02}", j + 1), 12., 600., GOLD).absolute(14., 19.))
            .child(
                txt(title, 14., 550., INK)
                    .w(503.)
                    .wrap()
                    .max_lines(2)
                    .absolute(48., 10.),
            );
        e = e
            .child(action(card, format!("guide-{j}"), move |m| m.browse(&link)).absolute(28., y))
            .child(
                button(
                    "Дерево  ›",
                    115.,
                    &format!("download-{j}"),
                    move |m| {
                        m.cmd = format!("get {key}");
                        m.notice = "Получаем варианты билда…".into()
                    },
                )
                .absolute(601., y + 10.),
            );
    }
    if m.list_page > 0 {
        e = e.child(button("‹ Назад", 100., "prev-list", |m| m.list_page -= 1).absolute(28., 595.))
    }
    if (m.list_page + 1) * 7 < m.guides.len() {
        e = e.child(button("Далее ›", 100., "next-list", |m| m.list_page += 1).absolute(616., 595.))
    }
    if !m.guides.is_empty() {
        e = e.child(
            label(format!(
                "{} билдов на странице  ·  Лист {} / {}",
                m.guides.len(),
                m.list_page + 1,
                m.guides.len().div_ceil(7)
            ))
            .absolute(261., 605.),
        )
    }
    e.child(
        label("Полный список, поиск и сборки сообщества доступны через «Все фильтры».")
            .absolute(28., 650.),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn complete_only() {
        let mut list = String::new();
        for (name, _, entries) in GROUPS {
            list += &format!("{name}-Tier\n");
            for (_, v) in *entries {
                list += &format!("{v}\n")
            }
        }
        assert!(Ranking::parse("S-Tier\nOracle\nA-Tier\nShaman").is_none());
        assert_eq!(Ranking::parse(&list).unwrap().tier("Oracle"), "B");
        let list = list
            .replace("Oracle\n", "")
            .replace("S-Tier", "S-Tier\nOracle");
        assert_eq!(Ranking::parse(&list).unwrap().tier("Oracle"), "S");
    }
}
