use super::*;
use rune::{Color, Cursor, Cx, El, Family, LineCap, Shape, TextStyle, canvas, col, el, row, text};
pub const BG: u32 = 0x101419;
pub const PANEL: u32 = 0x191f25;
const EDGE: u32 = 0x343a3e;
pub const INK: u32 = 0xf5f0e5;
pub const FADE: u32 = 0xa9b1b8;
pub const GOLD: u32 = 0xe6bf80;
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
pub fn label(t: impl AsRef<str>) -> El {
    txt(t, 12.5, 450., FADE)
}
pub fn eyebrow(t: &str, color: u32) -> El {
    text(t)
        .font(TextStyle::new(10.5, 650.).tracking(1.35))
        .color(c(color))
}
fn rule(w: f32) -> El {
    el().size(w, 1.).fill(c(EDGE))
}
pub fn action(e: El, key: impl AsRef<str>, f: impl Fn(&mut Model) + 'static) -> El {
    e.key(key.as_ref().to_string())
        .role("button")
        .focusable(true)
        .cursor(Cursor::Pointer)
        .hover(c(0x2a363e))
        .press(c(0x354653))
        .on_press(move |s: &mut State| change(&s.shared, |m| f(m)))
}
pub fn button(name: &str, w: f32, key: &str, f: impl Fn(&mut Model) + 'static) -> El {
    action(
        el().size(w, 36.)
            .center()
            .radius(4.)
            .fill(c(0x20262d))
            .border(1., c(0x43484d))
            .child(txt(name, 13., 550., INK)),
        key,
        f,
    )
}
pub fn open(url: &str) {
    let _ = std::process::Command::new("explorer.exe").arg(url).spawn();
}
fn crest() -> El {
    let d = "M22 1 L27 17 L43 22 L27 27 L22 43 L17 27 L1 22 L17 17 Z M22 11 L26 22 L22 33 L18 22 Z M8 16 A15 15 0 0 1 16 8 M28 8 A15 15 0 0 1 36 16 M36 28 A15 15 0 0 1 28 36 M16 36 A15 15 0 0 1 8 28";
    canvas(
        Shape::new()
            .stroke_svg(d, 1.4, LineCap::Round, c(GOLD))
            .view_box(44., 44.),
    )
    .size(40., 40.)
}
fn gem(i: usize, k: usize, w: f32) -> El {
    el().size(w, w)
        .radius(5.)
        .fill(c(0x06080a))
        .border(1., c(0x867355))
        .center()
        .child(art::gem(i, k, w - 5.).radius(3.))
}
fn rail(m: &Model) -> El {
    let mut e = el()
        .size(296., 686.)
        .fill(c(0x0b0e12))
        .child(crest().absolute(20., 18.))
        .child(
            text("COMPASS")
                .font(TextStyle::new(19., 700.).tracking(2.6))
                .color(c(INK))
                .absolute(72., 17.),
        )
        .child(eyebrow("PATH OF EXILE  II", GOLD).absolute(73., 44.))
        .child(
            action(
                el().size(75., 31.)
                    .radius(4.)
                    .center()
                    .fill(c(if m.tab == 8 { 0x3e3324 } else { PANEL }))
                    .child(txt("Бинды", 13., 600., GOLD)),
                "bindings",
                bindings::open,
            )
            .absolute(202., 23.),
        )
        .child(rule(252.).absolute(22., 76.))
        .child(eyebrow("МОИ БИЛДЫ", FADE).absolute(24., 98.))
        .child(
            action(
                el().size(130., 30.)
                    .radius(4.)
                    .center()
                    .fill(c(if m.tab == 7 { 0x3e3324 } else { PANEL }))
                    .child(txt("Мой герой   ›", 13., 600., GOLD)),
                "my-hero",
                |m| m.tab = 7,
            )
            .absolute(148., 87.),
        );
    for (order, i) in [5, 0, 1, 2, 3, 4].into_iter().enumerate() {
        let b = &BUILDS[i];
        let chosen = i == m.prefs.index && m.tab < 3 && m.online().is_none();
        let mut card = el()
            .size(272., 62.)
            .radius(5.)
            .child(gem(i, 0, 43.).absolute(12., 9.))
            .child(txt(b.name, 15., 600., if chosen { GOLD } else { INK }).absolute(68., 10.))
            .child(txt(format!("{}  ·  {}", b.class, b.asc), 11.5, 450., FADE).absolute(68., 34.));
        if chosen {
            card = card.fill(c(0x27241f)).border(1., c(0x5d503b)).child(
                el().size(3., 34.)
                    .radius(1.)
                    .fill(c(GOLD))
                    .absolute(0., 14.),
            )
        }
        e = e.child(
            action(card, format!("build-{i}"), move |m| {
                m.prefs.online = false;
                m.prefs.index = i;
                m.tab = 0;
                m.hud_tab = 0;
                m.status.clear();
                m.item.clear()
            })
            .absolute(12., 124. + order as f32 * 64.),
        );
    }
    e = e
        .child(rule(252.).absolute(22., 516.))
        .child(eyebrow("КАТАЛОГИ", FADE).absolute(24., 533.));
    if !m.variants.is_empty() {
        e = e.child(
            action(
                el().size(110., 25.)
                    .radius(4.)
                    .center()
                    .child(label("poe.ninja  ↗")),
                "ninja",
                |_| open("https://poe.ninja/poe2/builds"),
            )
            .absolute(171., 526.),
        )
    }
    for (i, (name, meta)) in [
        ("Тир-лист  1.0", "27 классов"),
        ("Билды Mobalytics", "›"),
        if m.variants.is_empty() {
            ("Статистика poe.ninja", "↗")
        } else {
            ("Варианты билда", "›")
        },
    ]
    .iter()
    .enumerate()
    {
        let mut line = el()
            .size(270., 38.)
            .radius(4.)
            .child(txt(name, 14., 550., if i == 0 { GOLD } else { INK }).absolute(12., 9.))
            .child(label(meta).absolute(if i == 0 { 175. } else { 243. }, 10.));
        if m.tab == [3, 6, 5][i] {
            line = line.fill(c(0x29251e))
        }
        e = e.child(
            action(line, format!("catalog-{i}"), move |m| match i {
                0 => m.tab = 3,
                1 => {
                    if m.guides.is_empty() {
                        m.list(web::HOME, "Все классы")
                    } else {
                        m.tab = 6;
                        m.notice.clear()
                    }
                }
                2 if !m.variants.is_empty() => {
                    m.tab = 5;
                    m.notice.clear()
                }
                _ => open("https://poe.ninja/poe2/builds"),
            })
            .absolute(12., 552. + i as f32 * 39.),
        );
    }
    e
}
fn hero(m: &Model) -> El {
    let b = m.build();
    let i = m.prefs.index;
    let mut e = el()
        .size(744., 172.)
        .clip_rounded(0.)
        .fill(c(0x10151c))
        .child(art::portrait(i, 450.).absolute(296., -57.))
        .child(
            el().size(744., 172.)
                .linear_gradient(
                    0.,
                    [
                        (0., c(BG)),
                        (0.45, c(BG)),
                        (0.74, c(BG).alpha(0.0)),
                        (1., c(BG).alpha(0.16)),
                    ],
                )
                .absolute(0., 0.),
        )
        .child(
            el().size(744., 60.)
                .gradient(c(BG).alpha(0.0), c(BG))
                .absolute(0., 112.),
        )
        .child(
            eyebrow(
                &format!(
                    "{}     /     {}",
                    b.class.to_uppercase(),
                    b.asc.to_uppercase()
                ),
                GOLD,
            )
            .absolute(30., 22.),
        )
        .child(head(b.name, 36.).absolute(28., 45.));
    for g in 0..4 {
        e = e.child(gem(i, g, 38.).absolute(30. + g as f32 * 47., 107.))
    }
    let detail = if i == 5 {
        "Холод  ·  Волколак  ·  Призыв"
    } else {
        "Камни сборки"
    };
    e.child(txt(detail, 13., 500., INK).absolute(228., 118.))
}
fn tabs(m: &Model) -> El {
    let mut e = el().size(688., 51.).child(rule(688.).absolute(0., 50.));
    for (i, (t, x, w)) in [
        ("Дерево", 0., 88.),
        ("Экипировка", 105., 124.),
        ("Камни", 245., 85.),
    ]
    .into_iter()
    .enumerate()
    {
        let active = i == m.tab;
        e = e.child(
            action(
                el().size(w, 39.).center().radius(4.).child(txt(
                    t,
                    14.,
                    600.,
                    if active { GOLD } else { FADE },
                )),
                format!("tab-{i}"),
                move |m| {
                    m.tab = i;
                    m.hud_tab = i;
                    m.item.clear()
                },
            )
            .absolute(x, 3.),
        );
        if active {
            e = e.child(el().size(w, 2.).fill(c(GOLD)).absolute(x, 49.))
        }
    }
    e.child(
        action(
            el().size(136., 35.).center().radius(4.).child(txt(
                "Гайд по классу  ↗",
                12.5,
                550.,
                FADE,
            )),
            "guide",
            |m| open(&m.build().url()),
        )
        .absolute(552., 6.),
    )
}
fn frame(n: &Step, w: f32, tint: u32) -> El {
    el().size(w, w)
        .fill(c(0x080c10))
        .radius(w / 2.)
        .border(1.4, c(tint))
        .center()
        .child(art::passive(n, w - 6.))
}
fn map(m: &Model) -> El {
    let b = m.build();
    let r = b.route();
    let pos = m.step();
    let mut points = vec![r.start];
    points.extend(r.steps.iter().map(|n| n.xy));
    let center = points[pos + 1];
    let mut shape = Shape::new();
    for p in &mut points {
        p[0] = 190. + (p[0] - center[0]) * 0.175;
        p[1] = 136. + (p[1] - center[1]) * 0.175;
    }
    for rad in [65., 110., 165., 218.] {
        let ring: Vec<_> = (0..=96)
            .map(|k| {
                let a = k as f32 * std::f32::consts::TAU / 96.;
                [190. + a.cos() * rad, 136. + a.sin() * rad]
            })
            .collect();
        shape = shape.stroke(ring, 0.8, c(0x24303a))
    }
    let mut root = el()
        .size(380., 272.)
        .clip_rounded(7.)
        .fill(c(0x0d1218))
        .border(1., c(EDGE));
    for (i, n) in r.steps.iter().enumerate() {
        let (a, z) = (points[n.parent], points[i + 1]);
        let color = if i < pos {
            GOLD
        } else if i == pos {
            b.color
        } else {
            0x425969
        };
        shape = shape.line(a, z, 4., LineCap::Round, c(0x060a0e)).line(
            a,
            z,
            1.8,
            LineCap::Round,
            c(color),
        );
    }
    root = root.child(
        canvas(shape.view_box(380., 272.))
            .size(380., 272.)
            .absolute(0., 0.),
    );
    for (i, n) in r.steps.iter().enumerate() {
        let [x, y] = points[i + 1];
        if i == pos || x < 6. || x > 374. || y < 5. || y > 267. {
            continue;
        }
        let w = if n.major { 31. } else { 21. };
        root = root.child(
            action(
                frame(n, w, if i < pos { GOLD } else { 0x687a84 }),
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
            .absolute(159., 105.),
    )
    .child(frame(&r.steps[pos], 46., b.color).absolute(167., 113.))
    .child(
        el().size(180., 25.)
            .radius(4.)
            .fill(c(BG).alpha(0.94))
            .center()
            .child(label(format!("Шаг {}  ·  фрагмент дерева", pos + 1)))
            .absolute(9., 237.),
    )
}
fn tree(m: &Model) -> El {
    let b = m.build();
    let r = b.route();
    let p = m.step();
    let mut e = el()
        .size(688., 350.)
        .child(map(m).absolute(0., 0.))
        .child(eyebrow("СЛЕДУЮЩИЕ ЦЕЛИ", FADE).absolute(406., 2.));
    let mut y = 25.;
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
        let card = el()
            .size(284., 56.)
            .radius(5.)
            .fill(c(if now { 0x212c35 } else { PANEL }))
            .child(frame(n, 38., if now { b.color } else { 0x816f52 }).absolute(9., 9.))
            .child(
                txt(
                    format!("ШАГ {:02}", i + 1),
                    10.,
                    650.,
                    if now { b.color } else { FADE },
                )
                .absolute(59., 9.),
            )
            .child(
                txt(name, 13.5, 550., INK)
                    .w(214.)
                    .max_lines(1)
                    .absolute(59., 27.),
            );
        e = e.child(
            action(card, format!("mark-{i}"), move |m| {
                m.prefs.steps[m.prefs.index] = i
            })
            .absolute(404., y),
        );
        y += 62.;
    }
    let current = &r.steps[p];
    let mut sub = hint(current).to_string();
    if b.id == "Druid1" && p == 18 {
        sub = "Вправо от узла урона, к Bastion of the Forest.".into()
    }
    e.child(txt(format!("{:02} / {}", p + 1, r.steps.len()), 14., 650., GOLD).absolute(2., 296.))
        .child(txt(sub, 13.5, 500., INK).w(420.).wrap().absolute(80., 296.))
        .child(button("‹", 43., "prev", |m| m.advance(-1)).absolute(520., 286.))
        .child(button("Далее  ›", 115., "next", |m| m.advance(1)).absolute(573., 286.))
        .child(
            el().size(688., 3.)
                .fill(c(EDGE))
                .child(
                    el().size(688. * (p + 1) as f32 / r.steps.len() as f32, 3.)
                        .fill(c(GOLD)),
                )
                .absolute(0., 340.),
        )
}
fn skills(m: &Model) -> El {
    let b = m.build();
    let mut e = el()
        .size(688., 350.)
        .child(eyebrow("УМЕНИЕ", FADE).absolute(0., 2.))
        .child(
            eyebrow(
                if b.id == "Druid1" {
                    "ПОДДЕРЖКА"
                } else {
                    "РОЛЬ"
                },
                FADE,
            )
            .absolute(360., 2.),
        );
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
        let line = el()
            .size(688., 51.)
            .fill(c(PANEL))
            .radius(4.)
            .child(gem(m.prefs.index, i, 39.).absolute(10., 6.))
            .child(txt(name, 15., 600., INK).absolute(66., 15.))
            .child(txt(note, 14., 500., b.color).absolute(360., 16.));
        e = e.child(line.absolute(0., 25. + i as f32 * 57.))
    }
    e.child(
        txt(b.plan, 14., 500., INK)
            .w(660.)
            .wrap()
            .absolute(1., 270.),
    )
}
fn gear(m: &Model) -> El {
    let b = m.build();
    let mut e = el().size(688., 350.);
    for (i, j) in [0, 1, 2, 3, 4, 5, 6, 8].into_iter().enumerate() {
        let line = el()
            .size(688., 32.)
            .fill(c(if i % 2 == 0 { PANEL } else { BG }))
            .child(
                txt(
                    format!(
                        "{}{}",
                        SLOTS[j].1,
                        if m.prefs.gear.0.contains_key(&j) {
                            "  ✓"
                        } else {
                            ""
                        }
                    ),
                    13.,
                    600.,
                    GOLD,
                )
                .absolute(13., 9.),
            )
            .child(txt(b.gear_hint(j), 13.5, 480., INK).absolute(152., 9.));
        e = e.child(line.absolute(0., i as f32 * 34.))
    }
    e.child(eyebrow("СРАВНЕНИЕ", GOLD).absolute(0., 292.))
        .child(
            button("Настроить бинды", 170., "gear-bindings", bindings::open).absolute(110., 281.),
        )
        .child(
            button(
                "Загрузить комплект   ›",
                218.,
                "equipment-import",
                |m| m.tab = 7,
            )
            .absolute(470., 281.),
        )
        .child(bindings::hover_toggle(m).absolute(288., 281.))
        .child(label(m.prefs.keys().hint()).absolute(0., 327.))
}
fn desktop(m: &Model) -> El {
    if m.tab == 4 {
        return browser(m);
    }
    let base = el()
        .w_full()
        .h_full()
        .fill(c(BG))
        .child(rail(m).absolute(0., 0.))
        .child(el().size(1., 686.).fill(c(EDGE)).absolute(295., 0.));
    if m.tab == 8 {
        return base.child(bindings::view(m).key("settings").absolute(296., 0.));
    }
    if m.tab == 7 {
        return base.child(pob::view(m).key("character").absolute(296., 0.));
    }
    if m.tab == 6 {
        return base.child(catalog::guides(m).key("guides").absolute(296., 0.));
    }
    if m.tab == 5 {
        return base.child(variants(m).key("variants").absolute(296., 0.));
    }
    if m.tab == 3 {
        return base.child(catalog::view(m).key("catalog").absolute(296., 0.));
    }
    let content = match m.tab {
        1 => gear(m),
        2 => skills(m),
        _ => tree(m),
    };
    base.child(hero(m).absolute(296., 0.))
        .child(tabs(m).absolute(324., 163.))
        .child(content.key(format!("page-{}", m.tab)).absolute(324., 232.))
        .child(rule(688.).absolute(324., 585.))
        .child(
            button(
                if m.preview {
                    "Скрыть панель"
                } else {
                    "Предпросмотр"
                },
                144.,
                "preview",
                |m| {
                    m.preview = !m.preview;
                    m.hidden = false;
                    m.hud_tab = m.tab
                },
            )
            .absolute(324., 604.),
        )
        .child(
            txt(
                if m.status.is_empty() {
                    format!(
                        "{} Панель   {} Раздел   {} Вещь",
                        m.prefs.keys().name(Panel),
                        m.prefs.keys().name(Tab),
                        m.prefs.keys().shortcut(Compare)
                    )
                } else {
                    m.status.clone()
                },
                12.,
                500.,
                FADE,
            )
            .w(296.)
            .wrap()
            .absolute(482., 612.),
        )
        .child(
            el().size(218., 42.)
                .radius(4.)
                .fill(c(GOLD))
                .hover(c(0xffda9b))
                .press(c(0xc69c62))
                .key("install")
                .cursor(Cursor::Pointer)
                .center()
                .child(txt("Добавить в PoE 2", 14., 700., BG))
                .on_press(|s: &mut State| change(&s.shared, Model::install))
                .absolute(794., 601.),
        )
        .child(
            txt(
                format!(
                    "{} Билд   ·   {} Сторона панели   ·   {} Вперёд   ·   {} Назад",
                    m.prefs.keys().name(CycleBuild),
                    m.prefs.keys().name(Side),
                    m.prefs.keys().name(Next),
                    m.prefs.keys().name(Prev)
                ),
                12.,
                500.,
                FADE,
            )
            .absolute(324., 655.),
        )
}
fn panel(m: &Model) -> El {
    if !m.preview && (!m.active || m.hidden) {
        return el().w_full().h_full();
    }
    let from_hover = m.prefs.hover && !m.sim.hover_text.is_empty() && m.item.is_empty();
    let from_copy = m.hud_tab == 1 && m.item.starts_with("PoB ·");
    if m.active && (from_hover || from_copy) {
        let card = col()
            .w(350.)
            .padding(14.)
            .gap(9.)
            .fill(c(0x0b0e12).alpha(0.96))
            .radius(6.)
            .border(1., c(0x7d6948))
            .child(eyebrow(
                if from_hover {
                    "ПРИМЕРКА    /    С ЭКРАНА"
                } else {
                    "ПРИМЕРКА    /    ИЗ ОПИСАНИЯ"
                },
                GOLD,
            ))
            .child(item_card(if from_hover {
                &m.sim.hover_text
            } else {
                &m.item
            }));
        let card = if from_hover {
            card.child(label(format!(
                "{}   ·   Проверить по описанию",
                m.prefs.keys().shortcut(Compare)
            )))
        } else {
            card
        };
        return el().w_full().h_full().child(card.absolute(4., 4.));
    }
    let b = m.build();
    let r = b.route();
    let p = m.step();
    if let Some(p) = m.online() {
        return online_panel(m, p);
    }
    let mut main = col()
        .w(350.)
        .padding(14.)
        .gap(10.)
        .fill(c(0x0b0e12).alpha(0.95))
        .radius(6.)
        .border(1., c(0x7d6948))
        .child(
            row()
                .items_center()
                .gap(11.)
                .child(gem(m.prefs.index, 0, 38.))
                .child(col().gap(2.).child(head(b.name, 19.)).child(eyebrow(
                    ["ДЕРЕВО", "ЭКИПИРОВКА", "КАМНИ", "МЕТА НА СТАРТЕ"][m.hud_tab],
                    GOLD,
                ))),
        )
        .child(rule(320.));
    match m.hud_tab {
        0 => {
            let focus = &r.steps[p];
            let caption = if p == 18 && b.id == "Druid1" {
                "Область действия • вправо от узла урона"
            } else {
                hint(focus)
            };
            main = main
                .child(
                    row()
                        .gap(11.)
                        .items_center()
                        .child(frame(focus, 42., b.color))
                        .child(
                            col()
                                .gap(3.)
                                .child(txt(
                                    format!("Шаг {} из {}", p + 1, r.steps.len()),
                                    12.,
                                    600.,
                                    b.color,
                                ))
                                .child(txt(caption, 14., 550., INK).w(264.).wrap()),
                        ),
                )
                .child(
                    el().size(320., 2.).fill(c(EDGE)).child(
                        el().size(320. * (p + 1) as f32 / r.steps.len() as f32, 2.)
                            .fill(c(b.color)),
                    ),
                );
            if let Some(n) = r.steps.iter().skip(p + 1).find(|n| n.major) {
                main = main.child(label(format!("Далее  ·  {}", n.name)))
            }
            main = main.child(label(format!(
                "{} Вперёд    {} Назад",
                m.prefs.keys().name(Next),
                m.prefs.keys().name(Prev)
            )));
        }
        1 => {
            if m.item.is_empty() {
                for j in [0, 1, 4] {
                    main = main.child(
                        txt(
                            format!("{}  ·  {}", SLOTS[j].1, b.gear_hint(j)),
                            13.,
                            500.,
                            INK,
                        )
                        .w(320.)
                        .wrap(),
                    )
                }
            } else {
                main = main.child(item_card(&m.item))
            }
            main = main.child(label(m.prefs.keys().hint()));
        }
        3 => {
            let mut list = col().gap(3.);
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
                        .child(art::gem(i, 0, 22.).radius(3.))
                        .child(txt(rank, 12., 650., GOLD).w(12.))
                        .child(
                            txt(
                                *name,
                                12.,
                                550.,
                                if m.prefs.index == i { b.color } else { INK },
                            )
                            .w(130.),
                        )
                        .child(txt(BUILDS[i].asc, 11., 450., FADE)),
                );
            }
            main = main.child(list).child(txt(
                "Тир восхождения на старте • Mobalytics, 1.0",
                11.,
                500.,
                FADE,
            ));
        }
        _ => {
            let mut icons = row().gap(8.);
            for g in 0..4 {
                icons = icons.child(gem(m.prefs.index, g, 35.))
            }
            main = main
                .child(icons)
                .child(txt(b.plan, 14., 500., INK).w(320.).wrap());
        }
    }
    if m.auto_notice.is_some() {
        main = main.child(txt(&m.auto_text, 12., 600., GOLD).w(320.).wrap())
    }
    main = main.child(rule(320.)).child(txt(
        if m.preview {
            "Предпросмотр   /   Закрой в Compass".to_owned()
        } else {
            m.prefs.keys().footer()
        },
        12.,
        500.,
        FADE,
    ));
    el().w_full().h_full().child(main.absolute(4., 4.))
}
pub(super) fn view(s: &State, _: &mut Cx<State>) -> El {
    if s.hud {
        panel(&s.view)
    } else {
        desktop(&s.view)
    }
}

