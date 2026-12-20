//! Core design system, left rail navigation, unified Build view,
//! embedded Mobalytics browser chrome, and click-through in-game HUD.
use super::*;
use rune::{
    Color, Cursor, Curve, Cx, Easing, El, Family, LineCap, ScrollSpec, Shape, TextStyle, canvas,
    col, el, row, text,
};

// Cohesive dark obsidian-slate palette + single warm PoE gold accent + strict semantics.
pub const CANVAS: u32 = 0x0d1015;
pub const RAIL: u32 = 0x090c10;
pub const SURFACE: u32 = 0x151a21;
pub const SURFACE_RAISED: u32 = 0x1c222b;
pub const SURFACE_HOVER: u32 = 0x222a35;
pub const SURFACE_PRESS: u32 = 0x2a3340;
pub const ACTIVE_BG: u32 = 0x1e1c18;
pub const ACTIVE_BORDER: u32 = 0x4e422e;
pub const LINE: u32 = 0x212832;
pub const LINE_STRONG: u32 = 0x343e4c;
pub const INK: u32 = 0xf3eee6;
pub const SUB: u32 = 0x9aa5b2;
pub const MUTED: u32 = 0x6e7987;
pub const GOLD: u32 = 0xe2ba78;
pub const GOLD_HOVER: u32 = 0xeec98c;
pub const GOLD_PRESS: u32 = 0xcda362;
pub const GOOD: u32 = 0x6fd4a6;
pub const WARN: u32 = 0xe2ba78;
pub const BAD: u32 = 0xeb7f6b;

pub fn c(v: u32) -> Color {
    Color::srgb(v)
}

pub fn txt(t: impl AsRef<str>, pt: f32, weight: f32, color: u32) -> El {
    text(t.as_ref())
        .font(TextStyle::new(pt, weight))
        .color(c(color))
}

pub fn head(t: &str, pt: f32) -> El {
    text(t)
        .font(TextStyle::new(pt, 600.).family(Family::Named("Georgia")))
        .color(c(INK))
}

pub fn section_title(t: &str) -> El {
    txt(t, 12., 600., SUB)
}

pub fn rule(w: f32) -> El {
    el().size(w, 1.).fill(c(LINE))
}

fn tactile(e: El) -> El {
    e.role("button")
        .focusable(true)
        .cursor(Cursor::Pointer)
        .press_scale(0.97)
        .press_scale_snap_reduced_motion(true)
        .press_motion(
            Curve::tween(0.11, Easing::EASE_OUT),
            Curve::tween(0.16, Easing::EASE_OUT),
        )
}

pub fn action(e: El, key: impl AsRef<str>, f: impl Fn(&mut Model) + 'static) -> El {
    tactile(e)
        .key(key.as_ref().to_string())
        .hover(c(SURFACE_HOVER))
        .press(c(SURFACE_PRESS))
        .on_press(move |s: &mut State| change(&s.shared, |m| f(m)))
}

pub fn action_state(e: El, key: impl AsRef<str>, f: impl Fn(&mut State) + 'static) -> El {
    tactile(e)
        .key(key.as_ref().to_string())
        .hover(c(SURFACE_HOVER))
        .press(c(SURFACE_PRESS))
        .on_press(move |s: &mut State| f(s))
}

pub fn primary_button(name: &str, w: f32, key: &str, f: impl Fn(&mut Model) + 'static) -> El {
    tactile(
        el().size(w, 36.)
            .center()
            .radius(6.)
            .fill(c(GOLD))
            .child(txt(name, 13., 600., CANVAS)),
    )
    .key(key.to_string())
    .hover(c(GOLD_HOVER))
    .press(c(GOLD_PRESS))
    .on_press(move |s: &mut State| change(&s.shared, |m| f(m)))
}

pub fn primary_button_state(name: &str, w: f32, key: &str, f: impl Fn(&mut State) + 'static) -> El {
    tactile(
        el().size(w, 36.)
            .center()
            .radius(6.)
            .fill(c(GOLD))
            .child(txt(name, 13., 600., CANVAS)),
    )
    .key(key.to_string())
    .hover(c(GOLD_HOVER))
    .press(c(GOLD_PRESS))
    .on_press(move |s: &mut State| f(s))
}

pub fn secondary_button(name: &str, w: f32, key: &str, f: impl Fn(&mut Model) + 'static) -> El {
    action(
        el().size(w, 36.)
            .center()
            .radius(6.)
            .fill(c(SURFACE_RAISED))
            .border(1., c(LINE_STRONG))
            .child(txt(name, 13., 550., INK)),
        key,
        f,
    )
}

pub fn secondary_button_state(
    name: &str,
    w: f32,
    key: &str,
    f: impl Fn(&mut State) + 'static,
) -> El {
    action_state(
        el().size(w, 36.)
            .center()
            .radius(6.)
            .fill(c(SURFACE_RAISED))
            .border(1., c(LINE_STRONG))
            .child(txt(name, 13., 550., INK)),
        key,
        f,
    )
}

pub fn ghost_button(name: &str, w: f32, key: &str, f: impl Fn(&mut Model) + 'static) -> El {
    action(
        el().size(w, 32.)
            .center()
            .radius(6.)
            .child(txt(name, 12.5, 500., SUB)),
        key,
        f,
    )
}

pub fn compact_btn(name: &str, w: f32, key: &str, f: impl Fn(&mut Model) + 'static) -> El {
    action(
        el().size(w, 24.)
            .center()
            .radius(4.)
            .fill(c(SURFACE_RAISED))
            .border(1., c(LINE_STRONG))
            .child(txt(name, 11.5, 550., INK)),
        key,
        f,
    )
}

pub fn sub_tab(
    label: impl AsRef<str>,
    active: bool,
    key: &str,
    f: impl Fn(&mut Model) + 'static,
) -> El {
    let tab = col()
        .h(38.)
        .justify_between()
        .items_center()
        .child(el().h(36.).px(2.).center().child(txt(
            label,
            13.5,
            550.,
            if active { INK } else { SUB },
        )))
        .child(
            el().w_full()
                .h(2.)
                .fill(c(if active { GOLD } else { CANVAS }).alpha(if active { 1. } else { 0. })),
        );
    action(tab, key, f).hover(c(CANVAS))
}

