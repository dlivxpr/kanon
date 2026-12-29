//! The 收藏 (Favorites) and 标签 (Tags) surfaces (docs/ui-design.md
//! §2.2; docs/kanon.html `desk()`'s `favorites` and `tags` views).
//!
//! 收藏 shows Knowledge Bases, Documents and Projects. 标签 renders
//! the tag cloud with its linked Tasks, Documents and Quick Notes.
//! Workspace mutations update both surfaces without a reload.

use nsh_core::prelude::*;

use crate::domain::{FavoriteEntry, FavoriteKind, TagUsage};
use crate::ui::chrome::{Icon, icon};
use crate::ui::controls::{
    ButtonKind, SegmentedKind, SegmentedOption, app_button, bare_button, chip, dialog_card,
    empty_state, input_field, section_heading, segmented_control,
};
use crate::ui::theme as tokens;

use super::store::Store;
use super::tabs::Route;

/// The 收藏 view for the active tab.
pub(super) fn favorites_view(store: Store) -> impl IntoElement {
    let filter = signal(None::<FavoriteKind>);
    let favorites = computed(move || store.favorites());
    let filtered = computed(move || {
        let filter = filter.get();
        favorites.with(|entries| {
            entries
                .iter()
                .filter(|entry| filter.is_none_or(|kind| kind == entry.kind))
                .cloned()
                .collect::<Vec<_>>()
        })
    });
    let header = view()
        .flex_col()
        .gap_4()
        .max_w(px(860.0))
        .w_full()
        .self_center()
        .pb_4()
        .child(
            text("收藏")
                .role(AccessibilityRole::Header)
                .test_id("favorites-heading")
                .text_size(px(28.0))
                .font_weight(FontWeight::BOLD)
                .text_color(tokens::fg_primary),
        )
        .child(segmented_control(
            "收藏筛选",
            SegmentedKind::Pills,
            false,
            vec![
                SegmentedOption::new(None, "全部").accessibility_label("筛选收藏：全部"),
                SegmentedOption::new(Some(FavoriteKind::Book), "知识库")
                    .accessibility_label("筛选收藏：知识库"),
                SegmentedOption::new(Some(FavoriteKind::Document), "文档")
                    .accessibility_label("筛选收藏：文档"),
                SegmentedOption::new(Some(FavoriteKind::Project), "项目")
                    .accessibility_label("筛选收藏：项目"),
            ],
            move || filter.get(),
            move |kind| filter.set(kind),
        ));

    view().flex_1().min_h(px(0.0)).flex_col().child(
        list(
            move || filtered.with(Vec::len),
            move |at| {
                let entry = computed(move || filtered.with(|items| items.get(at.index()).cloned()));
                view()
                    .max_w(px(860.0))
                    .w_full()
                    .self_center()
                    .child(favorite_row_reactive(store, entry))
            },
        )
        .test_id("favorites-list")
        .flex_1()
        .min_h(px(0.0))
        .key_at(move |index| {
            filtered.with(|items| {
                items.get(index).map(|entry| {
                    let kind = match entry.kind {
                        FavoriteKind::Book => 0_u8,
                        FavoriteKind::Document => 1_u8,
                        FavoriteKind::Project => 2_u8,
                    };
                    (kind, entry.id)
                })
            })
        })
        .estimated_item_size(px(40.0))
        .content_padding(px(20.0))
        .header(header)
        .empty(
            view().max_w(px(860.0)).w_full().self_center().child(
                when(
                    move || filter.get().is_some(),
                    || empty_state("此类型暂无收藏", "选择「全部」查看其他类型的收藏。"),
                )
                .otherwise(|| {
                    empty_state("暂无收藏", "在知识库、文档或项目中点亮星标后会显示在这里。")
                }),
            ),
        ),
    )
}

