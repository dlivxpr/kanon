//! The Project view (docs/ui-design.md §4.3, issue #8): the header with
//! live progress and the linked Knowledge Base scope, four sub-views
//! (概览与里程碑 / 任务列表 / 看板 / 关联文档), and the Project editor
//! (creation with its ADR-0001 binding choice and rebinding).
//!
//! Every mutation flows through the `Store` into `Workspace`; the
//! sub-view and the open Document of the Linked Documents sub-view are
//! remembered per tab (like the Today view's selected date).

use std::collections::{HashMap, HashSet};

use nsh_base::theme;
use nsh_core::PointerEvents;
use nsh_core::geometry::Axis;
use nsh_core::prelude::*;

use crate::domain::{
    LocalDate, Milestone, Priority, ProjectBinding, ProjectPatch, TaskAggregate, TaskStatus,
};
use crate::kb::{self, CatalogFocus, CatalogNav};
use crate::shell::store::Store;
use crate::shell::tabs::ProjectSection;
use crate::shell::task_row::{task_row, task_row_reactive};
use crate::ui::chrome::{Icon, icon};
use crate::ui::controls::{
    ButtonKind, DATE_CORRECTION, SegmentedKind, SegmentedOption, app_button, app_button_with_icon,
    app_menu, app_menu_danger_item, app_menu_item, app_menu_item_row, app_menu_separator,
    drag_preview_capsule, empty_state, field_error, input_field, panel_icon_button, popup_surface,
    section_heading, segmented_control, submit_field,
};
use crate::ui::motion::press_scale;
use crate::ui::theme as tokens;

/// The inner catalog sidebar's narrow breakpoint (docs/ui-design.md §3.4),
/// mirroring the book shell.
const NARROW_BREAKPOINT: f32 = 960.0;

/// The preset Project colors (user-selected data colors, like the book
/// color).
const COLORS: &[(&str, &str)] = &[
    ("#547093", "岩蓝"),
    ("#80ad8d", "苔绿"),
    ("#c9a168", "砂金"),
    ("#d9977f", "陶粉"),
    ("#9a8fb8", "雾紫"),
    ("#c17070", "砖红"),
];
/// The preset Project emojis.
const EMOJIS: &[&str] = &["📌", "🚀", "🎯", "🛠", "🌱", "📦"];

/// The Project page: header, sub-view switch, and the active sub-view.
pub fn project_view(store: Store, tab_id: u64, project_id: i64) -> impl IntoElement {
    // The sub-view lives on the tab; the computed re-runs on every strip
    // change and the dynamic rebuilds the content only when the section
    // actually changes (docs/ui-design.md §4.3).
    let section = computed(move || store.project_section_of(tab_id));
    view()
        .flex_1()
        .min_w(px(0.0))
        .min_h(px(0.0))
        .flex_col()
        .test_id("project-view")
        .child(when(
            move || store.project(project_id).is_none(),
            move || {
                view()
                    .flex_1()
                    .items_center()
                    .justify_center()
                    .child(empty_state(
                        "项目不存在",
                        "它可能已被彻底删除；任务与知识库内容不受项目删除影响。",
                    ))
            },
        ))
        .child(when(
            move || store.project(project_id).is_some(),
            move || {
                view()
                    .flex_1()
                    .min_h(px(0.0))
                    .flex_col()
                    .child(project_header(store, project_id))
                    .child(sub_view_switch(store, move || section.get()))
                    .child(view().flex_1().min_h(px(0.0)).child(dynamic(
                        move || match section.get() {
                            ProjectSection::Overview => overview(store, project_id).into_element(),
                            ProjectSection::Tasks => task_list(store, project_id).into_element(),
                            ProjectSection::Board => board(store, project_id).into_element(),
                            ProjectSection::Documents => {
                                documents(store, tab_id, project_id).into_element()
                            }
                        },
                    )))
            },
        ))
}

/// The header: emoji, name, description, the live progress bar, the
/// linked scope chip, and the project menu (edit / rebind / trash).
fn project_header(store: Store, project_id: i64) -> impl IntoElement {
    let favorite = computed(move || store.project_is_favorite(project_id));
    let tasks = move || store.project_tasks(project_id);
    let progress = move || {
        let tasks = tasks();
        let done = tasks
            .iter()
            .filter(|a| a.task.status == TaskStatus::Done)
            .count();
        (done, tasks.len())
    };
    view()
        .flex_col()
        .gap_2()
        .px_5()
        .pt_4()
        .pb_3()
        .border_b_1()
        .border_color(tokens::border_subtle)
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_3()
                .child(
                    text(move || {
                        store
                            .project(project_id)
                            .map(|p| p.emoji)
                            .unwrap_or_else(|| "📌".into())
                    })
                    .text_size(px(30.0)),
                )
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .gap_1()
                        .child(
                            text(move || {
                                store
                                    .project(project_id)
                                    .map(|p| p.name)
                                    .unwrap_or_default()
                            })
                            .text_size(px(22.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(tokens::fg_primary),
                        )
                        .child(
                            text(move || {
                                store
                                    .project(project_id)
                                    .map(|p| p.description)
                                    .filter(|d| !d.is_empty())
                                    .unwrap_or_else(|| "这个项目还没有简介。".to_owned())
                            })
                            .text_size(px(12.0))
                            .text_color(tokens::fg_muted)
                            .number_of_lines(2),
                        ),
                )
                .child(
                    panel_icon_button(
                        move || {
                            if favorite.get() {
                                Icon::StarFilled
                            } else {
                                Icon::Star
                            }
                        },
                        "收藏项目",
                        move || store.set_project_favorite(project_id, !favorite.get_untracked()),
                    )
                    .selected(favorite)
                    .selected_style(|s| s.text_color(tokens::warning)),
                )
                .child(project_menu(store, project_id)),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_3()
                .child(dynamic(move || {
                    // A `when` branch is built only when its condition flips;
                    // the filled width must re-derive from `progress()` on every
                    // workspace change, so the bar is a dynamic region.
                    let (done, total) = progress();
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .h(px(5.0))
                        .flex_row()
                        .overflow_hidden()
                        .rounded_full()
                        .bg(tokens::control_bg)
                        .child(when(
                            move || done > 0,
                            move || {
                                view()
                                    .h_full()
                                    .rounded_full()
                                    .bg(tokens::positive)
                                    .flex_grow(done as f32)
                            },
                        ))
                        // The unfilled remainder is the fill's SIBLING: the
                        // two flex-grow weights split the track. Nesting it
                        // inside the fill made one child take the whole row
                        // (the bar read 100% whenever done > 0).
                        .child(view().flex_grow((total - done) as f32))
                }))
                .child(
                    text(move || {
                        let (done, total) = progress();
                        let percent = (done * 100).checked_div(total).unwrap_or(0);
                        format!("{}%", percent)
                    })
                    .text_size(px(12.0))
                    .tabular_nums()
                    .text_color(tokens::fg_muted),
                )
                .child(scope_chip(store, project_id)),
        )
}

/// Where the project's documents live: a chip naming the linked book (or
/// the linked grouping node inside it); unbound projects invite binding.
fn scope_chip(store: Store, project_id: i64) -> impl IntoElement {
    let target = move || store.project_document_target(project_id);
    view()
        .child(when(
            move || target().is_none(),
            move || {
                app_button(ButtonKind::Soft, "未关联知识库", move || {
                    store.open_project_editor(Some(project_id));
                })
            },
        ))
        .child(when(
            move || target().is_some(),
            move || {
                let label = move || -> SharedString {
                    match target() {
                        Some(target) => {
                            let book = store
                                .knowledge_base(target.book_id)
                                .map(|kb| kb.name)
                                .unwrap_or_else(|| "知识库".to_owned());
                            match target.group_node_id {
                                Some(node_id) => {
                                    let node = store
                                        .catalog_node(node_id)
                                        .map(|node| node.title)
                                        .unwrap_or_default();
                                    format!("{} / {}", book, node)
                                }
                                None => book,
                            }
                        }
                        None => String::new(),
                    }
                    .into()
                };
                view()
                    .on_aux_click(move |event: &AuxClickEvent| {
                        if event.button == AuxClickButton::Middle
                            && let Some(target) = target()
                        {
                            store.open_in_new_tab_route(crate::shell::tabs::Route::Book(
                                target.book_id,
                            ));
                        }
                    })
                    .child(app_button_with_icon(
                        ButtonKind::Ghost,
                        Icon::Books,
                        label,
                        move || {
                            if let Some(target) = target() {
                                store.open_book(target.book_id);
                            }
                        },
                    ))
            },
        ))
}

