<script lang="ts">
  import { untrack } from "svelte";
  import {
    copyPageImage,
    copyPlansImage,
    MAX_SHEET_PAGES,
    planPages,
    savePageImage,
    savePlansZip,
    TOO_MANY_PAGES_MESSAGE,
  } from "../../lib/chart/image";
  import { overlays } from "../../lib/chart/overlays.svelte";
  import { importPayload, readShareCodes, ShareCodeError, shareCodes } from "../../lib/chart/share";
  import { chart } from "../../lib/chart/store.svelte";
  import { toasts } from "../../lib/toast.svelte";
  import Button from "../ui/Button.svelte";
  import ChartDialog from "./ChartDialog.svelte";
  import ChartIcon from "./ChartIcon.svelte";

  type Busy = "copy-image" | "save-image" | "copy-pictures" | "save-pictures" | "copy-code" | "open-code" | null;

  const id = $props.id();
  const OPEN_FAILED = "That code could not be opened. Copy it again from the sender.";

  let ink = $state(true);
  let code = $state<string | null>(null);
  let codeFailed = $state(false);
  let pasted = $state("");
  let importError = $state<string | null>(null);
  let busy = $state<Busy>(null);

  const open = $derived(overlays.sheet === "share" || overlays.sheet === "open");
  const opening = $derived(overlays.sheet === "open");
  const plan = $derived(chart.plan);
  const exporting = $derived(overlays.exportPlanIds.filter((planId) => chart.library.plans[planId] !== undefined));
  const several = $derived(overlays.exportPlanIds.length > 0);
  const exportedPages = $derived(several ? planPages(chart.library, exporting).length : 0);
  const tooManyToCopy = $derived(exportedPages > MAX_SHEET_PAGES);
  const showOpen = $derived(opening || (!several && !plan));
  const drawingPictures = $derived(busy === "copy-pictures" || busy === "save-pictures");
  const planCount = (count: number): string => `${count} ${count === 1 ? "plan" : "plans"}`;
  const pageCount = (count: number): string => `${count} ${count === 1 ? "page" : "pages"}`;
  const reason = (error: unknown): string => (error instanceof Error && error.message ? error.message : String(error));

  $effect(() => {
    if (!open) return;
    untrack(() => {
      ink = true;
      pasted = "";
      importError = null;
    });
  });

  $effect(() => {
    if (!open || opening || (several ? exporting.length === 0 : !plan)) return;
    const library = chart.library;
    const planIds = several ? exporting : plan ? [plan.id] : [];
    const withInk = ink;
    let stale = false;
    code = null;
    codeFailed = false;
    const making = shareCodes(library, planIds, { ink: withInk });
    making.then(
      (made) => {
        if (!stale) code = made;
      },
      () => {
        if (!stale) codeFailed = true;
      },
    );
    return () => {
      stale = true;
    };
  });

  function close(): void {
    overlays.sheet = null;
    overlays.exportPlanIds = [];
  }

  async function run(kind: Exclude<Busy, null>, work: () => Promise<void>): Promise<void> {
    if (busy) return;
    busy = kind;
    try {
      await work();
    } finally {
      busy = null;
    }
  }

  function failed(error: unknown, retry: () => void): void {
    toasts.show({ tone: "error", title: "That did not work", body: reason(error), action: { label: "Try again", run: retry } });
  }

  function copyImage(): void {
    void run("copy-image", async () => {
      try {
        await copyPageImage({ includeInk: ink });
        toasts.show({ title: "Image copied", body: "Paste it into Discord or any chat." });
      } catch (error) {
        failed(error, copyImage);
      }
    });
  }

  function saveImage(): void {
    void run("save-image", async () => {
      try {
        if (await savePageImage({ includeInk: ink })) toasts.show({ title: "Image saved", body: "" });
      } catch (error) {
        failed(error, saveImage);
      }
    });
  }

  function copyPictures(planIds: readonly string[]): void {
    void run("copy-pictures", async () => {
      try {
        const count = await copyPlansImage(planIds, { includeInk: ink });
        toasts.show({
          title: "Picture copied",
          body: `${pageCount(count)} from ${planCount(planIds.length)} in one picture. Paste it into Discord or any chat.`,
        });
      } catch (error) {
        failed(error, () => copyPictures(planIds));
      }
    });
  }

  function savePictures(planIds: readonly string[]): void {
    void run("save-pictures", async () => {
      try {
        const count = await savePlansZip(planIds, { includeInk: ink });
        if (count !== null) {
          toasts.show({ title: "Pictures saved", body: `A ZIP with a PNG for each of the ${pageCount(count)}.` });
        }
      } catch (error) {
        failed(error, () => savePictures(planIds));
      }
    });
  }

  function copyCode(): void {
    const text = code;
    if (!text) return;
    void run("copy-code", async () => {
      try {
        await navigator.clipboard.writeText(text);
        toasts.show(
          several
            ? { title: "Codes copied", body: `Send them to your team. They hold ${planCount(exporting.length)}, every page of each.` }
            : { title: "Code copied", body: "Send it to your team. It holds every page." },
        );
      } catch (error) {
        failed(error, copyCode);
      }
    });
  }

  function openCode(): void {
    void run("open-code", async () => {
      importError = null;
      try {
        const payloads = await readShareCodes(pasted);
        [...payloads].reverse().forEach((payload) => importPayload(payload));
        close();
        const first = payloads[0];
        toasts.show(
          payloads.length === 1 && first
            ? {
                title: `${first.plan.name || "Imported plan"} opened`,
                body: `${pageCount(first.pages.length)}, added to the top of the group.`,
              }
            : { title: `${planCount(payloads.length)} opened`, body: "Added to the top of the group, in the order of the codes." },
        );
      } catch (error) {
        importError = error instanceof ShareCodeError ? error.message : OPEN_FAILED;
      }
    });
  }
