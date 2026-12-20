//! Compass shortcuts and Settings view.
//! Poll only configured keys in PoE and listen for a new binding exclusively
//! while the foreground Settings page requests one.
use crate::{Model, Prefs, Screen, change, quick::Mode};

#[cfg(windows)]
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;

#[cfg(not(windows))]
mod vk {
    pub const VK_LBUTTON: u16 = 0x01;
    pub const VK_MBUTTON: u16 = 0x04;
    pub const VK_XBUTTON1: u16 = 0x05;
    pub const VK_XBUTTON2: u16 = 0x06;
    pub const VK_BACK: u16 = 0x08;
    pub const VK_SHIFT: u16 = 0x10;
    pub const VK_CONTROL: u16 = 0x11;
    pub const VK_MENU: u16 = 0x12;
    pub const VK_ESCAPE: u16 = 0x1B;
    pub const VK_SPACE: u16 = 0x20;
    pub const VK_PRIOR: u16 = 0x21;
    pub const VK_NEXT: u16 = 0x22;
    pub const VK_END: u16 = 0x23;
    pub const VK_HOME: u16 = 0x24;
    pub const VK_LEFT: u16 = 0x25;
    pub const VK_UP: u16 = 0x26;
    pub const VK_RIGHT: u16 = 0x27;
    pub const VK_DOWN: u16 = 0x28;
    pub const VK_INSERT: u16 = 0x2D;
    pub const VK_DELETE: u16 = 0x2E;
    pub const VK_0: u16 = 0x30;
    pub const VK_9: u16 = 0x39;
    pub const VK_A: u16 = 0x41;
    pub const VK_C: u16 = 0x43;
    pub const VK_I: u16 = 0x49;
    pub const VK_Z: u16 = 0x5A;
    pub const VK_LWIN: u16 = 0x5B;
    pub const VK_RWIN: u16 = 0x5C;
    pub const VK_NUMPAD0: u16 = 0x60;
    pub const VK_NUMPAD9: u16 = 0x69;
    pub const VK_MULTIPLY: u16 = 0x6A;
    pub const VK_ADD: u16 = 0x6B;
    pub const VK_SUBTRACT: u16 = 0x6D;
    pub const VK_DECIMAL: u16 = 0x6E;
    pub const VK_DIVIDE: u16 = 0x6F;
    pub const VK_F1: u16 = 0x70;
    pub const VK_F4: u16 = 0x73;
    pub const VK_F5: u16 = 0x74;
    pub const VK_F6: u16 = 0x75;
    pub const VK_F7: u16 = 0x76;
    pub const VK_F8: u16 = 0x77;
    pub const VK_F9: u16 = 0x78;
    pub const VK_F10: u16 = 0x79;
    pub const VK_F24: u16 = 0x87;
    pub const VK_OEM_1: u16 = 0xBA;
    pub const VK_OEM_PLUS: u16 = 0xBB;
    pub const VK_OEM_COMMA: u16 = 0xBC;
    pub const VK_OEM_MINUS: u16 = 0xBD;
    pub const VK_OEM_PERIOD: u16 = 0xBE;
    pub const VK_OEM_2: u16 = 0xBF;
    pub const VK_OEM_3: u16 = 0xC0;
    pub const VK_OEM_4: u16 = 0xDB;
    pub const VK_OEM_5: u16 = 0xDC;
    pub const VK_OEM_6: u16 = 0xDD;
    pub const VK_OEM_7: u16 = 0xDE;
}
#[cfg(not(windows))]
use vk::*;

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
            Panel => "Показать / скрыть панель",
            Side => "Перенести панель",
            Tab => "Следующий раздел HUD",
            Next => "Шаг / этап вперёд",
            Prev => "Шаг / этап назад",
            Compare => "Сравнить вещь",
            Pin => "Запомнить вещь",
            Paste => "Сравнить из буфера",
            Save => "Сохранить из буфера",
            Inventory => "Инвентарь в PoE 2",
        }
    }
}
const CTRL: u8 = 1;
const SHIFT: u8 = 2;
const ALT: u8 = 4;
#[cfg(windows)]
fn down(k: u16) -> bool {
    unsafe { GetAsyncKeyState(k as i32) < 0 }
}
#[cfg(not(windows))]
fn down(_k: u16) -> bool {
    false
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
            "{} сравнить · {} запомнить",
            self.shortcut(Compare),
            self.shortcut(Pin)
        )
    }
    pub fn footer(self) -> String {
        let mut s = format!(
            "{} Билд · {} Панель · {} Раздел",
            self.name(CycleBuild),
            self.name(Panel),
            self.name(Tab)
        );
        let item = format!(" · {} Вещь", self.shortcut(Compare));
        if s.chars().count() + item.chars().count() <= 48 {
            s.push_str(&item)
        }
        s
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
                    "{} уже назначено на «{}». Сначала освободи её.",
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
}
pub fn open(m: &mut Model) {
    m.editor = Editor::default();
    m.set_screen(Screen::Settings);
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
                "{}: {}",
                c.title(),
                if k.0 == 0 {
                    "отключено".into()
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
        if m.screen != Screen::Settings || m.editor.capture != Some(c) {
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

fn toggle_row(title: &str, on: bool, key: &str, f: impl Fn(&mut Model) + 'static) -> rune::El {
    use crate::ui::*;
    use rune::{el, row};
    let pill = el()
        .size(40., 22.)
        .radius(11.)
        .fill(c(if on { GOLD } else { SURFACE_RAISED }))
        .border(1., c(if on { GOLD } else { LINE_STRONG }))
        .child(
            el().size(16., 16.)
                .radius(8.)
                .fill(c(if on { CANVAS } else { SUB }))
                .absolute(if on { 21. } else { 3. }, 3.),
        );
    action(
        row()
            .w(248.)
            .h(44.)
            .px(12.)
            .items_center()
            .justify_between()
            .radius(6.)
            .fill(c(SURFACE))
            .border(1., c(LINE))
            .child(txt(title, 13., 500., INK))
            .child(pill),
        key,
        f,
    )
}

pub fn view(m: &Model) -> rune::El {
    use crate::ui::*;
    use rune::{col, el, row};

    let keys = m.prefs.keys();
    let editor = &m.editor;

    let header = row()
        .w_full()
        .items_center()
        .justify_between()
        .child(head("Настройки", 24.))
        .child(
            row()
                .gap(8.)
                .child(secondary_button(
                    if m.preview {
                        "Скрыть тест HUD"
                    } else {
                        "Показать тест HUD"
                    },
                    148.,
                    "settings-preview",
                    |m| {
                        m.preview = !m.preview;
                        m.hidden = false;
                    },
                ))
                .child(secondary_button(
                    if m.right {
                        "Панель: справа"
                    } else {
                        "Панель: слева"
                    },
                    136.,
                    "settings-side",
                    |m| m.right = !m.right,
                )),
        );

    let toggles = row()
        .w_full()
        .gap(12.)
        .child(toggle_row(
            "Наведение (OCR)",
            m.prefs.hover,
            "set-hover",
            |m| {
                m.prefs.hover = !m.prefs.hover;
                m.sim.end_hover();
            },
        ))
        .child(toggle_row(
            "Награды кампании",
            m.prefs.zone_hints,
            "set-zones",
            |m| {
                m.prefs.zone_hints = !m.prefs.zone_hints;
                if !m.prefs.zone_hints {
                    m.zone_hint = None;
                }
            },
        ))
        .child(toggle_row(
            "Автообновление",
            m.prefs.auto_sync,
            "set-auto",
            crate::auto::toggle,
        ));

    let make_row = |i: usize, cx: Command| {
        let on = editor.capture == Some(cx);
        let binding = if on {
            "Нажми клавишу…".into()
        } else {
            keys.name(cx)
        };
        let key_btn = action(
            el().size(116., 28.)
                .radius(4.)
                .center()
                .fill(c(if on { ACTIVE_BG } else { SURFACE_RAISED }))
                .border(1., c(if on { GOLD } else { LINE_STRONG }))
                .child(txt(
                    &binding,
                    if binding.chars().count() > 14 {
                        10.5
                    } else {
                        12.
                    },
                    600.,
                    if on { GOLD } else { INK },
                )),
            format!("bind-{i}"),
            move |m| {
                m.editor.capture = if on { None } else { Some(cx) };
                m.editor.message.clear();
                m.editor.confirm = false;
                m.editor.error = false;
            },
        )
        .focusable(false);

        let clear_btn = action(
            el().size(28., 28.)
                .radius(4.)
                .center()
                .child(txt("×", 16., 450., SUB)),
            format!("clear-{i}"),
            move |m| assign(m, cx, Key::default()),
        )
        .focusable(false);

        row()
            .w_full()
            .h(40.)
            .px(12.)
            .items_center()
            .justify_between()
            .radius(6.)
            .fill(c(SURFACE))
            .border(1., c(LINE))
            .child(txt(cx.title(), 13., 500., INK))
            .child(row().gap(6.).items_center().child(key_btn).child(clear_btn))
    };

    let mut left_col = col()
        .w(376.)
        .gap(8.)
        .child(section_title("Панель и маршрут"));
    for (i, cx) in COMMANDS[..6].iter().copied().enumerate() {
        left_col = left_col.child(make_row(i, cx));
    }

    let mut right_col = col()
        .w(376.)
        .gap(8.)
        .child(section_title("Предметы и инвентарь"));
    for (offset, cx) in COMMANDS[6..].iter().copied().enumerate() {
        right_col = right_col.child(make_row(6 + offset, cx));
    }

    let (msg, color) = if let Some(cmd) = editor.capture {
        (
            format!(
                "«{}»: нажми клавишу, М4, М5 или СКМ. Esc отменяет.",
                cmd.title()
            ),
            GOLD,
        )
    } else if editor.confirm {
        (
            "Сбросить все назначения к стандартным? Нажми ещё раз для подтверждения.".into(),
            GOLD,
        )
    } else if !editor.message.is_empty() {
        (
            editor.message.clone(),
            if editor.error { BAD } else { GOOD },
        )
    } else {
        (
            "Нажми на клавишу, чтобы переназначить. Сохраняется автоматически.".into(),
            SUB,
        )
    };

    let footer = row()
        .w_full()
        .items_center()
        .justify_between()
        .child(txt(msg, 12.5, 500., color).w(560.).max_lines(2).wrap())
        .child(secondary_button(
            if editor.confirm {
                "Подтвердить сброс"
            } else {
                "Сбросить клавиши"
            },
            168.,
            "bind-reset",
            |m| {
                m.editor.capture = None;
                if m.editor.confirm {
                    m.prefs.bindings = Some(Map::legacy(Mode::Side));
                    m.pob_info.clear();
                    m.editor.confirm = false;
                    m.editor.error = false;
                    m.editor.message = "Стандартные клавиши восстановлены.".into();
                } else {
                    m.editor.confirm = true;
                }
            },
        ));

    col()
        .size(824., 700.)
        .px(28.)
        .py(24.)
        .gap(20.)
        .fill(c(CANVAS))
        .child(header)
        .child(toggles)
        .child(row().w_full().gap(16.).child(left_col).child(right_col))
        .child(el().grow(1.))
        .child(rule(768.))
        .child(footer)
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
