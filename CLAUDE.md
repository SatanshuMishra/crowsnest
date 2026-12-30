# Crowsnest

Crowsnest is a Tauri 2 and Svelte 5 desktop app for Windows. DESIGN.md holds the design system and its tokens; read it before changing anything a player sees.

## Announcing what changed in a release

A first launch opens the Welcome and an update opens What's new, both on the onboarding card, `src/components/Onboarding.svelte`. The Welcome is three pages in `WELCOME` in `src/lib/intro.ts`, written in the present tense under the kicker Welcome aboard, then the appearance steps, then `WELCOME_COLUMNS`, which leads to the Customize columns page. `welcomePending` in the player's settings decides it, and the Welcome changes only when the owner asks.

What's new shows highlights from the releases a player has not seen, at most three cards, newest first, and its last page links to the release notes in Settings, About. The release notes list every change a player can see, so add no other changelog dialog, sheet, banner, popover or toast for that purpose. The owner approved this design as it stands, so reuse it exactly and change its look only when the owner asks.

### Add a release

1. In `src/lib/intro.ts`, append one entry to `RELEASES` whose `version` is one more than the last entry's and whose `appVersion` is the version release-please will tag. What's new shows the highlights of every release newer than the `introSeen` value in the player's settings, then saves the newest `version` when it closes. `INTRO_VERSION` follows the last entry on its own, and no Rust change is needed.
2. Give the entry one `notes` item per change a player would notice. Every change goes here, so the release notes stay whole:
   - `title`: the change's name in two or three words, sentence case, no full stop, such as Keep on top.
   - `body`: one plain sentence saying what the player can now do and where, such as The pin in the title bar keeps Crowsnest above the game, without a trip to Settings.
3. Give the entry zero to three `highlights`, one card for each thing a player would go and use, with one card per area when several changes touch it. Upkeep, such as speed, reliability, icons and new defaults, gets `notes` only, never a card. A highlight has:
   - `title`, `body`: worded like a note.
   - `points`: up to four short lines under the body, for a card that groups several changes to one area.
   - `hero`: `{ kind: "glyphs", icons: ["<icon>"] }` for one glyph tile, drawn in `src/components/ui/Icon.svelte` in its 24 by 24 stroke style. When a real piece of the interface explains the feature better, add a hero kind that renders it, as `palettes` does.
   - `wash`: teal, violet, amber or green, varied so neighbouring pages differ.
   - `link`: optional, for a feature with a page of its own: `{ label, opens }` adds a button under the text that closes the card and opens that page. Explain the feature in the card and link to it; never rebuild its controls there.
4. Set `appearanceSteps: false`. Release 1 set it so everyone met the appearance steps once; set it again only when the owner asks for everyone to see them.
5. Cover the entry in `src/lib/intro.test.ts`, then run `npm test` and `npm run check`.
6. Look at the card in a browser preview at 1280 by 760 and at the minimum window, 960 by 540, in the dark and light themes.

### The design to keep

- One modal card over a `--scrim`, at `--onboarding-width` by `--onboarding-height` with `--radius-xl` corners, rising and fading in and leaving faster than it came.
- Each page: a hero on top that fills the free height, washed with two soft radial tints that fade into the card and holding the feature's visual. Below it, left-aligned: the kicker, the title at `--fs-2xl`, and one muted line, with an optional list of up to four points under it. The kicker is Welcome aboard on Welcome pages and What's new on What's new pages, and never names a version, since one card can cover several releases.
- The footer: page dots on the left with the current one elongated; on the right, Skip on the first page or Back after it, then a primary Continue that reads Done on the last page.
- Never show the app icon or logo in the card.
- A first launch gets the Welcome and an update gets What's new, never both.
- The card opens only on the monitor between battles, closes unseen if a battle starts, and returns at the next quiet moment.
- The appearance steps follow the first three Welcome pages, and follow the What's new pages only when a release asks for them, in the same card, which widens to `--onboarding-wide-width`. They keep their own two-column layout, options on the left and the full player-table preview on the right; do not fold them into the hero layout.
