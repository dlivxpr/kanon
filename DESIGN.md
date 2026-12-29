# Kanon Design System & Motion Inventory

This document records Kanon's TSX presentation standards, semantic token rules, shared `src/ui/` contract, and required motion inventory for the NSH hybrid architecture (macOS and Windows desktop targets).

## 1. Platform Targets & Shell

- **Targets**: macOS and Windows desktop only (pointer and keyboard first, custom hidden title bar height `56pt`).
- **Terminology**: Strictly follow [GLOSSARY.md](GLOSSARY.md) (Knowledge Base, Document, Project, Task, Scheduled Date, Carryover, Due Date, Quick Note, Tag, Inbox, Task Overview, Catalog Node, Milestone, Checklist Item, Linked Task Card).
- **UI copy**: Simplified Chinese labels, accessible names, and messages matching the existing workbench (`docs/ui-design.md`).

## 2. Token-Only Styling

- **Zero raw colors in presentation code**: All colors in `src/ui/` and feature screens come exclusively from `theme.json` semantic Tailwind classes (`bg-panel-bg`, `bg-panel-raised`, `bg-control-bg`, `hover:bg-control-hover`, `text-fg-primary`, `text-fg-body`, `text-fg-muted`, `border-border-subtle`, `border-border-default`, `bg-accent`, `bg-accent-soft`, `text-accent-ink`, `bg-positive`, `text-positive-foreground`, `bg-info-soft`, `text-info`, `text-danger`, `bg-shell-bg`, `bg-shell-surface`, `bg-shell-surface-active`, `text-shell-fg`, `text-shell-muted`, `bg-popover`, `text-popover-foreground`) or `token(...)` when passed to native style props such as `tintColor`.
- **Radius scale**: Uses `theme.json` tokens (`rounded-(--radius)`, `rounded-(--radius-row)`, `rounded-(--radius-card)`, `rounded-(--radius-panel)`) plus `rounded-full` strictly for intentional pills and circles (`Button`, `TaskCircle`, `Switch`, `DragPreviewCapsule`).
- **Density tiers**: Controlled by `src/ui/density.ts` (synchronized with SQLite `density` preference and `KanonRuntime.applyAppearance`):
  - `comfortable` (default): controls `min-h-8` (`32pt`), task/list rows `min-h-[50px]`, sidebar rows `min-h-8` (`32pt`).
  - `compact`: controls `min-h-7` (`28pt`), task/list rows `min-h-[42px]`, sidebar rows `min-h-7` (`28pt`).
- **Typography & font scaling**: Uses Tailwind type steps (`text-xs`, `text-sm`, `text-base`, `text-lg`, `text-xl`), `tabular-nums` for aligned counts/times, and `min-h-*` frames so controls expand cleanly under `fontScale` (`0.92`, `1.0`, `1.08`, or system). Topbar chrome and tooltips opt out of scaling where geometry is fixed.
- **Icons**: Single SVG icon family (`src/ui/icons.tsx`, 60 variants ported verbatim from `ext/kanon-native/src/ui/chrome.rs`), rendered via `<Image>` with `data:image/svg+xml` markup and semantic `tintColor`. Never use Unicode symbols or emoji as GUI chrome icons.

## 3. Shared `src/ui/` Layer Contract

All feature code and shell chrome compose from `src/ui/` and layout primitives (`View`, `Text`, `Scroll`, `List`). Only `src/ui/` imports semantic controls from `nsh/base`:

| `src/ui/` component | Wraps (`nsh/base`) |
| --- | --- |
| `Button`, `IconButton`, `ChromeButton`, `PanelIconButton`, `BareButton` | `Button` |
| `Field`, `Input`, `Textarea`, `SubmitField` | `Input` |
| `TimeField` | `TimeField` |
| `Switch` | `Switch` |
| `Checkbox`, `InlineCheckbox`, `TaskCircle` | `Checkbox` |
| `Select` | `Select` |
| `Tooltip`, `Hint` | `Tooltip` |
| `Popover` | `Popover` |
| `Menu`, `MenuItem`, `MenuDangerItem`, `MenuSeparator`, `Submenu` | `Menu`, `MenuItem`, `MenuSeparator`, `Submenu` |
| `ContextMenu` | `ContextMenu` |
| `Dialog`, `DialogCard` | `Dialog` |
| `AlertDialog`, `showAlertDialog`, `confirmAction` | `AlertDialog` |
| `Sheet` | `Sheet` |
| `Tabs`, `Tab`, `SegmentedControl`, `NavTabs`, `NavTab`, `SectionTabs`, `SectionTab` | `Tabs`, `Tab` |
| `Command`, `SearchDialog` | `Command` |

Component API rules:
- Never destructure reactive props in parameters or component bodies.
- Expose semantic variants (`primary`, `positive`, `soft`, `ghost`, `danger`), sizes, state props (`disabled`, `selected`, `checked`, `invalid`, `busy`), and slots — never raw color overrides.
- Non-prose inputs (search, filter, tags, dates, times, find queries) set `autoCorrect={false}`; prose inputs keep the default.
- Controls keep the default arrow cursor; never wrap controls in a `selectable` container.
- Keyboard focus rings use `focus-visible:outline-2 focus-visible:outline-accent-ink` so rings appear only for keyboard focus and stay clear of pointer clicks.

## 4. Motion Tokens (`src/ui/motion.ts`)

