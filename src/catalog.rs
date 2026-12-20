//! Unified "Добавить гайд" screen: Quick Import (URL / .build file / clipboard)
//! + live Tier-list 1.0 + searchable Mobalytics build catalog.
use super::ui::*;
use super::*;
use rune::{El, ScrollSpec, TextStyle, col, el, row, text, text_input};

const GROUPS: &[(&str, u32, &[(usize, &str)])] = &[
    (
        "S",
        0xe2ba78,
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
        0x6fd4a6,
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
        0x82bde8,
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
        0xb8a8d0,
        &[
            (13, "Knight"),
            (12, "Invoker"),
            (28, "Smith of Kitava"),
            (39, "Witchhunter"),
        ],
    ),
    ("D", 0x9aa5b2, &[(3, "Blood Mage")]),
    ("—", 0x7d8794, &[(14, "Abyssal Lich"), (22, "Ritualist")]),
];

pub fn avatar_for_ascendancy(name: &str) -> Option<usize> {
    GROUPS
        .iter()
        .flat_map(|g| g.2)
        .find(|(_, n)| n.eq_ignore_ascii_case(name.trim()))
        .map(|(pic, _)| *pic)
}

pub fn all_ascendancies() -> impl Iterator<Item = &'static str> {
    GROUPS.iter().flat_map(|g| g.2).map(|(_, n)| *n)
}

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
            "Снимок 20 дек 2026".into()
        } else {
            let minutes = now().saturating_sub(self.at) / 60;
            if minutes < 60 {
                format!("Обновлено {minutes} мин назад")
            } else {
                format!("Обновлено {} ч назад", minutes / 60)
            }
        }
    }
}

fn submit_url(s: &mut State) {
    let raw = s.url_edit.text.trim().to_string();
    if raw.is_empty() {
        change(&s.shared, |m| {
            m.notice = "Вставь ссылку на гайд с mobalytics.gg/poe-2/builds/…".into()
        });
        return;
    }
    if let Some(url) = library::normalize_mobalytics_url(&raw) {
        s.url_edit.clear();
        change(&s.shared, |m| m.fetch_guide(&url));
    } else if raw.starts_with('{') {
        s.url_edit.clear();
        change(&s.shared, |m| m.accept_guide_bytes(raw.into_bytes(), None));
    } else {
        change(&s.shared, |m| {
            m.notice = "Нужна ссылка mobalytics.gg/poe-2/… или файл .build / .zip.".into()
        });
    }
}

fn import_from_clipboard(s: &mut State) {
    match items::clipboard(0, std::ptr::null_mut(), 2_097_152) {
        Ok(raw) => {
            let trimmed = raw.trim();
            if let Some(url) = library::normalize_mobalytics_url(trimmed) {
                s.url_edit = rune::TextEdit::new(&url);
                change(&s.shared, |m| m.fetch_guide(&url));
            } else if trimmed.starts_with('{') {
                let bytes = trimmed.as_bytes().to_vec();
                change(&s.shared, |m| m.accept_guide_bytes(bytes, None));
            } else {
                change(&s.shared, |m| {
                    m.notice = "В буфере нет ссылки Mobalytics или JSON файла .build.".into()
                });
            }
        }
        Err(e) => change(&s.shared, |m| m.notice = e.into()),
    }
}

