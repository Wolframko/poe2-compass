#![windows_subsystem = "windows"]
mod art;
mod atlas;
mod auto;
mod bindings;
mod builds;
use bindings::Command::*;
mod catalog;
mod character;
mod engine;
mod hover;
mod import;
mod items;
mod pob;
mod quick;
mod simulate;
mod translate;
mod ui;
mod web;
mod zone;
use builds::*;
use rune::{AppSpec, CpuFirst, Tx, Waker, WindowHandle, WindowOptions, WindowSpec};
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Duration,
};
use windows_sys::Win32::UI::{
    Input::KeyboardAndMouse::GetAsyncKeyState,
    WindowsAndMessaging::{GetForegroundWindow, GetWindowTextW},
};

#[derive(Default, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
struct Prefs {
    #[serde(default)]
    pob: pob::Source,
    #[serde(default)]
    pob_watch: bool,
    #[serde(default)]
    pob_hero: String,
    #[serde(default)]
    hero: character::Hero,
    #[serde(default = "auto::enabled")]
    auto_sync: bool,
    #[serde(default)]
    online: bool,
    #[serde(default)]
    gear: items::Gear,
    #[serde(default)]
    mouse: quick::Mode,
    #[serde(default)]
    bindings: Option<bindings::Map>,
    #[serde(default = "auto::enabled")]
    hover: bool,
    #[serde(default)]
    dps_skill: String,
    index: usize,
    steps: [usize; BUILDS.len()],
}
fn prefs_path() -> PathBuf {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default())
        .join("PoE2Compass/progress.json")
}
#[derive(Default, Clone, PartialEq)]
struct Model {
    editor: bindings::Editor,
    pob_info: String,
    auto_notice: Option<std::time::Instant>,
    auto_text: String,
    checked_at: String,
    sim: simulate::State,
    auto_retry: Option<std::time::Instant>,
    auto_login: bool,
    sync_hero: character::Sync,
    pob_refresh: bool,
    ranks: catalog::Ranking,
    guides: Arc<Vec<(String, String)>>,
    feed: String,
    category: String,
    list_page: usize,
    refresh: u64,
    sync: String,
    cmd: String,
    notice: String,
    variants: Arc<Vec<import::Plan>>,
    imported: Option<Arc<import::Plan>>,
    page: usize,
    prefs: Prefs,
    tab: usize,
    hud_tab: usize,
    hidden: bool,
    active: bool,
    item: String,