/// One bucket row (docs/kanon.html `.listline`) for a recycled virtualized
/// list cell: icon and title navigate to the item, a trailing label names the
/// module, and the star unfavorites it. All bindings follow `entry` reactively
/// so cells carry no local state across recycling.
fn favorite_row_reactive(store: Store, entry: Memo<Option<FavoriteEntry>>) -> impl IntoElement {
    let icon_glyph = move || {
        entry.with(|item| match item.as_ref().map(|entry| entry.kind) {
            Some(FavoriteKind::Document) => Icon::Document,
            Some(FavoriteKind::Project) => Icon::Project,
            _ => Icon::Book,
        })
    };
    let title = move || {
        entry.with(|item| {
            item.as_ref()
                .map_or_else(String::new, |entry| entry.title.clone())
        })
    };
    let kind_label = move || {
        entry.with(|item| item.as_ref().map_or("", |entry| entry.kind.label()))
    };
    let open_label = move || {
        entry.with(|item| {
            item.as_ref().map(|entry| {
                SharedString::from(match &entry.book_name {
                    Some(book) => format!("收藏 {}（{book}）", entry.title),
                    None => format!("收藏 {}", entry.title),
                })
            })
        })
    };
    let unfavorite_label = move || {
        entry.with(|item| {
            item.as_ref()
                .map(|entry| SharedString::from(format!("取消收藏 {}", entry.title)))
        })
    };
    view()
        .flex_row()
        .items_center()
        .gap_3()
        .min_h(px(40.0))
        .py(px(9.0))
        .border_b_1()
        .border_color(tokens::border_subtle)
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .on_aux_click(move |event: &AuxClickEvent| {
                    if event.button == AuxClickButton::Middle {
                        entry.with_untracked(|item| {
                            if let Some(entry) = item {
                                let route = match entry.kind {
                                    FavoriteKind::Book => Route::Book(entry.id),
                                    FavoriteKind::Document => Route::Document(entry.id),
                                    FavoriteKind::Project => Route::Project(entry.id),
                                };
                                store.open_in_new_tab_route(route);
                            }
                        });
                    }
                })
                .child(
                    bare_button()
                        .on_press(move || {
                            entry.with_untracked(|item| {
                                if let Some(entry) = item {
                                    match entry.kind {
                                        FavoriteKind::Book => store.open_book(entry.id),
                                        FavoriteKind::Document => store.open_document(entry.id),
                                        FavoriteKind::Project => store.open_project(entry.id),
                                    }
                                }
                            });
                        })
                        .accessibility_label(open_label)
                        .flex_row()
                        .justify_start()
                        .min_w(px(0.0))
                        .rounded(tokens::radius_row)
                        .hover(|s| s.bg(tokens::control_hover))
                        .active(|s| s.bg(tokens::control_bg))
                        .focus_visible(|s| s.outline(px(2.0)).outline_color(tokens::accent_ink))
                        .items_center()
                        .gap_2()
                        .child(icon(icon_glyph, px(16.0)))
                        .child(
                            text(title)
                                .text_size(px(14.0))
                                .text_color(tokens::fg_primary)
                                .number_of_lines(1),
                        ),
                ),
        )
        .child(
            text(kind_label)
                .text_size(px(11.0))
                .text_color(tokens::fg_muted),
        )
        .child(
            bare_button()
                .on_press(move || {
                    entry.with_untracked(|item| {
                        if let Some(entry) = item {
                            match entry.kind {
                                FavoriteKind::Book => store.set_kb_favorite(entry.id, false),
                                FavoriteKind::Document => {
                                    store.set_document_favorite(entry.id, false)
                                }
                                FavoriteKind::Project => {
                                    store.set_project_favorite(entry.id, false)
                                }
                            }
                        }
                    });
                })
                .accessibility_label(unfavorite_label)
                .size(px(26.0))
                .items_center()
                .justify_center()
                .rounded(tokens::radius_row)
                .text_color(tokens::warning)
                .hover(|s| s.bg(tokens::control_bg))
                .active(|s| s.opacity(0.75))
                .focus_visible(|s| s.outline(px(2.0)).outline_color(tokens::accent_ink))
                .child(icon(Icon::StarFilled, px(14.0))),
        )
}

/// One row of a Tag's 相关内容 list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RelatedKind {
    Task,
    Document,
    Note,
}

impl RelatedKind {
    fn key_tag(self) -> u8 {
        match self {
            Self::Task => 0,
            Self::Document => 1,
            Self::Note => 2,
        }
    }

