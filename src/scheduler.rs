use crate::{config::Config, platform::random};
fn range(a: u32, b: u32) -> u32 {
    a + random(b - a + 1)
}
impl Config {
    pub fn interval_seconds(&self) -> u32 {
        range(self.nums[0] * 60, self.nums[1] * 60)
    }
    pub fn playback(&self, egg: bool) -> (&'static str, u32) {
        let [_, _, min, max, percent] = self.nums;
        let file = if egg || random(100) < percent {
            "germany.mp4"
        } else {
            "origin.mp4"
        };
        (file, range(min, max))
    }
}
#[test]
fn routing() {
    let mut c = Config {
        nums: [1, 1, 20, 20, 0],
        ..Default::default()
    };
    assert_eq!(c.interval_seconds(), 60);
    assert_eq!(c.playback(false), ("origin.mp4", 20));
    assert_eq!(c.playback(true), ("germany.mp4", 20));
    c.nums[4] = 100;
    assert_eq!(c.playback(false), ("germany.mp4", 20));
}
// 每轮不放回抽取；跨轮时避开上一轮最后一条。
pub fn draw(pool: &mut Vec<usize>, count: usize, previous: Option<usize>) -> usize {
    if pool.is_empty() {
        pool.extend(0..count);
        if let Some(last) = previous.filter(|_| count > 1) {
            pool.swap(last, count - 1);
            return pool.swap_remove(random(count as u32 - 1) as usize);
        }
    }
    pool.swap_remove(random(pool.len() as u32) as usize)
}

pub fn delay(text: &str) -> u128 {
    let units: usize = text.chars().map(|c| if c.is_ascii() { 1 } else { 2 }).sum();
    let base = if units >= 110 { 4500 } else { 3000 };
    (base + random(6001 - base)) as u128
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