fn project_menu(store: Store, project_id: i64) -> impl IntoElement {
    app_menu()
        .popup_style(|s| popup_surface(s).w(px(180.0)))
        .trigger(panel_icon_button(Icon::More, "项目菜单", || {}))
        .child(app_menu_item("编辑与关联", move || {
            store.open_project_editor(Some(project_id))
        }))
        .child(app_menu_separator())
        .child(app_menu_danger_item("移入回收站", move || {
            store.trash_project(project_id)
        }))
}

/// The four sub-view pills (docs/ui-design.md §4.3).
fn sub_view_switch(
    store: Store,
    section: impl Fn() -> ProjectSection + Copy + 'static,
) -> impl IntoElement {
    nsh_base::tabs()
        .orientation(Axis::Horizontal)
        .accessibility_label("项目视图")
        .flex_row()
        .items_center()
        .gap_1()
        .px_5()
        .py_2()
        .border_b_1()
        .border_color(tokens::border_subtle)
        .indicator_style(|s| s.bottom(px(0.0)).h(px(2.0)).bg(tokens::accent))
        .children(
            [
                ProjectSection::Overview,
                ProjectSection::Tasks,
                ProjectSection::Board,
                ProjectSection::Documents,
            ]
            .into_iter()
            .map(|candidate| {
                let active = move || section() == candidate;
                nsh_base::tab()
                    .selected(active)
                    .on_press(move || store.set_project_section(candidate))
                    .accessibility_label(candidate.label())
                    .focus_visible(|s| s.outline(px(2.0)).outline_color(tokens::accent_ink))
                    .min_h(px(32.0))
                    .py_1()
                    .px_3()
                    .items_center()
                    .justify_center()
                    .rounded(tokens::radius_row())
                    .text_color(move || {
                        if active() {
                            tokens::fg_primary()
                        } else {
                            tokens::fg_muted()
                        }
                    })
                    .hover(|s| s.bg(tokens::control_hover))
                    .active(|s| s.opacity(0.8).scale(press_scale(0.97)))
                    .transition_colors()
                    .transition_transform()
                    .duration(tokens::ms(tokens::MOTION_FAST_MS))
                    .child(dynamic(move || {
                        if active() {
                            text(candidate.label())
                                .text_size(px(13.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .into_element()
                        } else {
                            text(candidate.label()).text_size(px(13.0)).into_element()
                        }
                    }))
                    .into_element()
            })
            .collect::<Vec<_>>(),
        )
}

// ---------------------------------------------------------------------
// 概览与里程碑
// ---------------------------------------------------------------------

fn overview(store: Store, project_id: i64) -> impl IntoElement {
    view().flex_1().min_h(px(0.0)).child(
        scroll().flex_1().child(
            view()
                .flex_col()
                .gap_4()
                .p_5()
                .max_w(px(860.0))
                .w_full()
                .self_center()
                .child(metrics(store, project_id))
                .child(milestones(store, project_id)),
        ),
    )
}

/// One key metric of the Overview (docs/kanon.html `.metrics`): a big
/// number over its label, separated from the next stat by a hairline.
fn metric(
    label: &'static str,
    value: impl Fn() -> usize + Copy + 'static,
    last: bool,
) -> impl IntoElement {
    let mut stat = view().flex_col().gap_1().pr(px(20.0));
    if !last {
        stat = stat.border_r_1().border_color(tokens::border_subtle);
    }
    stat.child(
        text(move || format!("{}", value()))
            .text_size(px(23.0))
            .tabular_nums()
            .font_weight(FontWeight::BOLD)
            .text_color(tokens::fg_primary),
    )
    .child(
        text(label)
            .text_size(px(11.0))
            .text_color(tokens::fg_muted),
    )
}

/// The key metrics: 总任务 / 进行中 / 已完成 / 关联文档.
fn metrics(store: Store, project_id: i64) -> impl IntoElement {
    let tasks = move || store.project_tasks(project_id);
    view()
        .flex_row()
        .items_center()
        .child(metric("总任务", move || tasks().len(), false))
        .child(metric(
            "进行中",
            move || {
                tasks()
                    .iter()
                    .filter(|a| a.task.status == TaskStatus::Doing)
                    .count()
            },
            false,
        ))
        .child(metric(
            "已完成",
            move || {
                tasks()
                    .iter()
                    .filter(|a| a.task.status == TaskStatus::Done)
                    .count()
            },
            false,
        ))
        .child(metric(
            "关联文档",
            move || store.project_document_count(project_id),
            true,
        ))
}

#[derive(Clone, Default, PartialEq, Eq)]
struct MilestoneEditDraft {
    title: String,
    date: String,
    error: Option<&'static str>,
}

/// The milestone list: one row per milestone with its target date, live
/// progress and the assigned Tasks, plus the inline add row. Deleting a
/// milestone clears the tasks' reference without deleting them
/// (ADR-0001).
fn milestones(store: Store, project_id: i64) -> impl IntoElement {
    let list_items = computed(move || store.milestones(project_id));
    let tasks = computed(move || store.project_tasks(project_id));
    let expanded = signal(HashSet::<i64>::new());
    let drafts = signal(HashMap::<i64, MilestoneEditDraft>::new());
    view()
        .flex_col()
        .gap_2()
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .child(section_heading("里程碑"))
                .child(
                    text(move || list_items.with(Vec::len).to_string())
                        .text_size(px(11.0))
                        .text_color(tokens::fg_muted),
                ),
        )
        .child(
            list(
                move || list_items.with(Vec::len),
                move |at| {
                    let milestone_id = move || {
                        list_items.with(|items| items.get(at.index()).map(|m| m.id))
                    };
                    milestone_row_reactive(
                        store,
                        milestone_id,
                        list_items,
                        tasks,
                        expanded,
                        drafts,
                    )
                },
            )
            .viewport(ListViewport::Parent)
            .test_id("project-milestones-list")
            .key_at(move |index| {
                list_items.with(|items| items.get(index).map_or(0, |m| m.id))
            })
            .estimated_item_size(px(52.0))
            .empty(empty_state(
                "还没有里程碑",
                "在下方添加第一个阶段性目标。",
            )),
        )
        .child(milestone_add_form(store, project_id))
}

fn milestone_row_reactive(
    store: Store,
    milestone_id: impl Fn() -> Option<i64> + Copy + 'static,
    list_items: Memo<Vec<Milestone>>,
    tasks: Memo<Vec<TaskAggregate>>,
    expanded: Signal<HashSet<i64>>,
    drafts: Signal<HashMap<i64, MilestoneEditDraft>>,
) -> impl IntoElement {
    let milestone = computed(move || {
        let id = milestone_id()?;
        list_items.with(|items| items.iter().find(|m| m.id == id).cloned())
    });
    let assigned = move || {
        let Some(id) = milestone_id() else {
            return Vec::new();
        };
        tasks.with(|items| {
            items
                .iter()
                .filter(|a| a.task.milestone_id == Some(id))
                .cloned()
                .collect::<Vec<_>>()
        })
    };
    let progress = move || {
        let Some(id) = milestone_id() else {
            return (0, 0);
        };
        tasks.with(|items| {
            let mut done = 0;
            let mut total = 0;
            for a in items.iter().filter(|a| a.task.milestone_id == Some(id)) {
                total += 1;
                if a.task.status == TaskStatus::Done {
                    done += 1;
                }
            }
            (done, total)
        })
    };
    let is_open = move || milestone_id().is_some_and(|id| expanded.with(|s| s.contains(&id)));
    let is_editing =
        move || milestone_id().is_some_and(|id| drafts.with(|map| map.contains_key(&id)));
    let toggle_open = move || {
        if let Some(id) = milestone_id() {
            expanded.update(|set| {
                if !set.remove(&id) {
                    set.insert(id);
                }
            });
        }
    };
    view()
        .flex_col()
        .gap_1()
        .py_2()
        .border_b_1()
        .border_color(tokens::border_subtle)
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    nsh_base::button()
                        .on_press(toggle_open)
                        .accessibility_label("切换里程碑任务清单")
                        .size(px(22.0))
                        .items_center()
                        .justify_center()
                        .rounded(tokens::radius_row())
                        .text_color(tokens::fg_muted)
                        .hover(|s| s.bg(tokens::control_hover))
                        .focus_visible(|s| s.outline(px(2.0)).outline_color(tokens::accent_ink))
                        .child(icon(
                            move || if is_open() { Icon::Down } else { Icon::Right },
                            px(12.0),
                        )),
                )
                .child(
                    nsh_base::button()
                        .on_press(toggle_open)
                        .accessibility_label("里程碑任务")
                        .items_center()
                        .flex_1()
                        .min_w(px(0.0))
                        .child(
                            text(move || {
                                milestone.with(|m| {
                                    m.as_ref().map_or_else(String::new, |m| m.title.clone())
                                })
                            })
                            .text_size(px(14.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(tokens::fg_primary)
                            .number_of_lines(1),
                        ),
                )
                .child(
                    text(move || {
                        milestone
                            .with(|m| m.as_ref().and_then(|m| m.target_date))
                            .map(|date| date.to_string())
                            .unwrap_or_default()
                    })
                    .text_size(px(11.0))
                    .tabular_nums()
                    .text_color(tokens::fg_muted),
                )
                .child(dynamic(move || {
                    let (done, total) = progress();
                    view()
                        .w(px(96.0))
                        .h(px(4.0))
                        .flex_row()
                        .overflow_hidden()
                        .rounded_full()
                        .bg(tokens::control_bg)
                        .child(when(
                            move || done > 0,
                            move || {
                                view()
                                    .h_full()
                                    .rounded_full()
                                    .bg(tokens::positive)
                                    .flex_grow(done as f32)
                            },
                        ))
                        // Sibling remainder, like the header bar: the two
                        // flex-grow weights split the track (nested, the
                        // fill took the whole row and read 100%).
                        .child(view().flex_grow((total - done) as f32))
                }))
                .child(
                    text(move || {
                        let (done, total) = progress();
                        format!("{}/{} 项完成", done, total)
                    })
                    .text_size(px(11.0))
                    .tabular_nums()
                    .text_color(tokens::fg_muted),
                )
                .child(
                    app_button(ButtonKind::Ghost, "编辑日期", move || {
                        if let Some(m) = milestone.get_untracked() {
                            drafts.update(|map| {
                                map.entry(m.id).or_insert_with(|| MilestoneEditDraft {
                                    title: m.title,
                                    date: m
                                        .target_date
                                        .map(|d| d.to_string())
                                        .unwrap_or_default(),
                                    error: None,
                                });
                            });
                        }
                    })
                    .accessibility_label(move || {
                        Some(
                            milestone
                                .with(|m| {
                                    m.as_ref()
                                        .map_or_else(String::new, |m| format!("编辑里程碑 {}", m.title))
                                })
                                .into(),
                        )
                    }),
                )
                .child(
                    nsh_base::button()
                        .on_press(move || {
                            if let Some(id) = milestone_id() {
                                expanded.update(|set| {
                                    set.remove(&id);
                                });
                                drafts.update(|map| {
                                    map.remove(&id);
                                });
                                store.delete_milestone(id);
                            }
                        })
                        .accessibility_label("删除里程碑")
                        .size(px(22.0))
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .text_color(tokens::fg_muted)
                        .hover(|s| s.bg(tokens::control_hover).text_color(tokens::danger))
                        .focus_visible(|s| s.outline(px(2.0)).outline_color(tokens::accent_ink))
                        .child(icon(Icon::Close, px(12.0))),
                ),
        )
        .child(when(is_editing, move || {
            milestone_edit_form(store, milestone_id, drafts)
        }))
        .child(when(
            move || is_open() && assigned().is_empty(),
            move || {
                text("在任务详情中为任务选择此里程碑。")
                    .text_size(px(11.0))
                    .text_color(tokens::fg_muted)
            },
        ))
        .child(when(is_open, move || {
            dynamic(move || {
                view().flex_col().gap(px(2.0)).children(
                    assigned()
                        .into_iter()
                        .map(|aggregate| task_row(store, aggregate.task.id).into_element())
                        .collect::<Vec<_>>(),
                )
            })
        }))
}

fn milestone_edit_form(
    store: Store,
    milestone_id: impl Fn() -> Option<i64> + Copy + 'static,
    drafts: Signal<HashMap<i64, MilestoneEditDraft>>,
) -> impl IntoElement {
    let submit = move || {
        let Some(id) = milestone_id() else {
            return;
        };
        let Some(current) = drafts.with_untracked(|map| map.get(&id).cloned()) else {
            return;
        };
        let target = {
            let trimmed = current.date.trim();
            if trimmed.is_empty() {
                Some(None)
            } else {
                LocalDate::parse(trimmed).map(Some)
            }
        };
        let Some(target) = target else {
            drafts.update(|map| {
                if let Some(entry) = map.get_mut(&id) {
                    entry.error = Some(DATE_CORRECTION);
                }
            });
            return;
        };
        let trimmed_title = current.title.trim();
        if trimmed_title.is_empty() {
            drafts.update(|map| {
                if let Some(entry) = map.get_mut(&id) {
                    entry.error = Some("请输入里程碑名称。");
                }
            });
            return;
        }
        if store.update_milestone(id, trimmed_title, target) {
            drafts.update(|map| {
                map.remove(&id);
            });
        } else {
            drafts.update(|map| {
                if let Some(entry) = map.get_mut(&id) {
                    entry.error = Some("无法保存里程碑，请重试。");
                }
            });
        }
    };
    view()
        .gap_1()
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    input_field(
                        "里程碑名称",
                        move || {
                            milestone_id()
                                .and_then(|id| drafts.with(|map| map.get(&id).map(|d| d.title.clone())))
                                .unwrap_or_default()
                        },
                        move |value| {
                            if let Some(id) = milestone_id() {
                                drafts.update(|map| {
                                    if let Some(entry) = map.get_mut(&id) {
                                        entry.title = value.to_owned();
                                        entry.error = None;
                                    }
                                });
                            }
                        },
                    )
                    .label("里程碑名称")
                    .submit_behavior(nsh_core::element::SubmitBehavior::Submit)
                    .on_submit(move |_: &str| submit()),
                )
                .child(
                    input_field(
                        "目标日期（可选，YYYY-MM-DD）",
                        move || {
                            milestone_id()
                                .and_then(|id| drafts.with(|map| map.get(&id).map(|d| d.date.clone())))
                                .unwrap_or_default()
                        },
                        move |value| {
                            if let Some(id) = milestone_id() {
                                drafts.update(|map| {
                                    if let Some(entry) = map.get_mut(&id) {
                                        entry.date = value.to_owned();
                                        entry.error = None;
                                    }
                                });
                            }
                        },
                    )
                    .label("目标日期")
                    .auto_focus(true)
                    .submit_behavior(nsh_core::element::SubmitBehavior::Submit)
                    .on_submit(move |_: &str| submit()),
                )
                .child(app_button(ButtonKind::Ghost, "取消", move || {
                    if let Some(id) = milestone_id() {
                        drafts.update(|map| {
                            map.remove(&id);
                        });
                    }
                }))
                .child(app_button(ButtonKind::Positive, "保存里程碑", submit).test_id("milestone-save")),
        )
        .child(field_error(move || {
            milestone_id().and_then(|id| drafts.with(|map| map.get(&id).and_then(|d| d.error)))
        }))
}

