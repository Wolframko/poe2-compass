use std::{
    path::PathBuf,
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::{
    Win32::{Foundation::*, System::Com::*, UI::WindowsAndMessaging::*},
    core::{HSTRING, Interface, PWSTR, w},
};

pub const HOME: &str = "https://mobalytics.gg/poe-2/builds";
pub const TIER: &str = "https://mobalytics.gg/poe-2/tier-list";
pub fn folder() -> PathBuf {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap()).join("PoE2Compass")
}
pub fn init() -> Result<ICoreWebView2Environment> {
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? }
    let (tx, rx) = mpsc::channel();
    let dir = folder().join("WebView");
    CreateCoreWebView2EnvironmentCompletedHandler::wait_for_async_operation(
        Box::new(move |handler| unsafe {
            CreateCoreWebView2EnvironmentWithOptions(
                None,
                &HSTRING::from(dir.as_os_str()),
                None,
                &handler,
            )
            .map_err(Into::into)
        }),
        Box::new(move |hr, env| {
            hr?;
            let _ = tx.send(env);
            Ok(())
        }),
    )?;
    rx.recv().ok().flatten().ok_or(Error::TaskCanceled)
}
pub struct Browser {
    pub wnd: HWND,
    pub ctrl: ICoreWebView2Controller,
    pub page: ICoreWebView2,
}
impl Browser {
    pub fn new(env: &ICoreWebView2Environment, parent: Option<HWND>, rect: RECT) -> Result<Self> {
        unsafe {
            let wnd = CreateWindowExW(
                Default::default(),
                w!("STATIC"),
                w!("Compass Web"),
                if parent.is_some() {
                    WS_CHILD | WS_CLIPCHILDREN
                } else {
                    WS_POPUP
                },
                rect.left,
                rect.top,
                rect.right - rect.left,
                rect.bottom - rect.top,
                parent,
                None,
                None,
                None,
            )?;
            let (tx, rx) = mpsc::channel();
            let env = env.clone();
            CreateCoreWebView2ControllerCompletedHandler::wait_for_async_operation(
                Box::new(move |handler| {
                    env.CreateCoreWebView2Controller(wnd, &handler)
                        .map_err(Into::into)
                }),
                Box::new(move |hr, c| {
                    hr?;
                    let _ = tx.send(c);
                    Ok(())
                }),
            )?;
            let ctrl = rx.recv().ok().flatten().ok_or(Error::TaskCanceled)?;
            ctrl.SetBounds(RECT {
                left: 0,
                top: 0,
                right: rect.right - rect.left,
                bottom: rect.bottom - rect.top,
            })?;
            ctrl.SetIsVisible(true)?;
            let page = ctrl.CoreWebView2()?;
            let settings = page.Settings()?;
            settings.SetIsWebMessageEnabled(false)?;
            settings.SetAreHostObjectsAllowed(false)?;
            let mut token = 0;
            page.add_NewWindowRequested(
                &NewWindowRequestedEventHandler::create(Box::new(|page, args| {
                    if let Some(args) = args {
                        args.SetHandled(true)?;
                        let mut url = PWSTR::null();
                        args.Uri(&mut url)?;
                        let url = take_pwstr(url);
                        if allowed(&url)
                            && let Some(page) = page
                        {
                            page.Navigate(&HSTRING::from(url))?;
                        }
                    }
                    Ok(())
                })),
                &mut token,
            )?;
            page.add_NavigationStarting(
                &NavigationStartingEventHandler::create(Box::new(|_, args| {
                    if let Some(args) = args {
                        let mut url = PWSTR::null();
                        args.Uri(&mut url)?;
                        let url = take_pwstr(url);
                        if !allowed(&url)
                            && !url.starts_with("blob:https://mobalytics.gg/")
                            && url != "about:blank"
                        {
                            args.SetCancel(true)?;
                        }
                    }
                    Ok(())
                })),
                &mut token,
            )?;
            Ok(Self { wnd, ctrl, page })
        }
    }
    pub fn go(&self, url: &str) -> Result<()> {
        unsafe {
            self.page.Navigate(&HSTRING::from(url))?;
        }
        Ok(())
    }
    pub fn js(&self, s: &str) -> Result<String> {
        let (tx, rx) = mpsc::channel();
        let page = self.page.clone();
        let js = HSTRING::from(s);
        ExecuteScriptCompletedHandler::wait_for_async_operation(
            Box::new(move |handler| unsafe {
                page.ExecuteScript(&js, &handler).map_err(Into::into)
            }),
            Box::new(move |hr, res| {
                hr?;
                let _ = tx.send(res);
                Ok(())
            }),
        )?;
        rx.recv().map_err(|_| Error::TaskCanceled)
    }
}
impl Drop for Browser {
    fn drop(&mut self) {
        unsafe {
            let _ = self.ctrl.Close();
            let _ = DestroyWindow(self.wnd);
        }
    }
}
pub fn allowed(url: &str) -> bool {
    url.starts_with("https://mobalytics.gg/poe-2/")
}
pub fn pump() {
    unsafe {
        let mut msg = MSG::default();
        while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

pub const EXPORT: &str = r#"(()=>{
 if(location.origin!=='https://mobalytics.gg'||!location.pathname.startsWith('/poe-2/'))return false;
 const btn=Array.from(document.querySelectorAll('button,a')).filter(x=>/^download build file$/i.test(x.innerText.trim())&&!x.disabled).at(-1);
 if(!btn)return false;const confirm=Array.from(document.querySelectorAll('button,a')).filter(x=>/^download build file$/i.test(x.innerText.trim())).length>1;
 btn.click();if(!confirm)setTimeout(()=>{let buttons=Array.from(document.querySelectorAll('button')).filter(x=>/^download build file$/i.test(x.innerText.trim()));if(buttons.length===2&&document.body.innerText.includes('Build File Name'))buttons[1].click()},450);return true
})()"#;

