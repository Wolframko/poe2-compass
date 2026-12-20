//! Compass shortcuts. Poll only configured keys in PoE and listen for a new
//! binding exclusively while the foreground settings page requests one.
use crate::{Model, Prefs, change, quick::Mode};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;

#[derive(Clone, Copy, PartialEq, Debug)]
#[repr(usize)]
pub enum Command {
    CycleBuild,
    Panel,
    Side,
    Tab,
    Next,
    Prev,
    Compare,
    Pin,
    Paste,
    Save,
    Inventory,
}
use Command::*;
const COMMANDS: [Command; 11] = [
    CycleBuild, Panel, Side, Tab, Next, Prev, Compare, Pin, Paste, Save, Inventory,
];
impl Command {
    fn title(self) -> &'static str {
        match self {
            CycleBuild => "Следующий билд",
            Panel => "Показать / скрыть",
            Side => "Сторона панели",
            Tab => "Следующий раздел",
            Next => "Шаг вперёд",
            Prev => "Шаг назад",
            Compare => "Примерить вещь",
            Pin => "Запомнить вещь",
            Paste => "Сравнить из буфера",
            Save => "Сохранить из буфера",
            Inventory => "Инвентарь PoE 2",
        }
    }
}
const CTRL: u8 = 1;
const SHIFT: u8 = 2;
const ALT: u8 = 4;
fn down(k: u16) -> bool {
    unsafe { GetAsyncKeyState(k as i32) < 0 }
}
fn mods() -> u8 {
    if down(VK_LWIN) || down(VK_RWIN) {
        return 8;
    }
    (down(VK_CONTROL) as u8) * CTRL | (down(VK_SHIFT) as u8) * SHIFT | (down(VK_MENU) as u8) * ALT
}
#[derive(Clone, Copy, Default, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
struct Key(u16, u8);
fn supported(k: u16) -> bool {
    matches!(k, VK_MBUTTON|VK_XBUTTON1|VK_XBUTTON2|VK_BACK|VK_SPACE|VK_PRIOR..=VK_DOWN|VK_INSERT|VK_DELETE|VK_0..=VK_9|VK_A..=VK_Z|VK_NUMPAD0..=VK_ADD|VK_SUBTRACT..=VK_F24|VK_OEM_1..=VK_OEM_3|VK_OEM_4..=VK_OEM_7)
}
impl Key {
    fn allowed(self) -> bool {
        self.1 < 8
            && supported(self.0)
            && !(self.0 == VK_C && self.1 & CTRL != 0)
            && !(self.0 == VK_F4 && self.1 & ALT != 0)
    }
    fn label(self) -> String {
        let Self(k, m) = self;
        let mut s = String::new();
        if m & CTRL != 0 {
            s.push_str("Ctrl+")
        }
        if m & SHIFT != 0 {
            s.push_str("Shift+")
        }
        if m & ALT != 0 {
            s.push_str("Alt+")
        }
        s.push_str(&match k {
            VK_0..=VK_9 | VK_A..=VK_Z => (k as u8 as char).to_string(),
            VK_F1..=VK_F24 => format!("F{}", k - VK_F1 + 1),
            VK_NUMPAD0..=VK_NUMPAD9 => format!("Num{}", k - VK_NUMPAD0),
            _ => match k {
                VK_XBUTTON1 => "М4",
                VK_XBUTTON2 => "М5",
                VK_MBUTTON => "СКМ",
                VK_BACK => "Backspace",
                VK_SPACE => "Space",
                VK_PRIOR => "PgUp",
                VK_NEXT => "PgDn",
                VK_END => "End",
                VK_HOME => "Home",
                VK_LEFT => "←",
                VK_UP => "↑",
                VK_RIGHT => "→",
                VK_DOWN => "↓",
                VK_INSERT => "Ins",
                VK_DELETE => "Del",
                VK_ADD => "Num+",
                VK_SUBTRACT => "Num−",
                VK_MULTIPLY => "Num*",
                VK_DECIMAL => "Num.",
                VK_DIVIDE => "Num/",
                VK_OEM_1 => ";",
                VK_OEM_PLUS => "=",
                VK_OEM_COMMA => ",",
                VK_OEM_MINUS => "−",
                VK_OEM_PERIOD => ".",
                VK_OEM_2 => "/",
                VK_OEM_3 => "~",
                VK_OEM_4 => "[",
                VK_OEM_5 => "\\",
                VK_OEM_6 => "]",
                VK_OEM_7 => "'",
                _ => "—",
            }
            .to_owned(),
        });
        s
    }
}
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Map([Key; COMMANDS.len()]);
impl Prefs {
    pub fn keys(&self) -> Map {
        self.bindings.unwrap_or_else(|| Map::legacy(self.mouse))
    }
}
impl Map {
    fn legacy(mode: Mode) -> Self {
        let (compare, pin) = match mode {
            Mode::Side => (Key(VK_XBUTTON1, 0), Key(VK_XBUTTON2, 0)),
            Mode::Wheel => (Key(VK_MBUTTON, 0), Key(VK_MBUTTON, CTRL)),
            Mode::Off => (Key::default(), Key::default()),
        };
        Self([
            Key(VK_F5, 0),
            Key(VK_F6, 0),
            Key(VK_F6, SHIFT),
            Key(VK_F7, 0),
            Key(VK_F10, 0),
            Key(VK_F10, SHIFT),
            compare,
            pin,
            Key(VK_F9, 0),
            Key(VK_F9, SHIFT),
            Key(VK_I, 0),
        ])
    }
    pub fn name(self, c: Command) -> String {
        self.0[c as usize].label()
    }
    pub fn shortcut(self, c: Command) -> String {
        let alt = match c {
            Compare => Paste,
            Pin => Save,
            _ => return self.name(c),
        };
        if self.0[c as usize].0 != 0 {
            self.name(c)
        } else if self.0[alt as usize].0 != 0 {
            format!("Ctrl+C → {}", self.name(alt))
        } else {
            "—".into()
        }
    }
    pub fn hint(self) -> String {
        format!(
            "{} сравнить   ·   {} запомнить",
            self.shortcut(Compare),
            self.shortcut(Pin)
        )
    }
    pub fn footer(self) -> String {
        let mut s = format!(
            "{} Билд    {} Панель    {} Раздел",
            self.name(CycleBuild),
            self.name(Panel),
            self.name(Tab)
        );
        let item = format!("    {} Вещь", self.shortcut(Compare));
        if s.chars().count() + item.chars().count() <= 46 {
            s.push_str(&item)
        }
        s
    }
    pub fn inventory(self) -> String {
        if self.0[Inventory as usize].0 == 0 {
            "По смене зоны и каждые 2 мин. Отслеживание инвентаря отключено.".into()
        } else {
            format!(
                "Проверяем PoB после инвентаря ({}), при смене зоны и каждые 2 мин.",
                self.name(Inventory)
            )
        }
    }
    fn set(&mut self, c: Command, k: Key) -> Result<(), String> {
        if k != Key::default() {
            if !k.allowed() {
                return Err("Системное сочетание или Ctrl+C. Выбери другую клавишу.".into());
            }
            if let Some(other) = COMMANDS
                .into_iter()
                .find(|&x| x != c && self.0[x as usize] == k)
            {
                return Err(format!(
                    "{} уже назначено на «{}». Сначала освободи сочетание.",
                    k.label(),
                    other.title()
                ));
            }
        }
        self.0[c as usize] = k;
        Ok(())
    }
}
#[derive(Default)]
pub struct Edges(Option<u16>);
impl Edges {
    fn sample(&mut self, map: Map, m: u8, is_down: impl Fn(u16) -> bool) -> Option<Command> {
        let mut held = 0;
        let mut matched = 0;
        for (i, key) in map.0.iter().enumerate() {
            if key.0 != 0 && is_down(key.0) {
                held |= 1 << i;
                if key.1 == m {
                    matched |= 1 << i
                }
            }
        }
        // A held main key cannot retrigger by changing modifiers or focus.
        let old = self.0.replace(held)?;
        let new = matched & !old;
        if new.count_ones() == 1 {
            Some(COMMANDS[new.trailing_zeros() as usize])
        } else {
            None
        }
    }
    pub fn poll(&mut self, map: Map) -> Option<Command> {
        self.sample(map, mods(), down)
    }
}

