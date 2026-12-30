# Kanon Design System & Motion Inventory

This document records Kanon's TSX presentation standards, semantic token rules, shared `src/ui/` contract, named layout-width exceptions, motion inventory, and NSH Finishing Checklist for the NSH 0.11.1 hybrid architecture (macOS and Windows desktop targets).

## 1. Platform Targets & Shell

- **Targets**: macOS and Windows desktop only (pointer and keyboard first, custom hidden title bar height `56pt`, single window `windows.max: 1`).
- **Terminology**: Strictly follow [GLOSSARY.md](GLOSSARY.md) (Knowledge Base, Document, Project, Task, Scheduled Date, Carryover, Due Date, Quick Note, Tag, Inbox, Task Overview, Catalog Node, Milestone, Checklist Item, Linked Task Card).
- **UI copy**: Simplified Chinese labels, accessible names, and messages matching the existing workbench (`docs/ui-design.md`).

## 2. Token-Only Styling (`theme.json`)

- **Zero raw colors in presentation code**: All colors in `src/ui/` and feature screens come exclusively from `theme.json` semantic Tailwind classes or `token(...)` when passed to native style props such as `tintColor`.
  - **Base & surfaces**: `background`, `foreground`, `card`, `card-foreground`, `popover`, `popover-foreground`, `primary`, `primary-foreground`, `secondary`, `secondary-foreground`, `muted`, `muted-foreground`, `accent`, `accent-foreground`, `destructive`, `border`, `input`, `ring`.
  - **Desktop chrome**: `shell-bg`, `shell-surface`, `shell-surface-active`, `shell-fg`, `shell-muted`, `shell-border`, `brand-bg`, `brand-fg`.
  - **Panels & controls**: `panel-bg`, `panel-subtle`, `panel-raised`, `control-bg`, `control-hover`, `border-subtle`, `border-default`.
  - **Typography colors**: `fg-primary`, `fg-body`, `fg-muted`.
  - **Semantic tones**: `accent-soft`, `accent-ink`, `positive`, `positive-foreground`, `positive-soft`, `warning`, `warning-soft`, `info`, `info-soft`, `danger`, `danger-soft`.
  - **Daybreak banner**: `daybreak-bg`, `daybreak-art`, `daybreak-fg`.
  - **Dynamic overrides**: `ext/kanon-native/src/ui/theme.rs` drives `set_tokens` for appearance mode, accent presets, and OS accent WCAG AA derivation; both TSX and Rust `<DocumentCanvas />` react immediately via `preferencesRevision`.
- **Radius scale**: `theme.json` tokens (`rounded-(--radius)`, `rounded-(--radius-row)` = `8px`, `rounded-(--radius-card)` = `12px`, `rounded-(--radius-panel)` = `14px`) plus `rounded-full` strictly for intentional pills and circles (`Button`, `OptionChip`, `TaskCircle`, `Switch`, `DragPreviewCapsule`).
- **Density tiers**: Controlled by `src/ui/density.ts` (single reader derived from SQLite `density` preference when workspace is open; fallback signal only for standalone UI harnesses):
  - `comfortable` (default): controls `min-h-8` (`32pt`), task/list rows `min-h-[50px]`, sidebar rows `min-h-8` (`32pt`).
  - `compact`: controls `min-h-7` (`28pt`), task/list rows `min-h-[42px]`, sidebar rows `min-h-7` (`28pt`).
