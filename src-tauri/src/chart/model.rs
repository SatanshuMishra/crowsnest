use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChartMap {
    pub id: String,
    pub name: String,
    pub image_km: f64,
    pub km: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChartCap {
    pub letter: String,
    pub x: f64,
    pub y: f64,
    pub r: f64,
    pub base: bool,
    pub team: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChartLayout {
    pub map_id: String,
    pub mode_id: String,
    pub caps: Vec<ChartCap>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChartShipClass {
    #[serde(rename = "dd")]
    Destroyer,
    #[serde(rename = "ca")]
    Cruiser,
    #[serde(rename = "bb")]
    Battleship,
    #[serde(rename = "cv")]
    AirCarrier,
    #[serde(rename = "ss")]
    Submarine,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChartShip {
    pub id: String,
    pub name: String,
    pub tier: u32,
    pub cls: ChartShipClass,
    pub nation: String,
    pub conceal: f64,
    pub air: f64,
    pub speed: Option<f64>,
    pub main: Option<f64>,
    pub torp: Vec<f64>,
    pub radar: Option<f64>,
    pub hydro: Option<f64>,
    pub hydro_torp: Option<f64>,
    pub airstrike: Option<f64>,
    pub sub_loc: Option<f64>,
    pub hydrophone: Option<f64>,
    pub ping: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CatalogState {
    Ready,
    NoInstall,
    Unreadable,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChartCatalog {
    pub build: Option<u32>,
    pub state: CatalogState,
    pub maps: Vec<ChartMap>,
    pub layouts: Vec<ChartLayout>,
    pub ships: Vec<ChartShip>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MapLayer {
    Land,
    Water,
}
