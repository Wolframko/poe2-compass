//! Read only a stationary, visible PoE 2 item tooltip. No input or clipboard.
#[cfg(windows)]
mod imp {
    use crate::{Shared, change, translate};
    use std::{
        sync::{Arc, Mutex},
        thread,
        time::{Duration, Instant},
    };
    use windows::{
        Globalization::Language,
        Graphics::{
            Capture::{Direct3D11CaptureFramePool, GraphicsCaptureItem, GraphicsCaptureSession},
            DirectX::{Direct3D11::IDirect3DDevice, DirectXPixelFormat},
            Imaging::{BitmapPixelFormat, SoftwareBitmap},
        },
        Media::Ocr::OcrEngine,
        Security::Cryptography::CryptographicBuffer,
        Win32::{
            Foundation::{HMODULE, HWND},
            Graphics::{
                Direct3D::D3D_DRIVER_TYPE_HARDWARE,
                Direct3D11::*,
                Dxgi::{Common::*, IDXGIDevice},
            },
            System::WinRT::{
                Direct3D11::{CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess},
                Graphics::Capture::IGraphicsCaptureItemInterop,
                RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize,
            },
        },
        core::{HSTRING, Interface, factory},
    };
    use windows_sys::Win32::{
        Foundation::{POINT, RECT},
        Graphics::Gdi::*,
        UI::WindowsAndMessaging::*,
    };

    #[derive(Clone, Copy, Debug, PartialEq)]
    struct Pointer {
        window: isize,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
    }
    impl Pointer {
        fn get() -> Option<Self> {
            unsafe {
                let hwnd = GetForegroundWindow();
                let mut pt = POINT::default();
                let mut r = RECT::default();
                if hwnd.is_null()
                    || !crate::in_game()
                    || GetCursorPos(&mut pt) == 0
                    || GetAncestor(WindowFromPoint(pt), GA_ROOT) != hwnd
                    || GetClientRect(hwnd, &mut r) == 0
                    || ScreenToClient(hwnd, &mut pt) == 0
                {
                    return None;
                }
                let (w, h) = (r.right, r.bottom);
                if !(640..=10000).contains(&w)
                    || !(480..=5000).contains(&h)
                    || !(0..w).contains(&pt.x)
                    || !(0..h).contains(&pt.y)
                {
                    return None;
                }
                if pt.x.min(w - pt.x) > h * 64 / 100 || pt.y > h * 86 / 100 {
                    return None;
                }
                Some(Self {
                    window: hwnd as isize,
                    x: pt.x,
                    y: pt.y,
                    w,
                    h,
                })
            }
        }
        fn near(self, b: Self) -> bool {
            self.window == b.window
                && self.w == b.w
                && self.h == b.h
                && (self.x - b.x).abs() <= 6
                && (self.y - b.y).abs() <= 6
        }
    }