pub fn keycap(label: &str) -> El {
    el().h(20.)
        .px(6.)
        .center()
        .radius(4.)
        .fill(c(SURFACE_RAISED))
        .border(1., c(LINE_STRONG))
        .child(txt(label, 11., 600., INK))
}

pub fn open(url: &str) {
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("explorer.exe").arg(url).spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = url;
    }
}

fn crest(size: f32) -> El {
    let d = "M22 1 L27 17 L43 22 L27 27 L22 43 L17 27 L1 22 L17 17 Z M22 11 L26 22 L22 33 L18 22 Z M8 16 A15 15 0 0 1 16 8 M28 8 A15 15 0 0 1 36 16 M36 28 A15 15 0 0 1 28 36 M16 36 A15 15 0 0 1 8 28";
    canvas(
        Shape::new()
            .stroke_svg(d, 1.5, LineCap::Round, c(GOLD))
            .view_box(44., 44.),
    )
    .size(size, size)
}

fn icon_svg(d: &str, color: u32) -> El {
    canvas(
        Shape::new()
            .stroke_svg(d, 1.6, LineCap::Round, c(color))
            .view_box(20., 20.),
    )
    .size(16., 16.)
}

fn gem(i: usize, k: usize, w: f32) -> El {
    el().size(w, w)
        .radius(6.)
        .fill(c(0x070a0e))
        .border(1., c(0x4b4132))
        .center()
        .child(art::gem(i, k, w - 4.).radius(4.))
}

fn guide_avatar(ascendancy: &str, size: f32) -> El {
    if let Some(pic) = catalog::avatar_for_ascendancy(ascendancy) {
        el().size(size, size)
            .radius(size * 0.5)
            .border(1., c(0x4b4132))
            .center()
            .child(art::avatar(pic, size - 2.))
    } else {
        el().size(size, size)
            .radius(6.)
            .fill(c(SURFACE_RAISED))
            .border(1., c(LINE_STRONG))
            .center()
            .child(crest(size * 0.62))
    }
}

fn nav_item(
    label: &str,
    svg: &str,
    meta: Option<String>,
    active: bool,
    key: &str,
    f: impl Fn(&mut Model) + 'static,
) -> El {
    let mut item = row()
        .w_full()
        .h(36.)
        .px(10.)
        .gap(10.)
        .items_center()
        .justify_between()
        .radius(6.)
        .child(
            row()
                .gap(10.)
                .items_center()
                .child(icon_svg(svg, if active { GOLD } else { SUB }))
                .child(txt(label, 13., 550., if active { INK } else { SUB })),
        );
    if let Some(m_txt) = meta {
        item = item.child(txt(m_txt, 11.5, 500., if active { GOLD } else { MUTED }));
    }
    if active {
        item = item.fill(c(ACTIVE_BG)).border(1., c(ACTIVE_BORDER));
    }
    action(item, key, f)
}

fn rail(m: &Model) -> El {
    // Brand header
    let brand = row()
        .w_full()
        .h(52.)
        .px(16.)
        .gap(10.)
        .items_center()
        .child(crest(26.))
        .child(txt("Compass", 16., 600., INK))
        .child(txt("PoE 2", 11.5, 500., MUTED));

    // Builds section header
    let builds_head = row()
        .w_full()
        .px(16.)
        .items_center()
        .justify_between()
        .child(txt("Мои билды", 12., 600., SUB));

    // Unified scrollable build list: Saved guides first, then starter routes
    let mut list = col()
        .w_full()
        .grow(1.)
        .min_h(0.)
        .px(10.)
        .py(4.)
        .gap(4.)
        .scroll(ScrollSpec::default());

    for g in &m.library.guides {
        let chosen =
            m.screen == Screen::Build && m.prefs.active_guide.as_deref() == Some(g.id.as_str());
        let id = g.id.clone();
        let meta = if g.is_bundled() {
            format!("Копейщица · {}", g.current().label)
        } else if g.stages.len() > 1 {
            if g.ascendancy.is_empty() {
                g.current().label.clone()
            } else {
                format!("{} · {}", g.current().label, g.ascendancy)
            }
        } else if !g.ascendancy.is_empty() {
            g.ascendancy.clone()
        } else {
            g.author.clone()
        };
        let mut card = row()
            .w_full()
            .h(52.)
            .px(10.)
            .gap(10.)
            .items_center()
            .radius(6.)
            .child(guide_avatar(&g.ascendancy, 34.))
            .child(
                col()
                    .grow(1.)
                    .gap(2.)
                    .child(
                        txt(&g.title, 13.5, 600., if chosen { GOLD } else { INK })
                            .w(170.)
                            .max_lines(1),
                    )
                    .child(txt(meta, 11.5, 450., SUB).w(170.).max_lines(1)),
            );
        if chosen {
            card = card.fill(c(ACTIVE_BG)).border(1., c(ACTIVE_BORDER));
        }
        list = list.child(action(card, format!("saved-{}", g.id), move |m| {
            m.select_saved_guide(id.clone())
        }));
    }

    if !m.library.guides.is_empty() {
        list = list.child(el().w_full().px(8.).py(6.).child(txt(
            "Стартовые маршруты",
            11.,
            500.,
            MUTED,
        )));
    }

    for i in [5, 0, 1, 2, 3, 4] {
        let b = &BUILDS[i];
        let chosen =
            m.screen == Screen::Build && m.prefs.active_guide.is_none() && i == m.prefs.index;
        let mut card = row()
            .w_full()
            .h(52.)
            .px(10.)
            .gap(10.)
            .items_center()
            .radius(6.)
            .child(gem(i, 0, 34.))
            .child(
                col()
                    .grow(1.)
                    .gap(2.)
                    .child(
                        txt(b.name, 13.5, 600., if chosen { GOLD } else { INK })
                            .w(170.)
                            .max_lines(1),
                    )
                    .child(
                        txt(format!("{} · {}", b.class, b.asc), 11.5, 450., SUB)
                            .w(178.)
                            .max_lines(1),
                    ),
            );
        if chosen {
            card = card.fill(c(ACTIVE_BG)).border(1., c(ACTIVE_BORDER));
        }
        list = list.child(action(card, format!("build-{i}"), move |m| {
            m.select_builtin(i)
        }));
    }

    // Permanent bottom navigation (never morphs or teleports!)
    let hero_meta = if !m.prefs.hero.name.is_empty() {
        Some(format!("ур. {}", m.prefs.hero.level))
    } else {
        None
    };

    let bottom_nav = col()
        .w_full()
        .px(10.)
        .py(10.)
        .gap(4.)
        .border_sides([1., 0., 0., 0.], c(LINE))
        .child(nav_item(
            "Добавить гайд",
            "M10 4 L10 16 M4 10 L16 10",
            None,
            matches!(m.screen, Screen::Discover | Screen::Browser),
            "nav-discover",
            |m| m.set_screen(Screen::Discover),
        ))
        .child(nav_item(
            "Мой герой",
            "M10 3 L16 6 L16 11 C16 14.5 13 17 10 18 C7 17 4 14.5 4 11 L4 6 Z",
            hero_meta,
            m.screen == Screen::Hero,
            "nav-hero",
            |m| m.set_screen(Screen::Hero),
        ))
        .child(nav_item(
            "Настройки",
            "M4 6 L16 6 M4 10 L16 10 M4 14 L16 14 M8 4 L8 8 M13 8 L13 12 M7 12 L7 16",
            None,
            m.screen == Screen::Settings,
            "nav-settings",
            bindings::open,
        ));

    col()
        .size(256., WIN_H)
        .fill(c(RAIL))
        .border_sides([0., 1., 0., 0.], c(LINE))
        .child(brand)
        .child(rule(256.))
        .child(el().h(10.))
        .child(builds_head)
        .child(el().h(4.))
        .child(list)
        .child(bottom_nav)
}

