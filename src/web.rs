use std::path::PathBuf;

pub const HOME: &str = "https://mobalytics.gg/poe-2/builds";
#[cfg(windows)]
pub const TIER: &str = "https://mobalytics.gg/poe-2/tier-list";

pub fn folder() -> PathBuf {
    #[cfg(windows)]
    {
        PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("PoE2Compass")
    }
    #[cfg(not(windows))]
    {
        std::env::temp_dir().join("PoE2Compass")
    }
}

pub fn allowed(url: &str) -> bool {
    url.starts_with("https://mobalytics.gg/poe-2/")
}

#[cfg(windows)]
mod imp {
    use super::{HOME, TIER, allowed, folder};
    use crate::{Shared, WINDOW_TITLE, catalog::Ranking, change};
    use std::{
        sync::{Arc, Mutex, mpsc},
        thread,
        time::{Duration, Instant},
    };
    use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
    use windows::{
        Win32::{Foundation::*, System::Com::*, UI::WindowsAndMessaging::*},
        core::{HSTRING, Interface, PWSTR},
    };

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
        pub fn new(
            env: &ICoreWebView2Environment,
            parent: Option<HWND>,
            rect: RECT,
        ) -> Result<Self> {
            unsafe {
                let wnd = CreateWindowExW(
                    Default::default(),
                    &HSTRING::from("STATIC"),
                    &HSTRING::from("Compass Web"),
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

        pub fn current_url(&self) -> Option<String> {
            self.js("location.origin+location.pathname")
                .ok()
                .and_then(|s| serde_json::from_str::<String>(&s).ok())
                .filter(|u| allowed(u))
        }

        pub fn downloads(
            &self,
        ) -> Result<mpsc::Receiver<std::result::Result<(Vec<u8>, String), String>>> {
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
                        let source_url = take_pwstr(url);
                        if !allowed(&source_url)
                            || !(filename.to_lowercase().ends_with(".build")
                                || filename.to_lowercase().ends_with(".zip"))
                        {
                            let _ = tx.send(Err("Нужен файл планировщика .build или .zip".into()));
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
                                            .map(|b| (b, source_url.clone()))
                                            .map_err(|_| {
                                                "Не удалось прочитать скачанный .build".to_string()
                                            })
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

    impl Drop for Browser {
        fn drop(&mut self) {
            unsafe {
                let _ = self.ctrl.Close();
                let _ = DestroyWindow(self.wnd);
            }
        }
    }

    fn pump() {
        unsafe {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }

    const EXPORT: &str = r#"(()=>{
 if(location.origin!=='https://mobalytics.gg'||!location.pathname.startsWith('/poe-2/'))return false;
 const rx=/^(download build file|export build)$/i;
 const btn=Array.from(document.querySelectorAll('button,a')).filter(x=>rx.test(x.innerText.trim())&&!x.disabled).at(-1);
 if(!btn)return false;
 const confirm=Array.from(document.querySelectorAll('button,a')).filter(x=>rx.test(x.innerText.trim())).length>1;
 btn.click();
 if(!confirm)setTimeout(()=>{
  let buttons=Array.from(document.querySelectorAll('button')).filter(x=>rx.test(x.innerText.trim()));
  if(buttons.length>=2&&document.body.innerText.includes('Build File Name'))buttons[buttons.length-1].click();
 },450);
 return true
})()"#;

    const CARDS: &str = r#"(()=>{
 let out=new Map;
 for(let a of document.links){
  let t=a.innerText.trim().split('\n')[0];
  if(a.origin!==location.origin || a.hash || !/^\/poe-2\/(builds\/[^/]+|profile\/[^/]+\/builds\/[^/]+)\/?$/.test(a.pathname)||t.length<5||t.startsWith('http'))continue;
  if(!out.has(a.href))out.set(a.href,t.slice(0,160))
 }
 return [...out].slice(0,150)
})()"#;

    pub fn spawn(shared: Arc<Mutex<Shared>>) {
        thread::spawn(move || {
            if run(&shared).is_err() {
                change(&shared, |m| {
                    m.fetching = None;
                    m.notice =
                        "WebView2 недоступен. Установи Edge WebView2 из папки Runtime.".into();
                    m.sync = "Показан сохранённый тир-лист.".into()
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
        let mut next =
            Instant::now() + Duration::from_secs(21600u64.saturating_sub(age.min(21600)));
        let mut refresh = 0;
        let mut visible = false;
        // (url, is_export, started_at, next_poll)
        let mut pending: Option<(String, bool, Instant, Instant)> = None;
        let mut browser = None;
        // (started_at, source_url)
        let mut waiting: Option<(Instant, String)> = None;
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

            // Background tier-list refresh (every 6h or manual refresh)
            if (now >= next && tab != 4 && browser.is_none() && cmd.is_empty() && !crate::in_game())
                || serial != refresh
            {
                refresh = serial;
                next = now + Duration::from_secs(6 * 3600);
                change(sh, |m| m.sync = "Обновляем тир-лист Mobalytics…".into());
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
                let ranking = b
                    .js("location.pathname==='/poe-2/tier-list'?document.body.innerText.slice(0,6000):''")
                    .ok()
                    .and_then(|s| serde_json::from_str::<String>(&s).ok())
                    .and_then(|s| Ranking::parse(&s));
                if let Some(r) = ranking {
                    r.save();
                    change(sh, |m| {
                        m.ranks = r;
                        m.sync.clear();
                    });
                    bg = None
                } else if now.duration_since(*start) > Duration::from_secs(30) {
                    change(sh, |m| {
                        m.sync = "Не удалось обновить. Показан сохранённый тир-лист.".into()
                    });
                    bg = None;
                    next = now + Duration::from_secs(1800);
                }
            }

            if cmd == "cancel" {
                pending = None;
                waiting = None;
                change(sh, |m| {
                    m.fetching = None;
                    m.notice.clear();
                });
            }

            let needs_browser = tab == 4 || cmd.starts_with("list ") || cmd.starts_with("get ");
            if needs_browser && browser.is_none() {
                let parent = unsafe { FindWindowW(None, &HSTRING::from(WINDOW_TITLE))? };
                let mut pid = 0;
                unsafe {
                    GetWindowThreadProcessId(parent, Some(&mut pid));
                }
                if pid != std::process::id() {
                    return Err(Error::TaskCanceled);
                }
                let mut r = RECT::default();
                unsafe { GetClientRect(parent, &mut r)? };
                r.top = r.bottom * 56 / 700;
                r.bottom = r.bottom * (700 - 36) / 700;
                let b = Browser::new(&env, Some(parent), r)?;
                unsafe {
                    b.ctrl.SetZoomFactor(0.80)?;
                }
                let rx = b.downloads()?;
                if cmd.is_empty() {
                    b.go(HOME)?;
                }
                browser = Some((b, rx));
            }

            if let Some((b, rx)) = &browser {
                if visible != (tab == 4) {
                    visible = tab == 4;
                    unsafe {
                        b.ctrl.SetIsVisible(visible)?;
                        let _ =
                            ShowWindow(b.wnd, if visible { SW_SHOWNOACTIVATE } else { SW_HIDE });
                    }
                }
                if let Some((verb, url)) = cmd.split_once(' ')
                    && matches!(verb, "list" | "get")
                    && allowed(url)
                {
                    waiting = None;
                    b.go(url)?;
                    pending = Some((
                        url.into(),
                        verb == "get",
                        now,
                        now + Duration::from_millis(1200),
                    ));
                }

                if let Some((url, export, start, due)) = pending.as_mut()
                    && now >= *due
                {
                    *due = now + Duration::from_millis(650);
                    let current = b.current_url().unwrap_or_default();
                    let target_path = url.split('?').next().unwrap_or("").trim_end_matches('/');
                    if start.elapsed() > Duration::from_secs(24) {
                        let failed = url.clone();
                        let was_export = *export;
                        change(sh, |m| {
                            m.fetching = None;
                            if was_export {
                                m.import_failed_url = Some(failed);
                                m.notice =
                                    "На странице не нашлась кнопка Download Build File. Открой гайд вручную."
                                        .into();
                            } else {
                                m.notice =
                                    "Подборка не загрузилась. Попробуй «Обновить» или открой каталог в браузере."
                                        .into();
                            }
                        });
                        pending = None;
                    } else if current.trim_end_matches('/') == target_path {
                        if *export {
                            if b.js(EXPORT).ok().as_deref() == Some("true") {
                                waiting = Some((Instant::now(), url.clone()));
                                pending = None;
                            }
                        } else if let Ok(data) = b.js(CARDS)
                            && let Ok(mut list) =
                                serde_json::from_str::<Vec<(String, String)>>(&data)
                        {
                            list.retain(|(u, t)| allowed(u) && !t.is_empty());
                            if !list.is_empty() {
                                change(sh, |m| {
                                    m.guides = Arc::new(list);
                                    m.fetching = None;
                                    m.notice.clear();
                                });
                                pending = None;
                            }
                        }
                    }
                }

                if visible
                    && !cmd.is_empty()
                    && !cmd.starts_with("list ")
                    && !cmd.starts_with("get ")
                {
                    match cmd.as_str() {
                        "back" => unsafe {
                            let _ = b.page.GoBack();
                        },
                        "reload" => unsafe {
                            let _ = b.page.Reload();
                        },
                        "export" => {
                            let page_url = b.current_url().unwrap_or_default();
                            if b.js(EXPORT).ok().as_deref() == Some("true") {
                                waiting = Some((Instant::now(), page_url));
                                change(sh, |m| {
                                    m.notice = "Скачиваем файл билда с Mobalytics…".into()
                                })
                            } else {
                                change(sh, |m| {
                                    m.notice =
                                        "Открой страницу гайда, где есть кнопка Download Build File."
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
                    let waited = waiting.take();
                    let page_url = waited
                        .as_ref()
                        .map(|(_, u)| u.clone())
                        .or_else(|| b.current_url());
                    change(sh, |m| {
                        m.fetching = None;
                        match result {
                            Ok((data, dl_url)) => {
                                let src = page_url
                                    .as_deref()
                                    .filter(|u| allowed(u))
                                    .or_else(|| allowed(&dl_url).then_some(dl_url.as_str()));
                                m.accept_guide_bytes(data, src);
                            }
                            Err(e) => m.notice = e,
                        }
                    });
                }

                if let Some((started, failed_url)) = &waiting
                    && started.elapsed() > Duration::from_secs(18)
                {
                    let failed = failed_url.clone();
                    waiting = None;
                    change(sh, |m| {
                        m.fetching = None;
                        m.import_failed_url = (!failed.is_empty()).then_some(failed);
                        m.notice =
                            "Файл билда не пришёл. Открой страницу гайда и нажми Download Build File."
                                .into()
                    })
                }
            }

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
}

#[cfg(windows)]
pub use imp::spawn;

#[cfg(not(windows))]
pub fn spawn(_shared: std::sync::Arc<std::sync::Mutex<crate::Shared>>) {}

impl crate::Model {
    pub fn list(&mut self, url: &str, title: &str) {
        self.tab = 6;
        self.discover_tab = 1;
        self.feed = url.into();
        self.category = title.into();
        self.list_page = 0;
        self.guides = Default::default();
        self.fetching = Some(url.into());
        self.import_failed_url = None;
        self.cmd = format!("list {url}");
        self.notice = format!("Загружаем билды ({title})…");
    }

    pub fn fetch_guide(&mut self, url: &str) {
        self.fetching = Some(url.into());
        self.import_failed_url = None;
        self.cmd = format!("get {url}");
        self.notice = "Скачиваем дерево, камни и вещи с Mobalytics…".into();
    }

    pub fn cancel_fetch(&mut self) {
        self.fetching = None;
        self.cmd = "cancel".into();
        self.notice.clear();
    }

    pub fn browse(&mut self, url: &str) {
        self.tab = 4;
        self.import_failed_url = None;
        self.cmd = url.into();
        self.notice.clear();
    }
}
