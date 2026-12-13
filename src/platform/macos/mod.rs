mod bridge;
extern "C" {
    fn jam_app(daemon: i32) -> i32;
    fn arc4random_uniform(limit: u32) -> u32;
}

pub fn random(n: u32) -> u32 {
    unsafe { arc4random_uniform(n) }
}

pub fn run() {
    let daemon = std::env::args_os().any(|arg| arg == "--daemon");
    let status = unsafe { jam_app(daemon.into()) };
    if status != 0 {
        std::process::exit(status);
    }
}