fn frame(n: &Step, w: f32, tint: u32) -> El {
    el().size(w, w)
        .fill(c(0x080c10))
        .radius(w / 2.)
        .border(1.4, c(tint))
        .center()
        .child(art::passive(n, w - 6.))
}

fn route_map(m: &Model) -> El {
    let b = m.build();
    let r = b.route();
    let pos = m.step();
    let mut points = vec![r.start];
    points.extend(r.steps.iter().map(|n| n.xy));
    let center = points[pos + 1];
    let mut shape = Shape::new();
    let (mw, mh) = (412., 312.);
    for p in &mut points {
        p[0] = mw * 0.5 + (p[0] - center[0]) * 0.18;
        p[1] = mh * 0.5 + (p[1] - center[1]) * 0.18;
    }
    for rad in [68., 116., 172., 228.] {
        let ring: Vec<_> = (0..=96)
            .map(|k| {
                let a = k as f32 * std::f32::consts::TAU / 96.;
                [mw * 0.5 + a.cos() * rad, mh * 0.5 + a.sin() * rad]
            })
            .collect();
        shape = shape.stroke(ring, 0.8, c(0x1f2832))
    }
    let mut root = el()
        .size(mw, mh)
        .clip_rounded(8.)
        .fill(c(0x0b0f15))
        .border(1., c(LINE));
    for (i, n) in r.steps.iter().enumerate() {
        let (a, z) = (points[n.parent], points[i + 1]);
        let color = if i < pos {
            GOLD
        } else if i == pos {
            b.color
        } else {
            0x3c4f5e
        };
        shape = shape.line(a, z, 4., LineCap::Round, c(0x060a0e)).line(
            a,
            z,
            1.8,
            LineCap::Round,
            c(color),
        );
    }
    root = root.child(canvas(shape.view_box(mw, mh)).size(mw, mh).absolute(0., 0.));
    for (i, n) in r.steps.iter().enumerate() {
        let [x, y] = points[i + 1];
        if i == pos || x < 8. || x > mw - 8. || y < 8. || y > mh - 8. {
            continue;
        }
        let w = if n.major { 31. } else { 21. };
        root = root.child(
            action(
                frame(n, w, if i < pos { GOLD } else { 0x62737f }),
                format!("node-{i}"),
                move |m| m.prefs.steps[m.prefs.index] = i,
            )
            .absolute(x - w / 2., y - w / 2.),
        )
    }
    root.child(
        el().size(62., 62.)
            .radius(31.)
            .fill(c(b.color).alpha(0.11))
            .border(1., c(b.color).alpha(0.38))
            .absolute(mw * 0.5 - 31., mh * 0.5 - 31.),
    )
    .child(frame(&r.steps[pos], 46., b.color).absolute(mw * 0.5 - 23., mh * 0.5 - 23.))
}

