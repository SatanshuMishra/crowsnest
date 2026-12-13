<script lang="ts">
  import { releaseNotes } from "../../lib/intro";

  const id = $props.id();
  const versions = releaseNotes();
</script>

<section class="release-notes" aria-labelledby="{id}-title">
  <h3 id="{id}-title" tabindex="-1">Release notes</h3>
  <ul class="versions">
    {#each versions as release (release.appVersion)}
      <li class="version">
        <h4 class="num">Version {release.appVersion}</h4>
        <ul class="notes">
          {#each release.notes as note (note)}
            <li class="note">
              <span class="title">{note.title}</span>
              <span class="body">{note.body}</span>
            </li>
          {/each}
        </ul>
      </li>
    {/each}
  </ul>
</section>

<style>
  .release-notes {
    display: grid;
    gap: var(--space-3);
    padding-top: var(--space-4);
    border-top: 1px solid var(--border);
  }

  h3 {
    margin: 0;
    color: var(--text-muted);
    font-size: var(--fs-sm);
    font-weight: var(--weight-medium);
  }

  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .versions {
    display: grid;
    gap: var(--space-4);
  }

  .version {
    display: grid;
    gap: var(--space-3);
  }

  .version + .version {
    padding-top: var(--space-4);
    border-top: 1px solid var(--border);
  }

  h4 {
    margin: 0;
    font-family: var(--font-display);
    font-size: var(--fs-lg);
    font-weight: var(--weight-strong);
  }

  .notes {
    display: grid;
    gap: var(--space-3);
  }

  .note {
    display: grid;
    gap: 2px;
    max-width: var(--measure);
  }

  .title {
    font-size: var(--fs-md);
    font-weight: var(--weight-medium);
  }

  .body {
    color: var(--text-muted);
    font-size: var(--fs-sm);
  }
</style>