fn milestone_add_form(store: Store, project_id: i64) -> impl IntoElement {
    let title = signal(String::new());
    let date = signal(String::new());
    let error = signal(None);
    let submit = move || {
        let target = date.with_untracked(|draft| {
            let draft = draft.trim();
            if draft.is_empty() {
                Some(None)
            } else {
                LocalDate::parse(draft).map(Some)
            }
        });
        let Some(target) = target else {
            error.set(Some(DATE_CORRECTION));
            return;
        };
        let saved = title.with_untracked(|draft| {
            let draft = draft.trim();
            if draft.is_empty() {
                return Err("请输入里程碑名称。");
            }
            store
                .create_milestone(project_id, draft, target)
                .then_some(())
                .ok_or("无法保存里程碑，请重试。")
        });
        match saved {
            Err(message) => error.set(Some(message)),
            Ok(()) => {
                title.set(String::new());
                date.set(String::new());
                error.set(None);
            }
        }
    };
    view()
        .gap_1()
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    input_field("里程碑名称，回车添加", move || title.get(), move |value| {
                        title.set(value.to_owned());
                        error.set(None);
                    })
                    .label("里程碑名称，回车添加")
                    .submit_behavior(nsh_core::element::SubmitBehavior::Submit)
                    .on_submit(move |_: &str| submit()),
                )
                .child(
                    input_field(
                        "目标日期（可选，YYYY-MM-DD）",
                        move || date.get(),
                        move |value| {
                            date.set(value.to_owned());
                            error.set(None);
                        },
                    )
                    .label("新里程碑目标日期")
                    .submit_behavior(nsh_core::element::SubmitBehavior::Submit)
                    .on_submit(move |_: &str| submit()),
                )
                .child(app_button(ButtonKind::Positive, "添加里程碑", submit).test_id("milestone-add")),
        )
        .child(field_error(move || error.get()))
}

// ---------------------------------------------------------------------
// 任务列表
// ---------------------------------------------------------------------

