#![windows_subsystem = "windows"]
mod config;
mod player;
use config::*;
use std::{
    mem::{size_of, zeroed},
    process::{Child, Command},
    ptr::null_mut as nil,
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    Security::Cryptography::*,
    System::{LibraryLoader::*, Registry::*, Threading::*},
    UI::{HiDpi::*, Shell::*, WindowsAndMessaging::*},
};
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn random(n: u32) -> u32 {
    assert!(n > 0);
    loop {
        let mut x = 0u32;
        unsafe {
            assert_eq!(
                BCryptGenRandom(
                    nil(),
                    (&mut x as *mut u32).cast(),
                    4,
                    BCRYPT_USE_SYSTEM_PREFERRED_RNG
                ),
                0
            )
        }
        if x >= n.wrapping_neg() % n {
            return x % n;
        }
    }
}
fn range(a: u32, b: u32) -> u32 {
    a + random(b - a + 1)
}
const TRAY: u32 = WM_APP + 1;
const ACTION: u32 = WM_APP + 2;
unsafe fn warn(h: HWND, msg: &str) {
    MessageBoxW(
        h,
        wide(msg).as_ptr(),
        wide("Pump Up the Jam").as_ptr(),
        MB_ICONWARNING,
    );
}
unsafe fn startup(on: bool) -> Result<(), String> {
    let key = wide(r"Software\Microsoft\Windows\CurrentVersion\Run");
    let name = wide("CunkJamDaemon");
    let cmd = wide(&format!(
        "\"{}\" --daemon",
        std::env::current_exe().unwrap().display()
    ));
    let r = if on {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ptr(),
            REG_SZ,
            cmd.as_ptr().cast(),
            (cmd.len() * 2) as u32,
        )
    } else {
        RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr())
    };
    if r == 0 || (!on && r == ERROR_FILE_NOT_FOUND) {
        Ok(())
    } else {
        Err(format!("更新登录启动项失败：{r}"))
    }
}
unsafe fn tray(h: HWND, action: u32) -> bool {
    let mut t: NOTIFYICONDATAW = zeroed();
    t.cbSize = size_of::<NOTIFYICONDATAW>() as _;
    t.hWnd = h;
    t.uID = 1;
    t.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    t.uCallbackMessage = TRAY;
    t.hIcon = LoadIconW(nil(), IDI_INFORMATION);
    let tip = wide("Pump Up the Jam · 双击设置，右键退出");
    t.szTip[..tip.len()].copy_from_slice(&tip);
    Shell_NotifyIconW(action, &t) != 0
}
unsafe extern "system" fn proc(h: HWND, m: u32, w: usize, l: isize) -> isize {
    let id = match m {
        WM_COMMAND => w & 65535,
        WM_CLOSE => 200,
        WM_TIMER => w,
        TRAY => match l as u32 {
            WM_LBUTTONDBLCLK => 201,
            WM_RBUTTONUP => {
                let menu = CreatePopupMenu();
                for (id, text) in [(201, "设置…"), (111, "立即测试"), (202, "退出")] {
                    AppendMenuW(menu, MF_STRING, id, wide(text).as_ptr());
                }
                let mut p = POINT::default();
                GetCursorPos(&mut p);
                SetForegroundWindow(h);
                TrackPopupMenu(menu, TPM_RIGHTBUTTON, p.x, p.y, 0, h, nil());
                DestroyMenu(menu);
                return 0;
            }
            _ => return 0,
        },
        _ => return DefWindowProcW(h, m, w, l),
    };
    PostMessageW(h, ACTION, id, 0);
    0
}
unsafe fn controls(h: HWND, c: &Config) -> HFONT {
    let scale = |x: i32| x * GetDpiForWindow(h) as i32 / 96;
    let font = CreateFontW(
        -scale(16),
        0,
        0,
        0,
        400,
        0,
        0,
        0,
        1,
        0,
        0,
        5,
        0,
        wide("Microsoft YaHei UI").as_ptr(),
    );
    let add = |class: &str, text: &str, id: usize, x, y, width, height, style| {
        let ctl = CreateWindowExW(
            if class == "EDIT" { WS_EX_CLIENTEDGE } else { 0 },
            wide(class).as_ptr(),
            wide(text).as_ptr(),
            WS_VISIBLE | WS_CHILD | style,
            scale(x),
            scale(y),
            scale(width),
            scale(height),
            h,
            id as _,
            GetModuleHandleW(nil()),
            nil(),
        );
        SendMessageW(ctl, WM_SETFONT, font as _, 1);
        ctl
    };
    add(
        "STATIC",
        "Pump Up the Jam   /   播放设置",
        0,
        24,
        18,
        360,
        24,
        0,
    );
    for (i, label) in [
        "最小间隔（分钟）",
        "最大间隔（分钟）",
        "最短播放（秒，至少 20）",
        "最长播放（秒）",
        "德国彩蛋概率（%）",
    ]
    .iter()
    .enumerate()
    {
        let y = 58 + 38 * i as i32;
        add("STATIC", label, 0, 24, y + 3, 224, 25, 0);
        add(
            "EDIT",
            &c.nums[i].to_string(),
            101 + i,
            252,
            y,
            122,
            28,
            WS_TABSTOP | ES_NUMBER as u32,
        );
    }
    add("STATIC", "字幕语言", 0, 24, 252, 178, 24, 0);
    let combo = add(
        "COMBOBOX",
        "",
        106,
        252,
        248,
        122,
        140,
        WS_TABSTOP | CBS_DROPDOWNLIST as u32,
    );
    for s in ["中英混合", "中文", "英文"] {
        SendMessageW(combo, CB_ADDSTRING, 0, wide(s).as_ptr() as _);
    }
    SendMessageW(combo, CB_SETCURSEL, c.language, 0);
    for (i, (s, v)) in [("固定居中", c.centered), ("登录时启动", c.startup)]
        .iter()
        .enumerate()
    {
        let b = add(
            "BUTTON",
            s,
            107 + i,
            24 + i as i32 * 184,
            290,
            172,
            28,
            WS_TABSTOP | BS_AUTOCHECKBOX as u32,
        );
        SendMessageW(b, BM_SETCHECK, *v as _, 0);
    }
    let button = |s, id, x, y, w| add("BUTTON", s, id, x, y, w, 38, WS_TABSTOP);
    button("立即测试", 111, 24, 334, 170);
    button("测试彩蛋视频", 112, 204, 334, 170);
    button("保存并后台潜伏", 110, 24, 382, 350);
    add(
        "STATIC",
        "按 Esc 或双击视频可提前关闭。",
        0,
        24,
        435,
        350,
        26,
        0,
    );
    font
}
unsafe fn read(h: HWND) -> Result<Config, String> {
    let mut c = Config::default();
    for i in 0..5 {
        let mut ok = 0;
        c.nums[i] = GetDlgItemInt(h, 101 + i as i32, &mut ok, 0);
        if ok == 0 {
            return Err("请输入有效的非负整数。".into());
        }
    }
    let val = |id, msg| SendDlgItemMessageW(h, id, msg, 0, 0) as usize;
    c.language = val(106, CB_GETCURSEL);
    c.centered = val(107, BM_GETCHECK) == 1;
    c.startup = val(108, BM_GETCHECK) == 1;
    c.validate()?;
    Ok(c)
}
struct App {
    h: HWND,
    c: Config,
    active: bool,
    child: Option<Child>,
}
impl App {
    unsafe fn schedule(&self) {
        if self.active && self.child.is_none() {
            // 进入长时间空闲时让系统回收 GUI 的非活跃驻留页。
            if IsWindowVisible(self.h) == 0 {
                SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
            }
            let [a, b, ..] = self.c.nums;
            SetTimer(self.h, 301, range(a * 60000, b * 60000), None);
        }
    }
    unsafe fn action(&mut self, id: usize) -> Result<bool, String> {
        let h = self.h;
        match id {
            200 if self.active => {
                ShowWindow(h, SW_HIDE);
            }
            200 | 202 => return Ok(false),
            201 => {
                ShowWindow(h, SW_RESTORE);
                SetForegroundWindow(h);
            }
            110 => {
                let c = read(h)?;
                for name in ["origin.mp4", "germany.mp4"] {
                    movie(name)?;
                }
                c.save()?;
                if c.startup != self.c.startup {
                    if let Err(e) = startup(c.startup) {
                        self.c.save()?;
                        return Err(e);
                    }
                }
                self.c = c;
                self.active = true;
                ShowWindow(h, SW_HIDE);
                self.schedule();
            }
            111 | 112 | 301 if self.child.is_none() => {
                let c = if id == 301 || IsWindowVisible(h) == 0 {
                    self.c.clone()
                } else {
                    read(h)?
                };
                let [_, _, a, b, p] = c.nums;
                let name = if id == 112 || random(100) < p {
                    "germany.mp4"
                } else {
                    "origin.mp4"
                };
                let path = movie(name)?;
                let child = Command::new(std::env::current_exe().unwrap())
                    .arg("--play")
                    .arg(path)
                    .arg(range(a, b).to_string())
                    .arg(c.centered.to_string())
                    .arg(c.language.to_string())
                    .spawn()
                    .map_err(|e| e.to_string())?;
                self.child = Some(child);
                KillTimer(h, 301);
                SetTimer(h, 302, 250, None);
            }
            302 => {
                if let Some(child) = &mut self.child {
                    if child.try_wait().map_err(|e| e.to_string())?.is_some() {
                        self.child = None;
                        KillTimer(h, 302);
                        self.schedule();
                    }
                }
            }
            _ => {}
        }
        Ok(true)
    }
}
fn main() {
    unsafe {
        SetProcessDPIAware();
        let mut args = std::env::args_os().skip(1);
        let mode = args.next().unwrap_or_default();
        if mode == "--play" {
            if let [path, seconds, centered, lang] = args.collect::<Vec<_>>().as_slice() {
                player::run(
                    std::path::Path::new(path),
                    seconds
                        .to_string_lossy()
                        .parse::<u32>()
                        .unwrap_or(20)
                        .clamp(20, 86400),
                    centered == "true",
                    quotes(lang.to_string_lossy().parse().unwrap_or(0)),
                );
            }
            return;
        }
        let lock = CreateMutexW(nil(), 0, wide(r"Local\CunkJamDaemon").as_ptr());
        let class = wide("JamConfig");
        if GetLastError() == ERROR_ALREADY_EXISTS {
            if mode != "--daemon" {
                PostMessageW(FindWindowW(class.as_ptr(), nil()), ACTION, 201, 0);
            }
            return;
        }
        let wc = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: GetModuleHandleW(nil()),
            hCursor: LoadCursorW(nil(), IDC_ARROW),
            hbrBackground: (COLOR_BTNFACE + 1) as _,
            lpszClassName: class.as_ptr(),
            ..Default::default()
        };
        RegisterClassW(&wc);
        let dpi = GetDpiForSystem() as i32;
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: 400 * dpi / 96,
            bottom: 472 * dpi / 96,
        };
        let style = WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
        AdjustWindowRect(&mut rect, style, 0);
        let h = CreateWindowExW(
            0,
            class.as_ptr(),
            wide("Pump Up the Jam").as_ptr(),
            style,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            rect.right - rect.left,
            rect.bottom - rect.top,
            nil(),
            nil(),
            wc.hInstance,
            nil(),
        );
        if h.is_null() {
            warn(nil(), "无法创建设置窗口");
            return;
        }
        let mut active = mode == "--daemon";
        let c = Config::load().unwrap_or_else(|e| {
            active = false;
            warn(h, &e);
            Config::default()
        });
        let font = controls(h, &c);
        if !tray(h, NIM_ADD) {
            warn(h, "无法添加托盘图标，请稍后重试。");
            return;
        }
        let restart = RegisterWindowMessageW(wide("TaskbarCreated").as_ptr());
        let mut app = App {
            h,
            c,
            active,
            child: None,
        };
        if active {
            app.schedule()
        } else {
            ShowWindow(h, SW_SHOW);
        }
        let mut m = MSG::default();
        while GetMessageW(&mut m, nil(), 0, 0) > 0 {
            if m.hwnd == h && m.message == ACTION {
                match app.action(m.wParam) {
                    Ok(false) => break,
                    Err(e) => {
                        warn(h, &e);
                        if m.wParam == 301 {
                            app.schedule()
                        }
                    }
                    _ => {}
                }
            } else if m.message == restart {
                tray(h, NIM_ADD);
            } else if IsDialogMessageW(h, &m) == 0 {
                TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        }
        if let Some(mut child) = app.child {
            let _ = child.kill();
            let _ = child.wait();
        }
        tray(h, NIM_DELETE);
        DestroyWindow(h);
        DeleteObject(font);
        CloseHandle(lock);
    }
}
