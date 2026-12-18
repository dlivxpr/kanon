//! The Tasks view (待办, docs/ui-design.md §4.2): every open Task in the
//! strict mutual-exclusion grouping `逾期 > 今天 > 即将到来 > 收件箱 >
//! 未排期（项目内或仅有截止）`, plus `已完成` and `已取消`, with
//! status / priority / Project filtering and in-group sorting.

use nsh_base::{button, theme};
use nsh_core::prelude::*;

use crate::domain::{
    Priority, ProjectFilter, TaskFilter, TaskGroups, TaskSort, TaskStatus,
};
use crate::ui::controls::{ButtonKind, app_button, empty_state, section_heading};
use crate::ui::theme as tokens;

use super::shell::store::Store;
use super::shell::task_row::task_row_reactive;

#[derive(Clone, PartialEq, Eq)]
enum TasksRow {
    Header { title: &'static str, count: usize },
    Task(i64),
}

#[derive(Hash, PartialEq, Eq)]
enum TasksRowKey {
    Header(&'static str),
    Task(i64),
}

impl TasksRow {
    fn key(&self) -> TasksRowKey {
        match self {
            Self::Header { title, .. } => TasksRowKey::Header(title),
            Self::Task(id) => TasksRowKey::Task(*id),
        }
    }
}

fn flatten_groups(groups: &TaskGroups) -> Vec<TasksRow> {
    let mut rows = Vec::with_capacity(groups.total() + 7);
    let sections = [
        ("逾期", &groups.overdue),
        ("今天", &groups.today),
        ("即将到来", &groups.upcoming),
        ("收件箱", &groups.inbox),
        ("未排期", &groups.unscheduled),
        ("已完成", &groups.done),
        ("已取消", &groups.cancelled),
    ];
    for (title, items) in sections {
        if items.is_empty() {
            continue;
        }
        rows.push(TasksRow::Header {
            title,
            count: items.len(),
        });
        rows.extend(items.iter().map(|agg| TasksRow::Task(agg.task.id)));
    }
    rows
}

/// The Tasks view for the active tab.
pub fn tasks_view(store: Store, create_task: impl Fn() + 'static) -> impl IntoElement {
    let filter = signal(TaskFilter::default());
    let sort = signal(TaskSort::default());
    // The page summary counts all unfinished tasks, independent of filters.
    // The filtered groups only control which sections and rows are shown.
    let data = computed(move || {
        store.bump.get();
        let all = store.task_groups();
        let total = all.total();
        let active = all.total_active();
        (
            all.filtered(&filter.get()).sorted(sort.get()),
            total,
            active,
        )
    });
    let rows = computed(move || data.with(|(groups, _, _)| flatten_groups(groups)));
    let header_content = view()
        .max_w(px(860.0))
        .w_full()
        .self_center()
        .flex_col()
        .gap_4()
        .pb_4()
        .child(header(data, create_task))
        .child(filter_bar(store, filter, sort));

    view().flex_1().min_h(px(0.0)).flex_col().child(
        list(
            move || rows.with(Vec::len),
            move |at| {
                let row = computed(move || rows.with(|r| r.get(at.index()).cloned()));
                let is_header = move || row.with(|r| matches!(r, Some(TasksRow::Header { .. })));
                let header_title = move || {
                    row.with(|r| match r {
                        Some(TasksRow::Header { title, .. }) => *title,
                        _ => "",
                    })
                };
                let header_count = move || {
                    row.with(|r| match r {
                        Some(TasksRow::Header { count, .. }) => *count,
                        _ => 0,
                    })
                };
                let task_id = move || {
                    row.with(|r| match r {
                        Some(TasksRow::Task(id)) => Some(*id),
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
                            .pt_3()
                            .child(
                                // docs/kanon.html `groupsList` names each
                                // section with a page-level `<h2>`.
                                text(header_title)
                                    .role(AccessibilityRole::Header)
                                    .text_size(px(18.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(tokens::fg_primary),
                            )
                            .child(
                                text(move || format!("{}", header_count()))
                                    .text_size(px(12.0))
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
        .test_id("tasks-list")
        .flex_1()
        .min_h(px(0.0))
        .key_at(move |index| rows.with(|r| r.get(index).map(TasksRow::key)))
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
                    move || data.with(|(_, total, _)| *total == 0),
                    || {
                        empty_state(
                            "暂无任务",
                            "在「今天」视图添加任务，或用右侧任务速览的速记框收进收件箱。",
                        )
                    },
                ))
                .child(when(
                    move || data.with(|(groups, total, _)| *total > 0 && groups_total(groups) == 0),
                    || {
                        empty_state(
                            "没有符合筛选的任务",
                            "调整上方的状态、优先级或项目筛选条件。",
                        )
                    },
                )),
        ),
    )
}

fn groups_total(groups: &TaskGroups) -> usize {
    groups.total()
}

fn header(
    data: Memo<(TaskGroups, usize, usize)>,
    create_task: impl Fn() + 'static,
) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .gap_2()
        .child(
            text("待办")
                .text_size(px(28.0))
                .font_weight(FontWeight::BOLD)
                .text_color(tokens::fg_primary),
        )
        .child(
            text(move || match data.with(|(_, _, active)| *active) {
                0 => "没有未完成的任务".to_owned(),
                count => format!("{count} 项未完成任务"),
            })
            .text_size(px(13.0))
            .tabular_nums()
            .text_color(tokens::fg_muted),
        )
        .child(view().flex_1())
        .child(app_button(ButtonKind::Primary, "新建任务", create_task))
}

/// The status / priority / Project filter rows and the sort row. Every
/// chip commits to the `filter` / `sort` signals; the sections re-group
/// from the domain.
fn filter_bar(
    store: Store,
    filter: Signal<TaskFilter>,
    sort: Signal<TaskSort>,
) -> impl IntoElement {
    view()
        .flex_col()
        .gap_2()
        .rounded(tokens::radius_card())
        .bg(tokens::panel_subtle)
        .p_3()
        .child(dynamic(move || {
            let current = filter.get();
            chip_row(
                "状态",
                &["全部", "待办", "进行中", "已完成", "已取消"],
                &[
                    current.status.is_none(),
                    current.status == Some(TaskStatus::Todo),
                    current.status == Some(TaskStatus::Doing),
                    current.status == Some(TaskStatus::Done),
                    current.status == Some(TaskStatus::Cancelled),
                ],
                "状态筛选",
                move |index| {
                    let status = [
                        None,
                        Some(TaskStatus::Todo),
                        Some(TaskStatus::Doing),
                        Some(TaskStatus::Done),
                        Some(TaskStatus::Cancelled),
                    ][index as usize];
                    filter.update(|f| f.status = status);
                },
            )
            .into_element()
        }))
        .child(dynamic(move || {
            let current = filter.get();
            chip_row(
                "优先级",
                &["全部", "无", "低", "中", "高"],
                &[
                    current.priority.is_none(),
                    current.priority == Some(Priority::None),
                    current.priority == Some(Priority::Low),
                    current.priority == Some(Priority::Medium),
                    current.priority == Some(Priority::High),
                ],
                "优先级筛选",
                move |index| {
                    let priority = [
                        None,
                        Some(Priority::None),
                        Some(Priority::Low),
                        Some(Priority::Medium),
                        Some(Priority::High),
                    ][index as usize];
                    filter.update(|f| f.priority = priority);
                },
            )
            .into_element()
        }))
        .child(dynamic(move || {
            let current = filter.get();
            // One typed option per chip: the two fixed scopes and every
            // Project (was the ("全部", -1)/("无项目", -2) sentinel
            // tuples plus parallel arrays).
            let options = std::iter::once(("全部".to_owned(), ProjectScope::All))
                .chain(std::iter::once((
                    "无项目".to_owned(),
                    ProjectScope::Unassigned,
                )))
                .chain(
                    store
                        .projects()
                        .into_iter()
                        .map(|project| (project.name, ProjectScope::Project(project.id))),
                )
                .map(|(name, scope)| (name, scope, current.project == scope.to_filter()))
                .collect::<Vec<_>>();
            chip_row_owned("项目", options, "项目筛选", move |scope| {
                filter.update(|f| f.project = scope.to_filter())
            })
            .into_element()
        }))
        .child(dynamic(move || {
            let current = sort.get();
            chip_row(
                "排序",
                &["手动", "创建时间", "截止日", "优先级"],
                &[
                    current == TaskSort::Manual,
                    current == TaskSort::CreatedAt,
                    current == TaskSort::DueDate,
                    current == TaskSort::Priority,
                ],
                "排序方式",
                move |index| {
                    sort.set(
                        [
                            TaskSort::Manual,
                            TaskSort::CreatedAt,
                            TaskSort::DueDate,
                            TaskSort::Priority,
                        ][index as usize],
                    );
                },
            )
            .into_element()
        }))
}

/// A labelled row of small toggle chips (the Tasks view's filters).
fn chip_row(
    label: &'static str,
    names: &[&str],
    selected: &[bool],
    action: &'static str,
    on_select: impl Fn(i64) + Copy + 'static,
) -> impl IntoElement {
    chip_row_owned(
        label,
        names
            .iter()
            .zip(selected)
            .enumerate()
            .map(|(index, (name, selected))| ((*name).to_owned(), index as i64, *selected))
            .collect(),
        action,
        on_select,
    )
}

/// One chip option: its label, the scope it reports, and whether it is
/// selected — a single pass, no parallel arrays.
fn chip_row_owned<S: Copy + 'static>(
    label: &'static str,
    options: Vec<(String, S, bool)>,
    action: &'static str,
    on_select: impl Fn(S) + Copy + 'static,
) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .gap_2()
        .child(view().w(px(56.0)).child(section_heading(label)))
        .child(
            view()
                .flex_row()
                .gap_1()
                .flex_wrap()
                .children(options.into_iter().map(|(name, scope, selected)| {
                    button()
                        .on_press(move |_: &()| on_select(scope))
                        .accessibility_label(Some(format!("{action} {name}").into()))
                        .h(px(26.0))
                        .px_2()
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .border_1()
                        .border_color(move || {
                            if selected {
                                tokens::accent()
                            } else {
                                tokens::border_default()
                            }
                        })
                        .bg(move || {
                            if selected {
                                tokens::accent_soft()
                            } else {
                                theme().background.opacity(0.0)
                            }
                        })
                        .text_color(move || {
                            if selected {
                                tokens::accent()
                            } else {
                                tokens::fg_body()
                            }
                        })
                        .hover(|s| s.bg(tokens::control_bg))
                        .focus_visible(|s| s.outline(px(2.0)).outline_color(tokens::accent))
                        .child(text(name).text_size(px(12.0)))
                        .into_element()
                })),
        )
}

/// The Project filter's scopes: the two fixed ones and a real Project.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ProjectScope {
    All,
    Unassigned,
    Project(i64),
}

impl ProjectScope {
    fn to_filter(self) -> ProjectFilter {
        match self {
            Self::All => ProjectFilter::All,
            Self::Unassigned => ProjectFilter::Unassigned,
            Self::Project(id) => ProjectFilter::Project(id),
        }
    }
}
