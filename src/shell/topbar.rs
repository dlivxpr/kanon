//! The themed window chrome and the icon-only work tab strip.

use nsh_core::{FadingEdge, PointerEvents};
use nsh_core::element::desktop::title_bar;
use nsh_core::prelude::*;

use crate::ui::chrome::{Icon, chrome_button, icon};
use crate::ui::controls::{
    app_menu, app_menu_item, bare_button, drag_preview_capsule, task_circle,
};
use crate::ui::theme as tokens;

use super::ContextChoice;
use super::create::Create;
use super::store::{Store, use_store};
use super::tabs::Tab;

/// A single app-drawn row; NSH still owns the system caption buttons.
pub(super) fn top_bar(
    search_open: Signal<bool>,
    create_open: Signal<Option<Create>>,
) -> impl IntoElement {
    let store = use_store();
    view()
        .test_id("window-topbar")
        .h(|| px(56.0).max(title_bar().top))
        .flex_shrink(0.0)
        .window_drag(true)
        .flex_row()
        .items_center()
        .gap_1()
        .pl(|| title_bar().left + px(8.0))
        .pr(|| title_bar().right + px(8.0))
        .bg(tokens::shell_bg)
        .child(
            chrome_button(|| Icon::Sidebar, || "切换侧栏".into(), false)
                .on_press(move || store.toggle_sidebar()),
        )
        .child(
            chrome_button(|| Icon::Back, || "后退".into(), false)
                .disabled(move || {
                    store
                        .strip
                        .with(|strip| !strip.tabs[strip.active].can_back())
                })
                .on_press(move || store.back()),
        )
        .child(
            chrome_button(|| Icon::Forward, || "前进".into(), false)
                .disabled(move || {
                    store
                        .strip
                        .with(|strip| !strip.tabs[strip.active].can_forward())
                })
                .on_press(move || store.forward()),
        )
        .child(
            view()
                .size(px(28.0))
                .flex_shrink(0.0)
                .items_center()
                .justify_center()
                .label("本地工作区")
                .tooltip(crate::ui::chrome::hint("本地工作区"))
                .text_color(tokens::shell_muted)
                .child(icon(|| Icon::Local, px(15.0))),
        )
        .child(tab_strip(store).flex_shrink(1.0).min_w(px(38.0)))
        .child(view().min_w(px(28.0)).h_full().flex_1().window_drag(true))
        .child(
            chrome_button(|| Icon::Search, || "全局搜索".into(), false)
                .on_press(move || search_open.set(true)),
        )
        .child(
            chrome_button(|| Icon::Plus, || "快速新建".into(), false)
                .on_press(move || create_open.set(Some(Create::Menu))),
        )
        .child(inbox_badge(store))
        .child(panel_modes(store))
        .child(
            chrome_button(|| Icon::Panel, || "切换上下文面板".into(), false)
                .selected(move || store.panel_visible())
                .selected_style(|s| s.bg(tokens::shell_surface_active))
                .on_press(move || store.toggle_panel()),
        )
}

fn inbox_badge(store: Store) -> impl IntoElement {
    let count = computed(move || {
        store.bump.get();
        store.inbox_count()
    });
    chrome_button(
        || Icon::Inbox,
        move || format!("收件箱 {} 项任务", count.get()).into(),
        false,
    )
    .test_id("inbox-badge")
    .selected(move || {
        store.panel_visible()
            && store.selected_task().is_none()
            && (store.panel_choice() == ContextChoice::Inbox
                || (store.panel_choice() == ContextChoice::Auto
                    && super::context::active_document(store).is_none()))
    })
    .selected_style(|s| s.bg(tokens::shell_surface_active))
    .on_press(move || {
        store.choose_panel(ContextChoice::Inbox);
    })
    .child(when(
        move || count.get() > 0,
        || {
            view()
                .absolute()
                .top_1()
                .right_1()
                .size(px(6.0))
                .rounded_full()
                .bg(tokens::accent_ink)
        },
    ))
}

