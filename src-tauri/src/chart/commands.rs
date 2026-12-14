use std::path::PathBuf;

use serde_json::Value;
use tauri::State;

use crate::AppState;

use super::catalog::{ChartState, NO_GAME};
use super::model::{ChartCatalog, ChartLayout, MapLayer};
use super::plans::{self, PlanError, PreviousPlans};

#[tauri::command]
pub async fn chart_catalog(
    app: State<'_, AppState>,
    chart: State<'_, ChartState>,
) -> Result<ChartCatalog, String> {
    Ok(chart.catalog(app.monitor.snapshot().install.as_ref()).await)
}

#[tauri::command]
pub async fn chart_refresh_layouts(
    app: State<'_, AppState>,
    chart: State<'_, ChartState>,
) -> Result<Vec<ChartLayout>, String> {
    let install = app.monitor.snapshot().install.ok_or(NO_GAME)?;
    let replays_dir = app
        .monitor
        .settings()
        .replays_dir_override
        .unwrap_or_else(|| install.replays_dir.clone());
    chart
        .refresh_layouts(&install, replays_dir)
        .await
        .map_err(str::to_owned)
}

#[tauri::command]
pub async fn chart_map_image(
    app: State<'_, AppState>,
    chart: State<'_, ChartState>,
    map_id: String,
    layer: MapLayer,
) -> Result<String, String> {
    chart
        .map_image(app.monitor.snapshot().install.as_ref(), &map_id, layer)
        .await
        .map_err(str::to_owned)
}

#[tauri::command]
pub async fn chart_library(chart: State<'_, ChartState>) -> Result<Value, String> {
    chart.library().await.map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn chart_save_library(
    chart: State<'_, ChartState>,
    library: Value,
    set_aside: bool,
) -> Result<(), String> {
    let previous = if set_aside {
        PreviousPlans::SetAside
    } else {
        PreviousPlans::Replace
    };
    chart
        .save_library(previous, library)
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn chart_save_image(path: String, png_base64: String) -> Result<(), String> {
    let path = PathBuf::from(path);
    tauri::async_runtime::spawn_blocking(move || plans::save_image(&path, &png_base64))
        .await
        .unwrap_or(Err(PlanError::ImageNotSaved))
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn chart_save_zip(path: String, zip_base64: String) -> Result<(), String> {
    let path = PathBuf::from(path);
    tauri::async_runtime::spawn_blocking(move || plans::save_zip(&path, &zip_base64))
        .await
        .unwrap_or(Err(PlanError::ArchiveNotSaved))
        .map_err(|error| error.to_string())
}
