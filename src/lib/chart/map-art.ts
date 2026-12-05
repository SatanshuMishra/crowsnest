import { chartApi } from "./api";
import type { MapLayer } from "./types";

export const MAP_LAYERS: readonly MapLayer[] = ["water", "land"];

export interface MapArt {
  mapId: string;
  images: string[];
  failed: boolean;
}

const PASS_THROUGH = /^(data:|blob:|https?:|asset:|tauri:)/;

const requests = new Map<string, Promise<string | null>>();

export function imageHref(value: string): string | null {
  const trimmed = value.trim();
  if (!trimmed) return null;
  return PASS_THROUGH.test(trimmed) ? trimmed : `data:image/png;base64,${trimmed}`;
}

export function mapImage(mapId: string, layer: MapLayer): Promise<string | null> {
  const key = `${mapId}:${layer}`;
  const known = requests.get(key);
  if (known) return known;
  const request = chartApi.mapImage(mapId, layer).then(imageHref, () => {
    requests.delete(key);
    return null;
  });
  requests.set(key, request);
  return request;
}

export async function loadMapArt(mapId: string): Promise<MapArt> {
  const hrefs = await Promise.all(MAP_LAYERS.map((layer) => mapImage(mapId, layer)));
  const images = hrefs.filter((href): href is string => href !== null);
  return { mapId, images, failed: images.length === 0 };
}
