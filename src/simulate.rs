//! Single-flight offline PoB comparison. New requests supersede older results.
use super::{Model, Shared, change, translate};
mod advice;
use serde::Deserialize;
use std::{
    io::{BufRead, BufReader, Write},
    process::{Child, Command, Stdio},
    sync::{Arc, Mutex, mpsc},
    thread,
    time::{Duration, Instant},
};

#[derive(Default, Clone, PartialEq)]
pub struct State {
    pub snapshot: Option<Arc<str>>,
    pub hover_text: String,
    pub until: Option<Instant>,
    seq: u64,
    pending: Option<Arc<Task>>,
    current: Option<Arc<Task>>,
    result: Option<Arc<ResultSet>>,
    error: String,
    busy: bool,
    pub open: bool,
    second: bool,
    wolves: Option<u32>,
}
impl State {
    pub fn end_hover(&mut self) {
        if !self.hover_text.is_empty() {
            self.hover_text.clear();
            if self.busy && self.current.as_ref().is_some_and(|t| t.hover) {
                self.cancel()
            }
        }
    }
    pub fn cancel(&mut self) {
        self.hover_text.clear();
        self.seq = self.seq.wrapping_add(1);
        self.pending = None;
        self.until = None;
        self.busy = false;
    }
    pub fn forget(&mut self) {
        self.cancel();
        self.current = None;
        self.result = None;
        self.second = false;
        self.error.clear();
    }
    fn enqueue(&mut self, task: Task) {
        let t = Arc::new(task);
        self.current = Some(t.clone());
        self.pending = Some(t);
        self.busy = true;
        self.error.clear();
    }
    pub fn invalidate(&mut self) {
        self.forget();
        self.open = false;
        self.wolves = None;
        self.snapshot = None;
    }
}
#[derive(Clone, PartialEq)]
struct Task {
    wolves: Option<u32>,
    panel: bool,
    hover: bool,
    seq: u64,
    snapshot: Arc<str>,
    skill: String,
    slot: usize,
    raw: String,
    mods: usize,
    fallback: String,
}
pub fn skill(m: &Model) -> Option<&str> {
    let list = &m.prefs.hero.skills;
    [m.prefs.dps_skill.as_str(), "Lunar Assault", "Shred"]
        .into_iter()
        .filter(|s| !s.is_empty())
        .find_map(|s| list.iter().find(|g| g.name == s))
        .or_else(|| list.first())
        .map(|g| g.name.as_str())
}
fn approximate(reason: &str, text: &str) -> String {
    format!("Ориентир без PoB\n{reason}\n{text}")
}
pub fn request(m: &mut Model, slot: usize, text: &str, fallback: String) -> String {
    m.sim.forget();
    let Some(snapshot) = m.sim.snapshot.clone() else {
        return approximate("Нужна синхронизация героя", &fallback);
    };
    let Some(skill) = skill(m).map(str::to_owned) else {
        return approximate("Нет активного умения", &fallback);
    };
    let candidate = match translate::convert(text) {
        Ok(x) => x,
        Err(reason) => {
            m.sim.error = reason.into();
            return approximate(reason, &fallback);
        }
    };
    let msg = format!("PoB · {skill}\nСчитаю замену предмета…");
    m.sim.enqueue(Task {
        wolves: m.sim.wolves,
        panel: false,
        hover: false,
        seq: m.sim.seq,
        snapshot,
        skill,
        slot,
        raw: candidate.raw,
        mods: candidate.mods,
        fallback,
    });
    m.sim.until = Some(Instant::now() + Duration::from_secs(22));
    msg
}
#[cfg_attr(not(windows), allow(dead_code))]
pub fn hover_request(m: &mut Model, slot: usize, item: translate::Candidate) -> String {
    let Some(snapshot) = m.sim.snapshot.clone() else {
        return "Жду обновления героя через PoB…".into();
    };
    let Some(skill) = skill(m).map(str::to_owned) else {
        return "Выбери умение для DPS в «Мой герой».".into();
    };
    m.sim.forget();
    m.sim.enqueue(Task {
        wolves: m.sim.wolves,
        panel: false,
        hover: true,
        seq: m.sim.seq,
        snapshot,
        skill,
        slot,
        raw: item.raw,
        mods: item.mods,
        fallback: String::new(),
    });
    "PoB считает замену…".into()
}

