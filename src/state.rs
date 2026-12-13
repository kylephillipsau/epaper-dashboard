//! What carries over between runs: today's quote and artwork, the shuffled bags
//! they're drawn from (so nothing repeats until everything has been shown), and
//! what the strip last showed.

use anyhow::Result;
use chrono::NaiveDate;
use rand::seq::SliceRandom;
use rand::Rng;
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
    /// The lists as they were at the last draw, to spot additions.
    pub quotes_known: Vec<String>,
    pub arts_known: Vec<u64>,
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
            self.quote = draw(&mut self.quote_bag, &mut self.quotes_known, quotes, self.quote.as_ref());
        }
        if new_day || !self.art.is_some_and(|a| arts.contains(&a)) {
            self.art = draw(&mut self.art_bag, &mut self.arts_known, arts, self.art.as_ref());
        }
        self.day = Some(today);
    }

    /// The artwork after today's, to fetch ahead of time.
    pub fn next_art(&self) -> Option<u64> {
        self.art_bag.last().copied()
    }
}

/// Take the next item from the bag, refilling it with a fresh shuffle of `all`
/// when empty. Items no longer in `all` are dropped, and items added to `all`
/// since the last draw are shuffled into the current bag, so an edited list takes
/// effect straight away. The item just shown is kept off the top of a fresh bag so
/// a refill never repeats it straight away.
fn draw<T: Clone + PartialEq>(bag: &mut Vec<T>, known: &mut Vec<T>, all: &[T], current: Option<&T>) -> Option<T> {
    let mut rng = rand::thread_rng();
    bag.retain(|x| all.contains(x));
    if !bag.is_empty() {
        for x in all {
            if !known.contains(x) && !bag.contains(x) && current != Some(x) {
                let at = rng.gen_range(0..=bag.len());
                bag.insert(at, x.clone());
            }
        }
    }
    *known = all.to_vec();
    if bag.is_empty() {
        *bag = all.to_vec();
        bag.shuffle(&mut rng);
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

    #[test]
    fn added_items_join_the_current_bag() {
        let old: Vec<String> = (0..50).map(|i| format!("old{}", i)).collect();
        let mut s = State::default();
        s.choose(d(1), &old, &[1]);
        // The list is replaced: 2 old quotes survive, 20 new ones arrive.
        let mut new: Vec<String> = old[..2].to_vec();
        new.extend((0..20).map(|i| format!("new{}", i)));
        let mut seen = HashSet::new();
        for day in 2..=23 {
            s.choose(d(day), &new, &[1]);
            seen.insert(s.quote.clone().unwrap());
        }
        // Every new quote appears within the first cycle, with no repeats.
        assert!((0..20).all(|i| seen.contains(&format!("new{}", i))), "{:?}", seen);
    }

    #[test]
    fn state_without_known_lists_still_loads() {
        let s: State = serde_json::from_str(r#"{"day":"2026-12-13","quote":"a","art":1,"quote_bag":["b"],"art_bag":[2]}"#).unwrap();
        assert!(s.quotes_known.is_empty());
    }
}