pub fn discover(s: &State) -> El {
    let m = &s.view;

    let header = row()
        .w_full()
        .items_center()
        .justify_between()
        .child(head("Добавить гайд", 24.))
        .child(
            row()
                .gap(8.)
                .child(ghost_button("poe.ninja ↗", 104., "disc-ninja", |_| {
                    open("https://poe.ninja/poe2/builds")
                }))
                .child(secondary_button(
                    "Открыть Mobalytics",
                    156.,
                    "disc-web",
                    |m| {
                        let target = if m.feed.is_empty() {
                            web::HOME.to_string()
                        } else {
                            m.feed.clone()
                        };
                        m.browse(&target);
                    },
                )),
        );

    // Quick Import Bar: URL input + Fetch + Clipboard + Local .build/.zip File Picker
    let url_box = row()
        .grow(1.)
        .h(36.)
        .px(12.)
        .items_center()
        .radius(6.)
        .fill(c(SURFACE))
        .border(1., c(LINE_STRONG))
        .child(
            text_input(&s.url_edit, TextStyle::new(13., 450.))
                .key("url-import-input")
                .w_full()
                .single_line()
                .color(c(INK))
                .caret_color(c(GOLD))
                .placeholder("Ссылка mobalytics.gg/poe-2/builds/…", c(MUTED))
                .on_edit(|s: &mut State| &mut s.url_edit)
                .on_submit(|s: &mut State, _| submit_url(s)),
        );

    let quick_bar = row()
        .w_full()
        .gap(8.)
        .items_center()
        .child(url_box)
        .child(primary_button_state(
            "Загрузить",
            104.,
            "url-import-go",
            |s| submit_url(s),
        ))
        .child(secondary_button_state(
            "Из буфера",
            100.,
            "url-import-clip",
            |s| import_from_clipboard(s),
        ))
        .child(secondary_button_state(
            if m.picking_file {
                "Выбор…"
            } else {
                "Файл .build"
            },
            106.,
            "url-import-file",
            |s| crate::spawn_file_picker(s.shared.clone()),
        ));

    // Live import feedback / error recovery bar (only shown when active)
    let status_bar = if m.fetching.is_some() || !m.notice.is_empty() {
        let mut bar = row()
            .w_full()
            .px(12.)
            .py(8.)
            .radius(6.)
            .fill(c(SURFACE))
            .border(
                1.,
                c(if m.import_failed_url.is_some() {
                    BAD
                } else {
                    ACTIVE_BORDER
                }),
            )
            .items_center()
            .justify_between()
            .child(
                txt(
                    if m.notice.is_empty() {
                        "Загружаем гайд с Mobalytics…"
                    } else {
                        &m.notice
                    },
                    12.5,
                    500.,
                    if m.import_failed_url.is_some() {
                        BAD
                    } else {
                        GOLD
                    },
                )
                .w(540.)
                .max_lines(2)
                .wrap(),
            );
        if m.fetching.is_some() {
            bar = bar.child(ghost_button("Отмена", 80., "cancel-fetch", |m| {
                m.cancel_fetch()
            }));
        } else if let Some(failed) = m.import_failed_url.clone() {
            bar = bar.child(secondary_button(
                "Открыть страницу",
                148.,
                "open-failed-url",
                move |m| m.browse(&failed),
            ));
        }
        Some(bar)
    } else {
        None
    };

    // Sub-tabs: Tier-list 1.0 | Mobalytics Catalog
    let tab_bar = row()
        .w_full()
        .h(38.)
        .items_center()
        .justify_between()
        .border_sides([0., 0., 1., 0.], c(LINE))
        .child(
            row()
                .gap(20.)
                .child(sub_tab(
                    "Тир-лист 1.0",
                    m.discover_tab == 0,
                    "disc-tab-0",
                    |m| {
                        m.discover_tab = 0;
                        m.set_screen(Screen::Discover);
                    },
                ))
                .child(sub_tab(
                    if m.category.is_empty() {
                        "Билды Mobalytics".to_string()
                    } else {
                        format!("Билды · {}", m.category)
                    },
                    m.discover_tab == 1,
                    "disc-tab-1",
                    |m| {
                        m.discover_tab = 1;
                        if m.guides.is_empty() && m.fetching.is_none() {
                            m.list(web::HOME, "Все классы");
                        } else {
                            m.set_screen(Screen::Discover);
                        }
                    },
                )),
        )
        .child(if m.discover_tab == 0 {
            row()
                .gap(10.)
                .items_center()
                .child(txt(
                    if m.sync.is_empty() {
                        m.ranks.age()
                    } else {
                        m.sync.clone()
                    },
                    11.5,
                    500.,
                    MUTED,
                ))
                .child(ghost_button("Обновить", 86., "tier-refresh", |m| {
                    m.refresh += 1;
                    m.sync = "Обновляем…".into();
                }))
        } else {
            row()
                .gap(8.)
                .items_center()
                .child(ghost_button(
                    "Все классы",
                    92.,
                    "builds-all",
                    |m| m.list(web::HOME, "Все классы"),
                ))
                .child(ghost_button(
                    "Обновить",
                    86.,
                    "builds-refresh",
                    |m| {
                        let feed = if m.feed.is_empty() {
                            web::HOME.to_string()
                        } else {
                            m.feed.clone()
                        };
                        let cat = if m.category.is_empty() {
                            "Все классы".to_string()
                        } else {
                            m.category.clone()
                        };
                        m.list(&feed, &cat);
                    },
                ))
        });

    let body = if m.discover_tab == 0 {
        tier_grid(m)
    } else {
        guides_list(s)
    };

    let mut page = col()
        .size(824., 700.)
        .px(28.)
        .py(24.)
        .gap(14.)
        .fill(c(CANVAS))
        .child(header)
        .child(quick_bar);
    if let Some(bar) = status_bar {
        page = page.child(bar);
    }
    page.child(tab_bar).child(body)
}

