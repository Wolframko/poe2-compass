//! Isolated, offline PoB LuaJIT process. Only constant program text is compiled.
//! Incoming lines are JSON arguments, never Lua source.
#[cfg(windows)]
pub fn run() -> Result<(), String> {
    use std::io::{self, BufRead, Write};
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::System::LibraryLoader::{
        GetProcAddress, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32,
        LoadLibraryExW,
    };

    type L = *mut std::ffi::c_void;
    let base = crate::pob::root();
    std::env::set_current_dir(&base).map_err(|e| e.to_string())?;
    let dll = base
        .join("lua51.dll")
        .as_os_str()
        .encode_wide()
        .chain([0])
        .collect::<Vec<_>>();
    unsafe {
        let handle = LoadLibraryExW(
            dll.as_ptr(),
            std::ptr::null_mut(),
            LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32,
        );
        if handle.is_null() {
            return Err("lua51.dll".into());
        }
        macro_rules! bind {
            ($name:ident, $ty:ty) => {{
                let p = GetProcAddress(handle, concat!(stringify!($name), "\0").as_ptr())
                    .ok_or(stringify!($name))?;
                std::mem::transmute::<unsafe extern "system" fn() -> isize, $ty>(p)
            }};
        }
        let create = bind!(luaL_newstate, unsafe extern "C" fn() -> L);
        let libs = bind!(luaL_openlibs, unsafe extern "C" fn(L));
        let load = bind!(
            luaL_loadbuffer,
            unsafe extern "C" fn(L, *const u8, usize, *const u8) -> i32
        );
        let call = bind!(lua_pcall, unsafe extern "C" fn(L, i32, i32, i32) -> i32);
        let get = bind!(lua_getfield, unsafe extern "C" fn(L, i32, *const u8));
        let push = bind!(lua_pushlstring, unsafe extern "C" fn(L, *const u8, usize));
        let clear = bind!(lua_settop, unsafe extern "C" fn(L, i32));
        let string = bind!(
            lua_tolstring,
            unsafe extern "C" fn(L, i32, *mut usize) -> *const u8
        );
        let l = create();
        if l.is_null() {
            return Err("memory".into());
        }
        libs(l);
        let top = || {
            let mut size = 0;
            let p = string(l, -1, &mut size);
            if p.is_null() {
                return "invalid".to_owned();
            }
            String::from_utf8_lossy(std::slice::from_raw_parts(p, size)).to_string()
        };
        for script in [
            include_str!("../tools/pob-headless/_SimpleGraphic.def.lua"),
            include_str!("../tools/Offline.lua"),
            include_str!("../tools/pob-headless/HeadlessWrapper.lua")
                .split_once('\n')
                .unwrap()
                .1,
            include_str!("../tools/Compare.lua"),
        ] {
            if load(l, script.as_ptr(), script.len(), c"Compass".as_ptr().cast()) != 0
                || call(l, 0, 0, 0) != 0
            {
                return Err(top());
            }
        }
        let mut out = io::stdout().lock();
        for row in io::stdin().lock().lines() {
            let row = row.map_err(|e| e.to_string())?;
            if row.len() > 256 * 1024 {
                return Err("size".into());
            }
            get(l, -10002, c"compassCompare".as_ptr().cast());
            push(l, row.as_ptr(), row.len());
            if call(l, 1, 1, 0) != 0 {
                return Err(top());
            }
            writeln!(out, "{}", top())
                .and_then(|_| out.flush())
                .map_err(|e| e.to_string())?;
            clear(l, 0);
        }
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn run() -> Result<(), String> {
    Err("PoB engine requires Windows".into())
}
