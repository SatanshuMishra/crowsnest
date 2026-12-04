<script lang="ts">
  import type { Attachment } from "svelte/attachments";
  import {
    cardTop,
    conditionSentence,
    impactHeading,
    learnedStatus,
    pointsLabel,
    spokenEffect,
    visibleLines,
    type VerticalSpan,
  } from "../../lib/captain";
  import type { SkillImpact, SkillSlot } from "../../lib/types";

  interface Props {
    id: string;
    skill: SkillSlot;
    learned: boolean;
    impact: SkillImpact | null;
    anchor: HTMLElement;
    pinned: boolean;
  }

  let { id, skill, learned, impact, anchor, pinned }: Props = $props();

  const CARD_GAP = 8;

  const lines = $derived(visibleLines(impact));
  const condition = $derived(impact?.condition ? conditionSentence(impact.condition) : null);

  function scrollingAncestor(node: HTMLElement | null): HTMLElement | null {
    if (!node) {
      return null;
    }
    return /auto|scroll/.test(getComputedStyle(node).overflowY) ? node : scrollingAncestor(node.parentElement);
  }

  function visibleArea(node: HTMLElement): VerticalSpan {
    return scrollingAncestor(node.parentElement)?.getBoundingClientRect() ?? { top: 0, bottom: window.innerHeight };
  }

  function placedBy(tile: HTMLElement): Attachment<HTMLElement> {
    return (node) => {
      const place = () => {
        const origin = (node.offsetParent ?? document.body).getBoundingClientRect();
        const top = cardTop(tile.getBoundingClientRect(), visibleArea(node), node.offsetHeight, CARD_GAP);
        node.style.top = `${top - origin.top}px`;
      };
      const observer = new ResizeObserver(place);
      observer.observe(node);
      observer.observe(tile);
      place();
      return () => observer.disconnect();
    };
  }
</script>

<div class="card" class:pinned {id} role="tooltip" {@attach placedBy(anchor)}>
  <div class="head">
    <p class="name">{skill.name}</p>
    <span class="cost num">{pointsLabel(skill.cost)}</span>
  </div>
  <p class="status">{learnedStatus(learned)}</p>
  {#if skill.description}
    <p class="perks">{skill.description}</p>
  {/if}
  {#if condition}
    <p class="condition">{condition}</p>
  {/if}
  {#if lines.length > 0}
    <div class="impact">
      <p class="impact-title">{impactHeading(learned)}</p>
      <dl>
        {#each lines as line, index (index)}
          {@const spoken = spokenEffect(line.effect)}
          <dt>{line.label}</dt>
          <dd class="num">
            <s class="before">{line.before}</s><span class="visually-hidden"> to </span><span
              class:better={line.effect === "better"}
              class:worse={line.effect === "worse"}>{line.after}</span
            >{#if spoken}<span class="visually-hidden">{spoken}</span>{/if}
          </dd>
        {/each}
      </dl>
    </div>
  {/if}
</div>

<style>
  .card {
    position: absolute;
    z-index: 1;
    right: 0;
    left: 0;
    padding: var(--space-4);
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-lg);
    background: var(--surface-raised);
    box-shadow: var(--shadow-pop);
    pointer-events: none;
    animation: card-in var(--duration-fast) var(--ease-out);
  }

  .card.pinned {
    pointer-events: auto;
  }

  @keyframes card-in {
    from {
      opacity: 0;
      translate: 0 var(--space-1);
    }
  }

  p {
    margin: 0;
  }

  .head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: var(--space-3);
  }

  .name {
    font-size: var(--fs-md);
    font-weight: var(--weight-strong);
  }

  .cost {
    flex: none;
    color: var(--text-muted);
    font-size: var(--fs-sm);
  }

  .status {
    margin-top: var(--space-1);
    color: var(--text-muted);
    font-size: var(--fs-sm);
  }

  .perks {
    margin-top: var(--space-3);
    font-size: var(--fs-sm);
    white-space: pre-line;
  }

  .condition {
    margin-top: var(--space-2);
    color: var(--text-muted);
    font-size: var(--fs-sm);
  }

  .impact {
    margin-top: var(--space-3);
    padding-top: var(--space-3);
    border-top: 1px solid var(--border);
  }

  .impact-title {
    margin-bottom: var(--space-2);
    color: var(--text-faint);
    font-size: var(--fs-xs);
  }

  dl {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: var(--space-1) var(--space-3);
    margin: 0;
    font-size: var(--fs-sm);
  }

  dt {
    color: var(--text-muted);
  }

  dd {
    margin: 0;
    text-align: right;
    white-space: nowrap;
  }

  .before {
    margin-right: var(--space-2);
    color: var(--text-faint);
  }

  .better {
    color: var(--tier-good);
  }

  .worse {
    color: var(--tier-bad);
  }

  @media (prefers-reduced-motion: reduce) {
    .card {
      animation: none;
    }
  }
</style>