    struct Capture {
        gpu: ID3D11Device,
        ctx: ID3D11DeviceContext,
        pool: Direct3D11CaptureFramePool,
        session: GraphicsCaptureSession,
        window: isize,
    }
    impl Drop for Capture {
        fn drop(&mut self) {
            let _ = self.session.Close();
            let _ = self.pool.Close();
        }
    }
    impl Capture {
        fn open(p: Pointer) -> windows::core::Result<Self> {
            unsafe {
                let item: GraphicsCaptureItem =
                    factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?
                        .CreateForWindow(HWND(p.window as _))?;
                let (mut device, mut context) = (None, None);
                D3D11CreateDevice(
                    None,
                    D3D_DRIVER_TYPE_HARDWARE,
                    HMODULE::default(),
                    D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                    None,
                    D3D11_SDK_VERSION,
                    Some(&mut device),
                    None,
                    Some(&mut context),
                )?;
                let gpu = device.unwrap();
                let dev: IDirect3DDevice =
                    CreateDirect3D11DeviceFromDXGIDevice(&gpu.cast::<IDXGIDevice>()?)?.cast()?;
                let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(
                    &dev,
                    DirectXPixelFormat::B8G8R8A8UIntNormalized,
                    2,
                    item.Size()?,
                )?;
                let session = pool.CreateCaptureSession(&item)?;
                let _ = session.SetIsCursorCaptureEnabled(false);
                // Remove the yellow Windows 11 capture border around PoE 2 when supported.
                let _ = session.SetIsBorderRequired(false);
                let _ = session
                    .SetMinUpdateInterval(windows::Foundation::TimeSpan { Duration: 800_000 });
                session.StartCapture()?;
                Ok(Self {
                    gpu,
                    ctx: context.unwrap(),
                    pool,
                    session,
                    window: p.window,
                })
            }
        }
        fn read(&self, p: Pointer) -> Option<Frame> {
            for _ in 0..2 {
                if let Ok(f) = self.pool.TryGetNextFrame() {
                    let _ = f.Close();
                } else {
                    break;
                }
            }
            let start = Instant::now();
            let f = loop {
                if let Ok(f) = self.pool.TryGetNextFrame() {
                    break f;
                }
                if start.elapsed() > Duration::from_millis(260) {
                    return None;
                }
                thread::sleep(Duration::from_millis(7));
            };
            let size = f.ContentSize().ok()?;
            if self.window != p.window
                || !Pointer::get()?.near(p)
                || size.Width < p.w
                || size.Height < p.h
            {
                return None;
            }
            let left = (p.x - p.h * 62 / 100).max(0);
            let right = (p.x + p.h * 62 / 100).min(p.w);
            let (w, h) = ((right - left) as usize, p.h as usize);
            let ox = (size.Width - p.w) / 2;
            let oy = (size.Height - p.h - ox).max(0);
            unsafe {
                let surface: IDirect3DDxgiInterfaceAccess = f.Surface().ok()?.cast().ok()?;
                let tex: ID3D11Texture2D = surface.GetInterface().ok()?;
                let mut desc = D3D11_TEXTURE2D_DESC::default();
                tex.GetDesc(&mut desc);
                if desc.Width < size.Width as u32
                    || desc.Height < size.Height as u32
                    || desc.Format != DXGI_FORMAT_B8G8R8A8_UNORM
                {
                    return None;
                }
                let stage = D3D11_TEXTURE2D_DESC {
                    Width: w as u32,
                    Height: h as u32,
                    MipLevels: 1,
                    ArraySize: 1,
                    Format: desc.Format,
                    SampleDesc: DXGI_SAMPLE_DESC {
                        Count: 1,
                        Quality: 0,
                    },
                    Usage: D3D11_USAGE_STAGING,
                    CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                    ..Default::default()
                };
                let mut dst = None;
                self.gpu
                    .CreateTexture2D(&stage, None, Some(&mut dst))
                    .ok()?;
                let dst = dst?;
                let region = D3D11_BOX {
                    left: (left + ox) as u32,
                    top: oy as u32,
                    right: (right + ox) as u32,
                    bottom: (oy + p.h) as u32,
                    front: 0,
                    back: 1,
                };
                self.ctx
                    .CopySubresourceRegion(&dst, 0, 0, 0, 0, &tex, 0, Some(&region));
                let mut map = D3D11_MAPPED_SUBRESOURCE::default();
                self.ctx
                    .Map(&dst, 0, D3D11_MAP_READ, 0, Some(&mut map))
                    .ok()?;
                let mut px = Vec::with_capacity(w * h);
                for row in 0..h {
                    let data = map.pData.cast::<u8>().add(row * map.RowPitch as usize);
                    px.extend_from_slice(std::slice::from_raw_parts(data.cast::<u32>(), w));
                }
                self.ctx.Unmap(&dst, 0);
                let _ = f.Close();
                Some(Frame {
                    w,
                    h,
                    x: (p.x - left) as usize,
                    y: p.y as usize,
                    px,
                })
            }
        }
    }

