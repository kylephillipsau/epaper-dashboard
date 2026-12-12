//! What carries over between runs: today's quote and artwork, the shuffled bags
//! they're drawn from (so nothing repeats until everything has been shown), and
//! what the strip last showed.

use anyhow::Result;
use chrono::NaiveDate;
use rand::seq::SliceRandom;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

use crate::strip::Shown;

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    pub day: Option<NaiveDate>,
    /// Today's quote, by its text, so an edited quotes file can't shift it.
    pub quote: Option<String>,
    pub art: Option<u64>,
    pub quote_bag: Vec<String>,
    pub art_bag: Vec<u64>,
    pub shown: Shown,
}

impl State {
    pub fn load(path: &Path) -> State {
        fs::read_to_string(path).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        fs::rename(&tmp, path)?;
        Ok(())
    }

    /// Settle today's quote and artwork. On a new day both move on to the next in
    /// their bags; a quote or artwork that has left its list is replaced at once.
    pub fn choose(&mut self, today: NaiveDate, quotes: &[String], arts: &[u64]) {
        let new_day = self.day != Some(today);
        if new_day || !self.quote.as_ref().is_some_and(|q| quotes.contains(q)) {
            self.quote = draw(&mut self.quote_bag, quotes, self.quote.as_ref());
        }
        if new_day || !self.art.is_some_and(|a| arts.contains(&a)) {
            self.art = draw(&mut self.art_bag, arts, self.art.as_ref());
        }
        self.day = Some(today);
    }

    /// The artwork after today's, to fetch ahead of time.
    pub fn next_art(&self) -> Option<u64> {
        self.art_bag.last().copied()
    }
}

/// Take the next item from the bag, refilling it with a fresh shuffle of `all`
/// when empty. Items no longer in `all` are dropped; the item just shown is kept
/// off the top of a fresh bag so a refill never repeats it straight away.
fn draw<T: Clone + PartialEq>(bag: &mut Vec<T>, all: &[T], current: Option<&T>) -> Option<T> {
    bag.retain(|x| all.contains(x));
    if bag.is_empty() {
        *bag = all.to_vec();
        bag.shuffle(&mut rand::thread_rng());
        if bag.len() > 1 && bag.last() == current {
            let n = bag.len();
            bag.swap(0, n - 1);
        }
    }
    bag.pop()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn d(n: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, n).unwrap()
    }

    #[test]
    fn no_repeats_within_a_bag() {
        let quotes: Vec<String> = (0..10).map(|i| format!("q{}", i)).collect();
        let arts: Vec<u64> = (0..10).collect();
        let mut s = State::default();
        let mut seen = HashSet::new();
        for day in 1..=10 {
            s.choose(d(day), &quotes, &arts);
            assert!(seen.insert(s.quote.clone().unwrap()), "repeat on day {}", day);
        }
        assert_eq!(seen.len(), 10);
    }

    #[test]
    fn same_day_is_stable() {
        let quotes = vec!["a".to_string(), "b".into(), "c".into()];
        let mut s = State::default();
        s.choose(d(1), &quotes, &[1, 2, 3]);
        let first = (s.quote.clone(), s.art);
        s.choose(d(1), &quotes, &[1, 2, 3]);
        assert_eq!((s.quote.clone(), s.art), first);
    }

    #[test]
    fn removed_item_is_replaced() {
        let mut s = State::default();
        s.choose(d(1), &["a".to_string(), "b".into()], &[1, 2]);
        let gone = s.art.unwrap();
        let left: Vec<u64> = [1, 2].into_iter().filter(|a| *a != gone).collect();
        s.choose(d(1), &["a".to_string(), "b".into()], &left);
        assert_eq!(s.art, Some(left[0]));
    }
}