    right: bool,
    status: String,
    preview: bool,
}
impl Model {
    fn build(&self) -> &'static Build {
        &BUILDS[self.prefs.index]
    }
    fn step(&self) -> usize {
        self.prefs.steps[self.prefs.index]
    }
    fn advance(&mut self, delta: isize) {
        let p = self
            .step()
            .saturating_add_signed(delta)
            .min(self.build().route().steps.len() - 1);
        self.prefs.steps[self.prefs.index] = p;
    }
    fn handle(&mut self, command: bindings::Command) {
        self.sim.end_hover();
        match command {
            Side => {
                self.right = !self.right;
                self.hidden = false;
            }
            Panel => {
                self.hidden = !self.hidden;
                self.preview = false
            }
            Tab => {
                self.hud_tab = (self.hud_tab + 1) % 4;
                self.hidden = false;
                self.item.clear()
            }
            Next | Prev => {
                if self.online().is_some() {
                    self.hud_tab = 0;
                    self.item.clear();
                    self.hidden = false;
                    return;
                }
                self.advance(if command == Prev { -1 } else { 1 });
                self.hud_tab = 0;
                self.hidden = false;
                self.item.clear()
            }
            Paste | Save => {
                self.item = items::read_item(self, command == Save);
                self.hidden = false;
                self.hud_tab = 1
            }
            CycleBuild => {
                self.prefs.online = false;
                self.prefs.index = (self.prefs.index + 1) % BUILDS.len();
                self.item.clear();
                self.hidden = false;
                self.status.clear();
                if self.hud_tab != 3 {
                    self.hud_tab = 0;
                }
            }
            Inventory | Compare | Pin => (),
        }
    }
    fn install(&mut self) {
        self.status = match self.build().install(planner_dir()) {
            Ok(_) => format!(
                "В PoE 2 выбери «Compass • {}» в планировщике.",
                self.build().name
            ),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                "Файл изменён вручную. Сохранил его без перезаписи.".into()
            }
            Err(_) => "Не удалось записать файл в BuildPlanner.".into(),
        }
    }
}
#[derive(Default)]
struct Shared {
    model: Model,
    wakers: Vec<Waker>,
    hud: Option<WindowHandle>,
    positions: [(i32, i32); 2],
    stop: bool,
}
#[derive(Default)]
struct State {
    shared: Arc<Mutex<Shared>>,
    hud: bool,
    view: Model,
    live: bool,
}
impl Drop for State {
    fn drop(&mut self) {
        if !self.hud {
            let mut sh = self.shared.lock().unwrap();
            sh.stop = true;
            if let Some(h) = sh.hud.take() {
                drop(sh);
                h.close()
            }
        }
    }
}
fn change(shared: &Mutex<Shared>, f: impl FnOnce(&mut Model)) {
    let mut sh = shared.lock().unwrap();
    let old = sh.model.clone();
    f(&mut sh.model);
    if sh.model.tab != 8 {
        sh.model.editor = Default::default()
    }
    if sh.model == old {
        return;
    }
    if !cfg!(test) && std::env::args_os().len() == 1 && old.prefs != sh.model.prefs {
        let path = prefs_path();
        let _ = std::fs::create_dir_all(path.parent().unwrap());
        let _ = std::fs::write(path, serde_json::to_vec(&sh.model.prefs).unwrap());
    }
    if old.right != sh.model.right
        && let Some(h) = &sh.hud
    {
        h.set_position(sh.positions[sh.model.right as usize]);
    }
    let wakes = sh.wakers.clone();
    drop(sh);
    for w in wakes {
        w()
    }
}
fn in_game() -> bool {
    let mut buf = [0u16; 96];
    let len = unsafe { GetWindowTextW(GetForegroundWindow(), buf.as_mut_ptr(), buf.len() as i32) };
    let title = String::from_utf16_lossy(&buf[..len as usize]);
    matches!(
        title.as_str(),
        "Path of Exile 2" | "Path of Exile 2 (Steam)" | "Path of Exile 2 (Epic)"
    )
}
fn setup(s: &mut State, wake: Waker) {
    if !s.live {
        return;
    }
    let shared = s.shared.clone();
    shared.lock().unwrap().wakers.push(wake);
    if s.hud {
        return;
    }
    simulate::spawn(shared.clone());
    hover::spawn(shared.clone());
    pob::spawn(shared.clone());
    web::spawn(shared.clone());
    std::thread::spawn(move || {
        let mut quick = quick::Quick::default();
        let mut monitor = auto::Monitor::default();
        let mut edges = bindings::Edges::default();
        let mut prev = false;
        loop {
            if shared.lock().unwrap().stop {
                break;
            }
            let active = in_game();
            if active != prev {
                quick.reset(&shared);
                change(&shared, |m| {
                    m.active = active;
                    if active {
                        m.preview = false;
                        if m.tab == 4 {
                            m.tab = if m.guides.is_empty() { 0 } else { 6 };
                            m.notice.clear()
                        }
                    }
                    if !active {
                        m.sim.end_hover();
                        m.item.clear()
                    }
                });
                prev = active;
            }
            let mut inventory = false;
            if active {
                let (keys, hidden) = {
                    let s = shared.lock().unwrap();
                    (s.model.prefs.keys(), s.model.hidden)
                };
                let event = edges.poll(keys);
                let mut quick_action = None;
                match event {
                    Some(Inventory) => inventory = true,
                    Some(Compare | Pin) if !hidden => quick_action = event,
                    Some(Compare | Pin) | None => {}
                    Some(command) => {
                        quick.reset(&shared);
                        change(&shared, |m| m.handle(command))
                    }
                }
                quick.tick(&shared, quick_action);
            } else {
                edges = bindings::Edges::default()
            }
            monitor.tick(&shared, active, inventory);
            std::thread::sleep(Duration::from_millis(if active { 12 } else { 150 }));
        }
    });
}
fn poll(s: &mut State, _: f64, tx: &mut Tx) -> bool {
    let sh = s.shared.lock().unwrap();
    if s.view == sh.model {
        return false;
    }
    tx.instant();
    s.view = sh.model.clone();
    true
}
fn spec(title: &'static str, size: (f32, f32)) -> AppSpec<State> {
    AppSpec {
        poll: Some(poll),
        setup: Some(setup),
        scenes: &[
            ("meta", |s| {
                let mut sh = s.shared.lock().unwrap();
                sh.model.hud_tab = 3;
                sh.model.preview = true
            }),
            ("variants", |s| {
                let mut sh = s.shared.lock().unwrap();
                if let Ok(data) = std::fs::read(web::folder().join("variants.bin"))
                    && let Ok(plans) = import::decode(&data)
                {
                    sh.model.variants = Arc::new(plans);
                    sh.model.tab = 5;
                }
            }),
            ("compare", |s| {
                let mut sh = s.shared.lock().unwrap();
                sh.model.hud_tab = 1;
                sh.model.preview = true;
                sh.model.prefs.index = 5;
                sh.model.item = items::sample(&mut sh.model);
            }),
            ("equipment", |s| {
                let mut sh = s.shared.lock().unwrap();
                sh.model.hud_tab = 1;
                sh.model.preview = true
            }),
            ("gems", |s| {
                let mut sh = s.shared.lock().unwrap();
                sh.model.hud_tab = 2;
                sh.model.preview = true;
                sh.model.prefs.index = 4
            }),
            ("bindings", |s| {
                bindings::open(&mut s.shared.lock().unwrap().model)
            }),
            ("character", |s| s.shared.lock().unwrap().model.tab = 7),
            ("gear", |s| s.shared.lock().unwrap().model.tab = 1),
            ("catalog", |s| s.shared.lock().unwrap().model.tab = 3),
            ("skills", |s| s.shared.lock().unwrap().model.tab = 2),
            ("hud", |s| s.shared.lock().unwrap().model.preview = true),
            ("wolf", |s| {
                let mut sh = s.shared.lock().unwrap();
                sh.model.prefs.index = 5;
                sh.model.preview = true;
                sh.model.prefs.steps[5] = 18;
            }),
            ("witch", |s| s.shared.lock().unwrap().model.prefs.index = 3),
        ],
        ..AppSpec::new(title, size, State::default, ui::view)
    }
}
fn main() {
    let args: Vec<_> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("--pob-engine") {
        if let Err(e) = engine::run() {
            eprintln!("{e}");
            std::process::exit(1)
        }
        return;
    }
    if args.get(1).map(String::as_str) == Some("--export") {
        let mut failed = false;
        for b in BUILDS {
            if let Err(e) = b.install(planner_dir()) {
                eprintln!("{} • {}", b.id, e);
                failed = true;
            }
        }
        if failed {
            std::process::exit(1)
        }
        return;
    }
    let live = args.len() == 1;
    rune::run_windows_with_cpu_first(
        rune::RunOptions::default(),
        CpuFirst::Only,
        move |displays| {
            let mut shared = Shared::default();
            shared.model.prefs.index = 5;
            shared.model.prefs.auto_sync = true;
            shared.model.prefs.hover = true;
            shared.model.prefs.steps[5] = 18;
            if live
                && let Ok(data) = std::fs::read(prefs_path())
                && let Ok(mut p) = serde_json::from_slice::<Prefs>(&data)
            {
                p.index = p.index.min(BUILDS.len() - 1);
                for (i, step) in p.steps.iter_mut().enumerate() {
                    *step = (*step).min(BUILDS[i].route().steps.len() - 1)
                }
                shared.model.prefs = p;
            }
            if live {
                let m = &mut shared.model;
                m.ranks = catalog::Ranking::load();
                m.imported = import::load_active(&web::folder()).map(Arc::new);
                if let Ok(bytes) = std::fs::read(web::folder().join("variants.bin"))
                    && let Ok(list) = import::decode(&bytes)
                {
                    m.variants = Arc::new(list);
                }
                if m.online().is_some() {
                    m.tab = 5;
                }
            }
            let initial = shared.model.clone();
            let sh = Arc::new(Mutex::new(shared));
            let state = |hud| State {
                hud,
                shared: sh.clone(),
                view: initial.clone(),
                live,
            };
            let mut windows = vec![
                WindowSpec::new(
                    "compass",
                    spec("Compass   /   Path of Exile 2", (1040., 686.)),
                )
                .state(state(false))
                .on_window_event(bindings::capture)
                .options(WindowOptions::default().resizable(false))
                .cpu_first(CpuFirst::Only),
            ];
            if let Some(d) = displays
                .iter()
                .find(|d| d.primary)
                .or_else(|| displays.first())
            {
                let mut opts = WindowOptions::overlay(d);
                let k = d.scale;
                opts.position = Some((
                    d.position.0 + (24. * k) as i32,
                    d.position.1 + ((d.size.1 as f64 / k * 0.30).clamp(155., 410.) * k) as i32,
                ));
                opts.physical_size = Some(((384. * k) as u32, (320. * k) as u32));
                let left = opts.position.unwrap();
                sh.lock().unwrap().positions = [
                    left,
                    (d.position.0 + d.size.0 as i32 - (378. * k) as i32, left.1),
                ];
                let handles = sh.clone();
                windows.push(
                    WindowSpec::new("hud", spec("Compass HUD", (384., 320.)))
                        .state(state(true))
                        .options(opts)
                        .cpu_first(CpuFirst::Only)
                        .on_created(move |h| handles.lock().unwrap().hud = Some(h)),
                );
            }
            windows
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn overlay_shortcuts() {
        let mut m = Model::default();
        m.handle(Panel);
        assert!(m.hidden);
        m.handle(Tab);
        assert!(!m.hidden);
        assert_eq!(m.hud_tab, 1);
        m.handle(Prev);
        assert_eq!(m.step(), 0);
        m.handle(Next);
        assert_eq!(m.step(), 1);
        m.handle(CycleBuild);
        assert_eq!(m.prefs.index, 1);
        assert_eq!(m.step(), 0);
        for _ in 1..BUILDS.len() {
            m.handle(CycleBuild);
        }
        assert_eq!(m.step(), 1);
        for _ in 0..100 {
            m.handle(Next);
        }
        assert_eq!(m.step(), m.build().route().steps.len() - 1);
    }
}