impl Browser {
    pub fn downloads(&self) -> Result<mpsc::Receiver<std::result::Result<Vec<u8>, String>>> {
        let (tx, rx) = mpsc::channel();
        unsafe {
            let mut token = 0;
            self.page.cast::<ICoreWebView2_4>()?.add_DownloadStarting(
                &DownloadStartingEventHandler::create(Box::new(move |source, args| {
                    let Some(a) = args else { return Ok(()) };
                    a.SetCancel(true)?;
                    let mut path = PWSTR::null();
                    a.ResultFilePath(&mut path)?;
                    let filename = take_pwstr(path);
                    let mut url = PWSTR::null();
                    source.unwrap().Source(&mut url)?;
                    if !allowed(&take_pwstr(url))
                        || !(filename.to_lowercase().ends_with(".build")
                            || filename.to_lowercase().ends_with(".zip"))
                    {
                        let _ = tx.send(Err("Нужен файл планировщика .build".into()));
                        return Ok(());
                    }
                    let dest = folder().join(format!(
                        "incoming-{}-{}.build",
                        std::process::id(),
                        std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .unwrap_or_default()
                            .as_nanos()
                    ));
                    let op = a.DownloadOperation()?;
                    a.SetResultFilePath(&HSTRING::from(dest.as_os_str()))?;
                    a.SetHandled(true)?;
                    let tx = tx.clone();
                    let mut token = 0;
                    op.add_StateChanged(
                        &StateChangedEventHandler::create(Box::new(move |op, _| {
                            let Some(op) = op else { return Ok(()) };
                            let mut state = COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS;
                            op.State(&mut state)?;
                            if state != COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS {
                                let bytes = if state == COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED
                                    && dest.metadata().is_ok_and(|m| m.len() <= 2_097_152)
                                {
                                    std::fs::read(&dest)
                                        .map_err(|_| "Не удалось прочитать .build".to_string())
                                } else {
                                    Err("Загрузка отменена или файл больше 2 МБ".to_string())
                                };
                                let _ = std::fs::remove_file(&dest);
                                let _ = tx.send(bytes);
                            }
                            Ok(())
                        })),
                        &mut token,
                    )?;
                    a.SetCancel(false)?;
                    Ok(())
                })),
                &mut token,
            )?;
        }
        Ok(rx)
    }
}

use super::{Model, Shared, catalog::Ranking, change};
use std::sync::{Arc, Mutex};