fn builtin_tree_tab(m: &Model) -> El {
    let b = m.build();
    let r = b.route();
    let p = m.step();

    let mut milestones = col().w(340.).gap(8.).child(section_title("Ближайшие узлы"));
    for (i, n) in r
        .steps
        .iter()
        .enumerate()
        .skip(p)
        .filter(|(i, n)| *i == p || n.major)
        .take(4)
    {
        let now = i == p;
        let name = if n.major { n.name.as_str() } else { hint(n) };
        let card = action(
            row()
                .w_full()
                .h(64.)
                .px(12.)
                .gap(12.)
                .items_center()
                .radius(6.)
                .fill(c(if now { SURFACE_RAISED } else { SURFACE }))
                .border(1., c(if now { ACTIVE_BORDER } else { LINE }))
                .child(frame(n, 38., if now { b.color } else { 0x6e5f47 }))
                .child(
                    col()
                        .grow(1.)
                        .gap(2.)
                        .child(txt(
                            format!("Шаг {}", i + 1),
                            11.5,
                            600.,
                            if now { b.color } else { MUTED },
                        ))
                        .child(txt(name, 13.5, 550., INK).w(260.).max_lines(1)),
                ),
            format!("mark-{i}"),
            move |m| m.prefs.steps[m.prefs.index] = i,
        );
        milestones = milestones.child(card);
    }

    let current = &r.steps[p];
    let mut sub = hint(current).to_string();
    if b.id == "Druid1" && p == 18 {
        sub = "Вправо от узла урона, к Bastion of the Forest.".into()
    }

    let stepper = row()
        .w_full()
        .items_center()
        .justify_between()
        .child(
            row()
                .gap(12.)
                .items_center()
                .child(txt(
                    format!("Шаг {} / {}", p + 1, r.steps.len()),
                    13.5,
                    600.,
                    GOLD,
                ))
                .child(txt(sub, 13., 450., INK).w(440.).max_lines(1)),
        )
        .child(
            row()
                .gap(8.)
                .child(secondary_button("Назад", 84., "prev", |m| {
                    m.advance(-1)
                }))
                .child(secondary_button("Далее", 88., "next", |m| {
                    m.advance(1)
                })),
        );

    let progress = el().size(768., 3.).radius(1.5).fill(c(LINE)).child(
        el().size(768. * (p + 1) as f32 / r.steps.len() as f32, 3.)
            .radius(1.5)
            .fill(c(GOLD)),
    );

    col()
        .w_full()
        .grow(1.)
        .min_h(0.)
        .gap(16.)
        .child(
            row()
                .w_full()
                .gap(16.)
                .child(route_map(m))
                .child(milestones),
        )
        .child(stepper)
        .child(progress)
}

fn saved_tree_tab(m: &Model, g: &library::SavedGuide) -> El {
    let rec = (!m.prefs.hero.name.is_empty())
        .then(|| g.recommended_stage(m.prefs.hero.level))
        .flatten();

    let mut content = col().w_full().grow(1.).min_h(0.).gap(14.);
    if g.is_bundled() {
        content = content.child(
            txt(g.plan().description(), 13., 500., GOLD)
                .w(760.)
                .wrap()
                .max_lines(3),
        );
    }

    if let Some(rec_idx) = rec {
        let rec_label = &g.stages[rec_idx].label;
        content = content.child(
            row()
                .w_full()
                .px(14.)
                .py(10.)
                .items_center()
                .justify_between()
                .radius(6.)
                .fill(c(ACTIVE_BG))
                .border(1., c(ACTIVE_BORDER))
                .child(txt(
                    format!(
                        "Герой {} уровня. Пора перейти на этап «{rec_label}».",
                        m.prefs.hero.level
                    ),
                    13.,
                    500.,
                    INK,
                ))
                .child(secondary_button(
                    &format!("Перейти на {rec_label}"),
                    172.,
                    "rec-stage",
                    move |m| m.select_stage(rec_idx),
                )),
        );
    }

    let mut stage_list = col()
        .w_full()
        .grow(1.)
        .min_h(0.)
        .gap(8.)
        .scroll(ScrollSpec::default());

    for (idx, st) in g.stages.iter().enumerate() {
        let active = idx == g.active_stage;
        let installed = g.installed_stage == Some(idx);
        let skills_count = st.plan.skill_groups().len();
        let meta = format!("Пассивные навыки: {} · Умения: {}", st.plan.nodes(), skills_count);
        let card = action(
            row()
                .w_full()
                .h(58.)
                .px(16.)
                .items_center()
                .justify_between()
                .radius(6.)
                .fill(c(if active { ACTIVE_BG } else { SURFACE }))
                .border(1., c(if active { ACTIVE_BORDER } else { LINE }))
                .child(
                    col()
                        .gap(3.)
                        .child(txt(&st.label, 14., 600., if active { GOLD } else { INK }))
                        .child(txt(meta, 12., 450., SUB)),
                )
                .child(row().gap(12.).items_center().child(if installed {
                    txt("В планировщике PoE 2 ✓", 12., 600., GOOD)
                } else if active {
                    txt("Выбран", 12., 600., GOLD)
                } else {
                    txt("Выбрать этап", 12., 500., MUTED)
                })),
            format!("stage-row-{idx}"),
            move |m| m.select_stage(idx),
        );
        stage_list = stage_list.child(card);
    }

    let hint_line = txt(
        format!(
            "В PoE 2 открой дерево (P) и выбери «{}» в планировщике слева вверху.",
            g.planner_name()
        ),
        12.5,
        450.,
        SUB,
    );

    content
        .child(section_title("Этапы прокачки"))
        .child(stage_list)
        .child(hint_line)
}

fn gear_tab(m: &Model, saved: Option<&library::SavedGuide>) -> El {
    let b = m.build();
    let mut list = col()
        .w_full()
        .grow(1.)
        .min_h(0.)
        .gap(4.)
        .scroll(ScrollSpec::default());

    for (i, j) in [0, 1, 2, 3, 4, 5, 6, 8].into_iter().enumerate() {
        let text_val = if let Some(g) = saved {
            let raw = g.plan().slots(SLOTS[j].0).trim();
            if raw.is_empty() {
                "По гайду нет отдельных заметок для этого слота".to_string()
            } else {
                raw.lines().take(2).collect::<Vec<_>>().join(" · ")
            }
        } else {
            b.gear_hint(j).to_string()
        };
        let has_equipped = m.prefs.gear.0.contains_key(&j);
        let row_el = row()
            .w_full()
            .min_h(36.)
            .px(14.)
            .py(8.)
            .gap(16.)
            .items_center()
            .radius(5.)
            .fill(c(if i % 2 == 0 { SURFACE } else { CANVAS }))
            .child(
                txt(
                    format!("{}{}", SLOTS[j].1, if has_equipped { " ✓" } else { "" }),
                    12.5,
                    600.,
                    if has_equipped { GOOD } else { GOLD },
                )
                .w(118.),
            )
            .child(txt(text_val, 13., 450., INK).grow(1.).wrap().max_lines(2));
        list = list.child(row_el);
    }

    let footer = row()
        .w_full()
        .items_center()
        .justify_between()
        .child(txt(
            if m.prefs.hero.name.is_empty() {
                "Подключи героя через PoB, чтобы сравнивать вещи при наведении в игре."
            } else {
                "Сравнение при наведении работает в инвентаре PoE 2 автоматически."
            },
            12.5,
            450.,
            SUB,
        ))
        .child(secondary_button(
            "Открыть героя",
            136.,
            "gear-hero",
            |m| m.set_screen(Screen::Hero),
        ));

    col()
        .w_full()
        .grow(1.)
        .min_h(0.)
        .gap(12.)
        .child(list)
        .child(footer)
}

