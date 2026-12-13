use std::{fs, path::PathBuf};

#[cfg(target_os = "macos")]
pub fn home() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").expect("无法确定用户目录"))
        .join("Library/Application Support/Pump Up the Jam")
}
#[cfg(windows)]
pub fn home() -> PathBuf {
    std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .to_owned()
}
pub const KEYS: [&str; 5] = [
    "min_interval_minutes",
    "max_interval_minutes",
    "min_duration_sec",
    "max_duration_sec",
    "germany_percent",
];
#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    pub nums: [u32; 5],
    pub centered: bool,
    pub startup: bool,
    pub language: usize,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            nums: [30, 90, 20, 45, 3],
            centered: false,
            startup: false,
            language: 0,
        }
    }
}
const LANG: [&str; 3] = ["mixed", "zh", "en"];
impl Config {
    pub fn validate(&self) -> Result<(), String> {
        let [a, b, c, d, p] = self.nums;
        if a == 0 || a > b || b > 30000 {
            return Err("间隔须为 1～30000 分钟，最小值不能大于最大值。".into());
        }
        if c < 20 || c > d || d > 86400 {
            return Err("播放时长须为 20～86400 秒，最短不能大于最长。".into());
        }
        if p > 100 || self.language >= LANG.len() {
            return Err("请检查概率（0～100）与字幕语言。".into());
        }
        Ok(())
    }
    fn text(&self) -> String {
        let mut s = String::new();
        for (k, v) in KEYS.iter().zip(self.nums) {
            s += &format!("{k} = {v}\n")
        }
        s + &format!(
            "centered = {}\nstartup = {}\nlanguage = \"{}\"\n",
            self.centered, self.startup, LANG[self.language]
        )
    }
    fn parse(s: &str) -> Result<Self, String> {
        let mut cfg = Self::default();
        for raw in s.trim_start_matches('\u{feff}').lines() {
            let l = raw.split('#').next().unwrap().trim();
            if l.is_empty() {
                continue;
            }
            let err = || format!("config.toml 配置无效：{l}");
            let (k, v) = l.split_once('=').ok_or_else(err)?;
            let v = v.trim();
            match k.trim() {
                "centered" => cfg.centered = v.parse().map_err(|_| err())?,
                "startup" => cfg.startup = v.parse().map_err(|_| err())?,
                "language" => {
                    cfg.language = LANG
                        .iter()
                        .position(|x| v == format!("\"{x}\""))
                        .ok_or_else(err)?
                }
                key => {
                    cfg.nums[KEYS.iter().position(|x| *x == key).ok_or_else(err)?] =
                        v.parse().map_err(|_| err())?
                }
            }
        }
        cfg.validate()?;
        Ok(cfg)
    }
    pub fn load() -> Result<Self, String> {
        match fs::read_to_string(home().join("config.toml")) {
            Ok(s) => Self::parse(&s),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let c = Self::default();
                c.save()?;
                Ok(c)
            }
            Err(e) => Err(e.to_string()),
        }
    }
    pub fn save(&self) -> Result<(), String> {
        self.validate()?;
        fs::create_dir_all(home()).map_err(|e| e.to_string())?;
        let tmp = home().join(format!("config.{}.tmp", std::process::id()));
        fs::write(&tmp, self.text())
            .and_then(|_| fs::rename(tmp, home().join("config.toml")))
            .map_err(|e| format!("无法保存 config.toml：{e}"))
    }
}
pub fn movie(name: &str) -> Result<PathBuf, String> {
    let dir = home();
    #[cfg(windows)]
    let folders = [dir.clone(), dir.join("movies"), dir.join("../../movies")];
    #[cfg(target_os = "macos")]
    let folders = {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let parent = exe.parent().unwrap();
        [
            dir.clone(),
            dir.join("movies"),
            parent.join(if parent.ends_with("MacOS") {
                "../Resources/movies"
            } else {
                "../../movies"
            }),
        ]
    };
    for folder in folders {
        let p = folder.join(name);
        if p.is_file() {
            return Ok(p);
        }
    }
    Err(format!(
        "找不到 {name}，请放在 {} 或其 movies 子目录。",
        dir.display()
    ))
}
pub fn quotes(lang: usize) -> Vec<String> {
    let built: Vec<String> = serde_json::from_str(include_str!("quotes.json")).unwrap();
    let matches = |s: &String| {
        !s.trim().is_empty()
            && (lang == 0
                || s.chars().any(|c| ('\u{3400}'..='\u{9fff}').contains(&c)) == (lang == 1))
    };
    let mut q = fs::read_to_string(home().join("quotes.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<Vec<String>>(s.trim_start_matches('\u{feff}')).ok())
        .unwrap_or_default();
    q.retain(matches);
    if q.is_empty() {
        q = built.into_iter().filter(matches).collect()
    }
    q
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn config_roundtrip() {
        let c = Config::default();
        assert_eq!(Config::parse(&c.text()).unwrap(), c);
        for s in [
            "min_duration_sec = 19",
            "germany_percent = 101",
            "min_interval_minutes = 100",
            "max_duration_sec = 0",
            "language = 42",
        ] {
            assert!(Config::parse(s).is_err())
        }
    }
}
