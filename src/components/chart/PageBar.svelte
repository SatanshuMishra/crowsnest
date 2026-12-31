<script lang="ts">
  import { tick } from "svelte";
  import type { Attachment } from "svelte/attachments";
  import {
    clearPage,
    deletePage,
    movePage,
    newPage,
    showPage,
    updatePage,
    type NewPageKind,
  } from "../../lib/chart/actions";
  import { steppedIndex } from "../../lib/chart/roving";
  import { isClock, pointRect, type Rect } from "../../lib/chart/panels";
  import { chart } from "../../lib/chart/store.svelte";
  import type { ChartIconName } from "../../lib/chart/ui-types";
  import MenuButton, { type MenuEntry } from "./MenuButton.svelte";
  import MenuPopover from "./MenuPopover.svelte";

  interface AddChoice {
    kind: NewPageKind;
    label: string;
    icon: ChartIconName;
    hint?: string;
  }

  const PAGE_NAME_LIMIT = 40;
  const CLOCK_LIMIT = 5;

  const ADD_CHOICES: readonly AddChoice[] = [
    { kind: "next", label: "Next phase, ships where they are", icon: "pages", hint: "Ctrl+Enter" },
    { kind: "copy", label: "Duplicate this page", icon: "copy" },
    { kind: "copy-ink", label: "Duplicate with ink", icon: "ink" },
    { kind: "blank", label: "Blank page", icon: "page" },
  ];
  const ADD_ENTRIES: readonly MenuEntry[] = ADD_CHOICES.map((choice) => ({
    kind: "action",
    id: choice.kind,
    label: choice.label,
    icon: choice.icon,
    hint: choice.hint,
  }));

  const plan = $derived(chart.plan);
  const pages = $derived(
    (plan?.pageIds ?? []).flatMap((id) => {
      const page = chart.library.pages[id];
      return page ? [page] : [];
    }),
  );
  const activeId = $derived(chart.ui.pageId);
  const activeIndex = $derived(pages.findIndex((page) => page.id === activeId));

  let strip: HTMLDivElement | undefined = $state();
  let nameInput: HTMLInputElement | undefined = $state();
  let clockInput: HTMLInputElement | undefined = $state();
  let overflowStart = $state(false);
  let overflowEnd = $state(false);
  let editing = $state<string | null>(null);
  let dragging: string | null = null;
  let menu = $state.raw<{ pageId: string; anchor: Rect; home: HTMLElement } | null>(null);

  const pageEntries = $derived<MenuEntry[]>([
    { kind: "action", id: "rename", label: "Rename and set clock", icon: "rename" },
    { kind: "action", id: "copy", label: "Duplicate without ink", icon: "copy" },
    { kind: "action", id: "copy-ink", label: "Duplicate with ink", icon: "ink" },
    { kind: "action", id: "left", label: "Move earlier", icon: "back", disabled: activeIndex <= 0 },
    { kind: "action", id: "right", label: "Move later", icon: "chevron", disabled: activeIndex >= pages.length - 1 },
    { kind: "separator" },
    { kind: "action", id: "clear-plan", label: "Clear the plan, keep ink", icon: "eraser" },
    { kind: "action", id: "clear-ink", label: "Clear ink", icon: "ink" },
    { kind: "action", id: "clear-all", label: "Clear everything", icon: "trash" },
    {
      kind: "action",
      id: "delete",
      label: pages.length > 1 ? "Delete page" : "Delete page, clears the only page",
      icon: "close",
      danger: true,
    },
  ]);

  function measure() {
    if (!strip) return;
    overflowStart = strip.scrollLeft > 1;
    overflowEnd = strip.scrollLeft + strip.clientWidth < strip.scrollWidth - 1;
  }

  const watched: Attachment<HTMLDivElement> = (node) => {
    const observer = new ResizeObserver(measure);
    observer.observe(node);
    return () => observer.disconnect();
  };

  $effect(() => {
    const node = strip;
    const id = activeId;
    if (!node || !id || pages.length === 0) return;
    const tab = node.querySelector<HTMLElement>(`[data-page="${id}"]`);
    if (tab) {
      const left = tab.offsetLeft - node.offsetLeft;
      const right = left + tab.offsetWidth;
      if (left < node.scrollLeft) node.scrollLeft = left;
      else if (right > node.scrollLeft + node.clientWidth) node.scrollLeft = right - node.clientWidth;
    }
    measure();
  });

  async function focusTab(id: string) {
    await tick();
    strip?.querySelector<HTMLElement>(`[data-page="${id}"] [role=tab]`)?.focus();
  }

  function tabKeys(event: KeyboardEvent) {
    const target = event.target;
    if (!(target instanceof HTMLElement) || target.getAttribute("role") !== "tab") return;
    if (event.key === "F2" && activeId) {
      event.preventDefault();
      event.stopPropagation();
      editing = activeId;
      return;
    }
    const next = steppedIndex(event.key, Math.max(0, activeIndex), pages.length, "horizontal");
    const page = next === null ? undefined : pages[next];
    if (!page) return;
    event.preventDefault();
    event.stopPropagation();
    showPage(page.id);
    void focusTab(page.id);
  }

  function pickPage(choice: string) {
    const pageId = activeId;
    if (!pageId) return;
    if (choice === "rename") editing = pageId;
    if (choice === "copy" || choice === "copy-ink") newPage(choice);
    if (choice === "left") movePage(pageId, -1);
    if (choice === "right") movePage(pageId, 1);
    if (choice === "clear-plan") clearPage("plan");
    if (choice === "clear-ink") clearPage("ink");
    if (choice === "clear-all") clearPage("all");
    if (choice === "delete") deletePage(pageId);
  }

  const isMenuKey = (event: KeyboardEvent): boolean =>
    event.key === "ContextMenu" || (event.key === "F10" && event.shiftKey);

  function openPageMenu(pageId: string, home: HTMLElement, anchor: Rect) {
    showPage(pageId);
    menu = { pageId, anchor, home };
  }

  function pageContext(event: MouseEvent & { currentTarget: EventTarget & HTMLElement }, pageId: string) {
    event.preventDefault();
    openPageMenu(pageId, event.currentTarget, pointRect(event.clientX, event.clientY));
  }

  function pageMenuKeys(event: KeyboardEvent & { currentTarget: EventTarget & HTMLElement }, pageId: string) {
    if (!isMenuKey(event)) return;
    event.preventDefault();
    event.stopPropagation();
    openPageMenu(pageId, event.currentTarget, event.currentTarget.getBoundingClientRect());
  }

  function closeMenu(returnFocus: boolean) {
    const home = menu?.home;
    menu = null;
    if (returnFocus) home?.focus();
  }

  function addPage(choice: string) {
    const picked = ADD_CHOICES.find((entry) => entry.kind === choice);
    if (picked) newPage(picked.kind);
  }

  const focusSelect: Attachment<HTMLInputElement> = (input) => {
    input.focus();
    input.select();
  };

  function finishEdit(commit: boolean, refocus: boolean) {
    const id = editing;
    const page = id ? chart.library.pages[id] : undefined;
    if (!id || !page) return;
    const name = nameInput?.value.trim() || page.name;
    const typed = clockInput?.value.trim() ?? page.clock;
    const clock = isClock(typed) ? typed : page.clock;
    editing = null;
    if (commit && (name !== page.name || clock !== page.clock)) updatePage(id, { name, clock });
    if (refocus) void focusTab(id);
  }

  function editKeys(event: KeyboardEvent) {
    event.stopPropagation();
    if (event.key !== "Enter" && event.key !== "Escape") return;
    event.preventDefault();
    finishEdit(event.key === "Enter", true);
  }

  function editFocusOut(event: FocusEvent & { currentTarget: EventTarget & HTMLDivElement }) {
    const next = event.relatedTarget;
    if (next instanceof Node && event.currentTarget.contains(next)) return;
    finishEdit(true, false);
  }

  function dragStart(event: DragEvent, id: string) {
    dragging = id;
    event.dataTransfer?.setData("text/plain", id);
    if (event.dataTransfer) event.dataTransfer.effectAllowed = "move";
  }

  function dragOver(event: DragEvent) {
    if (dragging) event.preventDefault();
  }

  function drop(event: DragEvent, targetId: string) {
    const from = dragging;
    dragging = null;
    if (!from || from === targetId || !plan) return;
    event.preventDefault();
    movePage(from, plan.pageIds.indexOf(targetId) - plan.pageIds.indexOf(from));
  }