fn skills_tab(m: &Model, saved: Option<&library::SavedGuide>) -> El {
    let mut list = col()
        .w_full()
        .grow(1.)
        .min_h(0.)
        .gap(8.)
        .scroll(ScrollSpec::default());

    if let Some(g) = saved {
        let groups = g.plan().skill_groups();
        if groups.is_empty() {
            list = list.child(txt(
                "В этом файле .build не указаны камни умений.",
                13.,
                500.,
                SUB,
            ));
        } else {
            for sk in groups {
                let supports = if sk.supports.is_empty() {
                    if sk.note.is_empty() {
                        "Без камней поддержки".to_string()
                    } else {
                        sk.note.clone()
                    }
                } else {
                    sk.supports.join(" · ")
                };
                list = list.child(
                    row()
                        .w_full()
                        .min_h(48.)
                        .px(14.)
                        .py(10.)
                        .gap(16.)
                        .items_center()
                        .radius(6.)
                        .fill(c(SURFACE))
                        .border(1., c(LINE))
                        .child(txt(sk.name, 14., 600., INK).w(210.).max_lines(1))
                        .child(txt(supports, 13., 500., GOLD).grow(1.).wrap().max_lines(2)),
                );
            }
        }
        return list;
    }

    let b = m.build();
    for (i, name) in b.gems.iter().enumerate() {
        let note = if b.id == "Druid1" {
            [
                "Быстрые атаки I",
                "Кулак войны I",
                "Неутомимость",
                "Крещендо I",
            ][i]
        } else {
            ["Основное умение", "Связка", "Связка", "Связка"][i]
        };
        list = list.child(
            row()
                .w_full()
                .h(52.)
                .px(12.)
                .gap(14.)
                .items_center()
                .radius(6.)
                .fill(c(SURFACE))
                .border(1., c(LINE))
                .child(gem(m.prefs.index, i, 36.))
                .child(txt(name, 14., 600., INK).w(240.))
                .child(txt(note, 13., 500., b.color).grow(1.)),
        );
    }

    col()
        .w_full()
        .grow(1.)
        .min_h(0.)
        .gap(14.)
        .child(list)
        .child(
            el().w_full()
                .px(14.)
                .py(12.)
                .radius(6.)
                .fill(c(SURFACE))
                .border(1., c(LINE))
                .child(txt(b.plan, 13., 450., INK).w(738.).wrap()),
        )
}

