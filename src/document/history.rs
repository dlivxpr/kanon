//! The local history panel (docs/ui-design.md §4.4): automatic snapshots
//! taken while editing, user-named versions saved on demand, and restore.
//! A restore archives the current state first, then brings back only the
//! Document's title/body (references re-anchor; no Task is ever touched).

use nsh_core::prelude::*;

use crate::shell::Store;
use crate::ui::chrome::Icon;
use crate::ui::controls::{
    ButtonKind, app_button, app_button_with, field_error, input_field, panel_icon_button,
};
use crate::ui::theme as tokens;

/// The header toggle of the docked history panel.
pub fn history_button(open: Signal<bool>) -> impl IntoElement {
    panel_icon_button(Icon::History, "本地历史版本", move || {
        open.update(|value| *value = !*value)
    })
}

/// The panel itself, docked at the document column's right edge.
pub fn history_panel(
    store: Store,
    tab_id: u64,
    document_id: i64,
    can_restore: bool,
    open: Signal<bool>,
    shown_version: impl Fn() -> Option<i64> + Copy + 'static,
) -> impl IntoElement {
    let revisions = computed(move || {
        store.bump.get();
        store.document_revisions(document_id)
    });
    when(
        move || open.get(),
        move || {
            view()
                .w(px(300.0))
                .flex_none()
                .min_h(px(0.0))
                .flex_col()
                .rounded(tokens::radius_card())
                .bg(tokens::panel_subtle())
                .border_1()
                .border_color(tokens::border_subtle())
                .child(panel_header(open))
                .child(save_named_row(store, tab_id, document_id, shown_version))
                .child(revision_list(store, can_restore, revisions))
        },
    )
}

fn panel_header(open: Signal<bool>) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .px_3()
        .py_2()
        .border_b_1()
        .border_color(tokens::border_subtle())
        .child(
            text("本地历史版本")
                .text_size(px(13.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(tokens::fg_primary())
                .flex_1(),
        )
        .child(panel_icon_button(Icon::Close, "关闭历史", move || {
            open.set(false)
        }))
}

fn save_named_row(
    store: Store,
    tab_id: u64,
    document_id: i64,
    shown_version: impl Fn() -> Option<i64> + Copy + 'static,
) -> impl IntoElement {
    let form = computed(move || store.named_revision_form(tab_id, document_id));
    view()
        .flex_col()
        .gap_2()
        .p_3()
        .border_b_1()
        .border_color(tokens::border_subtle())
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    input_field(
                        "命名当前版本，如「评审版」",
                        move || form.with(|form| form.name.clone()),
                        move |name| store.set_named_revision_name(document_id, name),
                    )
                    .label("版本名称")
                    .disabled(move || form.with(|form| form.pending)),
                )
                .child(
                    app_button(ButtonKind::Positive, "保存版本", move || {
                        store.save_named_version(tab_id, document_id, shown_version());
                    })
                    .disabled(move || form.with(|form| form.name.trim().is_empty()))
                    .flex_none(),
                ),
        )
        .child(field_error(move || form.with(|form| form.notice)))
        .child(when(
            move || form.with(|form| form.cancellable),
            move || {
                app_button(ButtonKind::Ghost, "取消本次命名", move || {
                    store.cancel_named_revision(tab_id, document_id);
                })
                .self_start()
            },
        ))
}

fn revision_list(
    store: Store,
    can_restore: bool,
    revisions: Memo<Vec<crate::domain::DocumentRevision>>,
) -> impl IntoElement {
    list(
        move || revisions.with(Vec::len),
        move |at| {
            let revision = computed(move || revisions.with(|list| list.get(at.index()).cloned()));
            revision_row(store, can_restore, revision)
        },
    )
    .flex_1()
    .min_h(px(0.0))
    .key_at(move |i| revisions.with(|list| list.get(i).map_or(0, |revision| revision.id)))
    .estimated_item_size(px(56.0))
    .content_padding(px(8.0))
    .row_gap(px(4.0))
    .empty(
        text("暂无历史版本")
            .text_size(px(12.0))
            .text_color(tokens::fg_muted())
            .px_2()
            .py_3(),
    )
    .test_id("revision-list")
}

fn revision_row(
    store: Store,
    can_restore: bool,
    revision: Memo<Option<crate::domain::DocumentRevision>>,
) -> impl IntoElement {
    let label = move || {
        revision.with(|revision| {
            revision
                .as_ref()
                .and_then(|revision| revision.name.clone())
                .unwrap_or_else(|| "自动快照".to_owned())
        })
    };
    let stamped = move || {
        revision.with(|revision| {
            revision
                .as_ref()
                .map(|revision| revision.created_at.clone())
                .unwrap_or_default()
        })
    };
    let title = move || {
        revision.with(|revision| {
            revision
                .as_ref()
                .map(|revision| revision.title.clone())
                .unwrap_or_default()
        })
    };
    view()
        .flex_col()
        .gap_1()
        .px_2()
        .py_2()
        .rounded(tokens::radius_row())
        .hover(|s| s.bg(tokens::control_bg()))
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    text(label)
                        .text_size(px(12.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(tokens::fg_primary())
                        .flex_1()
                        .min_w(px(0.0)),
                )
                .child(
                    text(stamped)
                        .text_size(px(11.0))
                        .tabular_nums()
                        .text_color(tokens::fg_muted()),
                ),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    text(title)
                        .text_size(px(11.0))
                        .text_color(tokens::fg_muted())
                        .flex_1()
                        .min_w(px(0.0)),
                )
                .child(when(
                    move || can_restore,
                    move || {
                        let name_for_label = label;
                        app_button_with(
                            ButtonKind::Ghost,
                            move || format!("恢复 {}", name_for_label()).into(),
                            move || {
                                if let Some(id) =
                                    revision.with_untracked(|revision| revision.as_ref().map(|r| r.id))
                                {
                                    store.restore_revision(id);
                                }
                            },
                        )
                    },
                ))
                .child(when(
                    move || !can_restore,
                    || {
                        text("退出编辑后可恢复")
                            .text_size(px(11.0))
                            .text_color(tokens::fg_muted())
                    },
                )),
        )
}