fn browser(m: &Model) -> El {
    let mut e=el().w_full().h_full().fill(c(BG))
   .child(button("‹  Compass",105.,"leave",|m|{m.tab=if !m.guides.is_empty(){6}else if m.online().is_some(){5}else{0};m.notice.clear()}).absolute(14.,13.))
   .child(button("Назад",76.,"back",|m|m.cmd="back".into()).absolute(129.,13.))
   .child(button("Каталог",92.,"browse",|m|m.browse(web::HOME)).absolute(215.,13.))
   .child(button("Обновить",99.,"reload",|m|m.cmd="reload".into()).absolute(317.,13.))
   .child(eyebrow("MOBALYTICS   /   POE 2",GOLD).absolute(453.,24.))
   .child(action(el().size(205.,38.).fill(c(0x604622)).radius(4.).center().child(txt("Получить билд  ›",15.,650.,INK)),"download",|m|{m.cmd="export".into();m.notice="Проверяем гайд…".into()}).absolute(820.,12.))
   .child(label("Запускаем Microsoft Edge WebView2…").absolute(400.,316.))
   .child(txt(if m.notice.is_empty(){"Открой гайд и нажми «Получить билд». Если вариантов несколько, выбери этап прокачки."}else{&m.notice},13.,500.,GOLD).absolute(18.,658.));
    if !m.variants.is_empty() {
        e = e.child(button("Варианты", 108., "saved", |m| m.tab = 5).absolute(699., 13.))
    }
    e
}
fn variants(m: &Model) -> El {
    let mut e = el()
        .size(744., 686.)
        .fill(c(BG))
        .child(eyebrow("MOBALYTICS    /    ЭКСПОРТ В ИГРУ", GOLD).absolute(28., 28.))
        .child(head("Варианты билда", 32.).absolute(28., 52.))
        .child(
            button("‹   К гайду", 130., "return-web", |m| {
                let url = m
                    .variants
                    .first()
                    .map(import::Plan::url)
                    .unwrap_or(web::HOME)
                    .to_owned();
                m.browse(&url)
            })
            .absolute(583., 46.),
        )
        .child(
            txt(
                if m.notice.is_empty() {
                    "Выбери вариант для планировщика PoE 2."
                } else {
                    &m.notice
                },
                14.,
                500.,
                GOLD,
            )
            .w(684.)
            .wrap()
            .absolute(30., 108.),
        );
    for (j, p) in m.variants.iter().enumerate().skip(m.page * 6).take(6) {
        let active = m.online() == Some(p);
        let card = el()
            .size(685., 58.)
            .fill(c(if active { 0x24352e } else { PANEL }))
            .radius(5.)
            .child(
                txt(p.name(), 15., 600., INK)
                    .w(503.)
                    .max_lines(1)
                    .absolute(16., 8.),
            )
            .child(
                label(format!(
                    "{}    ·    {} пассивок    ·    {} умений",
                    p.author(),
                    p.nodes(),
                    p.skills().len()
                ))
                .w(500.)
                .max_lines(1)
                .absolute(16., 32.),
            )
            .child(
                txt(
                    if active {
                        "Выбрано"
                    } else {
                        "В игру   ›"
                    },
                    14.,
                    600.,
                    if active { 0x96dac0 } else { GOLD },
                )
                .absolute(550., 19.),
            );
        e = e.child(
            action(card, format!("plan{j}"), move |m| m.choose(j))
                .absolute(29., 153. + (j % 6) as f32 * 64.),
        )
    }
    if m.page > 0 {
        e = e.child(button("‹ Назад", 90., "page-prev", |m| m.page -= 1).absolute(29., 542.))
    }
    if (m.page + 1) * 6 < m.variants.len() {
        e = e.child(button("Ещё ›", 90., "page-next", |m| m.page += 1).absolute(623., 542.))
    }
    e.child(rule(686.).absolute(29., 587.))
        .child(
            label("В игре открой дерево (P) и выбери «Compass • Mobalytics». При смене этапа")
                .absolute(30., 604.),
        )
        .child(
            label("обновляется этот же план. Если дерево не изменилось, выбери его повторно.")
                .absolute(30., 625.),
        )
        .child(txt(m.prefs.keys().hint(), 12., 550., GOLD).absolute(30., 654.))
}
fn item_card(item: &str) -> El {
    let (title, details) = item.split_once('\n').unwrap_or((item, ""));
    if title.starts_with("PoB ·") {
        let mut iter = details.lines();
        let verdict = iter.next().unwrap_or("");
        let tip = iter.next().unwrap_or("");
        let color = if verdict.starts_with("Стоит") || verdict.starts_with("Лучше") {
            0x98dfba
        } else if verdict.starts_with("Оставь текущую") || verdict.starts_with("Пока не надевай")
        {
            0xf19480
        } else {
            GOLD
        };
        let mut card = col()
            .gap(4.)
            .child(txt(verdict, 18., 700., color).w(320.).max_lines(1))
            .child(txt(tip, 13., 500., INK).w(320.).wrap().max_lines(2))
            .child(rule(320.))
            .child(txt(title, 12., 550., FADE).w(320.).max_lines(1));
        for line in iter.take(6) {
            let gain = line.contains('+');
            let loss = line.contains('-');
            let tint = match (gain, loss) {
                (true, false) => 0x98dfba,
                (false, true) => 0xf19480,
                (true, true) => GOLD,
                _ => INK,
            };
            card = card.child(txt(line, 13., 550., tint).w(320.).wrap().max_lines(2));
        }
        return card;
    }
    let tint = if title.to_lowercase().contains("лучше") {
        0x98dfba
    } else if title.to_lowercase().contains("хуже") {
        0xf19480
    } else {
        GOLD
    };
    col()
        .gap(7.)
        .child(txt(title, 15., 650., tint).w(320.).wrap())
        .child(txt(details, 13.5, 500., INK).w(320.).wrap().max_lines(6))
}
fn online_panel(m: &Model, p: &import::Plan) -> El {
    let title = match m.hud_tab {
        0 => "ДЕРЕВО",
        1 => "ЭКИПИРОВКА",
        2 => "КАМНИ",
        _ => "ГАЙД",
    };
    let body = match m.hud_tab {
        0 => format!(
            "{} пассивок   ·   {} умений\nP → Планировщик билдов\nВыбери «Compass • Mobalytics»",
            p.nodes(),
            p.skills().len()
        ),
        1 if !m.item.is_empty() => m.item.clone(),
        1 => format!(
            "{}\n{}",
            p.slots("Weapon1")
                .lines()
                .take(2)
                .collect::<Vec<_>>()
                .join("\n"),
            m.prefs.keys().hint()
        ),
        2 => p
            .skills()
            .into_iter()
            .take(7)
            .collect::<Vec<_>>()
            .join("   ·   "),
        _ => format!(
            "Автор   ·   {}\nВарианты прокачки доступны в Compass.",
            p.author()
        ),
    };
    let card = col()
        .w(350.)
        .padding(14.)
        .gap(9.)
        .fill(c(0x0b0e12).alpha(0.96))
        .radius(6.)
        .border(1., c(0x7d6948))
        .child(eyebrow(&format!("MOBALYTICS    /    {title}"), GOLD))
        .child(txt(p.name(), 16., 650., INK).w(320.).wrap().max_lines(2))
        .child(rule(320.))
        .child(if m.hud_tab == 1 && !m.item.is_empty() {
            item_card(&body)
        } else {
            txt(body, 14., 500., INK).w(320.).wrap().max_lines(8)
        })
        .child(rule(320.))
        .child(label(m.prefs.keys().footer()));
    let card = if m.auto_notice.is_some() {
        card.child(txt(&m.auto_text, 12., 600., GOLD).w(320.).wrap())
    } else {
        card
    };
    el().w_full().h_full().child(card.absolute(4., 4.))
}