- **Typography & font scaling**: Strictly uses Tailwind type steps (`text-xs`, `text-sm`, `text-base`, `text-lg`, `text-xl`, `text-2xl`, `text-3xl`, `text-4xl`) with zero arbitrary `text-[...]` classes in `src/` or `App.tsx`. Uses `tabular-nums` for aligned counts/dates/times, and `min-h-*` frames so controls expand cleanly under `fontScale` (`0.92`, `1.0`, `1.08`, or system). Topbar chrome and tooltips opt out of scaling where geometry is fixed.
- **Icons**: Single SVG icon family (`src/ui/icons.tsx`, 60 variants ported verbatim from `ext/kanon-native/src/ui/chrome.rs`), rendered via `<Image>` with `data:image/svg+xml` markup and semantic `tintColor`.
- **Named physical layout-width exceptions** (intentional readable widths and docked pane sizes):
  - Centered workbench reading columns: `max-w-[860px]` (Today, Tasks, Upcoming, Favorites, Tags, Trash, KB Shelf, Book Home, Project overview/tasks), `max-w-[960px]` (Settings), `max-w-[1000px]` (Quick Notes).
  - Docked & overlay pane widths: `w-[240px]` (narrow sidebar Sheet), `w-[252px]` (Knowledge Base / Project `CatalogSidebar` inline & Sheet), `w-[300px]` (narrow context panel Sheet), `w-[320px]` (default `Sheet` width).
  - Dialog & card widths: `max-w-[420px]` (`DialogCard`), `max-w-[460px]` (`Dialog`), `max-w-[520px]` (`SearchDialog`), `max-w-[220px]` (`DragPreviewCapsule`).

## 3. Shared `src/ui/` Layer Contract

All feature code and shell chrome compose from `src/ui/` and layout primitives (`View`, `Text`, `Scroll`, `List`). Only `src/ui/` imports semantic controls from `nsh/base`:

| `src/ui/` component                                                                  | Wraps (`nsh/base`)                             |
| ------------------------------------------------------------------------------------ | ---------------------------------------------- |
| `Button`, `ChromeButton`, `PanelIconButton`, `BareButton`, `OptionChip`, `ActionRow` | `Button`                                       |
| `Field`, `FieldError`, `Input`, `Textarea`, `SubmitField`                            | `Input`                                        |
| `DatePicker` (localized Simplified Chinese `renderItem`)                             | `DatePicker`                                   |
| `TimeField`                                                                          | `TimeField`                                    |
| `Switch`                                                                             | `Switch`                                       |
| `Checkbox`, `InlineCheckbox`, `TaskCircle`                                           | `Checkbox`                                     |
| `Select`                                                                             | `Select`                                       |
| `Tooltip`, `Hint`                                                                    | `Tooltip`                                      |
| `Popover`                                                                            | `Popover`                                      |
| `Menu`, `MenuItem`, `MenuDangerItem`, `MenuSeparator`, `Submenu`                     | `Menu`, `MenuItem`, `MenuSeparator`, `Submenu` |
| `ContextMenu`                                                                        | `ContextMenu`                                  |
| `Dialog`, `DialogCard`                                                               | `Dialog`                                       |
| `AlertDialog`, `showAlertDialog`, `confirmAction`                                    | `AlertDialog`                                  |
| `Sheet`                                                                              | `Sheet`                                        |
| `Tabs`, `Tab`, `SegmentedControl`, `NavTabs`, `NavTab`, `SectionTabs`, `SectionTab`  | `Tabs`, `Tab`                                  |
| `Command`, `SearchDialog`                                                            | `Command`                                      |

Component API rules:

- Never destructure reactive props in parameters or component bodies.
- Expose semantic variants (`primary`, `positive`, `soft`, `ghost`, `danger`), `selected` / `tone` props, sizes, and slots — never raw color overrides (`bg-accent-soft` overrides removed from feature screens).
- `Field` stores `messageRef` in a reactive `signal<ViewRef | null>(null)` so dynamically appearing validation errors immediately wire `accessibilityDescribedBy`.
- Non-prose inputs (search, filter, tags, dates, times, find queries) set `autoCorrect={false}`; prose inputs keep the default.
- Controls keep the default arrow cursor; never wrap controls in a `selectable` container.
- Keyboard focus rings use `focus-visible:outline-2 focus-visible:outline-accent-ink`.

## 4. Motion Tokens (`src/ui/motion.ts`)

