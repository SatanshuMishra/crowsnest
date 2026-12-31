<script lang="ts" module>
  export type Screen = "monitor" | "log" | "settings" | "columns" | "chart" | "setup" | "boot";
</script>

<script lang="ts">
  import { tick } from "svelte";
  import PinButton from "./PinButton.svelte";
  import PlaceNav from "./PlaceNav.svelte";
  import UpdateNotice from "./UpdateNotice.svelte";
  import WindowControls from "./WindowControls.svelte";
  import Button from "./ui/Button.svelte";
  import Icon from "./ui/Icon.svelte";
  import IconButton from "./ui/IconButton.svelte";
  import { backend } from "../lib/backend";
  import { connectionStatus } from "../lib/connection";
  import { focusViewHeading } from "../lib/focus";
  import { columnGroups } from "../lib/columns";
  import { matchType, RANDOM_SOURCE, regionLabel, regionName } from "../lib/format";
  import {
    REFRESH_MIN_SPIN_MS,
    canRefresh,
    cooldownSeconds,
    followRefresh,
    refreshLabel,
    refreshToast,
    type RefreshWatch,
  } from "../lib/refresh";
  import { sortApplies, sortDirection, sortName } from "../lib/sort";
  import { app } from "../lib/state.svelte";
  import { absentKinds } from "../lib/team";
  import { toasts } from "../lib/toast.svelte";
  import type { Snapshot } from "../lib/types";
  import { windowDrag } from "../lib/window";

  interface Props {
    snapshot: Snapshot | null;
    screen: Screen;
  }

  let { snapshot, screen }: Props = $props();

  const CLOCK_TICK_MS = 250;

  let actions = $state<HTMLElement>();
  let refreshing = $state(false);
  let refreshWatch: RefreshWatch | null = null;
  let lastRefreshAt = $state<number | null>(null);
  let now = $state(performance.now());

  const battle = $derived(snapshot?.battle ?? null);
  const region = $derived(battle?.region ?? snapshot?.install?.region ?? null);
  const onMonitor = $derived(screen === "monitor");
  const onChart = $derived(screen === "chart");
  const onLog = $derived(screen === "log");
  const titled = $derived(screen !== "setup" && screen !== "boot");
  const place = $derived(screen === "columns" ? "settings" : screen === "setup" || screen === "boot" ? null : screen);
  const inBattle = $derived(snapshot?.phase === "loading" || snapshot?.phase === "inBattle");
  const showsMatch = $derived(battle !== null && (onMonitor || onLog || (inBattle && onChart)));
  const lastBattle = $derived((onMonitor || onLog) && battle !== null && snapshot?.phase === "waiting");
  const activeSort = $derived.by(() => {
    const settings = app.settings;
    const groups = columnGroups(settings?.columns ?? [], absentKinds(battle?.statSource ?? RANDOM_SOURCE));
    return onMonitor && battle !== null && settings && sortApplies(settings.sort, groups) ? settings.sort : null;
  });
  const status = $derived(snapshot ? connectionStatus(snapshot) : null);
  const watchedFolder = $derived(app.settings?.replaysDirOverride ?? snapshot?.install?.replaysDir ?? null);
  const statusTitle = $derived(
    status?.connected && watchedFolder ? `Watching ${watchedFolder} for new battles` : undefined,
  );
  const availability = $derived({
    hasBattle: battle !== null,
    busy: refreshing,
    loading: snapshot?.phase === "loading",
    cooldown: cooldownSeconds(lastRefreshAt, now),
  });
  const working = $derived(availability.busy || availability.loading);

  $effect(() => {
    const since = lastRefreshAt;
    if (since === null) {
      return;
    }
    const timer = setInterval(() => {
      now = performance.now();
      if (cooldownSeconds(since, now) === 0) {
        clearInterval(timer);
      }
    }, CLOCK_TICK_MS);
    return () => clearInterval(timer);
  });

  $effect(() => {
    const current = snapshot;
    if (refreshWatch === null || !current) {
      return;
    }
    const progress = followRefresh(refreshWatch, current);
    if (progress.kind === "watching") {
      refreshWatch = progress.watch;
      return;
    }
    refreshWatch = null;
    if (progress.kind === "finished" && current.battle) {
      const toast = refreshToast(current.notice, [current.battle.allies, current.battle.enemies], () => void refresh());
      if (toast.tone === "error") {
        lastRefreshAt = null;
      }
      toasts.show(toast);
    }
  });

  function pause(milliseconds: number): Promise<void> {
    return new Promise((resolve) => setTimeout(resolve, Math.max(milliseconds, 0)));
  }

  async function refresh() {
    if (!canRefresh(availability)) {
      return;
    }
    const startedAt = performance.now();
    refreshing = true;
    refreshWatch = battle ? { battleId: battle.id, started: false } : null;
    lastRefreshAt = startedAt;
    now = startedAt;
    try {
      await backend.refresh();
    } catch (error) {
      refreshWatch = null;
      lastRefreshAt = null;
      toasts.show({
        tone: "error",
        title: "Refresh failed",
        body: String(error),
        action: { label: "Try again", run: () => void refresh() },
      });
    } finally {
      await pause(REFRESH_MIN_SPIN_MS - (performance.now() - startedAt));
      refreshing = false;
    }
  }

  async function resetSort() {
    void app.update({ sort: null });
    await tick();
    actions?.querySelector<HTMLElement>("button:not(:disabled)")?.focus();
  }