fn tier_grid(m: &Model) -> El {
    let all: Vec<_> = GROUPS.iter().flat_map(|g| g.2).copied().collect();
    let rows_data: Vec<Vec<_>> = (0..GROUPS.len())
        .map(|i| {
            all.iter()
                .copied()
                .filter(|x| m.ranks.group(x.0) == i)
                .collect()
        })
        .collect();

    let mut stack = col()
        .w_full()
        .gap(8.)
        .grow(1.)
        .min_h(0.)
        .scroll(ScrollSpec::default());
    for (i, &(tier, tint, _)) in GROUPS.iter().enumerate() {
        let entries = &rows_data[i];
        if entries.is_empty() {
            continue;
        }
        let mut grid_rows = col().grow(1.).gap(6.);
        for chunk in entries.chunks(3) {
            let mut r = row().w_full().gap(6.);
            for &(pic, name) in chunk {
                let slug = match pic {
                    3 => "bloodmage".to_string(),
                    39 => "witch-hunter".to_string(),
                    _ => name.to_lowercase().replace(' ', "-"),
                };
                let card = action(
                    row()
                        .w(232.)
                        .h(38.)
                        .px(6.)
                        .gap(10.)
                        .items_center()
                        .radius(6.)
                        .fill(c(SURFACE))
                        .border(1., c(LINE))
                        .child(art::avatar(pic, 28.))
                        .child(txt(name, 13., 500., INK).w(176.).max_lines(1)),
                    format!("asc-{pic}"),
                    move |m| m.list(&format!("https://mobalytics.gg/poe-2/{slug}-builds"), name),
                );
                r = r.child(card);
            }
            grid_rows = grid_rows.child(r);
        }

        let badge = el()
            .w(44.)
            .min_h(38.)
            .radius(6.)
            .fill(c(tint).alpha(0.12))
            .border(1., c(tint).alpha(0.28))
            .center()
            .child(text(tier).font(TextStyle::new(18., 600.)).color(c(tint)));

        stack = stack.child(
            row()
                .w_full()
                .gap(10.)
                .items_stretch()
                .child(badge)
                .child(grid_rows),
        );
    }
    stack
}

