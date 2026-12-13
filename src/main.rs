#![cfg_attr(windows, windows_subsystem = "windows")]
mod config;
mod scheduler;
// 在 Windows 上也执行跨语言数据布局和字幕接口的单元测试。
#[cfg(all(test, windows))]
#[path = "platform/macos/bridge.rs"]
mod bridge;

#[cfg(windows)]
#[path = "platform/windows/mod.rs"]
mod platform;
#[cfg(target_os = "macos")]
#[path = "platform/macos/mod.rs"]
mod platform;
#[cfg(not(any(windows, target_os = "macos")))]
compile_error!("目前仅支持 Windows 和 macOS");

fn main() {
    platform::run();
}
