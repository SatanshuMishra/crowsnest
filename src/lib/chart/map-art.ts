import { chartApi } from "./api";
import type { MapLayer } from "./types";

const loaded = new Map<string, Promise<string | null>>();

const SOURCE_SCHEMES = ["data:", "blob:", "http:", "https:", "asset:"];

export function imageSource(raw: string): string {
  return SOURCE_SCHEMES.some((scheme) => raw.startsWith(scheme)) ? raw : `data:image/png;base64,${raw}`;
}

export function mapArt(mapId: string, layer: MapLayer): Promise<string | null> {
  const key = `${mapId}/${layer}`;
  const known = loaded.get(key);
  if (known) return known;
  const loading = chartApi.mapImage(mapId, layer).then(imageSource, () => {
    loaded.delete(key);
    return null;
  });
  loaded.set(key, loading);
  return loading;
}