fn build_screen(m: &Model) -> El {
    let saved = m.active_saved_guide();
    let b = m.build();

    let (title, meta, guide_url, is_installed) = if let Some(g) = saved {
        let m_str = if g.ascendancy.is_empty() {
            g.author.clone()
        } else {
            format!("{} · {}", g.author, g.ascendancy)
        };
        let url = if !g.source_url.is_empty() {
            g.source_url.clone()
        } else {
            g.plan().url().to_string()
        };
        (g.title.clone(), m_str, url, g.is_active_installed())
    } else {
        (
            b.name.to_string(),
            format!("{} · {}", b.class, b.asc),
            b.url(),
            false,
        )
    };

    // Header actions
    let mut header_actions = row().gap(8.).items_center();
    if let Some(g) = saved.filter(|g| !g.is_bundled()) {
        let confirming = m.confirm_delete.as_deref() == Some(g.id.as_str());
        header_actions = header_actions.child(ghost_button(
            if confirming {
                "Точно удалить?"
            } else {
                "Удалить"
            },
            if confirming { 114. } else { 76. },
            "delete-guide",
            Model::delete_active_guide,
        ));
    }
    header_actions = header_actions.child(primary_button(
        if is_installed {
            "Обновить в PoE 2"
        } else {
            "В планировщик PoE 2"
        },
        178.,
        "install-build",
        Model::install_active,
    ));

    // Secondary strip in header: Stage selector pills (saved guide) OR 4 gem icons (built-in)
    let sub_strip = if let Some(g) = saved {
        let mut pills = row().gap(6.).items_center();
        let rec = (!m.prefs.hero.name.is_empty())
            .then(|| g.recommended_stage(m.prefs.hero.level))
            .flatten();
        for (idx, st) in g.stages.iter().take(6).enumerate() {
            let active = idx == g.active_stage;
            let recommended = rec == Some(idx);
            let pill = action(
                el().h(28.)
                    .px(12.)
                    .center()
                    .radius(5.)
                    .fill(c(if active { ACTIVE_BG } else { SURFACE }))
                    .border(
                        1.,
                        c(if active {
                            GOLD
                        } else if recommended {
                            GOOD
                        } else {
                            LINE_STRONG
                        }),
                    )
                    .child(txt(
                        &st.label,
                        12.,
                        if active { 600. } else { 500. },
                        if active {
                            GOLD
                        } else if recommended {
                            GOOD
                        } else {
                            INK
                        },
                    )),
                format!("stage-pill-{idx}"),
                move |m| m.select_stage(idx),
            );
            pills = pills.child(pill);
        }
        pills
    } else {
        let mut icons = row().gap(8.).items_center();
        for g_idx in 0..4 {
            icons = icons.child(gem(m.prefs.index, g_idx, 30.));
        }
        let tag = if m.prefs.index == 5 {
            "Холод · Волколак · Призыв"
        } else {
            ""
        };
        if !tag.is_empty() {
            icons = icons.child(el().w(4.)).child(txt(tag, 12.5, 500., SUB));
        }
        icons
    };

    // Subtle faded portrait on the right edge for built-in builds
    let mut header_wrap = el().w_full().min_h(112.).clip_rounded(0.);
    if saved.is_none() {
        header_wrap = header_wrap
            .child(art::portrait(m.prefs.index, 380.).absolute(420., -36.))
            .child(
                el().size(824., 148.)
                    .linear_gradient(
                        0.,
                        [
                            (0., c(CANVAS)),
                            (0.52, c(CANVAS)),
                            (0.82, c(CANVAS).alpha(0.35)),
                            (1., c(CANVAS).alpha(0.55)),
                        ],
                    )
                    .absolute(0., 0.),
            )
            .child(
                el().size(824., 56.)
                    .gradient(c(CANVAS).alpha(0.0), c(CANVAS))
                    .absolute(0., 92.),
            );
    }

    let title_block = if let Some(g) = saved {
        row()
            .gap(12.)
            .items_center()
            .child(guide_avatar(&g.ascendancy, 42.))
            .child(
                col()
                    .gap(3.)
                    .child(txt(meta, 12., 550., SUB))
                    .child(head(&title, 26.).w(464.).max_lines(1)),
            )
    } else {
        row().child(
            col()
                .gap(3.)
                .child(txt(meta, 12., 550., SUB))
                .child(head(&title, 26.).w(520.).max_lines(1)),
        )
    };

    let header_content = col()
        .w_full()
        .px(28.)
        .py(22.)
        .gap(12.)
        .child(
            row()
                .w_full()
                .items_center()
                .justify_between()
                .child(title_block)
                .child(header_actions),
        )
        .child(sub_strip);
    header_wrap = header_wrap.child(header_content);

    // Tab strip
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
                    if saved.is_some() {
                        "Этапы и дерево"
                    } else {
                        "Дерево"
                    },
                    m.build_tab == 0,
                    "btab-0",
                    |m| {
                        m.build_tab = 0;
                        m.hud_tab = 0;
                        m.item.clear();
                    },
                ))
                .child(sub_tab(
                    "Экипировка",
                    m.build_tab == 1,
                    "btab-1",
                    |m| {
                        m.build_tab = 1;
                        m.hud_tab = 1;
                        m.item.clear();
                    },
                ))
                .child(sub_tab("Камни", m.build_tab == 2, "btab-2", |m| {
                    m.build_tab = 2;
                    m.hud_tab = 2;
                    m.item.clear();
                })),
        )
        .child(
            row()
                .gap(6.)
                .items_center()
                .child(ghost_button(
                    if m.preview {
                        "Скрыть HUD"
                    } else {
                        "Тест HUD"
                    },
                    92.,
                    "build-preview",
                    |m| {
                        m.preview = !m.preview;
                        m.hidden = false;
                        m.hud_tab = m.build_tab;
                    },
                ))
                .child(ghost_button(
                    "Гайд ↗",
                    72.,
                    "build-guide-link",
                    move |_| open(&guide_url),
                )),
        );

    let tab_body = match m.build_tab {
        1 => gear_tab(m, saved),
        2 => skills_tab(m, saved),
        _ => {
            if let Some(g) = saved {
                saved_tree_tab(m, g)
            } else {
                builtin_tree_tab(m)
            }
        }
    };

    // Compact bottom bar: live status message OR crisp inline keycaps (never 2 walls of text!)
    let keys = m.prefs.keys();
    let footer = if !m.status.is_empty() {
        row()
            .w_full()
            .h(26.)
            .items_center()
            .child(txt(&m.status, 12.5, 550., GOOD).max_lines(1))
    } else {
        row()
            .w_full()
            .h(26.)
            .gap(16.)
            .items_center()
            .child(
                row()
                    .gap(6.)
                    .items_center()
                    .child(keycap(&keys.name(Panel)))
                    .child(txt("Панель", 12., 450., MUTED)),
            )
            .child(
                row()
                    .gap(6.)
                    .items_center()
                    .child(keycap(&keys.name(Tab)))
                    .child(txt("Раздел", 12., 450., MUTED)),
            )
            .child(
                row()
                    .gap(6.)
                    .items_center()
                    .child(keycap(&keys.shortcut(Compare)))
                    .child(txt("Сравнить вещь", 12., 450., MUTED)),
            )
            .child(
                row()
                    .gap(6.)
                    .items_center()
                    .child(keycap(&keys.name(Next)))
                    .child(txt(
                        if saved.is_some() {
                            "Этап"
                        } else {
                            "Шаг"
                        },
                        12.,
                        450.,
                        MUTED,
                    )),
            )
    };

    col()
        .size(824., WIN_H)
        .fill(c(CANVAS))
        .child(header_wrap)
        .child(
            col()
                .w_full()
                .grow(1.)
                .min_h(0.)
                .px(28.)
                .gap(14.)
                .child(tab_bar)
                .child(tab_body.key(format!("btab-body-{}", m.build_tab)))
                .child(rule(768.))
                .child(footer)
                .child(el().h(12.)),
        )
}

fn browser(m: &Model) -> El {
    let top_bar = row()
        .w_full()
        .h(56.)
        .px(16.)
        .items_center()
        .justify_between()
        .fill(c(RAIL))
        .border_sides([0., 0., 1., 0.], c(LINE))
        .child(
            row()
                .gap(8.)
                .items_center()
                .child(secondary_button(
                    "Назад в Compass",
                    136.,
                    "leave-web",
                    |m| {
                        m.set_screen(Screen::Discover);
                        m.notice.clear();
                    },
                ))
                .child(secondary_button("←", 38., "web-back", |m| {
                    m.cmd = "back".into()
                }))
                .child(secondary_button("↻", 38., "web-reload", |m| {
                    m.cmd = "reload".into()
                }))
                .child(ghost_button("Каталог", 76., "web-home", |m| {
                    m.browse(web::HOME)
                })),
        )
        .child(primary_button(
            "Добавить этот гайд",
            176.,
            "web-export",
            |m| {
                m.cmd = "export".into();
                m.notice = "Ищем файл билда на странице…".into();
            },
        ));

    let bottom_bar = row()
        .w_full()
        .h(36.)
        .px(16.)
        .items_center()
        .fill(c(RAIL))
        .border_sides([1., 0., 0., 0.], c(LINE))
        .child(txt(
            if m.notice.is_empty() {
                "Открой страницу любого билда Mobalytics и нажми «Добавить этот гайд»."
            } else {
                &m.notice
            },
            12.5,
            500.,
            if m.notice.is_empty() { SUB } else { GOLD },
        ));

    col()
        .w_full()
        .h_full()
        .fill(c(CANVAS))
        .child(top_bar)
        .child(el().w_full().grow(1.).center().child(txt(
            "Загружаем Mobalytics…",
            13.5,
            500.,
            MUTED,
        )))
        .child(bottom_bar)
}