| Token                                          | Value                    | Purpose                                                           |
| ---------------------------------------------- | ------------------------ | ----------------------------------------------------------------- |
| `MOTION_INSTANT_MS` / `DURATION_INSTANT_CLASS` | `120ms` / `duration-120` | Hover washes, color swaps, focus border shifts, chrome icon press |
| `MOTION_FAST_MS` / `DURATION_FAST_CLASS`       | `180ms` / `duration-180` | Press scales, popups, tabs, content reveal, task check spring     |
| `MOTION_BASE_MS`                               | `240ms`                  | Sidebar/panel layout transitions (`animatePanelChange`)           |
| `MOTION_SLOW_MS`                               | `320ms`                  | Dialog entrance (`dialogEnterMotion`)                             |

Constants & helpers:

- Distances & scales: `DIALOG_RISE_PT = 10`, `DIALOG_ENTER_SCALE = 0.97`, `PRESS_SCALE_BUTTON = 0.97`, `PRESS_SCALE_ICON = 0.95`, `PRESS_SCALE_CIRCLE = 0.9`.
- Reduced-motion helpers: `modalAnimation()`, `pressScale(scale)`, `popupFadeOpacity()`.
- Motion builders: `revealMotion()`, `dialogEnterMotion()`, `checkEnterMotion()`, `animateTabChange()`, `animatePanelChange()`.

## 5. Motion Inventory

| Screen / Component                                                        | State change   | Kind            | Tool & tokens                                                                                                                                                   | Reduced motion                   | Verification                                                                                     |
| ------------------------------------------------------------------------- | -------------- | --------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------- | ------------------------------------------------------------------------------------------------ |
| All `src/ui/` buttons                                                     | Hover          | Hover           | Color transition, `DURATION_INSTANT_CLASS` (`120ms`), ease-out                                                                                                  | Instant swap                     | `tests/ui-controls.test.tsx`                                                                     |
| `Button`, `NavTab`, `SectionTab`, `SegmentedControl`                      | Press          | Press           | Color + scale `0.97`, `DURATION_FAST_CLASS` (`180ms`)                                                                                                           | Scale `1.0`                      | `tests/ui-controls.test.tsx`                                                                     |
| `ChromeButton`, `PanelIconButton`                                         | Press          | Press           | Scale `0.95`, `DURATION_INSTANT_CLASS` (`120ms`)                                                                                                                | Scale `1.0`                      | `tests/ui-controls.test.tsx`                                                                     |
| `Switch`                                                                  | Toggle         | Control state   | Track `120ms`; thumb `translate-x` `180ms` ease-out                                                                                                             | Instant jump                     | `tests/ui-controls.test.tsx`                                                                     |
| `InlineCheckbox`                                                          | Toggle         | Control state   | Border/bg `180ms` ease-out                                                                                                                                      | Instant swap                     | `tests/ui-controls.test.tsx`                                                                     |
| `TaskCircle` (Today, Tasks, Upcoming, Project lists, Quick Notes)         | `todo → done`  | Acknowledgement | `AnimatedValue` spring `0.82 → 1.0` (`stiffness: 260, damping: 14`) + `checkEnterMotion` (`0.7 → 1.0`, `180ms`)                                                 | No pulse; instant check          | `tests/ui-controls.test.tsx`, `tests/planning-controls.test.tsx`                                 |
| `SegmentedControl`, `SectionTabs`                                         | Selection move | Selection       | Native `Tabs` sliding `indicatorClass`                                                                                                                          | Instant jump                     | `tests/ui-controls.test.tsx`, `tests/projects.test.tsx`                                          |
| `Popover`, `Menu`, `ContextMenu`, `Select`, `DatePicker`                  | Open & close   | Surface         | Popup opacity `popupFadeOpacity()`, `180ms` ease-out                                                                                                            | Opacity `1.0`                    | `tests/ui-controls.test.tsx`, `tests/acceptance.test.tsx`, `tests/quick-notes-calendar.test.tsx` |
| `Dialog`, `DialogCard`, `SearchDialog` (desktop & compact)                | Open & close   | Surface         | `animation={modalAnimation()}`, `dialogEnterMotion` (`opacity 0 → 1`, `translateY 10 → 0`, `scale 0.97 → 1`, `320ms`), desktop `backdropClass="bg-transparent"` | `animation="none"`; no transform | `tests/ui-controls.test.tsx`, `tests/dialogs.test.tsx`, `tests/palette-search.test.tsx`          |
| `Sheet` (narrow sidebar, narrow context panel, KB/Project catalog drawer) | Open & close   | Surface         | Native `Sheet` slide + optional scrim (`scrim={true                                                                                                             | false}`) + gated `closeOnEscape` | Native snap                                                                                      | `tests/ui-controls.test.tsx`, `tests/acceptance.test.tsx`, `tests/projects.test.tsx` |
| Settings subpages (`src/settings/settings.tsx`)                           | Subpage arrive | Content arrive  | `revealMotion()` (`opacity 0.72 → 1`, `180ms` ease-out)                                                                                                         | Instant final state              | `tests/appearance.test.tsx`                                                                      |
| Sidebar / context panel / tab switching (`src/store/shell.ts`)            | Layout change  | Layout          | `animatePanelChange()` (`240ms` ease-in-out), `animateTabChange()` (`180ms` ease-in-out)                                                                        | No-op                            | `src/store/shell.test.ts`                                                                        |
| `DragPreviewCapsule` (tabs, catalog nodes, Kanban cards)                  | Dragging       | Drag preview    | 1:1 native pointer tracking                                                                                                                                     | Same                             | `tests/dnd.test.tsx`, `tests/projects.test.tsx`                                                  |