#[derive(Default, Clone, Deserialize, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
struct Values {
    move_speed: Option<f64>,
    spirit: Option<f64>,
    req_str: Option<f64>,
    req_dex: Option<f64>,
    req_int: Option<f64>,
    total: f64,
    pets: f64,
    pack: f64,
    wolves: u32,
    cap: u32,
    others: u32,
    wolfhp: Option<f64>,
    wolfhit: Option<f64>,
    armour: Option<f64>,
    evasion: Option<f64>,
    block: Option<f64>,
    evade: Option<f64>,
    firehit: Option<f64>,
    coldhit: Option<f64>,
    lighthit: Option<f64>,
    chaoshit: Option<f64>,
    dps: Option<f64>,
    ehp: Option<f64>,
    phys: Option<f64>,
    hp: Option<f64>,
    es: Option<f64>,
    fire: Option<f64>,
    cold: Option<f64>,
    light: Option<f64>,
    chaos: Option<f64>,
    str: Option<f64>,
    dex: Option<f64>,
    int: Option<f64>,
}

#[derive(Deserialize, PartialEq, Debug)]
struct ResultSet {
    #[serde(default, rename = "levelGap")]
    level_gap: u32,
    quality: Option<Values>,
    rune: Option<Values>,
    #[serde(default, rename = "runeLabel")]
    rune_label: Option<String>,
    base: Option<String>,
    before: Option<Values>,
    after: Option<Values>,
    second: Option<Values>,
    set: Option<usize>,
    error: Option<String>,
}

pub fn seed_demo(m: &mut Model) {
    let before = Values {
        total: 1420.,
        dps: Some(890.),
        pack: 530.,
        pets: 530.,
        wolves: 4,
        cap: 4,
        wolfhp: Some(1120.),
        wolfhit: Some(132.5),
        ehp: Some(4250.),
        hp: Some(1180.),
        es: Some(240.),
        armour: Some(1840.),
        evasion: Some(420.),
        block: Some(0.),
        evade: Some(12.4),
        phys: Some(1680.),
        firehit: Some(2450.),
        coldhit: Some(3120.),
        lighthit: Some(2180.),
        chaoshit: Some(1420.),
        fire: Some(62.),
        cold: Some(75.),
        light: Some(54.),
        chaos: Some(12.),
        move_speed: Some(1.2),
        ..Default::default()
    };
    let after = Values {
        total: 1648.,
        dps: Some(1052.),
        pack: 596.,
        pets: 596.,
        ehp: Some(4410.),
        hp: Some(1245.),
        phys: Some(1740.),
        fire: Some(74.),
        ..before.clone()
    };
    let mut quality = after.clone();
    quality.total = 1753.;
    m.sim.current = Some(Arc::new(Task {
        wolves: None,
        panel: false,
        hover: true,
        seq: 1,
        snapshot: "{}".into(),
        skill: "Lunar Assault".into(),
        slot: 0,
        raw: "Rarity: Rare".into(),
        mods: 4,
        fallback: String::new(),
    }));
    m.sim.result = Some(Arc::new(ResultSet {
        level_gap: 0,
        quality: Some(quality),
        rune: None,
        rune_label: None,
        base: Some("Alpha Talisman".into()),
        before: Some(before),
        after: Some(after),
        second: None,
        set: Some(1),
        error: None,
    }));
}