#[derive(Default, Clone, PartialEq)]
pub struct Editor {
    capture: Option<Command>,
    message: String,
    error: bool,
    confirm: bool,
    previous: usize,
}
pub fn open(m: &mut Model) {
    if m.tab != 8 {
        m.editor = Editor {
            previous: m.tab,
            ..Default::default()
        };
        m.tab = 8
    }
}
fn assign(m: &mut Model, c: Command, k: Key) {
    let mut keys = m.prefs.keys();
    m.editor.capture = None;
    m.editor.confirm = false;
    match keys.set(c, k) {
        Ok(()) => {
            m.prefs.bindings = Some(keys);
            m.pob_info.clear();
            m.editor.message = format!(
                "{}   ·   {}",
                c.title(),
                if k.0 == 0 {
                    "Отключено".into()
                } else {
                    k.label()
                }
            );
            m.editor.error = false;
        }
        Err(msg) => {
            m.editor.error = true;
            m.editor.message = msg;
        }
    }
}
// Translate Rune's physical keys to the same virtual keys used for in-game
// polling. The letter labels refer to the US/Russian keyboard positions.
fn virtual_key(code: rune::PhysicalKeyCode) -> Option<u16> {
    use rune::PhysicalKeyCode::*;
    for (first, last, base) in [
        (KeyA, KeyZ, VK_A),
        (Digit0, Digit9, VK_0),
        (F1, F24, VK_F1),
        (Numpad0, Numpad9, VK_NUMPAD0),
    ] {
        if (first..=last).contains(&code) {
            return Some(base + (code as u16 - first as u16));
        }
    }
    Some(match code {
        Escape => VK_ESCAPE,
        Backspace => VK_BACK,
        Space => VK_SPACE,
        PageUp => VK_PRIOR,
        PageDown => VK_NEXT,
        End => VK_END,
        Home => VK_HOME,
        ArrowLeft => VK_LEFT,
        ArrowUp => VK_UP,
        ArrowRight => VK_RIGHT,
        ArrowDown => VK_DOWN,
        Insert => VK_INSERT,
        Delete => VK_DELETE,
        NumpadAdd => VK_ADD,
        NumpadSubtract => VK_SUBTRACT,
        NumpadMultiply => VK_MULTIPLY,
        NumpadDecimal => VK_DECIMAL,
        NumpadDivide => VK_DIVIDE,
        Semicolon => VK_OEM_1,
        Equal => VK_OEM_PLUS,
        Comma => VK_OEM_COMMA,
        Minus => VK_OEM_MINUS,
        Period => VK_OEM_PERIOD,
        Slash => VK_OEM_2,
        Backquote => VK_OEM_3,
        BracketLeft => VK_OEM_4,
        Backslash => VK_OEM_5,
        BracketRight => VK_OEM_6,
        Quote => VK_OEM_7,
        _ => return None,
    })
}
pub fn capture(s: &mut crate::State, event: &rune::WindowEvent, _: &mut rune::Tx) -> bool {
    use rune::{PhysicalKey, PointerButton, WindowEvent as Ev};
    if !matches!(
        event,
        Ev::Focused(false) | Ev::Key(_) | Ev::PointerButton { pressed: true, .. }
    ) {
        return false;
    }
    let Some(c) = s.shared.lock().unwrap().model.editor.capture else {
        return false;
    };
    let (vk, m) = match event {
        Ev::Focused(false) => {
            change(&s.shared, |m| m.editor.capture = None);
            return false;
        }
        Ev::Key(k) if k.pressed && !k.repeat => {
            let PhysicalKey::Code(code) = k.physical_key else {
                return true;
            };
            let Some(v) = virtual_key(code) else {
                return true;
            };
            (v, k.mods)
        }
        Ev::Key(_) => return true,
        Ev::PointerButton { button, mods, .. } => {
            let v = match button {
                PointerButton::Back => VK_XBUTTON1,
                PointerButton::Forward => VK_XBUTTON2,
                PointerButton::Middle => VK_MBUTTON,
                _ => return false,
            };
            (v, *mods)
        }
        _ => return false,
    };
    let flags =
        (m.ctrl as u8) * CTRL | (m.shift as u8) * SHIFT | (m.alt as u8) * ALT | (m.logo as u8) * 8;
    change(&s.shared, |m| {
        if m.tab != 8 || m.editor.capture != Some(c) {
            return;
        }
        if vk == VK_ESCAPE {
            m.editor.capture = None;
            m.editor.message.clear()
        } else {
            assign(m, c, Key(vk, flags))
        }
    });
    true
}
pub fn hover_toggle(m: &Model) -> rune::El {
    crate::ui::button(
        if m.prefs.hover {
            "Наведение  ·  вкл."
        } else {
            "Наведение  ·  выкл."
        },
        173.,
        "hover-toggle",
        |m| {
            m.prefs.hover = !m.prefs.hover;
            m.sim.end_hover()
        },
    )
}
pub fn view(m: &Model) -> rune::El {
    use crate::ui::*;
    use rune::el;
    let keys = m.prefs.keys();
    let editor = &m.editor;
    let mut e=el().size(744.,686.)
        .child(eyebrow("COMPASS     /     УПРАВЛЕНИЕ",GOLD).absolute(29.,24.))
        .child(head("Горячие клавиши",30.).absolute(28.,45.))
        .child(hover_toggle(m).absolute(422.,41.))
        .child(button("Готово",108.,"bind-done",|m|{m.tab=m.editor.previous;m.editor=Editor::default()}).absolute(606.,41.))
        .child(label("Нажми на назначение и задай новую клавишу.  ×  отключает команду.  Esc отменяет ввод.").absolute(29.,96.))
        .child(eyebrow("ПАНЕЛЬ И МАРШРУТ",GOLD).absolute(29.,142.))
        .child(eyebrow("ПРЕДМЕТЫ",GOLD).absolute(381.,142.))
        .child(eyebrow("АВТООБНОВЛЕНИЕ ГЕРОЯ",GOLD).absolute(381.,398.));
    for (i, cx) in COMMANDS.into_iter().enumerate() {
        let x = if i < 6 { 28. } else { 380. };
        let y = if cx == Inventory {
            428.
        } else {
            172. + (i % 6) as f32 * 51.2
        };
        let on = editor.capture == Some(cx);
        let binding = if on {
            "Нажми…".into()
        } else {
            keys.name(cx)
        };
        let key = el()
            .size(127., 32.)
            .radius(4.)
            .center()
            .fill(c(if on { 0x493920 } else { 0x222c34 }))
            .border(1., c(if on { GOLD } else { 0x3c474f }))
            .child(txt(
                &binding,
                if binding.chars().count() > 15 {
                    10.
                } else {
                    13.
                },
                600.,
                if on { GOLD } else { 0xa4d9f7 },
            ));
        let clear = el()
            .size(31., 32.)
            .radius(4.)
            .center()
            .child(txt("×", 18., 450., FADE));
        let row = el()
            .size(334., 45.)
            .radius(5.)
            .fill(c(PANEL))
            .child(txt(cx.title(), 13., 550., INK).absolute(10., 14.))
            .child(
                action(key, format!("bind-{i}"), move |m| {
                    m.editor.capture = if on { None } else { Some(cx) };
                    m.editor.message.clear();
                    m.editor.confirm = false;
                    m.editor.error = false;
                })
                .focusable(false)
                .absolute(171., 6.),
            )
            .child(
                action(clear, format!("clear-{i}"), move |m| {
                    assign(m, cx, Key::default())
                })
                .focusable(false)
                .absolute(300., 6.),
            );
        e = e.child(row.absolute(x, y));
    }
    let (msg, color) = if let Some(action) = editor.capture {
        (
            format!(
                "«{}»   ·   Нажми клавишу, М4, М5 или колесо. Esc — отмена.",
                action.title()
            ),
            GOLD,
        )
    } else if editor.confirm {
        (
            "Вернуть все назначения по умолчанию? Нажми ещё раз для сброса.".into(),
            GOLD,
        )
    } else if editor.message.is_empty() {
        (
            "Можно добавить Ctrl, Shift или Alt. Изменения сохраняются автоматически.".into(),
            FADE,
        )
    } else {
        (
            editor.message.clone(),
            if editor.error { 0xf19480 } else { 0x98dfba },
        )
    };
    e.child(el().size(686.,46.).radius(5.).fill(c(0x162128)).child(txt(msg,13.,550.,color).w(665.).wrap().absolute(12.,13.)).absolute(28.,496.))
        .child(label("Сочетания работают в активной игре. Выбирай свободные кнопки, игра тоже получит нажатие.").absolute(29.,562.))
        .child(label("Наведение читает подсказку с экрана. Если цифры вызывают сомнения, проверь вещь вручную.").absolute(29.,584.))
        .child(label("«Инвентарь» должен совпадать с кнопкой в PoE 2.").absolute(29.,636.))
        .child(button(if editor.confirm{"Подтвердить сброс"}else{"По умолчанию"},176.,"bind-reset",|m|{
            m.editor.capture=None;
            if m.editor.confirm {
                m.prefs.bindings=Some(Map::legacy(Mode::Side));
                m.pob_info.clear();
                m.editor.confirm=false;m.editor.error=false;
                m.editor.message="Восстановлены стандартные назначения.".into()
            }else{m.editor.confirm=true}
        }).absolute(538.,624.))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn legacy_and_persistence() {
        let mut p = Prefs::default();
        p.mouse = Mode::Wheel;
        assert_eq!(p.keys().name(Pin), "Ctrl+СКМ");
        p.mouse = Mode::Off;
        assert_eq!(p.keys().shortcut(Compare), "Ctrl+C → F9");
        let mut map = p.keys();
        map.set(Compare, Key(VK_F8, SHIFT | CTRL)).unwrap();
        map.set(Panel, Key::default()).unwrap();
        p.bindings = Some(map);
        let restored: Prefs = serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
        assert_eq!(restored.keys(), map);
        assert_eq!(restored.keys().shortcut(Compare), "Ctrl+Shift+F8");
    }
    #[test]
    fn reject_duplicates_and_reserved() {
        let mut m = Model::default();
        let init = m.prefs.keys();
        for k in [
            Key(VK_F6, SHIFT),
            Key(VK_C, CTRL),
            Key(VK_LBUTTON, 0),
            Key(VK_F4, ALT),
            Key(VK_I, 0),
        ] {
            assign(&mut m, Compare, k);
            assert!(m.editor.error);
            assert_eq!(m.prefs.keys(), init);
        }
        assign(&mut m, Panel, Key::default());
        assign(&mut m, Compare, Key(VK_F6, 0));
        assert_eq!(m.prefs.keys().name(Compare), "F6");
    }
    #[test]
    fn exact_edges_and_focus() {
        let map = Map::legacy(Mode::Side);
        let mut e = Edges::default();
        for (vk, modifiers, expected) in [
            (VK_XBUTTON1, 0, None),
            (0, 0, None),
            (VK_XBUTTON1, 0, Some(Compare)),
            (VK_XBUTTON1, 0, None),
            (0, 0, None),
            (VK_XBUTTON2, 0, Some(Pin)),
            (VK_F6, SHIFT, Some(Side)),
            (VK_F6, 0, None),
            (0, 0, None),
            (VK_F6, CTRL, None),
            (VK_F6, 0, None),
            (0, 0, None),
            (VK_F6, 0, Some(Panel)),
            (VK_I, 0, Some(Inventory)),
            (VK_I, 0, None),
            (VK_F10, SHIFT, Some(Prev)),
        ] {
            assert_eq!(e.sample(map, modifiers, |k| k == vk), expected)
        }
    }
}