    struct Frame {
        w: usize,
        h: usize,
        x: usize,
        y: usize,
        px: Vec<u32>,
    }
    fn blue(v: u32) -> bool {
        let (b, g, r) = (
            (v & 255) as i32,
            ((v >> 8) & 255) as i32,
            ((v >> 16) & 255) as i32,
        );
        b > 110 && b > g + 41 && b > r + 41 && (g - r).abs() < 22 && r > 45
    }

    #[derive(Debug, Clone, Copy)]
    struct Bar {
        left: usize,
        right: usize,
        y: usize,
    }
    impl Bar {
        fn center(self) -> usize {
            (self.left + self.right) / 2
        }
        fn width(self) -> usize {
            self.right - self.left
        }
    }
    #[derive(Debug, Clone, PartialEq)]
    struct Tip {
        left: usize,
        right: usize,
        base_y: usize,
        blocked: bool,
        plain: bool,
        signature: u64,
        rows: Vec<(usize, usize)>,
    }
    impl Frame {
        fn row(&self, y: usize) -> &[u32] {
            &self.px[y * self.w..(y + 1) * self.w]
        }
        fn detect(&self) -> Option<Tip> {
            let h = self.h;
            let mut bars: Vec<Bar> = Vec::new();
            for y in 0..(self.y + h / 4).min(h * 9 / 10) {
                let r = self.row(y);
                let mut start = 0;
                let mut value = r[0];
                for x in (4..r.len()).step_by(4) {
                    let v = r[x];
                    if (v & 255).abs_diff(value & 255) > 16
                        || ((v >> 8) & 255).abs_diff((value >> 8) & 255) > 18
                        || x + 4 >= r.len()
                    {
                        if x - start > h * 24 / 100
                            && value & 255 > 31
                            && self.x + h / 14 >= start
                            && self.x <= x + h / 14
                        {
                            let b = Bar {
                                left: start,
                                right: x,
                                y,
                            };
                            if b.center().abs_diff(self.x) < h / 3 {
                                bars.push(b)
                            }
                        }
                        value = v;
                        start = x;
                    }
                }
            }
            if bars.len() > 64 {
                return None;
            }
            let mut found = None;
            for b in bars.iter().rev() {
                if b.y < h / 40 || b.y + h / 20 >= h {
                    continue;
                }
                if !bars.iter().any(|a| {
                    (h * 22 / 1000..=h * 55 / 1000).contains(&b.y.saturating_sub(a.y))
                        && b.center().abs_diff(a.center()) < h / 35
                        && b.width().abs_diff(a.width()) < h / 13
                }) {
                    continue;
                }
                let left = b.left.saturating_sub(h / 70);
                let right = (b.right + h / 70).min(self.w);
                let mut blocked = false;
                let mut plain = true;
                let mut title = 0;
                for y in b.y - h / 48..b.y - h / 280 {
                    for &v in &self.row(y)[left + h / 30..right - h / 30] {
                        let r = (v >> 16) & 255;
                        let g = (v >> 8) & 255;
                        let blue = v & 255;
                        if r.max(blue) > 165 {
                            title += 1;
                            if r.abs_diff(blue) > 38 || g.abs_diff(blue) > 35 {
                                plain = false;
                            }
                        }
                    }
                }
                if title < h / 18 {
                    continue;
                }
                let mut rows: Vec<(usize, usize)> = vec![];
                let mut start = None;
                let (mut lo, mut hi) = (right, left);
                let end = if b.y < self.y {
                    self.y.min(b.y + h * 65 / 100)
                } else {
                    (b.y + h * 65 / 100).min(h)
                };
                let mut red_rows = 0;
                let mut uncertain = false;
                for y in b.y + h / 40..end {
                    let r = &self.row(y)[left..right];
                    if rows.last().is_some_and(|&(_, end)| y >= end + h / 225)
                        && start.is_none()
                        && r.iter()
                            .filter(|&&v| {
                                !blue(v) && ((v >> 8) & 255) > 88 && (v >> 16) & 255 < 175
                            })
                            .count()
                            > r.len() / 16
                    {
                        break;
                    }
                    let mut n = 0;
                    let mut red = 0;
                    let (mut l, mut u) = (right, left);
                    for (i, &v) in r.iter().enumerate() {
                        if ((v >> 16) & 255) > 175
                            && (v & 255) < 145
                            && ((v >> 8) & 255) < 135
                            && (i + left).abs_diff(b.center()) < h / 16
                        {
                            red += 1
                        }
                        if blue(v) {
                            l = l.min(left + i);
                            u = left + i;
                            n += 1;
                        }
                    }
                    if red > h / 80 {
                        red_rows += 1;
                    }
                    if red_rows >= h / 210 {
                        blocked = true;
                        break;
                    }
                    if n > h / 350 {
                        start.get_or_insert(y);
                        lo = lo.min(l);
                        hi = hi.max(u);
                    } else if let Some(y0) = start.take() {
                        if (h / 180..=h / 45).contains(&(y - y0))
                            && hi - lo > h / 22
                            && ((lo + hi) / 2).abs_diff(b.center()) < h / 35
                        {
                            rows.push((y0, y));
                        } else if !rows.is_empty() && y - y0 > h / 170 && hi - lo > h / 32 {
                            uncertain = true;
                        }
                        lo = right;
                        hi = left;
                    }
                    if rows.last().is_some_and(|&(_, last)| y > last + h / 29) {
                        break;
                    }
                }
                if blocked || plain || !rows.is_empty() {
                    let last = if blocked || rows.is_empty() {
                        self.y
                    } else {
                        rows.last()?.1
                    };
                    if !(last <= self.y + h / 80 && self.y.abs_diff(last) < h / 4
                        || b.y >= self.y && b.y - self.y < h / 4)
                    {
                        continue;
                    }
                    if uncertain && !blocked {
                        continue;
                    }
                    let tip = Tip {
                        left,
                        right,
                        base_y: b.y,
                        blocked,
                        plain,
                        signature: rows
                            .iter()
                            .flat_map(|&(top, end)| top..end)
                            .flat_map(|y| self.row(y)[left..right].iter().step_by(5))
                            .fold(0u64, |acc, &v| acc.rotate_left(3) ^ u64::from(blue(v))),
                        rows,
                    };
                    if let Some(old) = &found {
                        let old: &Tip = old;
                        if old.base_y.abs_diff(b.y) > h / 60 {
                            return None;
                        }
                    } else {
                        found = Some(tip)
                    }
                }
            }
            found
        }
    }