fn panel_modes(store: Store) -> impl IntoElement {
    let document = move || super::context::active_document(store).is_some();
    let narrow = || window().width.0 <= 700.0;
    let mode_button = move |mode, glyph, label: &'static str| {
        chrome_button(move || glyph, move || label.into(), false)
            .selected(move || {
                store.panel_choice() == mode
                    && store.panel_visible()
                    && store.selected_task().is_none()
            })
            .selected_style(|s| s.bg(tokens::accent_soft).text_color(tokens::accent_ink))
            .on_press(move || store.choose_panel(mode))
    };
    let menu_item = move |mode: ContextChoice, label: &'static str| {
        app_menu_item(label, move || store.choose_panel(mode))
    };
    view()
        .flex_row()
        .items_center()
        .gap_1()
        .child(when(
            move || !narrow() && document(),
            move || {
                view()
                    .flex_row()
                    .gap_1()
                    .child(mode_button(ContextChoice::Outline, Icon::Outline, "大纲"))
                    .child(mode_button(ContextChoice::Links, Icon::Links, "关联与反链"))
            },
        ))
        .child(when(
            move || !narrow() && !document(),
            move || mode_button(ContextChoice::Calendar, Icon::Calendar, "迷你日历"),
        ))
        .child(when(narrow, move || {
            app_menu()
                .trigger(
                    view()
                        .size(px(32.0))
                        .items_center()
                        .justify_center()
                        .rounded(tokens::radius_row)
                        .text_color(tokens::shell_muted)
                        .hover(|s| s.bg(tokens::shell_surface))
                        .label("选择面板模式")
                        .child(icon(|| Icon::Outline, px(16.0))),
                )
                .child(when(document, move || {
                    menu_item(ContextChoice::Outline, "大纲")
                }))
                .child(when(document, move || {
                    menu_item(ContextChoice::Links, "关联与反链")
                }))
                .child(when(
                    move || !document(),
                    move || menu_item(ContextChoice::Calendar, "迷你日历"),
                ))
        }))
}