fn diff(a: Option<f64>, b: Option<f64>) -> String {
    match (a, b) {
        (Some(0.), Some(0.)) => "0%".into(),
        (Some(x), Some(y)) if x > 0. && y >= 0. => {
            let percent = (y - x) * 100. / x;
            if percent.abs() < 0.05 {
                "0%".into()
            } else {
                format!("{percent:+.1}%")
            }
        }
        _ => "н/д".into(),
    }
}
fn pair(label: &str, a: Option<f64>, b: Option<f64>, digits: usize) -> String {
    match (a, b) {
        (Some(0.), Some(y)) if y > 0. => format!("{label}   0 → {y:.digits$}"),
        (Some(x), Some(y)) if x >= 0. && y >= 0. => {
            format!("{label}   {x:.digits$} → {y:.digits$}   {}", diff(a, b))
        }
        _ => format!("{label}   нет расчёта"),
    }
}
fn losses(a: &Values, b: &Values) -> String {
    let mut list = Vec::new();
    for (name, old, new) in [
        ("огонь", a.fire, b.fire),
        ("холод", a.cold, b.cold),
        ("молния", a.light, b.light),
        ("хаос", a.chaos, b.chaos),
    ] {
        if let (Some(x), Some(y)) = (old, new)
            && y < x
        {
            list.push(format!("{name} {:+.0} п.п.", y - x));
        }
    }
    if [(a.str, b.str), (a.dex, b.dex), (a.int, b.int)]
        .iter()
        .any(|&(x, y)| matches!((x,y),(Some(x),Some(y)) if y<x))
    {
        list.push("проверь требования".into())
    }
    list.join(" · ")
}
fn companion_label(a: &Values, b: &Values) -> String {
    if a.others + b.others > 0 {
        return "Приспешники".into();
    }
    if a.wolves == b.wolves {
        format!("Волки ×{}", a.wolves)
    } else {
        format!("Волки {}→{}", a.wolves, b.wolves)
    }
}
fn report(t: &Task, r: &ResultSet) -> String {
    let (Some(a), Some(b), Some(set)) = (r.before.as_ref(), r.after.as_ref(), r.set) else {
        return approximate(
            match r.error.as_deref() {
                Some("slot" | "weapon") => "Не подходит для комплекта умения",
                Some("duplicate") => "Два одинаковых умения в PoB",
                Some("skill") => "Выбери другое умение в «Мой герой»",
                Some("mods") => "PoB не разобрал все свойства",
                _ => "PoB не распознал предмет",
            },
            &t.fallback,
        );
    };
    let skill = match t.skill.as_str() {
        "Lunar Assault" => "Лунное нападение",
        "Shred" => "Раздирание",
        "Pounce" => "Бросок",
        s => s,
    };
    let mut lines = vec![format!("PoB · {skill} · набор {set}")];
    if let Some(advice) = advice::pick(t, r, None) {
        lines.push(advice.title);
        lines.push(advice.tip);
    }
    if let Some(c) = &r.second {
        for (i, v) in [(1, b), (2, c)] {
            lines.push(format!(
                "Кольцо {i}   Σ DPS {}   EHP {}",
                diff(Some(a.total), Some(v.total)),
                diff(a.ehp, v.ehp)
            ));
            if a.cap + v.cap + a.others + v.others > 0 {
                lines.push(format!(
                    "Герой {} · {} {}",
                    diff(a.dps, v.dps),
                    companion_label(a, v),
                    diff(Some(a.pets), Some(v.pets))
                ));
            }
            let lost = losses(a, v);
            if !lost.is_empty() {
                lines.push(lost);
            }
        }
    } else {
        lines.push(pair("Σ DPS", Some(a.total), Some(b.total), 0));
        let pets = a.cap + b.cap + a.others + b.others > 0;
        if pets {
            lines.push(pair("Герой", a.dps, b.dps, 0));
            lines.push(pair(&companion_label(a, b), Some(a.pets), Some(b.pets), 0));
        }
        lines.push(pair("EHP", a.ehp, b.ehp, 0));
        if let (Some(x), Some(y)) = (a.phys, b.phys) {
            lines.push(format!("Макс. физ. удар   {x:.0} → {y:.0}"));
        }
        if !pets
            && let (Some(x), Some(y), Some(u), Some(v)) = (a.hp, b.hp, a.es, b.es)
            && (x != y || u != v)
        {
            lines.push(format!("Жизнь {:+.0} · Щит {:+.0}", y - x, v - u));
        }
        let lost = losses(a, b);
        if !lost.is_empty() {
            lines.push(lost);
        }
    }
    lines.join("\n")
}