</script>

<header class={["top-bar", { sorted: activeSort !== null }]} {@attach windowDrag}>
  <div class="match">
    {#if titled}
      <svelte:element
        this={onMonitor ? "h1" : "p"}
        class="title"
        tabindex={onMonitor ? -1 : undefined}
        {@attach onMonitor && focusViewHeading}
      >
        {#if showsMatch && battle}
          <span class="visually-hidden">Crowsnest, </span>{matchType(battle.arena.gameType, battle.arena.matchGroup)}
        {:else}
          Crowsnest
        {/if}
      </svelte:element>
      {#if lastBattle}
        <span class="tag">Last battle</span>
      {/if}
      {#if region}
        <span class="chip" title="Game server: {regionName(region)}">{regionLabel(region)} server</span>
      {/if}
    {/if}
  </div>

  {#if status}
    <p
      class={["status", { connected: status.connected }]}
      title={statusTitle}
      aria-live="polite"
      aria-atomic="true"
    >
      <span class="dot" aria-hidden="true"></span>
      <span class="label">{status.label}</span>
      <span class="detail">{status.detail}</span>
    </p>
  {/if}

  {#if snapshot && titled}
    <div class="actions" inert={app.setup !== null} bind:this={actions}>
      <UpdateNotice />
      {#if activeSort}
        <Button
          variant="ghost"
          size="sm"
          title="Sorted by {sortName(activeSort)}, {sortDirection(activeSort)}. Go back to the usual order."
          onclick={resetSort}
        >
          <Icon name="undo" />
          Reset sort
        </Button>
      {/if}
      {#if availability.cooldown > 0 && !working}
        <span class="cooldown num" aria-hidden="true">{availability.cooldown}s</span>
      {/if}
      <IconButton
        icon="refresh"
        label={refreshLabel(availability)}
        busy={availability.hasBattle && working}
        disabled={!availability.hasBattle}
        aria-disabled={availability.hasBattle && !canRefresh(availability) ? "true" : undefined}
        onclick={refresh}
      />
      <PlaceNav current={place} />
    </div>
  {/if}

  <PinButton />
  <WindowControls />
</header>

<style>
  .top-bar {
    display: flex;
    flex: none;
    align-items: center;
    gap: var(--space-4);
    height: var(--titlebar-height);
    padding-left: var(--space-5);
    border-bottom: 1px solid var(--border);
    background: var(--bg);
    user-select: none;
  }

  .match {
    display: flex;
    flex: 1;
    align-items: baseline;
    gap: var(--space-2);
    min-width: 0;
    overflow: clip;
    overflow-clip-margin: var(--space-1);
    white-space: nowrap;
  }

  .title {
    margin: 0;
    overflow: hidden;
    font-family: var(--font-display);
    font-size: var(--fs-lg);
    font-weight: var(--weight-strong);
    text-overflow: ellipsis;
  }

  .tag,
  .chip {
    flex: none;
    color: var(--text-muted);
    font-size: var(--fs-sm);
  }

  .tag::before,
  .chip::before,
  .detail::before {
    content: "·" / "";
    margin-right: var(--space-2);
    color: var(--text-faint);
  }

  .status {
    display: inline-flex;
    flex: none;
    align-items: center;
    gap: var(--space-2);
    margin: 0;
    color: var(--text-muted);
    font-size: var(--fs-sm);
    white-space: nowrap;
  }

  .label {
    color: var(--warning);
    font-weight: var(--weight-medium);
    transition: color var(--duration-base) var(--ease-out);
  }

  .connected .label {
    color: var(--text);
  }

  .dot {
    flex: none;
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--warning);
    transition: background-color var(--duration-base) var(--ease-out);
  }

  .connected .dot {
    background: var(--success);
  }

  @media (max-width: 1060px) {
    .sorted .chip {
      display: none;
    }
  }

  .cooldown {
    color: var(--text-faint);
    font-size: var(--fs-xs);
  }

  .actions {
    display: flex;
    flex: none;
    align-items: center;
    gap: var(--space-1);
  }
</style>