/// The workbench tab strip: one chip per tab plus the new-tab button.
fn tab_strip(store: Store) -> View {
    let tabs = computed(move || store.strip.get().tabs.clone());
    let active_id = computed(move || {
        let strip = store.strip.get();
        strip.tabs.get(strip.active).map(|tab| tab.id).unwrap_or(0)
    });
    let drag = TabDrag::new();
    view()
        .flex_row()
        .items_center()
        .gap_1()
        .h(px(38.0))
        .border_l_1()
        .border_color(tokens::shell_border)
        .pl_1()
        .min_w(px(0.0))
        .child(
            scroll()
                .horizontal()
                .scrollbar(false)
                .fading_edge_length(|| FadingEdge::both(px(12.0)))
                .window_drag(false)
                .h_full()
                .test_id("tab-strip")
                .w(move || px(8.0 + 92.0 * tabs.with(Vec::len) as f32))
                .flex_shrink(1.0)
                .min_w(px(0.0))
                .can_drop(|value: &DragValue| value.downcast_ref::<TabDragValue>().is_some())
                .on_drag_enter(move |event: &DragEvent| {
                    if let Some(dragged) = event.value.downcast_ref::<TabDragValue>() {
                        drag.enter(dragged.0);
                    }
                    drag.target.set(None);
                })
                .on_drag_leave(move |_: &DragEvent| {
                    drag.schedule_leave_clear();
                })
                .on_drop(move |_: &DragEvent| {
                    drag.clear();
                })
                .child(
                    view()
                        .role(AccessibilityRole::Tablist)
                        .label("工作区标签页")
                        .flex_row()
                        .items_center()
                        .h_full()
                        .gap_1()
                        .px_1()
                        .child(each(
                            tabs,
                            |tab: &Tab| tab.id,
                            move |tab, _index| tab_chip(store, tab, active_id, drag),
                        )),
                ),
        )
        .child(
            chrome_button(|| Icon::Plus, || "新建标签页".into(), false)
                .on_press(move || store.open_new_tab()),
        )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct TabDragValue(u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TabDropSide {
    Before,
    After,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct TabDropTarget {
    tab: u64,
    side: TabDropSide,
}

/// Shared native drag state for the tab strip (docs/ui-design.md §3.1).
#[derive(Clone, Copy)]
struct TabDrag {
    active: Signal<Option<u64>>,
    target: Signal<Option<TabDropTarget>>,
    seq: Signal<u64>,
    owner: Owner,
}

impl TabDrag {
    fn new() -> Self {
        Self {
            active: signal(None),
            target: signal(None),
            seq: signal(0),
            owner: Owner::current(),
        }
    }

    fn enter(self, dragged: u64) {
        self.seq.update(|s| *s = s.wrapping_add(1));
        self.active.set(Some(dragged));
    }

    fn schedule_leave_clear(self) {
        let seq = self.seq.get_untracked();
        self.owner.run(|| {
            spawn(async move {
                if self.seq.get_untracked() == seq {
                    self.active.set(None);
                }
            });
        });
    }

    fn clear(self) {
        self.seq.update(|s| *s = s.wrapping_add(1));
        self.active.set(None);
        self.target.set(None);
    }
}

/// Resolves whether dropping `dragged` onto `target` at `position` inserts
/// before or after `target`, returning `None` when the drop is a no-op.
fn tab_drop_side(
    store: Store,
    dragged: u64,
    target: u64,
    position: Point<Points>,
    size: Size<Points>,
) -> Option<TabDropSide> {
    if dragged == target {
        return None;
    }
    let width = size.width.0.max(1.0);
    let ratio = position.x.0 / width;
    let side = if (ratio - 0.5).abs() < 1e-4 {
        let (from, to) = store.strip.with_untracked(|strip| {
            (
                strip.tabs.iter().position(|tab| tab.id == dragged),
                strip.tabs.iter().position(|tab| tab.id == target),
            )
        });
        match (from, to) {
            (Some(f), Some(t)) if f < t => TabDropSide::After,
            _ => TabDropSide::Before,
        }
    } else if ratio < 0.5 {
        TabDropSide::Before
    } else {
        TabDropSide::After
    };
    let valid = store.strip.with_untracked(|strip| {
        strip.would_reorder_relative(dragged, target, side == TabDropSide::After)
    });
    valid.then_some(side)
}

fn tab_chip(
    store: Store,
    tab: ReadSignal<Tab>,
    active_id: Memo<u64>,
    drag: TabDrag,
) -> impl IntoElement {
    let id = move || tab.with(|tab| tab.id);
    let is_active = move || id() == active_id.get();
    let pinned = move || tab.with(|tab| tab.pinned);
    let title = move || store.route_title(&tab.with(|tab| tab.current.clone()));
    let chip_id = tab.with_untracked(|tab| tab.id);
    let drop_side = move || {
        let current = id();
        drag.target
            .get()
            .and_then(|target| (target.tab == current).then_some(target.side))
    };
    view()
        .test_id(&format!("tab-chip-{chip_id}"))
        .on_aux_click(move |event: &AuxClickEvent| {
            if event.button == AuxClickButton::Middle {
                store.close_tab(id());
            }
        })
        .drag_value(move || DragValue::new(TabDragValue(id())))
        .drag_preview(drag_preview_capsule(
            move || tab.with(|tab| tab.current.icon()),
            move || SharedString::from(title()),
        ))
        .opacity(move || {
            if drag.active.get() == Some(id()) {
                0.4_f32
            } else {
                1.0_f32
            }
        })
        .can_drop(|value: &DragValue| value.downcast_ref::<TabDragValue>().is_some())
        .on_drag_enter(move |event: &DragEvent| {
            if let Some(dragged) = event.value.downcast_ref::<TabDragValue>() {
                drag.enter(dragged.0);
            }
        })
        .on_drag_over(move |event: &DragEvent| {
            if let Some(dragged) = event.value.downcast_ref::<TabDragValue>() {
                let target_id = id();
                drag.enter(dragged.0);
                drag.target.set(
                    tab_drop_side(store, dragged.0, target_id, event.position, event.size)
                        .map(|side| TabDropTarget {
                            tab: target_id,
                            side,
                        }),
                );
            }
        })
        .on_drag_leave(move |_: &DragEvent| {
            let current = id();
            if drag.target.with_untracked(|t| t.is_some_and(|t| t.tab == current)) {
                drag.target.set(None);
            }
            drag.schedule_leave_clear();
        })
        .on_drop(move |event: &DragEvent| {
            if let Some(dragged) = event.value.downcast_ref::<TabDragValue>()
                && let Some(side) =
                    tab_drop_side(store, dragged.0, id(), event.position, event.size)
            {
                let target_id = id();
                store.strip.update(|strip| {
                    strip.reorder_relative(dragged.0, target_id, side == TabDropSide::After);
                });
            }
            drag.clear();
        })
        .flex_row()
        .items_center()
        .gap(px(2.0))
        .px_1()
        .h(px(32.0))
        .flex_shrink(0.0)
        .window_drag(false)
        .rounded(tokens::radius_row)
        .style_when(is_active, |s| s.bg(tokens::shell_surface_active))
        .transition_colors()
        .duration(tokens::ms(tokens::MOTION_INSTANT_MS))
        .child(
            chrome_button(|| Icon::Pin, || "固定标签页".into(), true)
                .selected(pinned)
                .selected_style(|s| s.text_color(tokens::accent_ink))
                .on_press(move || store.toggle_pin(id())),
        )
        .child(
            chrome_button(
                move || tab.with(|tab| tab.current.icon()),
                move || format!("标签页 {}", title()).into(),
                false,
            )
            .h(px(28.0))
            .role(AccessibilityRole::Tab)
            .selected(is_active)
            .selected_style(|s| s.text_color(tokens::accent_ink))
            .on_press(move || store.activate_tab_by_id(id())),
        )
        .child(
            chrome_button(|| Icon::Close, || "关闭标签页".into(), true)
                .disabled(pinned)
                .on_press(move || store.close_tab(id())),
        )
        .child(when(
            move || drop_side() == Some(TabDropSide::Before),
            || {
                view()
                    .test_id("tab-drop-before")
                    .pointer_events(PointerEvents::None)
                    .absolute()
                    .left_0()
                    .top_1()
                    .bottom_1()
                    .w(px(2.0))
                    .rounded_full()
                    .bg(tokens::accent_ink)
            },
        ))
        .child(when(
            move || drop_side() == Some(TabDropSide::After),
            || {
                view()
                    .test_id("tab-drop-after")
                    .pointer_events(PointerEvents::None)
                    .absolute()
                    .right_0()
                    .top_1()
                    .bottom_1()
                    .w(px(2.0))
                    .rounded_full()
                    .bg(tokens::accent_ink)
            },
        ))
}

/// A compact row for the overview lists: circle, title, meta on the
/// right. Reused by the right context panel.
pub fn mini_task_row_reactive(
    store: Store,
    task_id: impl Fn() -> Option<i64> + Copy + 'static,
) -> impl IntoElement {
    let live = computed(move || task_id().and_then(|id| store.task(id)));
    let title = move || {
        live.with(|row| {
            row.as_ref()
                .map_or_else(String::new, |a| a.task.title.clone())
        })
    };
    let done = move || {
        live.with(|row| {
            row.as_ref()
                .is_some_and(|a| a.task.status == crate::domain::TaskStatus::Done)
        })
    };
    let overdue = move || {
        live.with(|row| {
            row.as_ref()
                .is_some_and(|a| a.task.is_overdue_at(store.now()))
        })
    };
    view()
        .flex_row()
        .items_center()
        .gap_2()
        .px_2()
        .py_1p5()
        .rounded(tokens::radius_row)
        .hover(|s| s.bg(tokens::control_bg))
        .child(task_circle(
            done,
            move || Some(format!("完成 {}", title()).into()),
            move || {
                if let Some(id) = task_id() {
                    store.toggle_circle(id);
                }
            },
        ))
        .child(
            bare_button()
                .on_press(move || {
                    if let Some(id) = task_id() {
                        store.open_task(id);
                    }
                })
                .accessibility_label(move || Some(format!("打开任务 {}", title()).into()))
                .flex_1()
                .min_w(px(0.0))
                .items_center()
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .flex_row()
                        .items_center()
                        .gap_1()
                        .child(
                            text(title)
                                .text_size(px(13.0))
                                .text_color(tokens::fg_primary)
                                .number_of_lines(1),
                        )
                        .child(when(overdue, crate::ui::controls::overdue_badge)),
                ),
        )
}
