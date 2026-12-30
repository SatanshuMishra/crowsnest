<script lang="ts" module>
  export type IconName =
    | "settings"
    | "refresh"
    | "back"
    | "close"
    | "folder"
    | "check"
    | "warning"
    | "info"
    | "error"
    | "external"
    | "download"
    | "search"
    | "anchor"
    | "user"
    | "eye"
    | "eyeOff"
    | "palette"
    | "pin"
    | "layers"
    | "users"
    | "helm"
    | "cursor"
    | "flag"
    | "chart"
    | "rings"
    | "share"
    | "resize"
    | "turn"
    | "mirror"
    | "ruler"
    | "gauge"
    | "notes"
    | "ship"
    | "columns"
    | "next"
    | "undo"
    | "grip"
    | "up"
    | "down";

  const paths: Record<IconName, string> = {
    settings:
      "M12 15.5a3.5 3.5 0 1 0 0-7 3.5 3.5 0 0 0 0 7Zm7.4-2.1a7.6 7.6 0 0 0 0-2.8l2-1.6-2-3.4-2.4 1a7.4 7.4 0 0 0-2.4-1.4L14.3 2.6h-4l-.4 2.5a7.4 7.4 0 0 0-2.4 1.4l-2.4-1-2 3.4 2 1.6a7.6 7.6 0 0 0 0 2.8l-2 1.6 2 3.4 2.4-1a7.4 7.4 0 0 0 2.4 1.4l.4 2.5h4l.4-2.5a7.4 7.4 0 0 0 2.4-1.4l2.4 1 2-3.4-2-1.6Z",
    refresh: "M20 11a8 8 0 1 0-2.3 5.7M20 4v7h-7",
    back: "M15 18l-6-6 6-6",
    close: "M6 6l12 12M18 6L6 18",
    folder: "M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7Z",
    check: "M5 12.5l4.5 4.5L19 7.5",
    warning: "M12 3l9.5 17h-19L12 3Zm0 6v5m0 3v.5",
    info: "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18Zm0-10v6m0-9.5V8",
    error: "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18Zm-3-12l6 6m0-6l-6 6",
    external: "M14 4h6v6m0-6L10 14M18 14v5a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1h5",
    download: "M12 4v11m0 0l-4.5-4.5M12 15l4.5-4.5M5 20h14",
    search: "M11 18a7 7 0 1 0 0-14 7 7 0 0 0 0 14Zm5-2l4 4",
    anchor: "M12 7a2 2 0 1 0 0-4 2 2 0 0 0 0 4Zm0 0v14m0 0a8 8 0 0 1-8-8m8 8a8 8 0 0 0 8-8M8 11h8",
    user: "M12 12a4 4 0 1 0 0-8 4 4 0 0 0 0 8Zm-7 8a7 7 0 0 1 14 0",
    eye: "M2.5 12S6 5.5 12 5.5 21.5 12 21.5 12 18 18.5 12 18.5 2.5 12 2.5 12Zm9.5 3a3 3 0 1 0 0-6 3 3 0 0 0 0 6Z",
    eyeOff: "M3 3l18 18M10.6 6.1A9.8 9.8 0 0 1 12 6c5 0 8.5 4.5 9.5 6a17 17 0 0 1-2.7 3.3M6.6 6.6C4.4 8 3 10.2 2.5 12c1 1.5 4.5 6 9.5 6a9.6 9.6 0 0 0 4.4-1.1M9.9 9.9a3 3 0 0 0 4.2 4.2",
    palette:
      "M12 21a9 9 0 1 1 9-9c0 2.2-1.6 3.5-3.5 3.5h-1.8a1.9 1.9 0 0 0-1.3 3.2 1.4 1.4 0 0 1-1 2.3H12ZM7.5 11.5h.01M10 7.5h.01M14.5 7.5h.01M17 11h.01",
    pin: "M7.9 3.4h8.2M12 15v5.6M9.75 3.4v5.85L6.75 15h10.5l-3-5.75V3.4Z",
    layers: "M12 3.5l9 4.75-9 4.75-9-4.75 9-4.75ZM3 12.25 12 17l9-4.75M3 16.25 12 21l9-4.75",
    users: "M9 11a3.5 3.5 0 1 0 0-7 3.5 3.5 0 0 0 0 7Zm-6 9a6 6 0 0 1 12 0M16 4.3a3.5 3.5 0 0 1 0 6.4M18 14.5a6 6 0 0 1 3 5.5",
    helm: "M12 18.75a6.75 6.75 0 1 0 0-13.5 6.75 6.75 0 0 0 0 13.5Zm0-4.25a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5Zm0-5V2.25m0 12.25v7.5M9.5 12H2.25m12.25 0h7.5M13.8 10.2l5.1-5.1M10.2 10.2 5.1 5.1m8.7 8.7 5.1 5.1m-8.7-5.1-5.1 5.1",
    cursor: "M10 18H5.5A1.5 1.5 0 0 1 4 16.5v-11A1.5 1.5 0 0 1 5.5 4h11A1.5 1.5 0 0 1 18 5.5V10M7.5 8h7m-7 3.5h4M13 13l7.5 2.6-3.3 1.4-1.4 3.3L13 13Z",
    flag: "M6 21V3m0 1h12l-3.5 4 3.5 4H6",
    chart: "M9 4.5 3.5 6.5v13l5.5-2 6 2 5.5-2v-13l-5.5 2-6-2Zm-2 10c2-1 3-4.5 5-4s2.5 2 5-1.5",
    rings: "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18Zm0-4.5a4.5 4.5 0 1 0 0-9 4.5 4.5 0 0 0 0 9Zm0-3.5a1 1 0 1 0 0-2 1 1 0 0 0 0 2Z",
    share: "M8.6 13.5l6.8 4m0-11-6.8 4M18 8a3 3 0 1 0 0-6 3 3 0 0 0 0 6ZM6 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6Zm12 7a3 3 0 1 0 0-6 3 3 0 0 0 0 6Z",
    resize: "M14 4h6v6M10 20H4v-6M20 4l-6.5 6.5M4 20l6.5-6.5",
    turn: "M19 12a7 7 0 1 1-2.1-5m2.6-3.3v4.3h-4.3",
    mirror: "M12 3.5v17M12 6.5 4 18h8Zm0 0 8 11.5h-8Z",
    ruler: "M3.5 15.5 15.5 3.5l5 5-12 12-5-5Zm3.5-3.5 2 2m1-5 2 2m1-5 2 2",
    gauge: "M4 16a8 8 0 0 1 16 0M12 16l-4.2-3.4",
    notes: "M6.5 3.5h11a1 1 0 0 1 1 1v15a1 1 0 0 1-1 1h-11a1 1 0 0 1-1-1v-15a1 1 0 0 1 1-1ZM9 8h6M9 12h6M9 16h3.5",
    ship: "M2.5 15h19l-2.75 5H5.25L2.5 15Zm4 0v-3.5h11V15m-7.25-3.5v-4h3.5v4M12 7.5V3.5",
    columns: "M4.5 5h15a1 1 0 0 1 1 1v12a1 1 0 0 1-1 1h-15a1 1 0 0 1-1-1V6a1 1 0 0 1 1-1ZM9.25 5v14m5.5-14v14M3.5 9.5h17",
    next: "M9 18l6-6-6-6",
    undo: "M8.5 5 4 9.5 8.5 14M4 9.5h10.5a5.5 5.5 0 0 1 0 11H11",
    grip: "M9 6h.01M15 6h.01M9 12h.01M15 12h.01M9 18h.01M15 18h.01",
    up: "M6 15l6-6 6 6",
    down: "M6 9l6 6 6-6",
  };
</script>

<script lang="ts">
  interface Props {
    name: IconName;
    size?: number;
  }

  let { name, size = 16 }: Props = $props();
</script>

<svg
  class="icon"
  width={size}
  height={size}
  viewBox="0 0 24 24"
  fill="none"
  stroke="currentColor"
  stroke-width="1.75"
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden="true"
  focusable="false"
>
  <path d={paths[name]} />
</svg>

<style>
  .icon {
    flex: none;
    display: block;
  }
</style>