    fn engines() -> Vec<OcrEngine> {
        let mut out = Vec::new();
        for tag in ["ru", "en"] {
            if let Ok(lang) = Language::CreateLanguage(&HSTRING::from(tag))
                && let Ok(eng) = OcrEngine::TryCreateFromLanguage(&lang)
            {
                out.push(eng);
            }
        }
        if out.is_empty()
            && let Ok(eng) = OcrEngine::TryCreateFromUserProfileLanguages()
        {
            out.push(eng);
        }
        out
    }

    impl Tip {
        fn recognize(&self, f: &Frame, ocr: &OcrEngine, scale: usize) -> Option<Vec<String>> {
            let mut bands = vec![(
                self.base_y.saturating_sub(f.h * 21 / 1000),
                self.base_y.saturating_sub(f.h / 300),
            )];
            bands.extend_from_slice(&self.rows);
            let width = (self.right - self.left) * scale + 32;
            let step = f.h / 37 * scale + 12;
            let height = step * bands.len();
            if width > 4000 || height > 4000 {
                return None;
            }
            let mut pixels = vec![255u8; width * height];
            for (i, &(top, bottom)) in bands.iter().enumerate() {
                for y in top..bottom {
                    let r = &f.row(y)[self.left..self.right];
                    if i > 0
                        && bottom - y <= f.h / 330
                        && r.split(|&v| !blue(v)).any(|p| p.len() >= f.h / 30)
                    {
                        continue;
                    }
                    for (x, &v) in r.iter().enumerate() {
                        let b = v & 255;
                        let g = (v >> 8) & 255;
                        let red = (v >> 16) & 255;
                        let ink = if i == 0 {
                            red.max(b).max(g).saturating_sub(85) * 2
                        } else if blue(v) {
                            (b - 90) * 2
                        } else {
                            0
                        };
                        if ink == 0 {
                            continue;
                        }
                        for dy in 0..scale {
                            let index =
                                (step * i + 6 + (y - top) * scale + dy) * width + x * scale + 16;
                            pixels[index..index + scale].fill(255 - ink.min(255) as u8);
                        }
                    }
                }
            }
            let buf = CryptographicBuffer::CreateFromByteArray(&pixels).ok()?;
            let bitmap = SoftwareBitmap::CreateCopyFromBuffer(
                &buf,
                BitmapPixelFormat::Gray8,
                width as i32,
                height as i32,
            )
            .ok()?;
            let result = ocr.RecognizeAsync(&bitmap).ok()?.join().ok()?;
            let mut lines = vec![String::new(); bands.len()];
            for line in result.Lines().ok()? {
                for word in line.Words().ok()? {
                    let rect = word.BoundingRect().ok()?;
                    let row = (rect.Y + rect.Height * 0.5) as usize / step;
                    let s = lines.get_mut(row)?;
                    if !s.is_empty() {
                        s.push(' ')
                    }
                    s.push_str(&word.Text().ok()?.to_string());
                }
            }
            Some(lines)
        }
    }