## 6. NSH Finishing Checklist

Reported honestly per group:

| Group                        | Status               | Notes                                                                                                                                                                                                                                                    |
| ---------------------------- | -------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Token & styling hygiene      | **Pass**             | Zero raw hex/RGB colors in presentation code; zero `text-[...]` in `src/`/`App.tsx`; zero `nsh/base` imports outside `src/ui/`; layout widths documented above.                                                                                          |
| Semantic controls & a11y     | **Pass**             | All 4 narrow drawers migrated to `Sheet`; `Field` `accessibilityDescribedBy` is reactive; `DatePicker` localized with Simplified Chinese `renderItem` and ISO `accessibilityLabel`; `Button`/`ChromeButton` own `selected` styling.                      |
| State ownership & reactivity | **Pass**             | 4 independent Rust signals (`revision`, `preferencesRevision`, `editorRevision`, `clockNow`); `density` single-reader derived from SQLite; `App.tsx` wraps startup in `resource` + `<Loading>` + `<ErrorBoundary>`; `settings.tsx` uses `resource(...)`. |
| Motion & reduced motion      | **Pass**             | All `src/ui/motion.ts` exports actively wired; dead exports pruned; every animation honors `reduceMotion()`.                                                                                                                                             |
| Tooling & CI gates           | **Pass**             | Biome 2.6.12 (`biome check .`), `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `nsh check --format json` (0/0), `nsh build` (0 warnings), SHA256-pinned NSH & Biome in CI, unified `macos-15` / `windows-2025` runners.               |
| Test pyramid                 | **Pass**             | 4-layer pyramid: `src/**/*.test.ts` unit tests, Rust `cargo test` (incl. `editor_locks.rs` tests), `tests/*.test.tsx` with direct `KanonWorkspace.open` seeding, `tests/acceptance.test.tsx`, and `EditorComposition.test.tsx --target macos             | windows`. |
| Visual screenshot sign-off   | **Pending re-check** | Prior light/dark macOS screenshots were completed in #70; visual re-capture after the `DatePicker` / `Sheet` / Tailwind type-scale convergence should be performed on macOS and Windows desktop before final release tagging.                            |