    fn icon(self) -> Icon {
        match self {
            Self::Task => Icon::Tasks,
            Self::Document => Icon::Document,
            Self::Note => Icon::Note,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Task => "任务",
            Self::Document => "文档",
            Self::Note => "小记",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct RelatedEntry {
    kind: RelatedKind,
    id: i64,
    title: String,
}

/// The global tag cloud and the live contents of the active tag route.
pub(super) fn tags_view(store: Store, selected: Option<i64>) -> impl IntoElement {
    let selected_name = computed(move || selected.and_then(|id| store.tag_name(id)));
    let renaming = signal(false);
    let usages = computed(move || store.tag_usages());
    let related_items = computed(move || {
        let Some(id) = selected else {
            return Vec::new();
        };
        if selected_name.with(Option::is_none) {
            return Vec::new();
        }
        store
            .tasks_for_tag(id)
            .into_iter()
            .map(|aggregate| RelatedEntry {
                kind: RelatedKind::Task,
                id: aggregate.task.id,
                title: aggregate.task.title,
            })
            .chain(
                store
                    .documents_for_tag(id)
                    .into_iter()
                    .map(|document| RelatedEntry {
                        kind: RelatedKind::Document,
                        id: document.id,
                        title: document.title,
                    }),
            )
            .chain(
                store
                    .quick_notes_for_tag(id)
                    .into_iter()
                    .map(|note| RelatedEntry {
                        kind: RelatedKind::Note,
                        id: note.id,
                        title: note_title(&note.content),
                    }),
            )
            .collect::<Vec<_>>()
    });
    let header = view()
        .flex_col()
        .gap_4()
        .max_w(px(860.0))
        .w_full()
        .self_center()
        .pb_2()
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    text(move || {
                        selected_name.with(|name| {
                            name.as_ref().map_or_else(
                                || "标签".to_owned(),
                                |name| format!("#{name}"),
                            )
                        })
                    })
                    .role(AccessibilityRole::Header)
                    .test_id("tags-heading")
                    .text_size(px(28.0))
                    .font_weight(FontWeight::BOLD)
                    .text_color(tokens::fg_primary),
                )
                .child(when(
                    move || selected_name.with(Option::is_some),
                    move || {
                        app_button(ButtonKind::Soft, "重命名标签", move || {
                            renaming.set(true)
                        })
                    },
                )),
        )
        .child(when(
            move || usages.with(Vec::is_empty),
            || empty_state("暂无标签", "在任务、文档或小记上添加标签后会显示在这里。"),
        ))
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .flex_wrap()
                .child(each(
                    move || usages.get(),
                    |usage| usage.tag.id,
                    move |usage, _index| tag_chip_reactive(store, usage, selected),
                )),
        )
        .child(when(
            move || selected.is_some() && selected_name.with(Option::is_some),
            || section_heading("相关内容"),
        ));
    view()
        .flex_1()
        .min_h(px(0.0))
        .flex_col()
        .child(
            list(
                move || related_items.with(Vec::len),
                move |at| {
                    let entry =
                        computed(move || related_items.with(|items| items.get(at.index()).cloned()));
                    view()
                        .max_w(px(860.0))
                        .w_full()
                        .self_center()
                        .child(related_row_reactive(store, entry))
                },
            )
            .test_id("tag-related-list")
            .flex_1()
            .min_h(px(0.0))
            .key_at(move |index| {
                related_items.with(|items| {
                    items
                        .get(index)
                        .map(|entry| (entry.kind.key_tag(), entry.id))
                })
            })
            .estimated_item_size(px(40.0))
            .content_padding(px(20.0))
            .header(header)
            .empty(when(
                move || selected.is_some() && selected_name.with(Option::is_some),
                || {
                    view()
                        .max_w(px(860.0))
                        .w_full()
                        .self_center()
                        .child(empty_state("暂无内容", "该标签下没有未移入回收站的内容。"))
                },
            )),
        )
        .child(when(renaming, move || {
            selected
                .zip(selected_name.get())
                .map(|(id, name)| rename_tag_dialog(store, id, name, renaming))
        }))
}

fn rename_tag_dialog(
    store: Store,
    id: i64,
    name: String,
    renaming: Signal<bool>,
) -> impl IntoElement {
    let draft = signal(name);
    let failed = signal(false);
    let close = move || renaming.set(false);
    let field_ref = element_ref();
    let save = move |proposed: &str| {
        let proposed = proposed.trim();
        if proposed.is_empty() {
            return;
        }
        if let Some(survivor) = store.rename_tag(id, proposed) {
            close();
            if survivor != id {
                store.open_or_focus(Route::Tag(survivor));
            }
        } else {
            failed.set(true);
        }
    };
    // End an active IME composition once per submission (Enter or button)
    // so the dialog close (or the failure state) is not held for it.
    let commit_and_save = move |proposed: &str| {
        field_ref.commit_composition();
        save(proposed);
    };
    dialog_card(
        "重命名标签",
        "若新名称已存在，会合并标签并保留所有关联内容。",
        AccessibilityRole::Dialog,
        close,
        view()
            .flex_col()
            .gap_3()
            .child(
                input_field(
                    "新名称",
                    move || draft.get(),
                    move |value| {
                        draft.set(value.to_owned());
                        failed.set(false);
                    },
                )
                .auto_correct(false)
                .label("新名称")
                .auto_focus(true)
                .element_ref(&field_ref)
                .on_submit(commit_and_save),
            )
            .child(when(failed, || {
                text("标签未能保存，请重试。")
                    .text_sm()
                    .text_color(tokens::danger)
            }))
            .child(
                view()
                    .flex_row()
                    .justify_end()
                    .gap_2()
                    .child(app_button(ButtonKind::Ghost, "取消", close))
                    .child(
                        app_button(ButtonKind::Primary, "保存标签", move || {
                            draft.with_untracked(|name| commit_and_save(name))
                        })
                        .disabled(move || draft.with(|name| name.trim().is_empty())),
                    ),
            ),
    )
}

