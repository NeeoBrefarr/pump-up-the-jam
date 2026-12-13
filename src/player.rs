use crate::{random, wide};
use std::{
    ffi::c_void,
    os::windows::ffi::OsStrExt,
    path::Path,
    ptr::{null, null_mut},
    time::Instant,
};
use windows_sys::{
    core::{s, w},
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::{Com::*, LibraryLoader::*},
        UI::{
            Input::KeyboardAndMouse::{GetAsyncKeyState, VK_ESCAPE},
            WindowsAndMessaging::*,
        },
    },
};

// IMFPMediaPlayer, including IUnknown (mfplay.h). Unused slots are pointer-sized.
type Player = *mut *const Vtable;
#[repr(C)]
struct Vtable {
    unknown: [usize; 2],
    release: unsafe extern "system" fn(Player) -> u32, // 2
    play: unsafe extern "system" fn(Player) -> i32,
    pause_to_rates: [usize; 9],
    state: unsafe extern "system" fn(Player, *mut i32) -> i32, // 13
    media_to_window: [usize; 18],
    update: unsafe extern "system" fn(Player) -> i32, // 32
    border_and_effects: [usize; 5],
    shutdown: unsafe extern "system" fn(Player) -> i32, // 38
}
type CreatePlayer =
    unsafe extern "system" fn(*const u16, i32, u32, *mut c_void, HWND, *mut Player) -> i32;

unsafe extern "system" fn video(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_CLOSE | WM_LBUTTONDBLCLK => PostQuitMessage(0),
        WM_KEYDOWN if wp == VK_ESCAPE as usize => PostQuitMessage(0),
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            BeginPaint(hwnd, &mut ps);
            let player = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as Player;
            if !player.is_null() {
                ((**player).update)(player);
            }
            EndPaint(hwnd, &ps);
        }
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    0
}

struct Caption {
    font: HFONT,
    text: Vec<u16>,
}

// An owned layered popup stays above the video renderer without taking focus.
unsafe extern "system" fn subtitle(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg != WM_PAINT {
        return DefWindowProcW(hwnd, msg, wp, lp);
    }
    let mut ps = PAINTSTRUCT::default();
    let dc = BeginPaint(hwnd, &mut ps);
    let mut rect = RECT::default();
    GetClientRect(hwnd, &mut rect);
    FillRect(dc, &rect, GetStockObject(BLACK_BRUSH) as HBRUSH);
    if let Some(c) = (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const Caption).as_ref() {
        let old = SelectObject(dc, c.font);
        SetBkMode(dc, TRANSPARENT as i32);
        SetTextColor(dc, 0xffffff);
        rect.left = rect.right / 30;
        rect.right -= rect.left;
        let flags = DT_CENTER | DT_WORDBREAK | DT_NOPREFIX;
        let mut measure = rect;
        let height = DrawTextW(dc, c.text.as_ptr(), -1, &mut measure, flags | DT_CALCRECT);
        rect.top = ((rect.bottom - height) / 2).max(0);
        DrawTextW(dc, c.text.as_ptr(), -1, &mut rect, flags | DT_END_ELLIPSIS);
        SelectObject(dc, old);
    }
    EndPaint(hwnd, &ps);
    0
}

// 每轮不放回抽取；跨轮时避开上一轮最后一条。
fn draw(pool: &mut Vec<usize>, count: usize, previous: Option<usize>) -> usize {
    if pool.is_empty() {
        pool.extend(0..count);
        if let Some(last) = previous.filter(|_| count > 1) {
            pool.swap(last, count - 1);
            return pool.swap_remove(random(count as u32 - 1) as usize);
        }
    }
    pool.swap_remove(random(pool.len() as u32) as usize)
}

fn delay(text: &str) -> u128 {
    let units: usize = text.chars().map(|c| if c.is_ascii() { 1 } else { 2 }).sum();
    let base = if units >= 110 { 4500 } else { 3000 };
    (base + random(6001 - base)) as u128
}

pub fn run(path: &Path, seconds: u32, centered: bool, quotes: Vec<String>) {
    unsafe {
        if CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32) < 0 {
            return;
        }
        let dll = LoadLibraryExW(w!("mfplay.dll"), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
        if !dll.is_null() {
            if let Some(proc) = GetProcAddress(dll, s!("MFPCreateMediaPlayer")) {
                let create =
                    std::mem::transmute::<unsafe extern "system" fn() -> isize, CreatePlayer>(proc);
                play(create, path, seconds.max(20), centered, &quotes);
            }
            FreeLibrary(dll);
        }
        CoUninitialize();
    }
}

