import { invoke } from "@tauri-apps/api/core";
import type { ChartCatalog, ChartLayout, Library, MapLayer } from "./types";

export const chartApi = {
  catalog: () => invoke<ChartCatalog>("chart_catalog"),
  refreshLayouts: () => invoke<ChartLayout[]>("chart_refresh_layouts"),
  mapImage: (mapId: string, layer: MapLayer) => invoke<string>("chart_map_image", { mapId, layer }),
  library: () => invoke<unknown>("chart_library"),
  saveLibrary: (library: Library, setAside = false) => invoke<void>("chart_save_library", { library, setAside }),
  saveImage: (path: string, pngBase64: string) => invoke<void>("chart_save_image", { path, pngBase64 }),
  saveZip: (path: string, zipBase64: string) => invoke<void>("chart_save_zip", { path, zipBase64 }),
};