| Token | Duration | Purpose |
| --- | --- | --- |
| `MOTION_INSTANT_MS` | `120ms` | Hover washes, color swaps, focus border shifts |
| `MOTION_FAST_MS` | `180ms` | Press scales, popups, tabs, find bar, reveal, task check spring |
| `MOTION_BASE_MS` | `240ms` | Toolbar entrance, sidebar/panel layout transitions |
| `MOTION_SLOW_MS` | `320ms` | Dialog entrance |

Easings & geometry:
- `ease-out` for entrances, `ease-in-out` for layout transitions between two places.
- Distances: `4pt` (toolbar/find bar rise), `10pt` (dialog rise).
- Scales: `0.97` button press, `0.95` icon button press, `0.90` task circle press, `0.97` dialog enter, `0.70 → 1.0` check mark enter, `0.82 → 1.0` task circle completion pulse.

## 5. Motion Inventory

Shared `src/ui/` controls, overlays, and workbench chrome:

| State change | Kind | Tool & tokens | Reduced motion | Verification |
| --- | --- | --- | --- | --- |
| `Button` / `ChromeButton` / `PanelIconButton` hover | Hover | Color transition, `MOTION_INSTANT_MS` (`120ms`), ease-out | Instant color swap (`0ms`) | Verified in `tests/ui-controls.test.tsx` (press/focus/disabled states) |
| `Button` / `Tab` / `NavTab` / `SectionTab` press | Press | Color + transform transition, `MOTION_FAST_MS` (`180ms`), scale `0.97` | Scale stays `1.0`; instant wash | Verified via `pressScale` unit + harness check |
| `ChromeButton` / `PanelIconButton` press | Press | Transform transition, `MOTION_INSTANT_MS` (`120ms`), scale `0.95` | Scale stays `1.0` | Verified via `pressScale` unit + harness check |
| `Switch` toggle | Control state | Track color `MOTION_INSTANT_MS` (`120ms`); thumb `translate-x` `MOTION_FAST_MS` (`180ms`) ease-out | Instant jump | Verified in `tests/ui-controls.test.tsx` |
| `Checkbox` / `InlineCheckbox` toggle | Control state | Border/bg color transition, `MOTION_FAST_MS` (`180ms`) | Instant swap | Verified in `tests/ui-controls.test.tsx` |
| `TaskCircle` completion (`todo → done`) | Glyph & acknowledgement | `AnimatedValue` spring pulse `0.82 → 1.0` (`stiffness: 260, damping: 14`) + check icon `checkEnterMotion` (`opacity 0 → 1`, `scale 0.7 → 1`, `MOTION_FAST_MS`) | No pulse (`1.0`); check appears instantly | Verified in `tests/ui-controls.test.tsx` (normal & `reducedMotion: true`) |
| `SegmentedControl` / `SectionTabs` selection | Selection move | Native `Tabs` sliding `indicatorClass` spring | Native `Tabs` jumps immediately | Verified in `tests/ui-controls.test.tsx` |
| `Popover` / `Menu` / `ContextMenu` / `Select` open & close | Surface open/close | Popup `opacity 0 → 1`, `MOTION_FAST_MS` (`180ms`) ease-out via `popupStartingStyle` / `popupEndingStyle` | Starting/ending opacity `1.0` (instant) | Verified in `tests/ui-controls.test.tsx` |
| `Dialog` / `DialogCard` / `SearchDialog` open & close | Surface open/close | `Dialog` `animation="fade"` + `dialogEnterMotion` (`opacity 0 → 1`, `translateY 10 → 0`, `scale 0.97 → 1`, `MOTION_SLOW_MS` `320ms` ease-out) | `animation="none"`; no enter transform | Verified in `tests/ui-controls.test.tsx` |
| `Sheet` / `DrawerShell` open & close | Surface open/close | Native `Sheet` slide + backdrop fade; `DrawerShell` backdrop click / Escape dismissal | Native `Sheet` snaps immediately | Verified in `tests/ui-controls.test.tsx` |
| Toolbar / find bar reveal | Content arrive | `toolbarEnterMotion` (`opacity 0.55 → 1`, `translateY -4 → 0`, `MOTION_BASE_MS`) & `findBarEnterMotion` (`opacity 0 → 1`, `translateY -4 → 0`, `MOTION_FAST_MS`) | Instant final state | Exported & tested via `reduceMotion` branch |
| Sidebar / context panel collapse & tab switch | Layout change | `animateTabChange` (`MOTION_FAST_MS` ease-in-out) / `animatePanelChange` (`MOTION_BASE_MS` ease-in-out) via `LayoutAnimation` | No-op (instant layout jump) | Exported & wired into `src/store/shell.ts` |
| `DragPreviewCapsule` | Drag preview | No continuous animation; follows pointer natively at 1:1 | Same (instant 1:1 tracking) | Rendered in harness |
| Live/continuous & loading | Continuous | None in `src/ui/` foundation layer (no ambient loops or spinners until feature screens require them) | N/A | N/A |

## 6. Verification Checklist

- `nsh check` passes with zero errors and zero warnings.
- `nsh build` passes with zero warnings (no unknown Tailwind classes, no destructured props).
- `nsh test` passes all suites including `tests/ui-controls.test.tsx`, `App.test.tsx`, and `tests/bridge.test.tsx`.
- No raw `#hex` / `rgb()` / `hsl()` literals or palette classes exist in `src/ui/`.
- No `nsh/base` imports exist outside `src/ui/`.
- Live macOS/Windows screenshot inspection is deferred to #63+ when `App.tsx` switches from `LegacyApp` to the TSX shell (recorded explicitly as unavailable on the headless foundation slice).