#[derive(Clone, PartialEq, Eq)]
enum ProjectTaskRow {
    Header {
        group_key: ProjectTaskGroupKey,
        title: String,
        count: usize,
    },
    Task(i64),
}

#[derive(Clone, Copy, Hash, PartialEq, Eq)]
enum ProjectTaskGroupKey {
    Status(&'static str),
    Milestone(i64),
    UnassignedMilestone,
}

#[derive(Hash, PartialEq, Eq)]
enum ProjectTaskRowKey {
    Header(ProjectTaskGroupKey),
    Task(i64),
}

impl ProjectTaskRow {
    fn key(&self) -> ProjectTaskRowKey {
        match self {
            Self::Header { group_key, .. } => ProjectTaskRowKey::Header(*group_key),
            Self::Task(id) => ProjectTaskRowKey::Task(*id),
        }
    }
}

/// The project task list, with a status filter independent of grouping.
fn task_list(store: Store, project_id: i64) -> impl IntoElement {
    let draft = signal(String::new());
    let filter = signal(None::<TaskStatus>);
    let by_milestone = signal(false);
    let field_ref = element_ref();
    let submit = move |text: &str| {
        if store.create_project_task(project_id, text).is_some() {
            draft.set(String::new());
        }
    };
    let tasks = computed(move || store.project_tasks(project_id));
    let states = [
        TaskStatus::Todo,
        TaskStatus::Doing,
        TaskStatus::Done,
        TaskStatus::Cancelled,
    ];
    let rows = computed(move || {
        let status = filter.get();
        let group_by_milestone = by_milestone.get();
        let milestones = if group_by_milestone {
            store.milestones(project_id)
        } else {
            Vec::new()
        };
        tasks.with(|items| {
            let mut flat = Vec::new();
            let push_group = |flat: &mut Vec<ProjectTaskRow>,
                              group_key: ProjectTaskGroupKey,
                              title: String,
                              matching: Vec<i64>| {
                if matching.is_empty() {
                    return;
                }
                flat.push(ProjectTaskRow::Header {
                    group_key,
                    title,
                    count: matching.len(),
                });
                flat.extend(matching.into_iter().map(ProjectTaskRow::Task));
            };
            if !group_by_milestone {
                for state in states {
                    if status.is_some_and(|wanted| wanted != state) {
                        continue;
                    }
                    let matching = items
                        .iter()
                        .filter(|item| item.task.status == state)
                        .map(|item| item.task.id)
                        .collect::<Vec<_>>();
                    push_group(
                        &mut flat,
                        ProjectTaskGroupKey::Status(state.as_str()),
                        state.label().to_owned(),
                        matching,
                    );
                }
            } else {
                for milestone in milestones {
                    let matching = items
                        .iter()
                        .filter(|item| {
                            status.is_none_or(|wanted| item.task.status == wanted)
                                && item.task.milestone_id == Some(milestone.id)
                        })
                        .map(|item| item.task.id)
                        .collect::<Vec<_>>();
                    push_group(
                        &mut flat,
                        ProjectTaskGroupKey::Milestone(milestone.id),
                        milestone.title,
                        matching,
                    );
                }
                let unassigned = items
                    .iter()
                    .filter(|item| {
                        status.is_none_or(|wanted| item.task.status == wanted)
                            && item.task.milestone_id.is_none()
                    })
                    .map(|item| item.task.id)
                    .collect::<Vec<_>>();
                push_group(
                    &mut flat,
                    ProjectTaskGroupKey::UnassignedMilestone,
                    "未分配里程碑".to_owned(),
                    unassigned,
                );
            }
            flat
        })
    });
    let header_content = view()
        .max_w(px(860.0))
        .w_full()
        .self_center()
        .flex_col()
        .gap_2()
        .pb_2()
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(submit_field(
                    "添加项目任务，回车创建",
                    &field_ref,
                    move || draft.get(),
                    move |text: &str| draft.set(text.to_owned()),
                    submit,
                ))
                .child(
                    app_button(ButtonKind::Positive, "添加任务", move || {
                        field_ref.commit_composition();
                        submit(&draft.get_untracked())
                    })
                    .test_id("project-quick-add"),
                ),
        )
        .child(segmented_control(
            "筛选项目任务",
            SegmentedKind::Pills,
            false,
            [None]
                .into_iter()
                .chain(states.map(Some))
                .map(|status| {
                    let label = status.map_or("全部", TaskStatus::label);
                    SegmentedOption::new(status, label)
                        .accessibility_label(format!("筛选项目任务 {label}"))
                })
                .collect(),
            move || filter.get(),
            move |status| filter.set(status),
        ))
        .child(segmented_control(
            "项目任务分组",
            SegmentedKind::Pills,
            false,
            vec![
                SegmentedOption::new(false, "按状态分组"),
                SegmentedOption::new(true, "按里程碑分组"),
            ],
            move || by_milestone.get(),
            move |choice| by_milestone.set(choice),
        ));

    view().flex_1().min_h(px(0.0)).flex_col().child(
        list(
            move || rows.with(Vec::len),
            move |at| {
                let row = computed(move || rows.with(|r| r.get(at.index()).cloned()));
                let is_header =
                    move || row.with(|r| matches!(r, Some(ProjectTaskRow::Header { .. })));
                let header_title = move || {
                    row.with(|r| match r {
                        Some(ProjectTaskRow::Header { title, .. }) => title.clone(),
                        _ => String::new(),
                    })
                };
                let header_count = move || {
                    row.with(|r| match r {
                        Some(ProjectTaskRow::Header { count, .. }) => *count,
                        _ => 0,
                    })
                };
                let task_id = move || {
                    row.with(|r| match r {
                        Some(ProjectTaskRow::Task(id)) => Some(*id),
                        _ => None,
                    })
                };
                view()
                    .max_w(px(860.0))
                    .w_full()
                    .self_center()
                    .child(when(is_header, move || {
                        view()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .pt_2()
                            .child(section_heading(header_title))
                            .child(
                                text(move || header_count().to_string())
                                    .text_size(px(11.0))
                                    .tabular_nums()
                                    .text_color(tokens::fg_muted),
                            )
                    }))
                    .child(when(
                        move || task_id().is_some(),
                        move || task_row_reactive(store, task_id),
                    ))
            },
        )
        .test_id("project-task-list")
        .flex_1()
        .min_h(px(0.0))
        .key_at(move |index| rows.with(|r| r.get(index).map(ProjectTaskRow::key)))
        .estimated_item_size(px(48.0))
        .row_gap(px(4.0))
        .content_padding(px(20.0))
        .header(header_content)
        .empty(
            view()
                .max_w(px(860.0))
                .w_full()
                .self_center()
                .child(when(
                    move || tasks.with(Vec::is_empty),
                    || empty_state("这个项目还没有任务", "在上方输入一条任务开始推进项目。"),
                ))
                .child(when(
                    move || !tasks.with(Vec::is_empty),
                    || empty_state("没有符合筛选的项目任务", "选择其他任务状态查看。"),
                )),
        ),
    )
}

// ---------------------------------------------------------------------
// 看板
// ---------------------------------------------------------------------