</script>

{#if open}
  <ChartDialog
    title={opening ? "Open a plan" : several ? `Export ${planCount(exporting.length)}` : plan ? `Share ${plan.name}` : "Open a plan"}
    width="34rem"
    locked={drawingPictures}
    onclose={close}
  >
    <div class="body">
      {#if !opening && several}
        <section aria-labelledby="{id}-pictures">
          <h3 id="{id}-pictures">Every page as pictures</h3>
          <p class="muted">
            {pageCount(exportedPages)} across {planCount(exporting.length)}. Save a ZIP with a 1600 pixel PNG of each page,
            or copy them all as one picture for Discord or a clan chat.
          </p>
          {#if tooManyToCopy}
            <p class="muted">{TOO_MANY_PAGES_MESSAGE}</p>
          {/if}
          <div class="actions">
            <Button
              size="sm"
              busy={busy === "copy-pictures"}
              disabled={exportedPages === 0 || tooManyToCopy}
              onclick={() => copyPictures(exporting)}
            >
              <ChartIcon name="image" size={16} />Copy picture
            </Button>
            <Button size="sm" busy={busy === "save-pictures"} disabled={exportedPages === 0} onclick={() => savePictures(exporting)}>
              <ChartIcon name="download" size={16} />Save ZIP
            </Button>
            <label class="check"><input type="checkbox" bind:checked={ink} /> Include ink</label>
          </div>
        </section>
        <section aria-labelledby="{id}-codes">
          <h3 id="{id}-codes">{planCount(exporting.length)} as codes</h3>
          <p class="muted">One code per line. Paste them all into Open a plan, in Crowsnest 1.9.0 or later, to get every plan back.</p>
          <textarea
            class="code"
            readonly
            rows="4"
            aria-label="Plan codes"
            value={exporting.length === 0
              ? "Those plans no longer exist."
              : (code ?? (codeFailed ? "The codes could not be made." : "Making the codes…"))}
          ></textarea>
          <div class="actions">
            <Button size="sm" busy={busy === "copy-code"} disabled={!code} onclick={copyCode}>
              <ChartIcon name="copy" size={16} />Copy codes
            </Button>
            {#if code}
              <span class="muted num">{code.length.toLocaleString()} characters</span>
            {/if}
          </div>
        </section>
      {:else if !opening && plan}
        <section aria-labelledby="{id}-image">
          <h3 id="{id}-image">This page as an image</h3>
          <p class="muted">A 1600 pixel picture of the map with the plan, for Discord or a clan chat.</p>
          <div class="actions">
            <Button size="sm" busy={busy === "copy-image"} onclick={copyImage}>
              <ChartIcon name="image" size={16} />Copy image
            </Button>
            <Button size="sm" busy={busy === "save-image"} onclick={saveImage}>
              <ChartIcon name="download" size={16} />Save PNG
            </Button>
            <label class="check"><input type="checkbox" bind:checked={ink} /> Include ink</label>
          </div>
        </section>
        <section aria-labelledby="{id}-code">
          <h3 id="{id}-code">The whole plan as a code</h3>
          <p class="muted">Anyone with Crowsnest can paste this code to get every page of the plan.</p>
          <textarea
            class="code"
            readonly
            rows="3"
            aria-label="Plan code"
            value={code ?? (codeFailed ? "The code could not be made." : "Making the code…")}
          ></textarea>
          <div class="actions">
            <Button size="sm" busy={busy === "copy-code"} disabled={!code} onclick={copyCode}>
              <ChartIcon name="copy" size={16} />Copy code
            </Button>
            {#if code}
              <span class="muted num">{code.length.toLocaleString()} characters</span>
            {/if}
          </div>
        </section>
      {/if}
      {#if showOpen}
        <section aria-labelledby="{id}-open">
          <h3 id="{id}-open">Open a plan from a code</h3>
          <textarea
            class="code"
            rows="2"
            bind:value={pasted}
            placeholder="Paste one or more codes that start with CRN1."
            aria-label="Plan code to open"
            aria-invalid={importError !== null}
            aria-describedby={importError ? `${id}-error` : undefined}
          ></textarea>
          {#if importError}
            <p class="inline-error" id="{id}-error" role="alert">
              <ChartIcon name="attention" size={14} />{importError}
            </p>
          {/if}
          <div class="actions">
            <Button variant="primary" size="sm" busy={busy === "open-code"} onclick={openCode}>
              Open plan
            </Button>
          </div>
        </section>
      {/if}
    </div>
  </ChartDialog>
{/if}

<style>
  .body {
    overflow-y: auto;
  }

  section {
    display: grid;
    gap: var(--space-2);
    padding: var(--space-4) var(--space-5);
    border-bottom: 1px solid var(--border);
  }

  section:last-child {
    border-bottom: 0;
  }

  h3 {
    margin: 0;
    font-size: var(--fs-md);
    font-weight: var(--weight-strong);
  }

  p {
    margin: 0;
    font-size: var(--fs-sm);
  }

  .muted {
    color: var(--text-muted);
    font-size: var(--fs-sm);
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
  }

  .check {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    min-height: var(--target-min);
    margin-left: auto;
    font-size: var(--fs-sm);
    cursor: pointer;
  }

  .check input {
    margin: 0;
    accent-color: var(--accent);
  }

  .code {
    width: 100%;
    padding: var(--space-2);
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-md);
    background: var(--bg);
    font-family: var(--font-mono);
    font-size: var(--fs-xs);
    line-height: 1.4;
    resize: none;
    word-break: break-all;
  }

  .code[aria-invalid="true"] {
    border-color: var(--danger);
  }

  .inline-error {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    color: var(--danger);
  }
</style>