struct Worker {
    child: Child,
    snapshot: Arc<str>,
    send: mpsc::Sender<String>,
    recv: mpsc::Receiver<String>,
}
impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
impl Worker {
    fn open(snapshot: Arc<str>) -> std::io::Result<Self> {
        #[cfg(not(test))]
        let exe = std::env::current_exe()?;
        #[cfg(test)]
        let exe =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/debug/poe2-compass.exe");
        let mut cmd = Command::new(exe);
        cmd.arg("--pob-engine")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(if cfg!(test) {
                Stdio::inherit()
            } else {
                Stdio::null()
            })
            .env_remove("COMPASS_POB_EXPORT")
            .env_remove("REGENERATE_MOD_CACHE")
            .env_remove("LUA_INIT");
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        let mut child = cmd.spawn()?;
        let mut input = child.stdin.take().unwrap();
        let mut output = BufReader::new(child.stdout.take().unwrap());
        let (send, requests) = mpsc::channel::<String>();
        let (answers, recv) = mpsc::channel();
        thread::spawn(move || {
            for request in requests {
                let mut line = String::new();
                if writeln!(input, "{request}").is_err()
                    || !matches!(output.read_line(&mut line),Ok(n) if n>0)
                    || answers.send(line).is_err()
                {
                    break;
                }
            }
        });
        Ok(Self {
            child,
            snapshot,
            send,
            recv,
        })
    }
}
fn calculate(worker: &mut Option<Worker>, t: &Task) -> Result<ResultSet, &'static str> {
    const ERROR: &str = "Расчёт PoB недоступен";
    let mut req = serde_json::json!({"raw":t.raw,"slot":t.slot,"skill":t.skill,"mods":t.mods});
    if let Some(count) = t.wolves {
        req["wolves"] = count.into();
    }
    if worker.as_ref().is_none_or(|w| w.snapshot != t.snapshot) {
        *worker = None;
        if !crate::auto::ram_ok() {
            return Err("Мало свободной памяти");
        }
        req["character"] = serde_json::from_str(&t.snapshot).map_err(|_| ERROR)?;
        *worker = Some(Worker::open(t.snapshot.clone()).map_err(|_| ERROR)?);
    }
    let w = worker.as_ref().unwrap();
    w.send.send(req.to_string()).map_err(|_| ERROR)?;
    let line = w
        .recv
        .recv_timeout(Duration::from_secs(18))
        .map_err(|_| ERROR)?;
    serde_json::from_str(&line).map_err(|_| ERROR)
}
pub fn spawn(sh: Arc<Mutex<Shared>>) {
    thread::spawn(move || {
        let mut worker: Option<Worker> = None;
        let mut last = Instant::now();
        loop {
            let task = {
                let mut s = sh.lock().unwrap();
                if s.stop {
                    return;
                }
                if worker.as_ref().is_some_and(|w| {
                    last.elapsed() > Duration::from_secs(60)
                        || s.model.sim.snapshot.as_ref() != Some(&w.snapshot)
                }) {
                    drop(s);
                    worker = None;
                    continue;
                }
                s.model.sim.pending.take()
            };
            if let Some(t) = task {
                let data = calculate(&mut worker, &t);
                if data.is_err() {
                    worker = None;
                }
                last = Instant::now();
                change(&sh, |m| {
                    if m.sim.seq != t.seq {
                        return;
                    }
                    m.sim.busy = false;
                    let text = match data {
                        Ok(r) if r.before.is_some() => {
                            let hud = if t.panel {
                                String::new()
                            } else {
                                report(&t, &r)
                            };
                            m.sim.result = Some(Arc::new(r));
                            hud
                        }
                        Ok(r) => {
                            m.sim.error =
                                "PoB не смог рассчитать предмет или выбранное умение.".into();
                            report(&t, &r)
                        }
                        Err(msg) => {
                            m.sim.error = msg.into();
                            approximate(msg, &t.fallback)
                        }
                    };
                    if t.hover && !t.panel {
                        if !m.sim.hover_text.is_empty() {
                            m.sim.hover_text = if text.starts_with("PoB ·") {
                                text
                            } else {
                                text.lines()
                                    .nth(1)
                                    .unwrap_or("Расчёт недоступен")
                                    .to_owned()
                            };
                        }
                    } else if !t.panel && m.active && m.hud_tab == 1 && !m.item.is_empty() {
                        m.item = text;
                        m.sim.until = Some(Instant::now() + Duration::from_secs(9));
                    }
                });
            } else {
                thread::sleep(Duration::from_millis(75));
            }
        }
    });
}
pub fn open_panel(m: &mut Model) {
    m.sim.open = true;
    if m.sim.result.is_none() && !m.sim.busy {
        recalc(m, false);
    }
}
fn recalc(m: &mut Model, reuse: bool) {
    let previous = if reuse { m.sim.current.clone() } else { None };
    let second = m.sim.second;
    m.sim.forget();
    let (Some(snapshot), Some(skill)) = (m.sim.snapshot.clone(), skill(m).map(str::to_string))
    else {
        m.sim.error = "Для расчёта обнови героя через PoB и выбери умение.".into();
        return;
    };
    let mut t = Task {
        seq: m.sim.seq,
        skill,
        snapshot,
        wolves: m.sim.wolves,
        panel: true,
        hover: false,
        slot: 0,
        mods: 0,
        raw: String::new(),
        fallback: String::new(),
    };
    if let Some(old) = previous
        && old.skill == t.skill
        && t.snapshot == old.snapshot
    {
        t.hover = old.hover;
        t.raw = old.raw.clone();
        t.mods = old.mods;
        t.slot = old.slot;
        m.sim.second = second;
    }
    m.sim.enqueue(t)
}
fn fmt(v: Option<f64>, dec: usize) -> String {
    v.map_or_else(|| "—".into(), |x| format!("{x:.dec$}"))
}
fn tone(x: Option<f64>, y: Option<f64>) -> u32 {
    match (x, y) {
        (Some(a), Some(b)) if b - a > 0.00001 => crate::ui::GOOD,
        (Some(a), Some(b)) if b - a < -0.00001 => crate::ui::BAD,
        _ => crate::ui::INK,
    }
}