/// The kanban: one lane per status (`todo`/`doing`/`done`, plus `cancel`
/// only while the project holds cancelled tasks — the optional column).
/// Cards move across lanes via native view-to-view DnD (`drag_value` +
/// `drag_preview` + `can_drop` + `on_drop`) or through their 移动 menu.
fn board(store: Store, project_id: i64) -> impl IntoElement {
    let tasks = computed(move || store.project_tasks(project_id));
    let lane_memo = |status: TaskStatus| {
        computed(move || {
            tasks.with(|items| {
                items
                    .iter()
                    .filter(|a| a.task.status == status)
                    .cloned()
                    .collect::<Vec<_>>()
            })
        })
    };
    let todo_items = lane_memo(TaskStatus::Todo);
    let doing_items = lane_memo(TaskStatus::Doing);
    let done_items = lane_memo(TaskStatus::Done);
    let cancel_items = lane_memo(TaskStatus::Cancelled);
    let drag = BoardDrag::new();
    view()
        .flex_1()
        .min_w(px(0.0))
        .min_h(px(0.0))
        .flex_row()
        .items_stretch()
        .gap_3()
        .p_5()
        .can_drop(|value: &DragValue| value.downcast_ref::<BoardCardDrag>().is_some())
        .on_drag_enter(move |event: &DragEvent| {
            if let Some(dragged) = event.value.downcast_ref::<BoardCardDrag>() {
                drag.enter(dragged.task_id);
            }
            drag.over.set(None);
        })
        .on_drag_leave(move |_: &DragEvent| {
            drag.schedule_leave_clear();
        })
        .on_drop(move |_: &DragEvent| {
            drag.clear();
        })
        .child(lane_column(store, "待办", TaskStatus::Todo, todo_items, drag))
        .child(lane_column(store, "进行中", TaskStatus::Doing, doing_items, drag))
        .child(lane_column(store, "已完成", TaskStatus::Done, done_items, drag))
        .child(when(
            move || !cancel_items.with(Vec::is_empty),
            move || lane_column(store, "已取消", TaskStatus::Cancelled, cancel_items, drag),
        ))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct BoardCardDrag {
    task_id: i64,
    from_status: TaskStatus,
}

/// Shared native drag state across the kanban columns.
#[derive(Clone, Copy)]
struct BoardDrag {
    active: Signal<Option<i64>>,
    over: Signal<Option<TaskStatus>>,
    seq: Signal<u64>,
    owner: Owner,
}

impl BoardDrag {
    fn new() -> Self {
        Self {
            active: signal(None),
            over: signal(None),
            seq: signal(0),
            owner: Owner::current(),
        }
    }

    fn enter(self, dragged: i64) {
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
        self.over.set(None);
    }
}

fn lane_column(
    store: Store,
    title: &'static str,
    status: TaskStatus,
    items: Memo<Vec<TaskAggregate>>,
    drag: BoardDrag,
) -> impl IntoElement {
    // The prototype's `.lane`: equal-width flexible columns sharing the
    // board's height, each with a virtualized card list.
    view()
        .flex_1()
        .min_w(px(180.0))
        .min_h(px(240.0))
        .flex_col()
        .gap_2()
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .px_1()
                .child(
                    text(title)
                        .text_size(px(13.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(tokens::fg_primary),
                )
                .child(
                    text(move || format!("{}", items.with(Vec::len)))
                        .text_size(px(11.0))
                        .tabular_nums()
                        .text_color(tokens::fg_muted),
                ),
        )
        .child(
            view()
                .flex_1()
                .min_h(px(240.0))
                .flex_col()
                .p_2()
                .rounded(tokens::radius_card())
                .bg(move || {
                    let over = drag.over.get();
                    if over == Some(status) {
                        tokens::accent_soft()
                    } else {
                        tokens::panel_subtle()
                    }
                })
                .test_id(&format!("kanban-{}", status.as_str()))
                .child(when(
                    move || drag.over.get() == Some(status),
                    || {
                        view()
                            .test_id("kanban-hover-active")
                            .pointer_events(PointerEvents::None)
                            .absolute()
                            .inset_0()
                    },
                ))
                .can_drop(move |value: &DragValue| {
                    value
                        .downcast_ref::<BoardCardDrag>()
                        .is_some_and(|dragged| dragged.from_status != status)
                })
                .on_drag_enter(move |event: &DragEvent| {
                    if let Some(dragged) = event.value.downcast_ref::<BoardCardDrag>() {
                        drag.enter(dragged.task_id);
                    }
                    drag.over.set(Some(status));
                })
                .on_drag_over(move |event: &DragEvent| {
                    if let Some(dragged) = event.value.downcast_ref::<BoardCardDrag>() {
                        drag.enter(dragged.task_id);
                    }
                    drag.over.set(Some(status));
                })
                .on_drag_leave(move |_: &DragEvent| {
                    if drag.over.get_untracked() == Some(status) {
                        drag.over.set(None);
                    }
                    drag.schedule_leave_clear();
                })
                .on_drop(move |event: &DragEvent| {
                    if let Some(dragged) = event.value.downcast_ref::<BoardCardDrag>()
                        && dragged.from_status != status
                    {
                        store.set_task_status(dragged.task_id, status);
                    }
                    drag.clear();
                })
                .child(
                    list(
                        move || items.with(Vec::len),
                        move |at| {
                            let card =
                                computed(move || items.with(|rows| rows.get(at.index()).cloned()));
                            board_card(store, card, status, drag)
                        },
                    )
                    .test_id(&format!("kanban-list-{}", status.as_str()))
                    .flex_1()
                    .min_h(px(0.0))
                    .key_at(move |index| {
                        items.with(|rows| rows.get(index).map_or(0, |a| a.task.id))
                    })
                    .estimated_item_size(px(76.0))
                    .row_gap(px(8.0))
                    .empty(
                        text("暂无任务")
                            .text_size(px(12.0))
                            .text_color(tokens::fg_muted)
                            .p_2(),
                    ),
                ),
        )
}

/// One kanban card (recycled by the column's virtualized `list()`): all
/// fields read `card` reactively without snapshotting at cell creation.
fn board_card(
    store: Store,
    card: Memo<Option<TaskAggregate>>,
    current: TaskStatus,
    drag: BoardDrag,
) -> impl IntoElement {
    let task_id = move || card.with(|c| c.as_ref().map(|a| a.task.id));
    let title = move || {
        card.with(|c| {
            c.as_ref()
                .map_or_else(String::new, |a| a.task.title.clone())
        })
    };
    let due = move || card.with(|c| c.as_ref().and_then(|a| a.task.due_date));
    let priority = move || {
        card.with(|c| {
            c.as_ref()
                .map_or(Priority::None, |a| a.task.priority)
        })
    };
    let overdue = computed(move || {
        card.with(|c| {
            c.as_ref()
                .is_some_and(|a| a.task.is_overdue_at(store.now()))
        })
    });
    let subtask_counts = move || {
        card.with(|c| {
            c.as_ref()
                .map_or((0, 0), |a| crate::domain::Task::subtask_progress(&a.subtasks))
        })
    };
    let document = computed(move || {
        task_id().and_then(|id| store.task_documents(id, Some(1)).into_iter().next())
    });
    view()
        .test_id("kanban-card")
        .flex_col()
        .gap_1()
        .p_2()
        .rounded(tokens::radius_row())
        .border_1()
        .border_color(tokens::border_subtle)
        .bg(move || theme().card)
        .drag_value(move || {
            task_id().map_or_else(DragValue::default, |id| {
                DragValue::new(BoardCardDrag {
                    task_id: id,
                    from_status: current,
                })
            })
        })
        .drag_preview(drag_preview_capsule(Icon::Tasks, move || {
            SharedString::from(title())
        }))
        .opacity(move || {
            let active = drag.active.get();
            if active.is_some() && active == task_id() {
                0.4_f32
            } else {
                1.0_f32
            }
        })
        .child(
            view()
                .flex_row()
                .items_start()
                .gap_1()
                .child(
                    nsh_base::button()
                        .on_press(move || {
                            if let Some(id) = task_id() {
                                store.open_task(id);
                            }
                        })
                        .accessibility_label(move || Some(format!("打开任务 {}", title()).into()))
                        .flex_1()
                        .min_w(px(0.0))
                        .items_start()
                        .child(
                            text(title)
                                .text_size(px(13.0))
                                .text_color(tokens::fg_primary)
                                .number_of_lines(2),
                        ),
                )
                .child(card_move_menu(store, task_id, current, title)),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .flex_wrap()
                .child(when(
                    move || due().is_some(),
                    move || {
                        text(move || due().map(|d| d.to_string()).unwrap_or_default())
                            .text_size(px(11.0))
                            .text_color(move || {
                                if overdue.get() {
                                    tokens::danger()
                                } else {
                                    tokens::fg_muted()
                                }
                            })
                    },
                ))
                .child(when(
                    move || priority() == Priority::High,
                    || {
                        text("高优先级")
                            .text_size(px(11.0))
                            .text_color(tokens::warning)
                    },
                ))
                .child(when(
                    move || subtask_counts().1 > 0,
                    move || {
                        text(move || {
                            let (done_subs, total_subs) = subtask_counts();
                            format!("{done_subs}/{total_subs}")
                        })
                        .text_size(px(11.0))
                        .tabular_nums()
                        .text_color(tokens::fg_muted)
                    },
                ))
                .child(dynamic(move || {
                    document.get().map(|(document_id, document_title)| {
                        let label = format!("关联文档 {document_title}");
                        app_button(ButtonKind::Ghost, document_title, move || {
                            store.open_document(document_id)
                        })
                        .accessibility_label(label)
                        .min_h(px(22.0))
                        .py_0p5()
                        .px_2()
                    })
                })),
        )
}

/// The card's move menu: every status but the current one.
fn card_move_menu(
    store: Store,
    task_id: impl Fn() -> Option<i64> + Copy + 'static,
    current: TaskStatus,
    title: impl Fn() -> String + Copy + 'static,
) -> impl IntoElement {
    let targets = [
        TaskStatus::Todo,
        TaskStatus::Doing,
        TaskStatus::Done,
        TaskStatus::Cancelled,
    ]
    .into_iter()
    .filter(|status| *status != current)
    .collect::<Vec<_>>();
    app_menu()
        .popup_style(|s| popup_surface(s).w(px(160.0)))
        .trigger(
            panel_icon_button(Icon::More, "移动", || {})
                .accessibility_label(move || Some(format!("移动 {}", title()).into())),
        )
        .children(
            targets
                .into_iter()
                .map(|status| {
                    app_menu_item(format!("移到{}", status.label()), move || {
                        if let Some(id) = task_id() {
                            store.set_task_status(id, status);
                        }
                    })
                    .into_element()
                })
                .collect::<Vec<_>>(),
        )
}

// ---------------------------------------------------------------------
// 关联文档
// ---------------------------------------------------------------------

/// The Linked Documents sub-view (ADR-0001). Bound projects reuse the
/// Knowledge Base catalog sidebar plus the document canvas; the unbound
/// and trashed-link states explain themselves with their actions.
fn documents(store: Store, tab_id: u64, project_id: i64) -> impl IntoElement {
    view()
        .flex_1()
        .min_w(px(0.0))
        .min_h(px(0.0))
        .child(when(
            move || store.project_document_target(project_id).is_none(),
            move || unbound_documents(store, project_id),
        ))
        .child(when(
            move || {
                store.project_document_target(project_id).is_some()
                    && store.project_link_in_trash(project_id)
            },
            move || trashed_link_notice(store, project_id),
        ))
        .child(when(
            move || {
                store.project_document_target(project_id).is_some()
                    && !store.project_link_in_trash(project_id)
            },
            move || linked_documents(store, tab_id, project_id),
        ))
}

/// The unbound state: offer binding an existing book/node or the
/// one-click same-named book (ADR-0001).
fn unbound_documents(store: Store, project_id: i64) -> impl IntoElement {
    let name = move || {
        store
            .project(project_id)
            .map(|p| p.name)
            .unwrap_or_default()
    };
    view().flex_1().items_center().justify_center().child(
        view()
            .flex_col()
            .gap_3()
            .items_center()
            .max_w(px(420.0))
            .child(
                text("还没有关联知识库")
                    .text_size(px(18.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(tokens::fg_primary),
            )
            .child(
                text("项目本身不存放文档：把项目关联到一本知识库或其中一个目录分组，这里就会出现项目的文档树。")
                    .text_size(px(12.0))
                    .text_color(tokens::fg_muted),
            )
            .child(
                view()
                    .flex_row()
                    .gap_2()
                    .child(
                        app_button(ButtonKind::Primary, "绑定已有知识库", move || {
                            store.open_project_editor(Some(project_id));
                        })
                        .test_id("project-bind"),
                    )
                    .child(
                        app_button(ButtonKind::Soft, "一键创建同名知识库", move || {
                            store.bind_project_new_book(project_id);
                        })
                        .test_id("project-bind-new-book"),
                    ),
            )
            .child(
                text(move || format!("将创建与项目同名的知识库「{}」", name()))
                    .text_size(px(11.0))
                    .text_color(tokens::fg_muted),
            ),
    )
}

/// The recoverable binding: restore the book or grouping node, or rebind.
fn trashed_link_notice(store: Store, project_id: i64) -> impl IntoElement {
    let target = move || store.project_document_target(project_id);
    let book_in_trash = move || target().is_some_and(|target| store.book_in_trash(target.book_id));
    view().flex_1().items_center().justify_center().child(
        view()
            .flex_col()
            .gap_3()
            .items_center()
            .max_w(px(460.0))
            .px_5()
            .py_4()
            .rounded(tokens::radius_card())
            .border_1()
            .border_color(tokens::warning)
            .bg(move || theme().card)
            .child(icon(Icon::Warning, px(28.0)).text_color(tokens::warning))
            .child(
                text(move || {
                    let Some(target) = target() else { return String::new() };
                    if book_in_trash() {
                        let name = store.knowledge_base(target.book_id).map(|book| book.name).unwrap_or_default();
                        format!("关联知识库「{name}」在回收站中")
                    } else {
                        let title = target.group_node_id.and_then(|id| store.catalog_node(id)).map(|node| node.title).unwrap_or_default();
                        format!("关联目录「{title}」在回收站中")
                    }
                })
                .text_size(px(16.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(tokens::fg_primary),
            )
            .child(
                text("项目仍保持绑定。恢复关联位置后可继续新建文档，也可以改绑到其他知识库或目录分组。")
                    .text_size(px(12.0))
                    .text_color(tokens::fg_muted),
            )
            .child(
                view()
                    .flex_row()
                    .gap_2()
                    .child(
                        crate::ui::controls::app_button_with(
                            ButtonKind::Positive,
                            move || (if book_in_trash() { "恢复知识库" } else { "恢复目录" }).into(),
                            move || {
                                if let Some(target) = target() {
                                    if book_in_trash() {
                                        store.restore_knowledge_base(target.book_id);
                                    } else if let Some(id) = target.group_node_id {
                                        store.restore_catalog_node(id);
                                    }
                                }
                            },
                        ).test_id("project-restore-node"),
                    )
                    .child(
                        app_button(ButtonKind::Soft, "改绑", move || {
                            store.open_project_editor(Some(project_id));
                        })
                        .test_id("project-rebind"),
                    ),
            ),
    )
}

/// The bound state: the catalog sidebar on the left, the document
/// canvas (or the scoped book home) on the right — the book shell's layout with
/// the Project's navigation rules (docs/ui-design.md §3.4).
fn linked_documents(store: Store, tab_id: u64, project_id: i64) -> impl IntoElement {
    let narrow = move || window().width.0 < NARROW_BREAKPOINT;
    let drawer = signal(false);
    let hidden = move || store.catalog_hidden(tab_id);
    let on_close = move || {
        if narrow() {
            drawer.set(false);
        } else {
            store.set_catalog_hidden(tab_id, true);
        }
    };
    view()
        .flex_1()
        .min_w(px(0.0))
        .min_h(px(0.0))
        .flex_row()
        .child(when(
            move || !narrow() && !hidden(),
            move || {
                each(
                    move || vec![linked_catalog_key(store, tab_id, project_id)],
                    |key: &(i64, Option<i64>, Option<i64>)| *key,
                    move |key, _index| {
                        let (book_id, group_node, doc) = key.get();
                        kb::catalog_sidebar(
                            store,
                            book_id,
                            match doc {
                                Some(doc) => CatalogFocus::Document(doc),
                                None => CatalogFocus::Home,
                            },
                            false,
                            on_close,
                            CatalogNav::Project {
                                linked_node: group_node,
                            },
                        )
                        .w(px(kb::CATALOG_W))
                        .test_id("catalog-inline")
                        .into_element()
                    },
                )
            },
        ))
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .min_h(px(0.0))
                .relative()
                .flex_col()
                .child(when(
                    move || narrow() || hidden(),
                    move || {
                        kb::catalog_reopen(move || {
                            if narrow() {
                                drawer.set(true);
                            } else {
                                store.set_catalog_hidden(tab_id, false);
                            }
                        })
                    },
                ))
                .child(each(
                    move || {
                        visible_document(store, tab_id)
                            .into_iter()
                            .collect::<Vec<_>>()
                    },
                    |doc_id: &i64| *doc_id,
                    move |doc_id, _index| {
                        kb::document_view(store, tab_id, doc_id.get()).into_element()
                    },
                ))
                .child(when(
                    move || visible_document(store, tab_id).is_none(),
                    move || {
                        // The no-document-open state IS the book home of
                        // the linked scope (docs/kanon.html `bookHome`
                        // with the grouping-node root), not a separate
                        // empty state.
                        let target = store.project_document_target(project_id);
                        let scope = target.and_then(|target| target.group_node_id);
                        let book_id = target.map(|target| target.book_id).unwrap_or_default();
                        kb::book_home(
                            store,
                            book_id,
                            scope,
                            CatalogNav::Project { linked_node: scope },
                        )
                    },
                ))
                .child(when(
                    move || narrow() && drawer.get(),
                    move || {
                        on_key_with(
                            "escape",
                            nsh_core::element::KeyOptions {
                                when: nsh_core::keymap::When::Always,
                                ..Default::default()
                            },
                            move |_| drawer.set(false),
                        );
                        view()
                            .absolute()
                            .inset_0()
                            .flex_row()
                            .child(
                                nsh_base::button()
                                    .on_press(on_close)
                                    .flex_1()
                                    .bg(move || theme().background.opacity(0.35))
                                    .accessibility_label("关闭目录"),
                            )
                            .child(each(
                                move || vec![linked_catalog_key(store, tab_id, project_id)],
                                |key: &(i64, Option<i64>, Option<i64>)| *key,
                                move |key, _index| {
                                    let (book_id, group_node, doc) = key.get();
                                    kb::catalog_sidebar(
                                        store,
                                        book_id,
                                        match doc {
                                            Some(doc) => CatalogFocus::Document(doc),
                                            None => CatalogFocus::Home,
                                        },
                                        true,
                                        on_close,
                                        CatalogNav::Project {
                                            linked_node: group_node,
                                        },
                                    )
                                    .w(px(kb::CATALOG_W))
                                    .shadow_lg()
                                    .test_id("catalog-overlay")
                                    .into_element()
                                },
                            ))
                    },
                )),
        )
}

/// The keyed identity of the Linked Documents chrome: the binding
/// target (book + grouping node) and the open document. The sidebar and
/// the canvas rebuild when — and only when — this identity changes
/// (switching documents inside the sub-view, rebinding): a `when`
/// branch would bake the first visible document until the condition
/// flips back.
fn linked_catalog_key(
    store: Store,
    tab_id: u64,
    project_id: i64,
) -> (i64, Option<i64>, Option<i64>) {
    let target = store.project_document_target(project_id);
    let book_id = target.map(|target| target.book_id).unwrap_or_default();
    let group_node = target.and_then(|target| target.group_node_id);
    (book_id, group_node, visible_document(store, tab_id))
}

/// The document open in this tab's Linked Documents sub-view, when it
/// still exists and its tree row is not trashed.
fn visible_document(store: Store, tab_id: u64) -> Option<i64> {
    let doc_id = store.project_document_of(tab_id)?;
    store.document(doc_id)?;
    let node = store.catalog_node_of_document(doc_id)?;
    if store.catalog_node_is_trashed(node.id) {
        return None;
    }
    Some(doc_id)
}

// ---------------------------------------------------------------------
// The Project editor (creation and rebinding)
// ---------------------------------------------------------------------

/// How the editor binds the Project's documents.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BindMode {
    None,
    WholeBook,
    Node,
    NewBook,
}

/// The full-page Project editor: name, description, color/emoji, and the
/// ADR-0001 binding choice (none / a book / a grouping node / a new
/// same-named book). `editing == None` creates; `Some(id)` rebinds.
pub fn project_editor_view(store: Store, editing: Option<i64>) -> impl IntoElement {
    let existing = editing.and_then(|id| store.project(id));
    let name = signal(
        existing
            .as_ref()
            .map(|p| p.name.clone())
            .unwrap_or_default(),
    );
    let description = signal(
        existing
            .as_ref()
            .map(|p| p.description.clone())
            .unwrap_or_default(),
    );
    let color = signal(
        existing
            .as_ref()
            .map(|p| p.color.clone())
            .unwrap_or_else(|| COLORS[0].0.to_owned()),
    );
    let emoji = signal(
        existing
            .as_ref()
            .map(|p| p.emoji.clone())
            .unwrap_or_else(|| EMOJIS[0].to_owned()),
    );
    let mode = signal(
        match existing.as_ref().and_then(|p| p.linked_group_node_id) {
            Some(_) => BindMode::Node,
            None => match existing.as_ref().and_then(|p| p.linked_book_id) {
                Some(_) => BindMode::WholeBook,
                None => BindMode::None,
            },
        },
    );
    let book_sel = signal(existing.as_ref().and_then(|p| p.linked_book_id));
    let node_sel = signal(existing.as_ref().and_then(|p| p.linked_group_node_id));
    let title = if editing.is_some() {
        "编辑项目"
    } else {
        "新建项目"
    };

    view().flex_1().min_h(px(0.0)).child(
        scroll().flex_1().child(
            view()
                .flex_col()
                .gap_4()
                .p_5()
                .max_w(px(640.0))
                .w_full()
                .self_center()
                .child(
                    text(title)
                        .text_size(px(22.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(tokens::fg_primary),
                )
                .child(
                    view()
                        .flex_col()
                        .gap_1()
                        .child(section_heading("名称"))
                        .child(
                            input_field(
                                "项目名称",
                                move || name.get(),
                                move |text: &str| name.set(text.to_owned()),
                            )
                            .label("项目名称"),
                        ),
                )
                .child(
                    view()
                        .flex_col()
                        .gap_1()
                        .child(section_heading("简介"))
                        .child(
                            input_field(
                                "这个项目要达成什么？",
                                move || description.get(),
                                move |text: &str| description.set(text.to_owned()),
                            )
                            .label("项目简介"),
                        ),
                )
                .child(
                    view()
                        .flex_row()
                        .gap_4()
                        .flex_wrap()
                        .child(picker(
                            "颜色",
                            COLORS.iter().copied().map(|(value, name)| {
                                let color = nsh_core::Hsla::parse_hex(value)
                                    .expect("valid project color preset");
                                (
                                    value,
                                    name,
                                    view()
                                        .size(px(16.0))
                                        .rounded_full()
                                        .bg(color)
                                        .into_element(),
                                )
                            }),
                            color,
                        ))
                        .child(picker(
                            "图标",
                            EMOJIS.iter().copied().map(|emoji| {
                                (emoji, emoji, text(emoji).text_size(px(13.0)).into_element())
                            }),
                            emoji,
                        )),
                )
                .child(binding_section(store, mode, book_sel, node_sel))
                .child(
                    view()
                        .flex_row()
                        .gap_2()
                        .child(
                            app_button(
                                ButtonKind::Primary,
                                if editing.is_some() {
                                    "保存"
                                } else {
                                    "创建项目"
                                },
                                move || {
                                    submit_editor(
                                        store,
                                        &EditorDraft {
                                            editing,
                                            name: name.get(),
                                            description: description.get(),
                                            color: color.get(),
                                            emoji: emoji.get(),
                                            mode: mode.get(),
                                            book_sel: book_sel.get(),
                                            node_sel: node_sel.get(),
                                        },
                                    );
                                },
                            )
                            .test_id("project-save")
                            // An empty name or an unfinished binding choice
                            // used to commit nothing (or an empty-named
                            // Project) with no feedback: the submit stays
                            // disabled until the form can commit.
                            .disabled(move || {
                                name.get().trim().is_empty()
                                    || (mode.get() == BindMode::WholeBook
                                        && book_sel.get().is_none())
                                    || (mode.get() == BindMode::Node && node_sel.get().is_none())
                            }),
                        )
                        .child(app_button(ButtonKind::Ghost, "取消", move || {
                            cancel_editor(store, editing);
                        })),
                ),
        ),
    )
}

/// A labeled row of preset choices (color dots / emoji tiles).
fn picker(
    label: &'static str,
    choices: impl IntoIterator<Item = (&'static str, &'static str, AnyElement)>,
    selected: Signal<String>,
) -> impl IntoElement {
    view()
        .flex_col()
        .gap_1()
        .child(section_heading(label))
        .child(view().flex_row().gap_2().children(choices.into_iter().map(
            |(value, name, content)| {
                let is_selected = move || selected.with(|current| current == value);
                nsh_base::button()
                    .on_press(move || selected.set(value.to_owned()))
                    .accessibility_label(name)
                    .selected(is_selected)
                    .size(px(26.0))
                    .items_center()
                    .justify_center()
                    .rounded(tokens::radius_row())
                    .border_1()
                    .border_color(move || {
                        if is_selected() {
                            tokens::accent()
                        } else {
                            tokens::border_subtle()
                        }
                    })
                    .bg(move || {
                        if is_selected() {
                            tokens::accent_soft()
                        } else {
                            theme().background.opacity(0.0)
                        }
                    })
                    .hover(|s| s.bg(tokens::control_hover))
                    .active(|s| s.bg(tokens::control_bg))
                    .focus_visible(|s| s.outline(px(2.0)).outline_color(tokens::accent_ink))
                    .child(content)
            },
        )))
}

/// The binding choice: 暂不关联 / 整本知识库 / 目录分组 / 新建同名知识库,
/// with the book and grouping-node pickers.
fn binding_section(
    store: Store,
    mode: Signal<BindMode>,
    book_sel: Signal<Option<i64>>,
    node_sel: Signal<Option<i64>>,
) -> impl IntoElement {
    view()
        .flex_col()
        .gap_2()
        .child(section_heading("关联文档来源（ADR-0001）"))
        .child(
            view().flex_row().gap_2().flex_wrap().children(
                [
                    (BindMode::None, "暂不关联"),
                    (BindMode::WholeBook, "关联整本知识库"),
                    (BindMode::Node, "关联目录分组"),
                    (BindMode::NewBook, "新建同名知识库"),
                ]
                .iter()
                .map(|(candidate, label)| {
                    let candidate = *candidate;
                    let active = move || mode.get() == candidate;
                    nsh_base::button()
                        .on_press(move || mode.set(candidate))
                        .accessibility_label(Some((*label).into()))
                        .min_h(px(28.0))
                        .py_0p5()
                        .px_3()
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .border_1()
                        .border_color(move || {
                            if active() {
                                tokens::accent()
                            } else {
                                tokens::border_subtle()
                            }
                        })
                        .bg(move || {
                            if active() {
                                tokens::accent_soft()
                            } else {
                                theme().background.opacity(0.0)
                            }
                        })
                        .text_color(move || {
                            if active() {
                                tokens::accent()
                            } else {
                                tokens::fg_body()
                            }
                        })
                        .hover(|s| s.bg(tokens::control_hover))
                        .child(text(*label).text_size(px(12.0)))
                })
                .collect::<Vec<_>>(),
            ),
        )
        .child(when(
            move || matches!(mode.get(), BindMode::WholeBook | BindMode::Node),
            move || book_picker(store, book_sel, node_sel),
        ))
        .child(when(
            move || mode.get() == BindMode::Node,
            move || node_picker(store, book_sel, node_sel),
        ))
        .child(when(
            move || mode.get() == BindMode::NewBook,
            move || {
                text("创建项目时同时新建一本同名知识库，项目的文档默认落在它的目录顶部。")
                    .text_size(px(11.0))
                    .text_color(tokens::fg_muted)
            },
        ))
}

/// The book dropdown for the WholeBook/Node modes.
fn book_picker(
    store: Store,
    book_sel: Signal<Option<i64>>,
    node_sel: Signal<Option<i64>>,
) -> impl IntoElement {
    let label = move || {
        book_sel
            .get()
            .and_then(|id| store.knowledge_base(id))
            .map(|kb| kb.name)
            .unwrap_or_else(|| "选择知识库".to_owned())
    };
    view().flex_col().gap_1().child(
        app_menu()
            .popup_style(|s| popup_surface(s).w(px(240.0)))
            .trigger(
                nsh_base::button()
                    .accessibility_label("选择知识库")
                    .test_id("project-book-picker")
                    .min_h(px(30.0))
                    .py_0p5()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .rounded(tokens::radius_row())
                    .border_1()
                    .border_color(tokens::border_subtle)
                    .bg(move || theme().background.opacity(0.0))
                    .text_color(tokens::fg_primary)
                    .hover(|s| s.bg(tokens::control_hover))
                    .child(text(label).text_size(px(13.0)).flex_1())
                    .child(icon(Icon::Down, px(12.0)).text_color(tokens::fg_muted)),
            )
            .child(each(
                move || store.knowledge_bases(),
                |kb: &crate::domain::KnowledgeBase| kb.id,
                move |kb, _index| {
                    app_menu_item_row()
                        .test_id(&format!("project-bind-book-{}", kb.with(|kb| kb.id)))
                        .on_select(move || {
                            let book = Some(kb.with(|kb| kb.id));
                            if book_sel.get_untracked() != book {
                                node_sel.set(None);
                                book_sel.set(book);
                            }
                        })
                        .child(
                            text(move || kb.with(|kb| kb.name.clone()))
                                .text_size(px(13.0))
                                .text_color(tokens::fg_primary),
                        )
                },
            )),
    )
}

/// The grouping-node dropdown of the chosen book (flattened with depth
/// indentation; only pure grouping nodes can bind a Project). The list
/// binds to `book_sel` so choosing a book refreshes the popup.
fn node_picker(
    store: Store,
    book_sel: Signal<Option<i64>>,
    node_sel: Signal<Option<i64>>,
) -> impl IntoElement {
    let nodes = move || {
        book_sel
            .get()
            .map(|book_id| {
                store
                    .catalog_outline(book_id)
                    .into_iter()
                    .filter(|entry| entry.node.document_id.is_none())
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default()
    };
    let label = move || {
        node_sel
            .get()
            .and_then(|id| store.catalog_node(id))
            .map(|node| node.title)
            .unwrap_or_else(|| "选择目录分组".to_owned())
    };
    view().flex_col().gap_1().child(
        app_menu()
            .popup_style(|s| popup_surface(s).w(px(240.0)))
            .trigger(
                nsh_base::button()
                    .accessibility_label("选择目录分组")
                    .test_id("project-node-picker")
                    .min_h(px(30.0))
                    .py_0p5()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .rounded(tokens::radius_row())
                    .border_1()
                    .border_color(tokens::border_subtle)
                    .bg(move || theme().background.opacity(0.0))
                    .text_color(tokens::fg_primary)
                    .hover(|s| s.bg(tokens::control_hover))
                    .child(text(label).text_size(px(13.0)).flex_1())
                    .child(icon(Icon::Down, px(12.0)).text_color(tokens::fg_muted)),
            )
            .child(when(
                move || nodes().is_empty(),
                move || {
                    text("这本知识库还没有目录分组")
                        .text_size(px(12.0))
                        .text_color(tokens::fg_muted)
                        .px_3()
                        .py_2()
                },
            ))
            .child(each(
                nodes,
                |entry: &crate::domain::CatalogEntry| entry.node.id,
                move |entry, _index| {
                    app_menu_item_row()
                        .test_id(&format!(
                            "project-bind-node-{}",
                            entry.with(|entry| entry.node.id)
                        ))
                        .on_select(move || node_sel.set(Some(entry.with(|entry| entry.node.id))))
                        .child(
                            view()
                                .flex_row()
                                .items_center()
                                .pl(move || px(entry.with(|entry| entry.depth as f32 * 12.0)))
                                .child(
                                    text(move || entry.with(|entry| entry.node.title.clone()))
                                        .text_size(px(13.0))
                                        .text_color(tokens::fg_primary),
                                ),
                        )
                },
            )),
    )
}

/// The editor form's committed state.
struct EditorDraft {
    editing: Option<i64>,
    name: String,
    description: String,
    color: String,
    emoji: String,
    mode: BindMode,
    book_sel: Option<i64>,
    node_sel: Option<i64>,
}

/// Commits the editor: creates (with the binding) or rebinds, then lands
/// on the Project page.
fn submit_editor(store: Store, draft: &EditorDraft) {
    let binding = match draft.mode {
        BindMode::None => ProjectBinding::None,
        BindMode::WholeBook => match draft.book_sel {
            Some(book_id) => ProjectBinding::Book(book_id),
            None => return,
        },
        BindMode::Node => match draft.node_sel {
            Some(node_id) => ProjectBinding::Node(node_id),
            None => return,
        },
        BindMode::NewBook => ProjectBinding::NewBook,
    };
    match draft.editing {
        Some(id) => {
            let saved = if draft.mode == BindMode::NewBook {
                // One-click binding on an existing project: save the
                // fields first so the new book takes the (possibly new)
                // project name, then create and bind it.
                if store.update_project(
                    id,
                    &ProjectPatch {
                        name: Some(draft.name.trim().to_owned()),
                        description: Some(draft.description.clone()),
                        color: Some(draft.color.clone()),
                        emoji: Some(draft.emoji.clone()),
                        ..Default::default()
                    },
                ) {
                    store.bind_project_new_book(id)
                } else {
                    false
                }
            } else {
                store.update_project(
                    id,
                    &ProjectPatch {
                        name: Some(draft.name.trim().to_owned()),
                        description: Some(draft.description.clone()),
                        color: Some(draft.color.clone()),
                        emoji: Some(draft.emoji.clone()),
                        linked_book_id: Some(binding_book(store, binding)),
                        linked_group_node_id: Some(binding_node(binding)),
                    },
                )
            };
            if saved {
                store.open_project(id);
            }
        }
        None => {
            if let Some(id) =
                store.create_project_with_binding(&draft.name, &draft.color, &draft.emoji, binding)
            {
                store.open_project(id);
            }
        }
    }
}

/// The rebind's book column: a node binding stores the node's book.
fn binding_book(store: Store, binding: ProjectBinding) -> Option<i64> {
    match binding {
        ProjectBinding::None => None,
        ProjectBinding::Book(book_id) => Some(book_id),
        ProjectBinding::Node(node_id) => store.catalog_node(node_id).map(|node| node.book_id),
        ProjectBinding::NewBook => None,
    }
}

fn binding_node(binding: ProjectBinding) -> Option<i64> {
    match binding {
        ProjectBinding::Node(node_id) => Some(node_id),
        _ => None,
    }
}

fn cancel_editor(store: Store, editing: Option<i64>) {
    match editing {
        Some(id) => store.open_project(id),
        None => store.open_or_focus(crate::shell::tabs::Route::Tasks),
    }
}