/// One cloud chip (`#设计`): selecting it shows its 相关内容;
/// selecting it again clears the pick (the prototype navigates back to
/// the bare `tags` route). Keyed by tag ID so sibling chips survive updates.
fn tag_chip_reactive(
    store: Store,
    usage: ReadSignal<TagUsage>,
    selected: Option<i64>,
) -> impl IntoElement {
    let id = move || usage.with(|u| u.tag.id);
    let name = move || usage.with(|u| u.tag.name.clone());
    bare_button()
        .selected(move || selected == Some(id()))
        .on_press(move || {
            let id = id();
            store.open_or_focus(if selected == Some(id) {
                Route::Tags
            } else {
                Route::Tag(id)
            })
        })
        .accessibility_label(move || Some(SharedString::from(format!("查看标签 {}", name()))))
        .child(chip(move || SharedString::from(format!("#{}", name()))))
}

/// One 相关内容 row for a recycled virtualized list cell, same shape as the
/// favorites bucket row. All bindings follow `entry` reactively so cells
/// carry no local state across recycling.
fn related_row_reactive(store: Store, entry: Memo<Option<RelatedEntry>>) -> impl IntoElement {
    let icon_glyph = move || entry.with(|item| item.as_ref().map_or(Icon::Tasks, |e| e.kind.icon()));
    let title = move || {
        entry.with(|item| item.as_ref().map_or_else(String::new, |e| e.title.clone()))
    };
    let kind_label = move || entry.with(|item| item.as_ref().map_or("", |e| e.kind.label()));
    let open_label = move || {
        entry.with(|item| {
            item.as_ref()
                .map(|entry| SharedString::from(format!("打开 {}", entry.title)))
        })
    };
    view()
        .flex_row()
        .items_center()
        .gap_3()
        .min_h(px(40.0))
        .py(px(9.0))
        .border_b_1()
        .border_color(tokens::border_subtle)
        .child(
            view().flex_1().min_w(px(0.0)).child(
                bare_button()
                    .on_press(move || {
                        entry.with_untracked(|item| {
                            if let Some(entry) = item {
                                match entry.kind {
                                    RelatedKind::Task => store.open_task(entry.id),
                                    RelatedKind::Document => store.open_document(entry.id),
                                    RelatedKind::Note => {
                                        store.open_or_focus(Route::QuickNote(entry.id));
                                    }
                                }
                            }
                        });
                    })
                    .accessibility_label(open_label)
                    .flex_row()
                    .justify_start()
                    .min_w(px(0.0))
                    .rounded(tokens::radius_row)
                    .hover(|s| s.bg(tokens::control_hover))
                    .active(|s| s.bg(tokens::control_bg))
                    .focus_visible(|s| s.outline(px(2.0)).outline_color(tokens::accent_ink))
                    .items_center()
                    .gap_2()
                    .child(icon(icon_glyph, px(16.0)))
                    .child(
                        text(title)
                            .text_size(px(14.0))
                            .text_color(tokens::fg_primary)
                            .number_of_lines(1),
                    ),
            ),
        )
        .child(
            text(kind_label)
                .text_size(px(11.0))
                .text_color(tokens::fg_muted),
        )
}

/// A Quick Note's bucket title: its first line, trimmed to one row
/// (docs/kanon.html slices note rows the same way).
fn note_title(content: &str) -> String {
    let first = content.lines().next().unwrap_or("").trim();
    let mut title: String = first.chars().take(48).collect();
    if first.chars().count() > 48 {
        title.push('…');
    }
    title
}
