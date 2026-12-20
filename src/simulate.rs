//! Single-flight offline PoB comparison. New requests supersede older results.
use super::{Model, Shared, change, translate};
mod advice;
use serde::Deserialize;
use std::{
    io::{BufRead, BufReader, Write},
    os::windows::process::CommandExt,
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
    let msg = format!("PoB  ·  {skill}\nСчитаю замену предмета…");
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
pub fn hover_request(m: &mut Model, slot: usize, item: translate::Candidate) -> String {
    let Some(snapshot) = m.sim.snapshot.clone() else {
        return "Жду обновления героя через PoB…".into();
    };
    let Some(skill) = skill(m).map(str::to_owned) else {
        return "Выбери умение для DPS.".into();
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
    base: Option<String>,
    before: Option<Values>,
    after: Option<Values>,
    second: Option<Values>,
    set: Option<usize>,
    error: Option<String>,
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
                    "Герой {}   ·   {} {}",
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
        lines.push(pair("Σ DPS", Some(a.total), Some(b.total), 2));
        let pets = a.cap + b.cap + a.others + b.others > 0;
        if pets {
            lines.push(pair("Герой", a.dps, b.dps, 2));
            lines.push(pair(&companion_label(a, b), Some(a.pets), Some(b.pets), 2));
        }
        lines.push(pair("EHP", a.ehp, b.ehp, 0));
        if let (Some(x), Some(y)) = (a.phys, b.phys) {
            lines.push(format!("Макс. физ. удар   {x:.0} → {y:.0}"));
        }
        if !pets
            && let (Some(x), Some(y), Some(u), Some(v)) = (a.hp, b.hp, a.es, b.es)
            && (x != y || u != v)
        {
            lines.push(format!("Жизнь {:+.0}   ·   Щит {:+.0}", y - x, v - u));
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
        let mut child = Command::new(exe)
            .arg("--pob-engine")
            .creation_flags(0x08000000)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(if cfg!(test) {
                Stdio::inherit()
            } else {
                Stdio::null()
            })
            .env_remove("COMPASS_POB_EXPORT")
            .env_remove("REGENERATE_MOD_CACHE")
            .env_remove("LUA_INIT")
            .spawn()?;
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
        (Some(a), Some(b)) if b - a > 0.00001 => 0x98dfba,
        (Some(a), Some(b)) if b - a < -0.00001 => 0xf19480,
        _ => crate::ui::INK,
    }
}
pub fn panel(mut e: rune::El, m: &Model) -> rune::El {
    use crate::ui::*;
    use rune::el;
    let sim = &m.sim;
    let Some(r) = &sim.result else {
        let text = if sim.busy {
            "PoB рассчитывает характеристики…"
        } else if sim.error.is_empty() {
            "Обнови расчёт для выбранного умения."
        } else {
            &sim.error
        };
        e = e.child(txt(text, 15., 550., GOLD).absolute(29., 178.));
        if !sim.busy {
            e = e.child(
                button("Пересчитать", 160., "calc-again", |m| {
                    recalc(m, false)
                })
                .absolute(29., 222.),
            );
        }
        return e;
    };
    let Some(a) = r.before.as_ref() else {
        return e;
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
        format!("Надето · набор оружия {}", r.set.unwrap_or(1))
    };
    e = e.child(
        txt(subtitle, 15., 600., INK)
            .w(379.)
            .max_lines(1)
            .absolute(29., 161.),
    );
    if r.second.is_some() {
        for i in 0..2 {
            let on = sim.second == (i == 1);
            let name = format!("Кольцо {}{}", i + 1, if on { " ✓" } else { "" });
            e = e.child(
                button(&name, 100., &format!("ring-{i}"), move |m| {
                    m.sim.second = i == 1
                })
                .absolute(394. + i as f32 * 106., 151.),
            );
        }
    }
    e = e.child(
        button(
            if comparison {
                "Сбросить"
            } else {
                "Обновить"
            },
            105.,
            "clear-swap",
            |m| recalc(m, false),
        )
        .absolute(609., 151.),
    );
    for (i, (title, x, y, dec)) in [
        ("ОБЩИЙ DPS", Some(a.total), Some(b.total), 2),
        ("DPS СТАИ", Some(a.pack), Some(b.pack), 2),
        ("ЭФФ. ЗДОРОВЬЕ", a.ehp, b.ehp, 0),
    ]
    .into_iter()
    .enumerate()
    {
        let sub = if comparison {
            format!("Было {}   ·   {}", fmt(x, dec), diff(x, y))
        } else {
            match i {
                0 => "Герой и приспешники".into(),
                1 => format!("Волков {} из {}", a.wolves, a.cap),
                _ => "По модели урона PoB".into(),
            }
        };
        let card = el()
            .size(222., 88.)
            .radius(6.)
            .fill(c(if i == 1 { 0x172b32 } else { PANEL }))
            .child(eyebrow(title, if i == 1 { 0x8dd3ff } else { GOLD }).absolute(13., 10.))
            .child(txt(fmt(y, dec), 24., 650., tone(x, y)).absolute(13., 26.))
            .child(label(sub).w(202.).max_lines(1).absolute(13., 62.));
        e = e.child(card.absolute(28. + i as f32 * 232., 196.));
    }
    let val = |name: &str, x: Option<f64>, y: Option<f64>, d: usize| (name.to_owned(), x, y, d);
    let left = [
        val("DPS героя", a.dps, b.dps, 2),
        val("DPS приспешников", Some(a.pets), Some(b.pets), 2),
        val(
            "Волков в расчёте",
            Some(a.wolves as f64),
            Some(b.wolves as f64),
            0,
        ),
        val("DPS удара волка", a.wolfhit, b.wolfhit, 2),
        val("Жизнь волка", a.wolfhp, b.wolfhp, 0),
        val("Жизнь героя", a.hp, b.hp, 0),
        val("Энерг. щит", a.es, b.es, 0),
        val("Броня", a.armour, b.armour, 0),
        val("Уклонение", a.evasion, b.evasion, 0),
        val("Блок, %", a.block, b.block, 1),
    ];
    let right = [
        val("Макс. физ. удар", a.phys, b.phys, 0),
        val("Макс. огонь", a.firehit, b.firehit, 0),
        val("Макс. холод", a.coldhit, b.coldhit, 0),
        val("Макс. молния", a.lighthit, b.lighthit, 0),
        val("Макс. хаос", a.chaoshit, b.chaoshit, 0),
        val("Сопр. огню, %", a.fire, b.fire, 0),
        val("Сопр. холоду, %", a.cold, b.cold, 0),
        val("Сопр. молнии, %", a.light, b.light, 0),
        val("Сопр. хаосу, %", a.chaos, b.chaos, 0),
        val("Шанс уклонения, %", a.evade, b.evade, 1),
    ];
    for (i, rows) in [left, right].into_iter().enumerate() {
        let x = 28. + i as f32 * 350.;
        let mut table = el()
            .size(336., 278.)
            .radius(6.)
            .fill(c(PANEL))
            .child(
                eyebrow(
                    if i == 0 {
                        "ГЕРОЙ И СТАЯ"
                    } else {
                        "ЗАЩИТА"
                    },
                    GOLD,
                )
                .absolute(12., 10.),
            )
            .child(label("Сейчас").absolute(184., 9.));
        if comparison {
            table = table.child(label("Замена").absolute(260., 9.));
        }
        for (j, (title, old, new, d)) in rows.into_iter().enumerate() {
            let y = 35. + j as f32 * 24.;
            table = table
                .child(txt(title, 13., 500., 0xbbc5ce).absolute(12., y))
                .child(
                    txt(fmt(old, d), 13., 550., INK)
                        .w(75.)
                        .max_lines(1)
                        .absolute(184., y),
                );
            if comparison {
                table = table.child(
                    txt(fmt(new, d), 13., 600., tone(old, new))
                        .w(72.)
                        .max_lines(1)
                        .absolute(260., y),
                );
            }
        }
        e = e.child(table.absolute(x, 294.));
    }
    let cap = a.cap.max(b.cap);
    if cap > 0 {
        let current = sim.wolves.unwrap_or(cap).min(cap);
        let mode = if sim.wolves.is_none() {
            "по лимиту".to_owned()
        } else {
            format!("{current} из {cap}")
        };
        e = e
            .child(txt(format!("Волки · {mode}"), 14., 600., 0x8dd3ff).absolute(29., 594.))
            .child(
                button("−", 42., "wolf-minus", move |m| {
                    m.sim.wolves = Some(current.saturating_sub(1));
                    recalc(m, true)
                })
                .absolute(204., 583.),
            )
            .child(
                button("+", 42., "wolf-plus", move |m| {
                    m.sim.wolves = Some((current + 1).min(cap));
                    recalc(m, true)
                })
                .absolute(251., 583.),
            )
            .child(
                button("По лимиту", 115., "wolf-auto", |m| {
                    m.sim.wolves = None;
                    recalc(m, true)
                })
                .absolute(300., 583.),
            )
            .child(label("Учитываются обычные атаки волков.").absolute(463., 595.));
    } else {
        e = e.child(
            label("Число приспешников берётся из настроек импортированных умений PoB.")
                .absolute(29., 595.),
        );
    }
    if comparison
        && let Some(t) = sim.current.as_deref()
        && let Some(advice) = advice::pick(t, r, Some(sim.second))
    {
        let color = if advice.good() {
            0x98dfba
        } else if advice.bad() {
            0xf19480
        } else {
            GOLD
        };
        return e
            .child(
                txt(&advice.title, 15., 650., color)
                    .w(285.)
                    .max_lines(1)
                    .absolute(29., 636.),
            )
            .child(
                txt(&advice.tip, 13., 500., INK)
                    .w(392.)
                    .wrap()
                    .max_lines(2)
                    .absolute(320., 636.),
            );
    }
    e.child(label(format!("{} — примерить вещь. Стая входит в DPS приспешников. Число живых волков игра не передаёт.",m.prefs.keys().shortcut(crate::bindings::Command::Compare))).w(684.).wrap().max_lines(2).absolute(29.,637.))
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

#[cfg(test)]
pub fn verify_engine(model: &Model) {
    let mut m = model.clone();
    let mut worker = None;
    let mut one = |slot, raw: &str| {
        let msg = request(&mut m, slot, raw, String::new());
        let task = m.sim.pending.take().expect(&msg);
        let start = Instant::now();
        let data = calculate(&mut worker, &task).unwrap();
        let text = report(&task, &data);
        eprintln!("{:?} {text}", start.elapsed());
        text
    };
    let ring = one(6, translate::tests::RING);
    assert!(
        ring.starts_with("PoB") && ring.contains("Кольцо 2"),
        "{ring}"
    );
    let boots = one(
        4,
        "Класс предмета: Сапоги\nРедкость: Редкий\nТестовые\nСыромятные сапоги\n--------\nУровень предмета: 12\n--------\n+65 к максимуму здоровья\n20% повышение скорости передвижения",
    );
    assert!(
        boots.starts_with("PoB") && boots.contains("Макс. физ."),
        "{boots}"
    );
    if skill(model) == Some("Lunar Assault") {
        let weapon = one(
            0,
            "Класс предмета: Талисманы\nРедкость: Редкий\nТестовый\nТалисман из крапивы\n--------\nУровень предмета: 12\n--------\n50% увеличение физического урона\nДобавляет от 4 до 7 физического урона",
        );
        assert!(
            weapon.starts_with("PoB") && weapon.contains("набор 2"),
            "{weapon}"
        );
    }
    if model
        .prefs
        .gear
        .0
        .get(&6)
        .is_some_and(|v| v.name == "Lazuli Ring" && v.v[23] == 29.)
    {
        let same = one(
            6,
            "Класс предмета: Кольца\nРедкость: Обычный\nКольцо с лазуритом\n--------\nУровень предмета: 12\n--------\n+29 к максимуму маны (implicit)",
        );
        assert!(same.contains("Кольцо 1   Σ DPS 0%   EHP 0%"), "{same}");
    }
    let unknown = one(
        6,
        "Item Class: Rings\nRarity: Rare\nTrial\nLazuli Ring\n--------\nItem Level: 14\n--------\n+123 to Fictional Bonus",
    );
    assert!(unknown.contains("без PoB"), "{unknown}");
    for (slot, base, stats) in [
        (6, "Lazuli Ring", vec!["+29 к максимуму маны"]),
        (
            4,
            "Padded Leggings",
            vec![
                "+21 к максимуму маны",
                "9% повышение редкости найденных предметов",
                "+9 к силе",
                "Регенерация 3.9 здоровья в секунду",
            ],
        ),
        (
            3,
            "Rope Cuffs",
            vec![
                "Добавляет от 5 до 9 урона от огня к атакам",
                "+20 к меткости",
                "+13 к максимуму здоровья",
                "+12 к ловкости",
            ],
        ),
    ] {
        let lines = stats.into_iter().map(str::to_owned).collect::<Vec<_>>();
        let mut hovered = model.clone();
        let candidate = crate::translate::screen_item(base, None, &lines).unwrap();
        let msg = hover_request(&mut hovered, slot, candidate);
        let t = hovered.sim.pending.take().expect(&msg);
        let out = calculate(&mut worker, &t).unwrap();
        let text = report(&t, &out);
        eprintln!("OCR {base} {text}");
        assert!(out.after.is_some(), "{text}");
    }
    if skill(model) == Some("Lunar Assault")
        && model.prefs.hero.skills.iter().any(|g| g.name == "Pounce")
    {
        let mut run = |wolves: Option<u32>, modifier: &str| {
            let mut s = model.clone();
            s.sim.wolves = wolves;
            let item = format!(
                "Класс предмета: Кольца\nРедкость: Редкий\nЛуна\nКольцо с лазуритом\n--------\nУровень предмета: 14\n--------\n+29 к максимуму маны (implicit)\n--------\n{modifier}"
            );
            request(&mut s, 6, &item, String::new());
            let task = s.sim.pending.take().unwrap();
            let out = calculate(&mut worker, &task).unwrap();
            eprintln!("{}", report(&task, &out));
            let (a, b) = (out.before.unwrap(), out.after.unwrap());
            eprintln!(
                "hero={:?} pack={} total={} count={} -> hero={:?} pack={} total={} count={}",
                a.dps, a.pack, a.total, a.wolves, b.dps, b.pack, b.total, b.wolves
            );
            assert!(a.cap > 0 && a.wolves == wolves.unwrap_or(a.cap).min(a.cap));
            (a, b)
        };
        let damage = "Приспешники имеют 50% увеличение урона";
        let (a, b) = run(None, damage);
        assert!(a.pack > 0. && a.total > a.dps.unwrap() && b.pack > a.pack && b.total > a.total);
        let (empty, _) = run(Some(0), damage);
        assert_eq!(empty.pack, 0.);
        assert_eq!(empty.total, empty.dps.unwrap());
        let (solo, _) = run(Some(1), damage);
        assert!(solo.pack > 0. && solo.pack < a.pack);
        let (again, levels) = run(None, "+3 к уровню всех камней умений приспешников");
        assert_eq!(again.total, a.total);
        assert!(levels.pack > again.pack);
        let mut panel = model.clone();
        open_panel(&mut panel);
        let t = panel.sim.pending.take().unwrap();
        let base = calculate(&mut worker, &t).unwrap();
        assert_eq!(base.before.as_ref().unwrap().total, a.total);
        assert!(base.after.is_none());
    }
}