fn guides_list(s: &State) -> El {
    let m = &s.view;
    let q = s.search_edit.text.trim().to_lowercase();

    let filtered: Vec<(usize, &(String, String))> = m
        .guides
        .iter()
        .enumerate()
        .filter(|(_, (url, title))| {
            q.is_empty() || title.to_lowercase().contains(&q) || url.to_lowercase().contains(&q)
        })
        .collect();

    let search_bar = row()
        .w_full()
        .gap(8.)
        .items_center()
        .child(
            row()
                .grow(1.)
                .h(34.)
                .px(12.)
                .items_center()
                .radius(6.)
                .fill(c(SURFACE))
                .border(1., c(LINE))
                .child(
                    text_input(&s.search_edit, TextStyle::new(13., 450.))
                        .key("guides-filter-input")
                        .w_full()
                        .single_line()
                        .color(c(INK))
                        .caret_color(c(GOLD))
                        .placeholder("Фильтр по названию, умению или автору…", c(MUTED))
                        .on_edit(|s: &mut State| &mut s.search_edit)
                        .on_input_change(|s: &mut State, _| {
                            let val = s.search_edit.text.clone();
                            change(&s.shared, |m| {
                                m.filter_query = val;
                                m.list_page = 0;
                            });
                        }),
                ),
        )
        .child(txt(
            format!("Найдено: {}", filtered.len()),
            12.,
            500.,
            MUTED,
        ));

    if m.guides.is_empty() {
        let empty = col()
            .w_full()
            .grow(1.)
            .center()
            .gap(12.)
            .child(txt(
                if m.fetching.is_some() {
                    "Загружаем список билдов Mobalytics…"
                } else {
                    "Выбери восхождение в тир-листе или загрузи все классы."
                },
                13.5,
                500.,
                SUB,
            ))
            .child(if m.fetching.is_none() {
                secondary_button(
                    "Загрузить все классы",
                    176.,
                    "load-all-empty",
                    |m| m.list(web::HOME, "Все классы"),
                )
            } else {
                el().size(0., 0.)
            });
        return col()
            .w_full()
            .grow(1.)
            .min_h(0.)
            .gap(12.)
            .child(search_bar)
            .child(empty);
    }

    let per_page = 7;
    let total_pages = filtered.len().div_ceil(per_page).max(1);
    let page = m.list_page.min(total_pages - 1);

    let mut list = col().w_full().grow(1.).min_h(0.).gap(8.);
    for &(orig_idx, (url, title)) in filtered.iter().skip(page * per_page).take(per_page) {
        let open_url = url.clone();
        let fetch_url = url.clone();
        let is_saved = m.library.guides.iter().any(|g| g.source_url == *url);
        let is_loading = m.fetching.as_deref() == Some(url.as_str());

        let row_el = row()
            .w_full()
            .h(52.)
            .px(14.)
            .gap(12.)
            .items_center()
            .justify_between()
            .radius(6.)
            .fill(c(SURFACE))
            .border(1., c(LINE))
            .child(
                action(
                    el().grow(1.)
                        .h(50.)
                        .items_center()
                        .child(txt(title, 13.5, 500., INK).w(516.).max_lines(2).wrap()),
                    format!("open-guide-{orig_idx}"),
                    move |m| m.browse(&open_url),
                )
                .hover(c(SURFACE)),
            )
            .child(
                row()
                    .gap(8.)
                    .items_center()
                    .child(ghost_button("Гайд", 62., &format!("peek-{orig_idx}"), {
                        let u = url.clone();
                        move |m| m.browse(&u)
                    }))
                    .child(if is_loading {
                        secondary_button("Загрузка…", 104., &format!("dl-{orig_idx}"), |_| {})
                    } else if is_saved {
                        secondary_button(
                            "Обновить",
                            104.,
                            &format!("dl-{orig_idx}"),
                            move |m| m.fetch_guide(&fetch_url),
                        )
                    } else {
                        action(
                            el().size(104., 32.)
                                .center()
                                .radius(6.)
                                .fill(c(ACTIVE_BG))
                                .border(1., c(ACTIVE_BORDER))
                                .child(txt("Добавить", 12.5, 600., GOLD)),
                            format!("dl-{orig_idx}"),
                            move |m| m.fetch_guide(&fetch_url),
                        )
                    }),
            );
        list = list.child(row_el);
    }

    let mut out = col()
        .w_full()
        .grow(1.)
        .min_h(0.)
        .gap(10.)
        .child(search_bar)
        .child(list);

    if total_pages > 1 {
        let pager = row()
            .w_full()
            .h(34.)
            .items_center()
            .justify_between()
            .child(if page > 0 {
                secondary_button("Назад", 88., "list-prev", |m| {
                    m.list_page = m.list_page.saturating_sub(1)
                })
            } else {
                el().size(88., 1.)
            })
            .child(txt(
                format!("Страница {} из {total_pages}", page + 1),
                12.,
                500.,
                MUTED,
            ))
            .child(if page + 1 < total_pages {
                secondary_button("Дальше", 88., "list-next", |m| m.list_page += 1)
            } else {
                el().size(88., 1.)
            });
        out = out.child(pager);
    }
    out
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