fn desktop(s: &State) -> El {
    let m = &s.view;
    if m.screen == Screen::Browser {
        return browser(m);
    }
    let content = match m.screen {
        Screen::Discover => catalog::discover(s).key("screen-discover"),
        Screen::Hero => pob::view(m).key("screen-hero"),
        Screen::Settings => bindings::view(m).key("screen-settings"),
        Screen::Build | Screen::Browser => build_screen(m).key("screen-build"),
    };
    row()
        .w_full()
        .h_full()
        .fill(c(CANVAS))
        .hover_motion_within(
            Curve::tween(0.11, Easing::EASE_OUT),
            Curve::tween(0.15, Easing::EASE_OUT),
        )
        .child(rail(m))
        .child(content)
}

// =========================================================================
// Click-through In-Game HUD Overlay (Zero animation, <0.4s scan readability)
// =========================================================================

fn item_card(item: &str, from_hover: bool) -> El {
    let (title, details) = item.split_once('\n').unwrap_or((item, ""));
    if title.starts_with("PoB ·") {
        let mut iter = details.lines();
        let verdict = iter.next().unwrap_or("");
        let tip = iter.next().unwrap_or("");
        let color = if verdict.starts_with("Стоит") || verdict.starts_with("Лучше") {
            GOOD
        } else if verdict.starts_with("Оставь текущую") || verdict.starts_with("Пока не надевай")
        {
            BAD
        } else {
            GOLD
        };
        let mut card = col()
            .gap(6.)
            .child(
                row()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .child(txt(verdict, 17., 600., color))
                    .child(txt(
                        if from_hover {
                            "С экрана"
                        } else {
                            "По описанию"
                        },
                        11.,
                        500.,
                        MUTED,
                    )),
            )
            .child(txt(tip, 12.5, 500., INK).w(324.).wrap().max_lines(2))
            .child(rule(324.));

        for line in iter.take(6) {
            let gain = line.contains('+');
            let loss = line.contains('-');
            let tint = match (gain, loss) {
                (true, false) => GOOD,
                (false, true) => BAD,
                (true, true) => WARN,
                _ => SUB,
            };
            let is_primary = line.starts_with("Σ DPS") || line.starts_with("EHP");
            card = card.child(
                txt(
                    line,
                    if is_primary { 13.5 } else { 12.5 },
                    if is_primary { 600. } else { 500. },
                    tint,
                )
                .w(324.)
                .wrap()
                .max_lines(2),
            );
        }
        return card.child(txt(title, 11., 500., MUTED).w(324.).max_lines(1));
    }
    let tint = if title.to_lowercase().contains("лучше") {
        GOOD
    } else if title.to_lowercase().contains("хуже") {
        BAD
    } else {
        GOLD
    };
    col()
        .gap(6.)
        .child(txt(title, 15., 600., tint).w(324.).wrap())
        .child(txt(details, 13., 450., INK).w(324.).wrap().max_lines(6))
}

fn zone_banner(r: zone::CampaignReward) -> El {
    col()
        .w(324.)
        .px(10.)
        .py(8.)
        .gap(2.)
        .radius(5.)
        .fill(c(ACTIVE_BG))
        .border(1., c(ACTIVE_BORDER))
        .child(
            row()
                .w_full()
                .items_center()
                .justify_between()
                .child(txt(r.zone_ru, 11.5, 600., GOLD))
                .child(txt(r.reward, 11.5, 600., GOOD)),
        )
        .child(txt(r.how, 11.5, 450., SUB).w(302.).max_lines(1))
}