const CARDS: &str = r#"(()=>{
 let out=new Map;
 for(let a of document.links){
  let t=a.innerText.trim().split('\n')[0];
  if(a.origin!==location.origin || a.hash || !/^\/poe-2\/(builds\/[^/]+|profile\/[^/]+\/builds\/[^/]+)\/?$/.test(a.pathname)||t.length<5||t.startsWith('http'))continue;
  if(!out.has(a.href))out.set(a.href,t.slice(0,160))
 }
 return [...out].slice(0,150)
})()"#;
impl Model {
    pub fn list(&mut self, url: &str, title: &str) {
        self.tab = 6;
        self.feed = url.into();
        self.category = title.into();
        self.list_page = 0;
        self.guides = Default::default();
        self.cmd = format!("list {url}");
        self.notice = "Загружаем подборку Mobalytics…".into()
    }
    pub fn browse(&mut self, url: &str) {
        self.tab = 4;
        self.cmd = url.into();
        self.notice.clear()
    }
}
pub fn spawn(shared: Arc<Mutex<Shared>>) {
    thread::spawn(move || {
        if run(&shared).is_err() {
            change(&shared, |m| {
                m.notice =
                    "WebView2 недоступен. Перезапусти Compass или обнови Edge WebView2.".into();
                m.sync = "Не удалось обновить. Показан сохранённый рейтинг.".into()
            })
        }
    });
}
fn run(sh: &Mutex<Shared>) -> Result<()> {
    let env = init()?;
    let mut bg = None;
    let age = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        .saturating_sub(sh.lock().unwrap().model.ranks.at);
    let mut next = Instant::now() + Duration::from_secs(21600u64.saturating_sub(age.min(21600)));
    let mut refresh = 0;
    let mut visible = false;
    let mut pending: Option<(String, bool, Instant, Instant)> = None;
    let mut browser = None;
    let mut waiting = None;
    let mut lazy = Instant::now();
    loop {
        pump();
        let (tab, cmd, serial) = {
            let mut s = sh.lock().unwrap();
            if s.stop {
                break;
            }
            let m = &mut s.model;
            (m.tab, std::mem::take(&mut m.cmd), m.refresh)
        };
        let now = Instant::now();
        if (now >= next && tab != 4 && browser.is_none() && cmd.is_empty() && !super::in_game())
            || serial != refresh
        {
            refresh = serial;
            next = now + Duration::from_secs(6 * 3600);
            change(sh, |m| m.sync = "Получаем рейтинг Mobalytics…".into());
            let b = Browser::new(
                &env,
                None,
                RECT {
                    left: 0,
                    top: 0,
                    right: 1340,
                    bottom: 840,
                },
            )?;
            b.go(TIER)?;
            bg = Some((b, now));
            lazy = now + Duration::from_secs(2);
        }
        if let Some((b, start)) = &bg
            && now >= lazy
        {
            lazy = now + Duration::from_secs(2);
            let ranking=b.js("location.pathname==='/poe-2/tier-list'?document.body.innerText.slice(0,6000):''").ok().and_then(|s|serde_json::from_str::<String>(&s).ok()).and_then(|s|Ranking::parse(&s));
            if let Some(r) = ranking {
                r.save();
                change(sh, |m| {
                    m.ranks = r;
                    m.sync = "Синхронизировано с Mobalytics   ·   Проверка раз в 6 часов".into()
                });
                bg = None
            } else if now.duration_since(*start) > Duration::from_secs(30) {
                change(sh, |m| {
                    m.sync = "Сохранённый рейтинг. Проверь «Источник» и нажми «Обновить».".into()
                });
                bg = None;
                next = now + Duration::from_secs(1800);
            }
        }
        if (tab == 4 || (tab == 6 && !cmd.is_empty())) && browser.is_none() {
            let parent = unsafe { FindWindowW(None, w!("Compass   /   Path of Exile 2"))? };
            let mut pid = 0;
            unsafe {
                GetWindowThreadProcessId(parent, Some(&mut pid));
            }
            if pid != std::process::id() {
                return Err(Error::TaskCanceled);
            }
            let mut r = RECT::default();
            unsafe { GetClientRect(parent, &mut r)? };
            r.top = r.bottom * 62 / 686;
            r.bottom = r.bottom * 650 / 686;
            let b = Browser::new(&env, Some(parent), r)?;
            unsafe {
                b.ctrl.SetZoomFactor(0.78)?;
            }
            let rx = b.downloads()?;
            if cmd.is_empty() {
                b.go(HOME)?
            }
            browser = Some((b, rx))
        }
        if let Some((b, rx)) = &browser {
            if visible != (tab == 4) {
                visible = tab == 4;
                unsafe {
                    b.ctrl.SetIsVisible(visible)?;
                    let _ = ShowWindow(b.wnd, if visible { SW_SHOWNOACTIVATE } else { SW_HIDE });
                }
            }
            if tab != 6 {
                pending = None
            }
            if !matches!(tab, 4 | 6) {
                waiting = None
            }
            if tab == 6
                && let Some((verb, url)) = cmd.split_once(' ')
                && allowed(url)
            {
                b.go(url)?;
                pending = Some((
                    url.into(),
                    verb == "get",
                    now,
                    now + Duration::from_millis(1400),
                ));
            }
            if let Some((url, export, start, due)) = pending.as_mut()
                && now >= *due
            {
                *due = now + Duration::from_millis(700);
                let current = b
                    .js("location.origin+location.pathname")
                    .ok()
                    .and_then(|s| serde_json::from_str::<String>(&s).ok())
                    .unwrap_or_default();
                if start.elapsed() > Duration::from_secs(22) {
                    change(sh, |m| {
                        m.notice = "Нет данных. Открой гайд или «Все фильтры» для проверки.".into()
                    });
                    pending = None;
                } else if current.trim_end_matches('/')
                    == url.split('?').next().unwrap_or("").trim_end_matches('/')
                {
                    if *export {
                        if b.js(EXPORT).ok().as_deref() == Some("true") {
                            waiting = Some(Instant::now());
                            pending = None;
                        }
                    } else if let Ok(data) = b.js(CARDS)
                        && let Ok(mut list) = serde_json::from_str::<Vec<(String, String)>>(&data)
                    {
                        list.retain(|(u, t)| allowed(u) && !t.is_empty());
                        if !list.is_empty() {
                            change(sh, |m| {
                                m.guides = Arc::new(list);
                                m.notice.clear()
                            });
                            pending = None;
                        }
                    }
                }
            }
            if visible && !cmd.is_empty() {
                match cmd.as_str() {
                    "back" => unsafe {
                        let _ = b.page.GoBack();
                    },
                    "reload" => unsafe {
                        let _ = b.page.Reload();
                    },
                    "export" => {
                        if b.js(EXPORT).ok().as_deref() == Some("true") {
                            waiting = Some(Instant::now());
                            change(sh, |m| {
                                m.notice = "Получаем дерево, камни и экипировку…".into()
                            })
                        } else {
                            change(sh, |m| {
                                m.notice =
                                    "Открой гайд с кнопкой Download Build File и дождись загрузки."
                                        .into()
                            })
                        }
                    }
                    url if allowed(url) => {
                        b.go(url)?;
                    }
                    _ => {}
                }
            }
            while let Ok(result) = rx.try_recv() {
                let requested = waiting.take().is_some();
                change(sh, |m| match result {
                    Ok(data) if requested => m.accept(data),
                    Ok(data) => match super::import::decode(&data) {
                        Ok(list) => {
                            m.variants = Arc::new(list);
                            m.page = 0;
                            m.tab = 5;
                            m.notice = "Выбери вариант для установки.".into();
                            let _ = std::fs::write(folder().join("variants.bin"), data);
                        }
                        Err(e) => m.notice = e,
                    },
                    Err(e) => m.notice = e,
                });
            }
            if waiting.is_some_and(|t| t.elapsed() > Duration::from_secs(18)) {
                waiting = None;
                change(sh, |m| {
                    m.notice =
                        "Не получен файл. Проверь окно Download Build File на странице гайда."
                            .into()
                })
            }
        }
        // Release all renderer processes as soon as the selected page is no longer needed.
        if tab != 4 && pending.is_none() && waiting.is_none() {
            browser = None;
            visible = false;
        }
        thread::sleep(Duration::from_millis(if visible {
            12
        } else if bg.is_some() || pending.is_some() || waiting.is_some() {
            35
        } else {
            110
        }));
    }
    Ok(())
}