    enum Reading {
        Item(usize, translate::Candidate),
        Message(&'static str),
    }
    const FAILED: &str = "Не удалось прочитать все свойства.";

    impl Tip {
        fn read_with(&self, f: &Frame, ocr: &OcrEngine) -> Option<Reading> {
            let mut base = None;
            let mut passes = vec![];
            for scale in [1, 2, 3] {
                let Some(lines) = self.recognize(f, ocr, scale) else {
                    continue;
                };
                if let Some(b) = translate::screen_base(&lines[0]) {
                    if base.is_some_and(|old| old != b) {
                        return None;
                    }
                    base = Some(b);
                }
                if self.blocked && base.is_some() {
                    return Some(Reading::Message(
                        "Сначала опознай вещь или проверь требования.",
                    ));
                }
                if let Some(candidate) = translate::screen_item("Compass", None, &lines[1..]) {
                    passes.push((candidate.raw, lines));
                }
                if base.is_some() && passes.len() == 2 && passes[0].0 == passes[1].0 {
                    break;
                }
            }
            let (name, slot) = base?;
            if self.blocked || self.rows.is_empty() && !self.plain {
                return None;
            }
            if passes.len() < 2 || passes.iter().any(|v| v.0 != passes[0].0) {
                return Some(Reading::Message(FAILED));
            }
            Some(Reading::Item(
                slot,
                translate::screen_item(name, None, &passes[0].1[1..])?,
            ))
        }

        fn read(&self, f: &Frame, ocrs: &[OcrEngine]) -> Option<Reading> {
            let mut fallback_msg = None;
            for ocr in ocrs {
                match self.read_with(f, ocr) {
                    Some(Reading::Item(slot, c)) => return Some(Reading::Item(slot, c)),
                    Some(msg @ Reading::Message(_)) if fallback_msg.is_none() => {
                        fallback_msg = Some(msg)
                    }
                    _ => {}
                }
            }
            fallback_msg
        }
    }

    fn clear(sh: &Mutex<Shared>) {
        if sh.lock().unwrap().model.sim.hover_text.is_empty() {
            return;
        }
        change(sh, |m| m.sim.end_hover());
    }

    pub fn spawn(sh: Arc<Mutex<Shared>>) {
        thread::spawn(move || {
            unsafe {
                use windows_sys::Win32::UI::HiDpi::*;
                SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
                if RoInitialize(RO_INIT_MULTITHREADED).is_err() {
                    return;
                }
            }
            watch(sh);
            unsafe { RoUninitialize() }
        });
    }

