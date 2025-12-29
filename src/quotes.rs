//! Quote management.

use anyhow::{Context, Result};
use rand::seq::SliceRandom;
use std::fs;

pub fn get_random_quote(path: &str) -> Result<String> {
    let content = fs::read_to_string(path)
        .with_context(|| format!("Failed to read quotes file: {}", path))?;

    let quotes: Vec<&str> = content
        .lines()
        .map(|line| line.trim())
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect();

    if quotes.is_empty() {
        return Ok("No quotes available".to_string());
    }

    let mut rng = rand::thread_rng();
    let quote = quotes.choose(&mut rng).unwrap();

    Ok(quote.to_string())
}