pub fn panel(m: &Model) -> rune::El {
    use crate::ui::*;
    use rune::{col, el, row};

    let sim = &m.sim;
    let Some(r) = &sim.result else {
        let text = if sim.busy {
            "PoB рассчитывает характеристики…"
        } else if sim.error.is_empty() {
            "Нажми «Пересчитать» для расчёта DPS и защиты."
        } else {
            &sim.error
        };
        let mut box_el = col()
            .w_full()
            .grow(1.)
            .center()
            .gap(12.)
            .child(txt(text, 14., 550., GOLD));
        if !sim.busy {
            box_el = box_el.child(secondary_button(
                "Пересчитать",
                148.,
                "calc-again",
                |m| recalc(m, false),
            ));
        }
        return box_el;
    };
    let Some(a) = r.before.as_ref() else {
        return el();
    };
    let after = if sim.second {
        r.second.as_ref()
    } else {
        r.after.as_ref()
    };
    let b = after.unwrap_or(a);
    let comparison = after.is_some();

    let subtitle = if let Some(base) = &r.base {
        format!(
            "Примерка{} · {base}",
            if sim.current.as_ref().is_some_and(|t| t.hover) {
                " с экрана"
            } else {
                ""
            }
        )
    } else {
        format!("Текущая экипировка · набор оружия {}", r.set.unwrap_or(1))
    };

    let mut top_controls = row().gap(8.).items_center();
    if r.second.is_some() {
        for i in 0..2 {
            let on = sim.second == (i == 1);
            let label = format!("Кольцо {}{}", i + 1, if on { " ✓" } else { "" });
            top_controls = top_controls.child(secondary_button(
                &label,
                104.,
                &format!("ring-{i}"),
                move |m| m.sim.second = i == 1,
            ));
        }
    }
    top_controls = top_controls.child(secondary_button(
        if comparison {
            "Сбросить"
        } else {
            "Обновить"
        },
        104.,
        "clear-swap",
        |m| recalc(m, false),
    ));

    let top_row = row()
        .w_full()
        .items_center()
        .justify_between()
        .child(txt(subtitle, 13.5, 600., INK))
        .child(top_controls);

    // Hierarchy-driven KPI row (U23 fix: primary hero metric gets visual weight!)
    let dps_delta = comparison.then(|| diff(Some(a.total), Some(b.total)));
    let dps_card = col()
        .w(324.)
        .h(92.)
        .px(16.)
        .py(12.)
        .gap(4.)
        .radius(6.)
        .fill(c(SURFACE_RAISED))
        .border(1., c(ACTIVE_BORDER))
        .child(
            row()
                .w_full()
                .items_center()
                .justify_between()
                .child(txt("Общий DPS", 12., 600., GOLD))
                .child(if let Some(d) = dps_delta {
                    txt(d, 13., 600., tone(Some(a.total), Some(b.total)))
                } else {
                    txt("Герой + стая", 11.5, 450., MUTED)
                }),
        )
        .child(txt(
            fmt(Some(b.total), 0),
            28.,
            600.,
            tone(Some(a.total), Some(b.total)),
        ))
        .child(
            txt(
                if comparison {
                    format!(
                        "Было {} · Герой {} · Стая {}",
                        fmt(Some(a.total), 0),
                        fmt(b.dps, 0),
                        fmt(Some(b.pets), 0)
                    )
                } else {
                    format!(
                        "Герой {} · Приспешники {}",
                        fmt(a.dps, 0),
                        fmt(Some(a.pets), 0)
                    )
                },
                11.5,
                500.,
                SUB,
            )
            .max_lines(1),
        );

    let ehp_delta = comparison.then(|| diff(a.ehp, b.ehp));
    let ehp_card = col()
        .w(210.)
        .h(92.)
        .px(14.)
        .py(12.)
        .gap(4.)
        .radius(6.)
        .fill(c(SURFACE))
        .border(1., c(LINE))
        .child(
            row()
                .w_full()
                .items_center()
                .justify_between()
                .child(txt("Эфф. здоровье", 12., 550., SUB))
                .child(if let Some(d) = ehp_delta {
                    txt(d, 12.5, 600., tone(a.ehp, b.ehp))
                } else {
                    el().size(0., 0.)
                }),
        )
        .child(txt(fmt(b.ehp, 0), 22., 600., tone(a.ehp, b.ehp)))
        .child(
            txt(
                format!("Жизнь {} · Щит {}", fmt(b.hp, 0), fmt(b.es, 0)),
                11.5,
                500.,
                MUTED,
            )
            .max_lines(1),
        );

    let cap = a.cap.max(b.cap);
    let current_wolves = sim.wolves.unwrap_or(cap).min(cap);
    let pack_card = {
        let mut card = col()
            .w(210.)
            .h(92.)
            .px(14.)
            .py(12.)
            .gap(4.)
            .radius(6.)
            .fill(c(SURFACE))
            .border(1., c(LINE))
            .child(
                row()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .child(txt("DPS стаи", 12., 550., SUB))
                    .child(txt(
                        if cap > 0 {
                            format!("{} из {cap}", b.wolves)
                        } else {
                            "нет волков".into()
                        },
                        11.5,
                        500.,
                        MUTED,
                    )),
            )
            .child(txt(
                fmt(Some(b.pack), 0),
                22.,
                600.,
                tone(Some(a.pack), Some(b.pack)),
            ));
        if cap > 0 {
            card = card.child(
                row()
                    .gap(4.)
                    .items_center()
                    .child(compact_btn("−", 26., "wolf-minus", move |m| {
                        m.sim.wolves = Some(current_wolves.saturating_sub(1));
                        recalc(m, true)
                    }))
                    .child(compact_btn("+", 26., "wolf-plus", move |m| {
                        m.sim.wolves = Some((current_wolves + 1).min(cap));
                        recalc(m, true)
                    }))
                    .child(compact_btn("Лимит", 56., "wolf-auto", |m| {
                        m.sim.wolves = None;
                        recalc(m, true)
                    })),
            );
        } else {
            card = card.child(txt("По настройкам PoB", 11.5, 450., MUTED));
        }
        card
    };

    let kpi_row = row()
        .w_full()
        .gap(12.)
        .child(dps_card)
        .child(ehp_card)
        .child(pack_card);

    let val = |name: &str, x: Option<f64>, y: Option<f64>, d: usize| (name.to_owned(), x, y, d);
    let left_rows = [
        val("DPS героя", a.dps, b.dps, 0),
        val("DPS приспешников", Some(a.pets), Some(b.pets), 0),
        val("Удар одного волка", a.wolfhit, b.wolfhit, 1),
        val("Здоровье волка", a.wolfhp, b.wolfhp, 0),
        val("Броня", a.armour, b.armour, 0),
        val("Уклонение", a.evasion, b.evasion, 0),
        val("Шанс уклонения, %", a.evade, b.evade, 1),
        val("Блок, %", a.block, b.block, 1),
    ];
    let right_rows = [
        val("Макс. физ. удар", a.phys, b.phys, 0),
        val("Макс. огонь", a.firehit, b.firehit, 0),
        val("Макс. холод", a.coldhit, b.coldhit, 0),
        val("Макс. молния", a.lighthit, b.lighthit, 0),
        val("Сопр. огню, %", a.fire, b.fire, 0),
        val("Сопр. холоду, %", a.cold, b.cold, 0),
        val("Сопр. молнии, %", a.light, b.light, 0),
        val("Сопр. хаосу, %", a.chaos, b.chaos, 0),
    ];

    let build_table = |title: &str, rows_data: [(String, Option<f64>, Option<f64>, usize); 8]| {
        let mut tbl = col()
            .w(378.)
            .px(14.)
            .py(12.)
            .gap(6.)
            .radius(6.)
            .fill(c(SURFACE))
            .border(1., c(LINE))
            .child(
                row()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .child(txt(title, 12., 600., GOLD))
                    .child(
                        row()
                            .gap(16.)
                            .child(txt("Сейчас", 11.5, 500., MUTED).w(64.))
                            .child(if comparison {
                                txt("Замена", 11.5, 500., MUTED).w(64.)
                            } else {
                                el().size(0., 0.)
                            }),
                    ),
            )
            .child(rule(350.));

        for (name, old, new, d) in rows_data {
            let low_res = name.starts_with("Сопр.")
                && !name.contains("хаосу")
                && new.is_some_and(|v| v < 75.);
            let new_color = if comparison {
                tone(old, new)
            } else if low_res {
                WARN
            } else {
                INK
            };
            tbl = tbl.child(
                row()
                    .w_full()
                    .h(22.)
                    .items_center()
                    .justify_between()
                    .child(txt(name, 12.5, 450., SUB))
                    .child(
                        row()
                            .gap(16.)
                            .child(
                                txt(
                                    fmt(old, d),
                                    12.5,
                                    550.,
                                    if !comparison && low_res { WARN } else { INK },
                                )
                                .w(64.)
                                .max_lines(1),
                            )
                            .child(if comparison {
                                txt(fmt(new, d), 12.5, 600., new_color).w(64.).max_lines(1)
                            } else {
                                el().size(0., 0.)
                            }),
                    ),
            );
        }
        tbl
    };

    let tables = row()
        .w_full()
        .gap(12.)
        .child(build_table("Урон и характеристики", left_rows))
        .child(build_table("Защита и сопротивления", right_rows));

    let footer = if comparison
        && let Some(t) = sim.current.as_deref()
        && let Some(advice) = advice::pick(t, r, Some(sim.second))
    {
        let color = if advice.good() {
            GOOD
        } else if advice.bad() {
            BAD
        } else {
            GOLD
        };
        row()
            .w_full()
            .px(14.)
            .py(10.)
            .gap(16.)
            .items_center()
            .radius(6.)
            .fill(c(SURFACE))
            .border(1., c(color).alpha(0.45))
            .child(txt(&advice.title, 14., 600., color))
            .child(
                txt(&advice.tip, 13., 450., INK)
                    .grow(1.)
                    .max_lines(2)
                    .wrap(),
            )
    } else {
        row().w_full().items_center().justify_between().child(txt(
            format!(
                "Наведи на вещь в игре или нажми {} для примерки в PoB.",
                m.prefs.keys().shortcut(crate::bindings::Command::Compare)
            ),
            12.5,
            450.,
            SUB,
        ))
    };

    col()
        .w_full()
        .grow(1.)
        .min_h(0.)
        .gap(14.)
        .child(top_row)
        .child(kpi_row)
        .child(tables)
        .child(el().grow(1.))
        .child(footer)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_invented_percentages() {
        assert_eq!(diff(Some(0.), Some(0.)), "0%");
        assert_eq!(pair("DPS", Some(0.), Some(3.5), 1), "DPS   0 → 3.5");
        assert_eq!(diff(Some(0.), Some(1.)), "н/д");
        assert_eq!(diff(None, Some(423.)), "н/д");
        assert_eq!(diff(Some(100.), Some(123.)), "+23.0%");
        assert_eq!(diff(Some(100.), Some(80.)), "-20.0%");
    }
    #[test]
    fn prefers_chosen_skill_and_cancels_stale_jobs() {
        let mut m = Model::default();
        for name in ["Shred", "Lunar Assault"] {
            m.prefs.hero.skills.push(crate::character::Skill {
                name: name.into(),
                supports: vec![],
            });
        }
        assert_eq!(skill(&m), Some("Lunar Assault"));
        m.prefs.dps_skill = "Shred".into();
        assert_eq!(skill(&m), Some("Shred"));
        m.sim.snapshot = Some("{}".into());
        request(&mut m, 6, translate::tests::RING, "".into());
        let seq = m.sim.pending.as_ref().unwrap().seq;
        assert!(request(&mut m, 6, "unknown", "".into()).contains("без PoB"));
        assert_ne!(seq, m.sim.seq);
        assert!(m.sim.pending.is_none());
    }
}