unsafe fn play(create: CreatePlayer, path: &Path, seconds: u32, centered: bool, quotes: &[String]) {
    let instance = GetModuleHandleW(null());
    let mut class = WNDCLASSW {
        style: CS_DBLCLKS,
        hInstance: instance,
        hCursor: LoadCursorW(null_mut(), IDC_ARROW),
        lpfnWndProc: Some(video),
        lpszClassName: w!("JamVideo"),
        hbrBackground: GetStockObject(BLACK_BRUSH) as HBRUSH,
        ..Default::default()
    };
    RegisterClassW(&class);
    class.lpfnWndProc = Some(subtitle);
    class.lpszClassName = w!("JamSubtitle");
    RegisterClassW(&class);

    let mut cursor = POINT::default();
    GetCursorPos(&mut cursor);
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if GetMonitorInfoW(
        MonitorFromPoint(cursor, MONITOR_DEFAULTTOPRIMARY),
        &mut info,
    ) == 0
    {
        return;
    }
    let area = info.rcWork;
    let (sw, sh) = (area.right - area.left, area.bottom - area.top);
    let unit = (sw * 45 / 400).min(sh / 4);
    let (width, height) = (unit * 4, unit * 3);
    let corner = if centered { 0 } else { random(5) };
    let offset = |space, far| {
        if corner == 0 {
            space / 2
        } else if far {
            space - unit / 12
        } else {
            unit / 12
        }
    };
    let x = area.left + offset(sw - width, corner == 2 || corner == 4);
    let y = area.top + offset(sh - height, corner >= 3);
    let ex = WS_EX_TOPMOST | WS_EX_TOOLWINDOW;
    let hwnd = CreateWindowExW(
        ex,
        w!("JamVideo"),
        w!("Pump Up the Jam"),
        WS_POPUP,
        x,
        y,
        width,
        height,
        null_mut(),
        null_mut(),
        instance,
        null(),
    );
    if hwnd.is_null() {
        return;
    }
    let url: Vec<_> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut player = null_mut();
    if create(url.as_ptr(), 1, 0, null_mut(), hwnd, &mut player) < 0 || player.is_null() {
        DestroyWindow(hwnd);
        return;
    }
    SetWindowLongPtrW(hwnd, GWLP_USERDATA, player as isize);
    ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    ((**player).update)(player);
    let mut caption = Caption {
        font: CreateFontW(
            -(width / 36).max(12),
            0,
            0,
            0,
            500,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            0,
            0,
            ANTIALIASED_QUALITY as u32,
            0,
            w!("Microsoft YaHei UI"),
        ),
        text: vec![0],
    };
    let mut overlay = null_mut();
    let mut pool = Vec::new();
    let mut index = 0;
    let mut next = 0;
    if !quotes.is_empty() {
        index = draw(&mut pool, quotes.len(), None);
        next = delay(&quotes[index]);
        caption.text = wide(&quotes[index]);
        overlay = CreateWindowExW(
            ex | WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE,
            class.lpszClassName,
            null(),
            WS_POPUP,
            x,
            y + height * 3 / 4,
            width,
            height / 4,
            hwnd,
            null_mut(),
            instance,
            null(),
        );
        if !overlay.is_null() {
            SetWindowLongPtrW(overlay, GWLP_USERDATA, &raw const caption as isize);
            SetLayeredWindowAttributes(overlay, 0, 205, LWA_ALPHA);
            ShowWindow(overlay, SW_SHOWNOACTIVATE);
        }
    }
    let start = Instant::now();
    let mut playing = None;
    let mut msg = MSG::default();
    let timer = SetTimer(hwnd, 1, 60, None);
    while timer != 0 && GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
        if msg.hwnd == hwnd && msg.message == WM_TIMER && msg.wParam == timer {
            if GetAsyncKeyState(VK_ESCAPE as i32) < 0 {
                break;
            }
            let mut state = 0;
            if ((**player).state)(player, &mut state) < 0 || state == 4 {
                break;
            }
            if state == 2 {
                playing.get_or_insert_with(Instant::now);
            }
            if let Some(t) = playing {
                let elapsed = t.elapsed().as_secs();
                // 时长超过片长时从头继续，倒计时不重置。
                if elapsed >= seconds as u64
                    || state == 0
                    || (state == 1 && ((**player).play)(player) < 0)
                {
                    break;
                }
                let ms = t.elapsed().as_millis();
                if ms >= next && quotes.len() > 1 && !overlay.is_null() {
                    index = draw(&mut pool, quotes.len(), Some(index));
                    caption.text = wide(&quotes[index]);
                    InvalidateRect(overlay, null(), 0);
                    next = ms + delay(&quotes[index]);
                }
            } else if start.elapsed().as_secs() >= 10 {
                break;
            }
        } else {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    KillTimer(hwnd, timer);
    ShowWindow(hwnd, SW_HIDE);
    SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
    ((**player).shutdown)(player);
    ((**player).release)(player);
    DestroyWindow(hwnd); // also destroys the owned caption
    DeleteObject(caption.font);
}

#[test]
fn subtitle_rounds() {
    let quotes: Vec<String> = serde_json::from_str(include_str!("quotes.json")).unwrap();
    assert_eq!(quotes.len(), 24);
    let mut pool = Vec::new();
    let mut previous = None;
    for _ in 0..10 {
        let mut seen = std::collections::HashSet::new();
        for _ in &quotes {
            let i = draw(&mut pool, quotes.len(), previous);
            assert_ne!(previous, Some(i));
            assert!(seen.insert(&quotes[i]));
            assert!((3000..=6000).contains(&delay(&quotes[i])));
            previous = Some(i);
        }
    }
}