</script>

<div class="pagebar">
  {#if plan}
    <div
      class="page-tabs"
      role="tablist"
      aria-label="Pages"
      tabindex="-1"
      data-overflow-start={overflowStart}
      data-overflow-end={overflowEnd}
      bind:this={strip}
      {@attach watched}
      onscroll={measure}
      onkeydown={tabKeys}
    >
      {#each pages as page, index (page.id)}
        {const active = $derived(page.id === activeId)}
        {#if editing === page.id}
          <div class="page-tab editing" data-page={page.id} role="presentation" onfocusout={editFocusOut}>
            <input
              class="inline-input page-name-input"
              value={page.name}
              aria-label="Page name"
              maxlength={PAGE_NAME_LIMIT}
              spellcheck="false"
              bind:this={nameInput}
              {@attach focusSelect}
              onkeydown={editKeys}
            />
            <input
              class="inline-input page-clock-input num"
              value={page.clock}
              aria-label="Battle clock, minutes and seconds left"
              maxlength={CLOCK_LIMIT}
              inputmode="numeric"
              bind:this={clockInput}
              onkeydown={editKeys}
            />
          </div>
        {:else}
          <div
            class="page-tab"
            class:active
            data-page={page.id}
            role="presentation"
            draggable={menu?.pageId !== page.id}
            ondragstart={(event) => dragStart(event, page.id)}
            ondragover={dragOver}
            ondrop={(event) => drop(event, page.id)}
            ondragend={() => (dragging = null)}
          >
            <button
              type="button"
              role="tab"
              aria-selected={active}
              tabindex={active ? 0 : -1}
              title="Double-click or press F2 to rename, right-click for page options"
              aria-haspopup="menu"
              aria-keyshortcuts="Shift+F10"
              onclick={() => showPage(page.id)}
              ondblclick={() => (editing = page.id)}
              oncontextmenu={(event) => pageContext(event, page.id)}
              onkeydown={(event) => pageMenuKeys(event, page.id)}
            >
              <span class="page-text">
                <span class="page-index num">{index + 1}</span>
                <span class="page-name">{page.name}</span>
                <span class="page-clock num">{page.clock}</span>
              </span>
              {#if page.ink.length}
                <span class="ink-dot" aria-hidden="true"></span>
                <span class="visually-hidden">, has ink</span>
              {/if}
            </button>
          </div>
        {/if}
      {/each}
    </div>
    {#if menu}
      <MenuPopover
        label="Page options"
        entries={pageEntries}
        anchor={menu.anchor}
        placement="above"
        onpick={pickPage}
        onclose={closeMenu}
      />
    {/if}
    <MenuButton icon="plus" label="Add a page" placement="above" entries={ADD_ENTRIES} onpick={addPage} />
    <span class="pagebar-note">
      {pages.length > 1 ? "Page Up and Page Down step through phases" : "Add a page for each phase of the battle"}
    </span>
  {/if}
</div>

<style>
  .pagebar {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    height: var(--pagebar-height);
    padding: 0 var(--space-3);
    border-top: 1px solid var(--border);
    background: var(--bg);
    container-type: inline-size;
  }

  .page-tabs {
    display: flex;
    min-width: 0;
    overflow-x: auto;
    scrollbar-width: none;
  }

  .page-tabs[data-overflow-end="true"] {
    mask-image: linear-gradient(to right, #000 calc(100% - 32px), transparent);
  }

  .page-tabs[data-overflow-start="true"] {
    mask-image: linear-gradient(to right, transparent, #000 32px);
  }

  .page-tabs[data-overflow-start="true"][data-overflow-end="true"] {
    mask-image: linear-gradient(to right, transparent, #000 32px, #000 calc(100% - 32px), transparent);
  }

  .page-tab {
    position: relative;
    display: flex;
    flex: none;
    align-items: center;
  }

  [role="tab"] {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    height: var(--pagebar-height);
    padding: 0 var(--space-3);
    border: 0;
    background: none;
    color: var(--text-muted);
    font-size: var(--fs-sm);
    white-space: nowrap;
    cursor: pointer;
  }

  [role="tab"]:hover {
    color: var(--text);
  }

  [role="tab"]:focus-visible {
    outline-offset: -2px;
  }

  [role="tab"][aria-selected="true"] {
    box-shadow: inset 0 2px 0 var(--text);
    color: var(--text);
    font-weight: var(--weight-strong);
  }

  .page-text {
    display: inline-flex;
    align-items: baseline;
    gap: var(--space-2);
  }

  .page-index,
  .page-clock {
    color: var(--text-faint);
    font-weight: var(--weight-regular);
  }

  .page-clock {
    font-size: var(--fs-xs);
  }

  .ink-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--laser);
  }

  .editing {
    gap: var(--space-1);
    padding: 0 var(--space-1);
  }

  .inline-input {
    min-height: 28px;
    padding: 0 var(--space-2);
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-sm);
    background: var(--bg);
    color: var(--text);
    font-size: var(--fs-sm);
  }

  .inline-input:focus {
    border-color: transparent;
    outline: 2px solid var(--focus);
    outline-offset: -1px;
  }

  .page-name-input {
    width: 9rem;
  }

  .page-clock-input {
    width: 4rem;
  }

  .pagebar-note {
    margin-left: auto;
    color: var(--text-faint);
    font-size: var(--fs-xs);
    white-space: nowrap;
  }

  @container (max-width: 860px) {
    .pagebar-note {
      display: none;
    }
  }
</style>
