use std::collections::HashMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use wowsunpack::data::Version;

use super::model::ChartLayout;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RawCap {
    pub index: i32,
    pub x: f64,
    pub z: f64,
    pub radius: f64,
    pub kind: u8,
    pub team: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RawLayout {
    pub map_id: String,
    pub mode_id: String,
    pub caps: Vec<RawCap>,
    pub border: Option<f64>,
}

pub fn seed_layouts() -> Vec<RawLayout> {
    Vec::new()
}

pub fn harvest(
    store_file: &Path,
    replays_dir: &Path,
    game_root: &Path,
    version: &Version,
) -> Vec<RawLayout> {
    let _ = (store_file, replays_dir, game_root, version);
    Vec::new()
}

pub fn chart_layouts(
    seed: &[RawLayout],
    harvested: &[RawLayout],
    space_units: &HashMap<String, f64>,
) -> Vec<ChartLayout> {
    let _ = (seed, harvested, space_units);
    Vec::new()
}

pub fn map_borders(seed: &[RawLayout], harvested: &[RawLayout]) -> HashMap<String, f64> {
    let _ = (seed, harvested);
    HashMap::new()
}