fn panel(m: &Model) -> El {
    if !m.preview && (!m.active || m.hidden) {
        return el().w_full().h_full();
    }
    let from_hover = m.prefs.hover && !m.sim.hover_text.is_empty() && m.item.is_empty();
    let from_copy = m.hud_tab == 1 && m.item.starts_with("PoB ·");
    if (m.active || m.preview) && (from_hover || from_copy) {
        let mut card = col()
            .w(352.)
            .padding(14.)
            .gap(8.)
            .fill(c(0x0b0e13).alpha(0.96))
            .radius(8.)
            .border(1., c(ACTIVE_BORDER))
            .child(item_card(
                if from_hover {
                    &m.sim.hover_text
                } else {
                    &m.item
                },
                from_hover,
            ));
        if from_hover {
            card = card.child(rule(324.)).child(
                row()
                    .gap(6.)
                    .items_center()
                    .child(keycap(&m.prefs.keys().shortcut(Compare)))
                    .child(txt("Перепроверить по описанию", 11.5, 500., MUTED)),
            );
        }
        return el().w_full().h_full().child(card.absolute(6., 6.));
    }

    // Saved guide HUD
    if let Some(g) = m.active_saved_guide() {
        let p = g.plan();
        let tab_name = ["Дерево", "Экипировка", "Камни", "Гайд"][m.hud_tab.min(3)];
        let mut card = col()
            .w(352.)
            .padding(14.)
            .gap(10.)
            .fill(c(0x0b0e13).alpha(0.95))
            .radius(8.)
            .border(1., c(ACTIVE_BORDER))
            .child(
                row().w_full().items_center().justify_between().child(
                    row()
                        .gap(10.)
                        .items_center()
                        .child(guide_avatar(&g.ascendancy, 32.))
                        .child(
                            col()
                                .gap(1.)
                                .child(txt(&g.title, 14.5, 600., INK).w(210.).max_lines(1))
                                .child(txt(
                                    format!("{} · {tab_name}", g.current().label),
                                    11.5,
                                    550.,
                                    GOLD,
                                )),
                        ),
                ),
            )
            .child(rule(324.));

        match m.hud_tab {
            0 => {
                card = card
                    .child(txt(
                        format!("{} пассивок · {} умений", p.nodes(), p.skill_groups().len()),
                        13.,
                        550.,
                        INK,
                    ))
                    .child(txt(
                        format!("P → Планировщик → «{}»", g.planner_name()),
                        12.,
                        450.,
                        SUB,
                    ));
            }
            1 if !m.item.is_empty() => {
                card = card.child(item_card(&m.item, false));
            }
            1 => {
                let weapon_tip = p.slots("Weapon1");
                let text_line = if weapon_tip.is_empty() {
                    m.prefs.keys().hint()
                } else {
                    weapon_tip.lines().take(2).collect::<Vec<_>>().join(" · ")
                };
                card = card.child(txt(text_line, 12.5, 450., INK).w(324.).wrap().max_lines(3));
            }
            2 => {
                let skills = p
                    .skills()
                    .into_iter()
                    .take(6)
                    .collect::<Vec<_>>()
                    .join(" · ");
                card = card.child(txt(skills, 12.5, 500., INK).w(324.).wrap().max_lines(4));
            }
            _ => {
                card = card.child(txt(format!("Автор: {}", g.author), 12.5, 500., SUB));
            }
        }
        if let Some(z) = m.zone_hint
            && m.prefs.zone_hints
        {
            card = card.child(zone_banner(z));
        }
        if m.auto_notice.is_some() {
            card = card.child(txt(&m.auto_text, 11.5, 600., GOLD));
        }
        card = card.child(rule(324.)).child(txt(
            if m.preview {
                "Предпросмотр HUD".to_owned()
            } else {
                m.prefs.keys().footer()
            },
            11.,
            500.,
            MUTED,
        ));
        return el().w_full().h_full().child(card.absolute(6., 6.));
    }

    // Built-in route HUD
    let b = m.build();
    let r = b.route();
    let p = m.step();
    let tab_name = ["Дерево", "Экипировка", "Камни", "Мета 1.0"][m.hud_tab.min(3)];

    let mut main = col()
        .w(352.)
        .padding(14.)
        .gap(10.)
        .fill(c(0x0b0e13).alpha(0.95))
        .radius(8.)
        .border(1., c(ACTIVE_BORDER))
        .child(
            row()
                .items_center()
                .gap(10.)
                .child(gem(m.prefs.index, 0, 34.))
                .child(
                    col()
                        .gap(1.)
                        .child(txt(b.name, 15., 600., INK))
                        .child(txt(tab_name, 11.5, 550., GOLD)),
                ),
        )
        .child(rule(324.));

    match m.hud_tab {
        0 => {
            let focus = &r.steps[p];
            let caption = hint(focus);
            main = main
                .child(
                    row()
                        .gap(10.)
                        .items_center()
                        .child(frame(focus, 40., b.color))
                        .child(
                            col()
                                .gap(2.)
                                .child(txt(
                                    format!("Шаг {} из {}", p + 1, r.steps.len()),
                                    11.5,
                                    600.,
                                    b.color,
                                ))
                                .child(txt(caption, 13.5, 550., INK).w(268.).wrap()),
                        ),
                )
                .child(
                    el().size(324., 2.).fill(c(LINE)).child(
                        el().size(324. * (p + 1) as f32 / r.steps.len() as f32, 2.)
                            .fill(c(b.color)),
                    ),
                );
            if let Some(n) = r.steps.iter().skip(p + 1).find(|n| n.major) {
                main = main.child(txt(format!("Далее: {}", n.name), 12., 450., SUB));
            }
        }
        1 => {
            if m.item.is_empty() {
                for j in [0, 1, 4] {
                    main = main.child(
                        txt(
                            format!("{} · {}", SLOTS[j].1, b.gear_hint(j)),
                            12.5,
                            450.,
                            INK,
                        )
                        .w(324.)
                        .wrap(),
                    );
                }
            } else {
                main = main.child(item_card(&m.item, false));
            }
        }
        3 => {
            let mut list = col().gap(4.);
            for (j, name) in [
                "Concussive Trap",
                "Cyclone",
                "Explosive Grenade",
                "Ice Shot",
                "Skeletal Arsonist",
                "Ледяная стая",
            ]
            .iter()
            .enumerate()
            {
                let i = [1, 2, 4, 0, 3, 5][j];
                let rank = m.ranks.tier(BUILDS[i].asc);
                list = list.child(
                    row()
                        .gap(8.)
                        .items_center()
                        .child(art::gem(i, 0, 20.).radius(3.))
                        .child(txt(rank, 12., 600., GOLD).w(14.))
                        .child(
                            txt(
                                *name,
                                12.,
                                550.,
                                if m.prefs.index == i { b.color } else { INK },
                            )
                            .w(136.),
                        )
                        .child(txt(BUILDS[i].asc, 11., 450., SUB)),
                );
            }
            main = main.child(list);
        }
        _ => {
            let mut icons = row().gap(8.);
            for g in 0..4 {
                icons = icons.child(gem(m.prefs.index, g, 32.));
            }
            main = main
                .child(icons)
                .child(txt(b.plan, 12.5, 450., INK).w(324.).wrap());
        }
    }

    if let Some(z) = m.zone_hint
        && m.prefs.zone_hints
    {
        main = main.child(zone_banner(z));
    }
    if m.auto_notice.is_some() {
        main = main.child(txt(&m.auto_text, 11.5, 600., GOLD).w(324.).wrap());
    }
    main = main.child(rule(324.)).child(txt(
        if m.preview {
            "Предпросмотр HUD".to_owned()
        } else {
            m.prefs.keys().footer()
        },
        11.,
        500.,
        MUTED,
    ));
    el().w_full().h_full().child(main.absolute(6., 6.))
}

pub(super) fn view(s: &State, _: &mut Cx<State>) -> El {
    if s.hud { panel(&s.view) } else { desktop(s) }
}
