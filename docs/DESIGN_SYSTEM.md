# Design System

Original dark-first Windows 11 monitoring UI. Source: `apps/desktop/src/styles/index.css` (tokens) and `apps/desktop/src/components/ui/` (components). Live gallery (dev builds only): run `npm run dev` in `apps/desktop` and open `http://localhost:5173/#/dev/ui`.

## Principles
- **Calm, information-dense.** Neutral surfaces; accent color only for data series, primary actions and focus. Most numbers stay in the foreground color.
- **Honest data.** Evidence-aware labels (`Measured`, `Estimated`, `Inferred`, `Not measured`); never show 0 when something was not measured.
- **Status is never color-only.** Every status has text (and a dot shape); charts have a one-line text summary.
- **Semantic tokens only.** Components use `bg-surface`, `text-fg-2`, `text-warning`… never raw hex.

## Tokens
| Token | Dark | Light | Use |
|---|---|---|---|
| `bg` | #090B0F | #F4F6F9 | window background |
| `surface` | #11151B | #FFFFFF | cards, sidebar |
| `elevated` | #181E26 | #F8FAFC | hover, popovers, selected |
| `border` | #252D38 | #DDE3EA | dividers, outlines |
| `fg` | #F2F5F9 | #0F1722 | primary text |
| `fg-2` | #A8B2C1 | #3F4B5B | secondary text |
| `fg-3` | **#7C8796** | #66717F | muted text, axis labels |
| `primary` | #6EA8FE | #2E6CD2 | download series, primary action, focus ring |
| `secondary` | #8B9FFF | #5563D9 | upload series |
| `success` / `warning` / `danger` | #56D6A0 / #F5C26B / #FF6B7A | #117F54 / #9C6300 / #C9283C | status only |

**Contrast (WCAG 2.1, computed 2026-12-17):** every text token is ≥ 4.5:1 on `bg`, `surface` and `elevated` in both themes. Two deviations from the spec palette were required:
- Dark `fg-3`: spec #697586 measured **3.91:1** on `surface` (fails AA for the 11–12 px text it is used for) → #7C8796.
- Light primary/secondary/success/warning were darkened slightly (were 4.0–4.4:1 on `bg`).

Spacing: `--gap` and `--card-pad` (1rem / 1rem comfortable; 0.625rem / 0.75rem compact). Radius: `rounded-card` (0.75rem) for cards, `rounded-md` for controls. Fonts: Segoe UI Variable (UI), Cascadia Mono (addresses, ports). Numbers use tabular figures.

## Themes and density
`useUi().theme` = `dark` (default) | `light` | `system`; `ThemeEffect` sets `<html data-theme>` and follows Windows live in System mode. `density` = `comfortable` | `compact` (table rows 38 / 30 px, smaller gaps). Both persist in localStorage (`netra.ui`, versioned with migration). Sidebar has a theme toggle; full controls arrive with Settings (Phase 7).

## Components (`components/ui`)
| Component | Built on | Notes |
|---|---|---|
| `Button` | cva | `primary`, `secondary`, `ghost`, `subtle`, `danger`; sizes `sm`, `md`, `icon`, `icon-sm` |
| `Badge`, `EvidenceBadge` | cva | tones neutral/info/success/warning/danger; optional dot |
| `Page`, `Card`, `Stat` | — | page header with description/actions; density-aware padding |
| `Tooltip` | Radix Tooltip | hover + keyboard focus; triggers must be focusable |
| `ConfirmDialog`, `Dialog` | Radix AlertDialog / Dialog | destructive confirm focuses **Cancel**; verified Enter cancels |
| `Select`, `Switch`, `Segmented`, `Tabs` | Radix Select / Switch / ToggleGroup / Tabs | arrow-key navigation from Radix |
| `DateRangeControl` | Radix Popover | presets + custom (local days, inclusive, ≤ 400 days, no future start); inline validation |
| `DataTable` | TanStack Table v8 + Virtual | sorting, `aria-sort`, sticky header row, keyboard-activatable rows; verified 20,000 rows → 20 rendered |
| `EmptyState`, `ErrorState` (retry), `LoadingState`, `Skeleton` | — | every query renders one of loading / error / empty / data |

## Charts
Recharts with token colors via CSS variables (theme-aware), animations off (no motion while values update every few seconds). Each chart has a text summary above it and the chart itself is `aria-hidden`.

## Accessibility checklist
Visible focus ring (`:focus-visible`, 2 px primary) · `prefers-reduced-motion` disables transitions · landmarks (`nav`, `main`, `header`) · `role=status` + `aria-live` for collector state · tables expose `role=table/row/cell` and `aria-rowcount` for virtualized rows · text scales with system zoom (rem/px mix is limited to fixed-size UI chrome).

## Dependency notes
- shadcn/ui is followed as a *pattern* (copy-in components, cva, tailwind-merge) on the unified `radix-ui` package rather than via its CLI.
- TanStack Table pinned to **v8**: v9 is a major API rewrite; v8 is stable and React 19 compatible.