    fn watch(sh: Arc<Mutex<Shared>>) {
        let mut device: Option<Capture> = None;
        let mut ocrs: Vec<OcrEngine> = Vec::new();
        let mut anchor: Option<Pointer> = None;
        let mut last_tip = None;
        let mut next = Instant::now();
        let mut used = next;
        let mut done = false;
        loop {
            let enabled = {
                let s = sh.lock().unwrap();
                if s.stop {
                    return;
                }
                let m = &s.model;
                m.active
                    && m.prefs.hover
                    && !m.hidden
                    && m.item.is_empty()
                    && !m.prefs.hero.name.is_empty()
            };
            thread::sleep(Duration::from_millis(if enabled { 45 } else { 150 }));
            let now = Instant::now();
            if !enabled || now.duration_since(used) > Duration::from_secs(3) {
                device = None
            }
            if !enabled || now.duration_since(used) > Duration::from_secs(30) {
                ocrs.clear()
            }
            let pointer = if enabled { Pointer::get() } else { None };
            let Some(p) = pointer else {
                if anchor.take().is_some() {
                    clear(&sh)
                }
                last_tip = None;
                continue;
            };
            if !anchor.is_some_and(|a| a.near(p)) {
                clear(&sh);
                anchor = Some(p);
                last_tip = None;
                done = false;
                next = now + Duration::from_millis(330);
                continue;
            }
            if done || now < next {
                continue;
            }
            if !crate::auto::ram_ok() {
                clear(&sh);
                done = true;
                continue;
            }
            used = now;
            if device.as_ref().is_none_or(|d| d.window != p.window) {
                device = Capture::open(p).ok();
            }
            let Some(frame) = device.as_ref().and_then(|d| d.read(p)) else {
                device = None;
                clear(&sh);
                done = true;
                continue;
            };
            let Some(tip) = frame.detect() else {
                clear(&sh);
                done = true;
                continue;
            };
            next = Instant::now() + Duration::from_millis(580);
            if last_tip.as_ref() == Some(&tip)
                && !sh.lock().unwrap().model.sim.hover_text.is_empty()
            {
                continue;
            }
            clear(&sh);
            if ocrs.is_empty() {
                ocrs = engines();
            }
            let Some(result) = tip.read(&frame, &ocrs) else {
                done = true;
                continue;
            };
            if !Pointer::get().is_some_and(|b| p.near(b)) {
                continue;
            }
            last_tip = Some(tip);
            change(&sh, |m| {
                if !m.active || m.hidden || !m.prefs.hover || !m.item.is_empty() {
                    return;
                }
                m.sim.hover_text = match result {
                    Reading::Message(msg) => msg.to_string(),
                    Reading::Item(slot, item) => crate::simulate::hover_request(m, slot, item),
                }
            });
        }
    }
}

#[cfg(windows)]
pub use imp::spawn;

#[cfg(not(windows))]
pub fn spawn(_sh: std::sync::Arc<std::sync::Mutex<crate::Shared>>) {}

#[cfg(test)]
mod tests {
    use crate::translate;
    #[test]
    fn ring_and_gloves() {
        assert_eq!(
            translate::screen_base("Кольцо с лазуритом"),
            Some(("Lazuli Ring", 6))
        );
        assert_eq!(
            translate::screen_base("Верёвочные манжеты"),
            Some(("Rope Cuffs", 3))
        );
        assert!(translate::screen_base("Случайный текст").is_none());
        let item = translate::screen_item(
            "Padded Leggings",
            None,
            &[
                "+21 к максимуму маны".into(),
                "9% повышение редкости найденных предметов".into(),
                "+9 к силе".into(),
                "Регенерация 3.9 здоровья в секунду".into(),
            ],
        )
        .unwrap();
        assert_eq!(item.mods, 4);
        assert!(item.raw.contains("3.9 Life Regeneration"));
        assert!(
            translate::screen_item(
                "Padded Leggings",
                None,
                &["+9 к силе".into(), "+99 к неизвестному свойству".into()]
            )
            .is_none()
        );
    }
}
