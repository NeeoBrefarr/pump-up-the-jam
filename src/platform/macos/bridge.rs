use crate::{
    config::{movie, quotes, Config},
    platform::random,
    scheduler::{delay, draw},
};
use std::{
    cell::RefCell,
    ffi::{c_char, CString},
};

#[repr(C)]
#[derive(Default)]
struct Raw {
    nums: [u32; 5],
    centered: u32,
    startup: u32,
    language: u32,
}
impl Raw {
    fn config(&self) -> Config {
        Config {
            nums: self.nums,
            centered: self.centered != 0,
            startup: self.startup != 0,
            language: self.language as usize,
        }
    }
}
#[derive(Default)]
struct Playback {
    path: CString,
    seconds: u32,
    lines: Vec<String>,
    pool: Vec<usize>,
    last: Option<usize>,
    text: CString,
    ms: u32,
}
// AppKit 在主线程同步取值，返回的 C 字符串保持有效直到对应值更新。
thread_local! {
 static SESSION:RefCell<Playback>=RefCell::default();
 static ERROR:RefCell<CString>=RefCell::default();
}
fn status(result: Result<(), String>) -> i32 {
    if let Err(e) = result {
        ERROR.with(|v| *v.borrow_mut() = CString::new(e.replace('\0', "�")).unwrap());
        1
    } else {
        0
    }
}
#[no_mangle]
extern "C" fn jam_load(out: &mut Raw) -> i32 {
    status(Config::load().map(|c| {
        *out = Raw {
            nums: c.nums,
            centered: c.centered.into(),
            startup: c.startup.into(),
            language: c.language as u32,
        }
    }))
}
#[no_mangle]
extern "C" fn jam_validate(c: &Raw) -> i32 {
    status(c.config().validate())
}
#[no_mangle]
extern "C" fn jam_save(c: &Raw) -> i32 {
    status(
        movie("origin.mp4")
            .and_then(|_| movie("germany.mp4"))
            .and_then(|_| c.config().save()),
    )
}
#[no_mangle]
extern "C" fn jam_interval(c: &Raw) -> u32 {
    c.config().interval_seconds()
}
#[no_mangle]
extern "C" fn jam_random(n: u32) -> u32 {
    random(n)
}
#[no_mangle]
extern "C" fn jam_error() -> *const c_char {
    ERROR.with(|v| v.borrow().as_ptr())
}
#[no_mangle]
extern "C" fn jam_begin(raw: &Raw, force: bool) -> i32 {
    let c = raw.config();
    status(c.validate().and_then(|_| {
        let (name, seconds) = c.playback(force);
        let path =
            CString::new(movie(name)?.to_string_lossy().as_bytes()).map_err(|e| e.to_string())?;
        SESSION.with(|s| {
            *s.borrow_mut() = Playback {
                path,
                seconds,
                lines: quotes(c.language),
                ..Default::default()
            }
        });
        Ok(())
    }))
}
#[no_mangle]
extern "C" fn jam_path() -> *const c_char {
    SESSION.with(|s| s.borrow().path.as_ptr())
}
#[no_mangle]
extern "C" fn jam_duration() -> u32 {
    SESSION.with(|s| s.borrow().seconds)
}
#[no_mangle]
extern "C" fn jam_next_quote() -> *const c_char {
    SESSION.with(|s| {
        let state = &mut *s.borrow_mut();
        if !state.lines.is_empty() {
            let i = draw(&mut state.pool, state.lines.len(), state.last);
            state.last = Some(i);
            state.ms = delay(&state.lines[i]) as u32;
            state.text = CString::new(state.lines[i].replace('\0', "�")).unwrap();
        }
        state.text.as_ptr()
    })
}
#[no_mangle]
extern "C" fn jam_delay_ms() -> u32 {
    SESSION.with(|s| s.borrow().ms)
}

#[test]
fn bridge_layout_and_quotes() {
    assert_eq!(std::mem::size_of::<Raw>(), 32);
    let mut raw = Raw {
        nums: [1, 1, 20, 20, 0],
        ..Default::default()
    };
    assert_eq!(jam_validate(&raw), 0);
    assert_eq!(jam_interval(&raw), 60);
    raw.language = 3;
    assert_eq!(jam_validate(&raw), 1);
    SESSION.with(|s| s.borrow_mut().lines = vec!["字幕".into()]);
    assert_eq!(
        unsafe { std::ffi::CStr::from_ptr(jam_next_quote()) }
            .to_str()
            .unwrap(),
        "字幕"
    );
    assert!((3000..=6000).contains(&jam_delay_ms()));
}
