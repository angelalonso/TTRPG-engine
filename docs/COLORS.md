# Colour palette

There are two layers of colour configuration:

1. **Dataset theme colours** in `gtr2career/colors.csv`. These become CSS
   variables such as `--primary-accent` and `--link-text` at runtime.
2. **Interaction colours** in `public/plugin.css` under `:root`. These control
   hover states and other behaviours that are not part of the dataset theme.

Changing a token in one of those two places updates every use of that token.

## Interaction palette

Defined in `public/plugin.css`:

| Token | Value | Used by |
|---|---:|---|
| `--interaction-hover-background` | `#FFDAA2` | Startup screen choice hover/focus, ordinary Load-screen button hover, and in-game button hover. |
| `--interaction-hover-text` | `#A85A00` | Text on the same hover surfaces. This is also the Market car-name hover colour. |
| `--interaction-hover-danger-background` | `#FFAEBB` | Startup screen **Quit**, Load-screen accent button, in-game primary/danger/error/warning/exit hover, and every `.danger-ghost` button. |
| `--interaction-hover-danger-text` | `#A00018` | Text on those danger hover surfaces. |
| `--market-item-name-hover` | `var(--interaction-hover-text)` | Available Market item names when their button is hovered. |
| `--market-item-name-unavailable-hover` | `var(--interaction-hover-danger-text)` | Unavailable Market item names when their button is hovered. |
| `--danger-ghost-text` | `var(--danger-action, var(--primary-accent))` | Text colour for `.danger-ghost` buttons at rest. |
| `--blue-light` | `#CDFAFF` | Blue interaction light colour and `.blue-ghost` hover background. |
| `--blue-dark` | `#2A9D90` | Blue interaction dark colour and `.blue-ghost` text. |
| `--blue-hover-background` | `var(--blue-light)` | `.blue-ghost` hover/focus background. |
| `--blue-hover-text` | `var(--blue-dark)` | `.blue-ghost` hover/focus text. |
| `--blue-ghost-text` | `var(--blue-dark)` | `.blue-ghost` text at rest. |

The Market item name at rest uses the dataset token `--link-text`.

Buttons that cancel or quit use the `danger-ghost` class. At rest the button
has a transparent background and transparent border, with `--danger-ghost-text`
text. On hover/focus it uses the danger interaction background and text tokens.
This applies to Cancel, Quit Game, Quit job, and the cancel branch of
delete/overwrite confirmations, and can be reused on any other danger-adjacent
button.

The reusable `blue-ghost` class follows the same pattern with the blue palette:
transparent background and border with `--blue-ghost-text` at rest, then the
`--blue-hover-background` and `--blue-hover-text` colours on hover/focus.

## Dataset theme tokens

The active dataset supplies these through `gtr2career/colors.csv`. The app maps
each `element_id` to `--element-id` on `document.documentElement`.

| Theme token | Current value | Main use |
|---|---:|---|
| `--app-background` | `#1D3A50` gradient start | Application background |
| `--app-background-gradient` | `#1D3A50` → `#3A2D52` | Outer application background |
| `--surface-background` | `#111316` | Cards, dialogs, tables |
| `--primary-text` | `#F3F4F5` | Main text |
| `--secondary-text` | `#D4D7DA` | Secondary labels |
| `--muted-text` | `#8B9298` | Muted/helper text |
| `--surface-border` | `#3B4045` | Card and table borders |
| `--control-border` | `#737B82` | Inputs and control borders |
| `--control-background` | `#313439` | Inputs and control surfaces |
| `--primary-accent` | `#B84A4A` | Primary actions and active tabs |
| `--primary-accent-border` | `#C5A87B` | Primary-action borders and accents |
| `--link-text` | `#EACA6F` | Market item names and other links |
| `--white-text` | `#FFFFFF` | Text on primary/danger surfaces |
| `--danger-text` | `#FF777C` | Danger and unavailable states |
| `--warning-text` | `#FBBF24` | Warnings |
| `--error-background` | `#3A1518` | Error banners |
| `--error-border` | `#D45050` | Error borders |
| `--error-light-text` | `#FEE2E2` | Error text |
| `--modal-overlay` | `rgba(2,6,23,72%)` | Modal backdrop |
| `--modal-overlay-dark` | `rgba(2,6,23,45%)` | Dark modal shadow |

## Component-local colours

A few self-contained components still define their own palette because they
embed HTML/CSS for plugin-style surfaces. The main examples are:

- `src/components/DetailModal.tsx` — `--gtr-*` catalogue-page tokens;
- `src/components/SponsorNegotiationModal.tsx` — sponsor-specific status colours;
- `src/components/ResultPromptModal.tsx` — result-status colours;
- `src/components/RequirementsTable.tsx` — requirement-check colours.

These are intentionally local to those surfaces. Move them into
`public/plugin.css` or `colors.csv` if they should become globally themeable.
