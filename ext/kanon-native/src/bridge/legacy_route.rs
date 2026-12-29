//! Temporary Rust route wrapper (`LegacyRouteView`) bridging unmigrated
//! workbench feature screens to the live TSX workbench shell.
//!
//! During hybrid migration (#63–#69), unmigrated routes (Today, Upcoming,
//! Tasks, Quick Notes, Calendar, Collections, Settings, Knowledge Base,
//! Projects, and Document editing/reading) run inside `LegacyRouteView` backed
//! by the exact same `KanonWorkspace` SQLite connection and reactive revision
//! stream as the TSX shell. Full removal happens in #70.

use nsh_core::prelude::*;

use crate::domain::LocalDate;
use crate::shell::appearance::SettingsPage;
use crate::shell::create::Create;
use crate::shell::store::OutlineRequest;
use crate::shell::tabs::{ProjectSection, Route};
use crate::shell::{Store, appearance, calendar, collections, keymap, quick_notes};

/// Props passed from the TSX route dispatch map to [`LegacyRouteView`].
#[derive(Clone, PartialEq, Props)]
pub struct LegacyRouteViewProps {
    /// Numeric registry ID of the live `KanonWorkspace` shared with TSX.
    pub workspace_id: Prop<u32>,
    /// Active workbench tab ID owning this route view.
    pub tab_id: Prop<u32>,
    /// Route kind matching `Route["kind"]` (`today`, `upcoming`, `tasks`, ...).
    pub route_kind: Prop<String>,
    /// Optional entity identifier for parameterized routes (`document`, `book`, `project`, `tag`, `quickNote`, `projectEditor`).
    #[prop(default)]
    pub entity_id: Prop<Option<i64>>,
    /// Optional selected floating local date (`YYYY-MM-DD`) for `today` or `calendar`.
    #[prop(default)]
    pub selected_date: Prop<Option<String>>,
    /// Optional active Project sub-view (`overview`, `tasks`, `board`, `documents`).
    #[prop(default)]
    pub project_section: Prop<Option<String>>,
    /// Optional active Settings sub-page (`general`, `appearance`, `editor`, `notifications`, `data`, `shortcuts`, `about`).
    #[prop(default)]
    pub settings_page: Prop<Option<String>>,
    /// Optional outline jump request encoded as `"<tabId>:<ordinal>:<nonce>"`.
    #[prop(default)]
    pub outline_jump: Prop<Option<String>>,
    /// Whether the TSX right context panel is currently open.
    #[prop(default)]
    pub panel_open: Prop<bool>,
    /// Whether a Document route should immediately enter edit mode upon opening.
    #[prop(default)]
    pub edit_on_open: Prop<bool>,
}

/// Events emitted by [`LegacyRouteView`] when an unmigrated Rust screen asks
/// the TSX shell to navigate, open a Task, open Quick Create, or sync tab state.
#[derive(Debug, Clone, PartialEq, Event)]
pub enum LegacyRouteViewEvent {
    /// Navigate to a route inside the active tab or open it in a new tab.
    Navigate {
        /// Destination route kind string matching TSX `Route["kind"]`.
        route_kind: String,
        /// Optional entity identifier for parameterized routes.
        entity_id: Option<i64>,
        /// Whether to open the route in a new tab instead of replacing/focusing.
        new_tab: bool,
    },
    /// Open Task Detail for `taskId` in the TSX right context panel.
    OpenTask {
        /// Identifier of the Task to display.
        task_id: i64,
    },
    /// Open the TSX Quick Create dialog in the requested mode.
    OpenCreate {
        /// Creation mode (`menu`, `task`, `book`, `document`, `templates`).
        mode: String,
    },
    /// Update the active tab's selected floating local date (`YYYY-MM-DD`).
    SelectDate {
        /// Floating local date string (`YYYY-MM-DD`).
        date: String,
    },
    /// Update the active tab's Project sub-view section.
    ProjectSection {
        /// Section name (`overview`, `tasks`, `board`, `documents`).
        section: String,
        /// Optional linked Document ID when `section` is `documents`.
        document_id: Option<i64>,
    },
    /// Update the active tab's catalog sidebar hidden flag.
    CatalogHidden {
        /// Whether the catalog sidebar is hidden.
        hidden: bool,
    },
    /// Report whether a Document tab entered or exited edit mode.
    EditingChanged {
        /// Document identifier whose editing state changed.
        document_id: i64,
        /// `true` while this tab holds the Document editor lock, `false` in reading mode.
        editing: bool,
    },
}

/// Temporary wrapper rendering one unmigrated Rust feature route over a shared
/// `KanonWorkspace` instance and emitting shell coordination events back to TSX.
#[component]
pub fn LegacyRouteView(
    props: LegacyRouteViewProps,
    cx: Scope<LegacyRouteViewEvent>,
) -> impl IntoElement {
    let workspace_id = props.workspace_id.get_untracked();
    let initial_tab_id = u64::from(props.tab_id.get_untracked());
    let initial_route = decode_route(
        &props.route_kind.get_untracked(),
        props.entity_id.get_untracked(),
    );
    let initial_date = props
        .selected_date
        .get_untracked()
        .as_deref()
        .and_then(LocalDate::parse);

    let Some(store) = Store::new_shared(
        workspace_id,
        initial_tab_id,
        initial_route.clone(),
        initial_date,
    ) else {
        return view()
            .flex_1()
            .items_center()
            .justify_center()
            .child(text("无法连接工作区，请重试。"));
    };

    provide_context(store);
    keymap::provide_action_bus();

    // Synchronize shared KanonWorkspace revision and clock signals into this Store.
    if let Ok((shared_rev, _shared_editor_rev, shared_clock)) =
        super::registry::with_workspace_mut(workspace_id, |entry| entry.ensure_reactive())
    {
        let last_rev = stored(shared_rev.get_untracked());
        effect(move || {
            let next = shared_rev.get();
            let changed = last_rev.with(|seen| {
                if next != *seen {
                    *seen = next;
                    true
                } else {
                    false
                }
            });
            if changed {
                untracked(|| store.sync_from_shared_revision());
            }
        });
        effect(move || {
            let snapshot = shared_clock.get();
            if let Some(local) = crate::domain::LocalDateTime::parse(&snapshot.now) {
                untracked(|| store.sync_clock_from_shared(local));
            }
        });
    }

    // Keep shadow tab identity and route synced with TSX props.
    let expected_route = stored((initial_tab_id, initial_route));
    effect(move || {
        let next_tab_id = u64::from(props.tab_id.get());
        let next_route = decode_route(&props.route_kind.get(), props.entity_id.get());
        let next_section = props
            .project_section
            .get()
            .as_deref()
            .and_then(decode_project_section);
        let next_date = props
            .selected_date
            .get()
            .as_deref()
            .and_then(LocalDate::parse);
        expected_route.replace((next_tab_id, next_route.clone()));
        untracked(|| {
            store.strip.update(|strip| {
                strip.tabs.truncate(1);
                strip.active = 0;
                strip.tabs[0].id = next_tab_id;
                strip.tabs[0].current = next_route;
                strip.tabs[0].past.clear();
                strip.tabs[0].future.clear();
                if let Some(section) = next_section {
                    strip.tabs[0].project_section = section;
                }
                if let Some(date) = next_date {
                    strip.tabs[0].selected_date = date;
                }
            });
        });
    });

    // Forward Settings sub-page requests from TSX (e.g. Help -> Keyboard Shortcuts).
    effect(move || {
        if let Some(page_key) = props.settings_page.get()
            && let Some(page) = decode_settings_page(&page_key)
        {
            untracked(|| store.settings_page.set(page));
        }
    });

    // Forward outline jump requests from the TSX right context panel.
    let last_outline_nonce = stored(0_u64);
    effect(move || {
        if let Some(encoded) = props.outline_jump.get()
            && let Some(req) = decode_outline_jump(&encoded)
        {
            let is_new = last_outline_nonce.with(|seen| {
                if req.nonce > *seen {
                    *seen = req.nonce;
                    true
                } else {
                    false
                }
            });
            if is_new {
                untracked(|| store.outline_request.set(Some(req)));
            }
        }
    });

    // Keep right-context-panel visibility synced so Document reading outline rail adapts.
    effect(move || {
        let open = props.panel_open.get();
        untracked(|| store.sync_panel_open_from_host(open));
    });

    // Honor `editOnOpen` for newly created or returning-to-edit Document tabs.
    effect(move || {
        let should_edit = props.edit_on_open.get();
        let tab_id = u64::from(props.tab_id.get());
        let route = decode_route(&props.route_kind.get(), props.entity_id.get());
        if should_edit && let Route::Document(doc_id) = route {
            untracked(|| {
                if store.editor_for(doc_id).is_none() {
                    let _ = store.request_edit(tab_id, doc_id);
                }
            });
        }
    });

    // Emit editing state transitions back to the TSX shell so tab switches restore edit mode.
    let last_editing_doc = stored(None::<(i64, bool)>);
    effect(move || {
        let route = decode_route(&props.route_kind.get(), props.entity_id.get());
        if let Route::Document(doc_id) = route {
            let tab_id = u64::from(props.tab_id.get());
            let editing = store
                .editor_for(doc_id)
                .is_some_and(|key| key.tab_id == tab_id);
            let changed = last_editing_doc.with(|seen| {
                let next = Some((doc_id, editing));
                if *seen != next {
                    *seen = next;
                    true
                } else {
                    false
                }
            });
            if changed {
                untracked(|| {
                    cx.emit(LegacyRouteViewEvent::EditingChanged {
                        document_id: doc_id,
                        editing,
                    });
                });
            }
        }
    });

    // Mirror active legacy editor composing/conflict/failed state into the shared
    // workspace registry so TSX tab navigation and quit guard protect IME input.
    effect(move || {
        let tab_id = props.tab_id.get();
        let route = decode_route(&props.route_kind.get(), props.entity_id.get());
        let blocker = if let Route::Document(doc_id) = route
            && let Some(key) = store.editor_for(doc_id)
            && key.tab_id == u64::from(tab_id)
        {
            let composing = store.composing(key);
            let save_state = store.save_state(key);
            let has_conflict = matches!(
                save_state,
                crate::shell::store::editor::SaveState::Conflict(_)
            );
            let failed = matches!(save_state, crate::shell::store::editor::SaveState::Failed);
            let dirty = !matches!(save_state, crate::shell::store::editor::SaveState::Saved);
            let (can_leave, reason) = if composing {
                (false, Some("请先确认输入法文字后再离开。".to_owned()))
            } else if has_conflict {
                (false, Some("文档存在版本冲突，请先处理冲突。".to_owned()))
            } else if failed {
                (false, Some("文档保存失败，请重试后再离开。".to_owned()))
            } else {
                (true, None)
            };
            Some(super::dto::LeaveTabCheckDto {
                can_leave,
                document_id: Some(doc_id),
                dirty,
                composing,
                has_conflict,
                reason,
            })
        } else {
            None
        };
        let _ = super::registry::with_workspace_mut(workspace_id, |entry| {
            if let Some(check) = blocker {
                entry.legacy_blockers.insert(tab_id, check);
            } else {
                entry.legacy_blockers.remove(&tab_id);
            }
        });
    });

    // Flush confirmed drafts when unmounting this temporary wrapper (e.g. switching to TSX Start tab).
    cleanup(move || {
        let (host_tab_id, _) = expected_route.with(|pair| pair.clone());
        let _ = super::registry::with_workspace_mut(workspace_id, |entry| {
            entry.legacy_blockers.remove(&(host_tab_id as u32));
        });
        let _ = store.finish_tab_editor(host_tab_id);
    });

    // Observe legacy Store task selections and forward them to the TSX context panel.
    effect(move || {
        if let Some(task_id) = store.selected_task_any_scene() {
            untracked(|| {
                store.clear_local_task_selection();
                cx.emit(LegacyRouteViewEvent::OpenTask { task_id });
            });
        }
    });

    // Observe legacy Store create requests (e.g. Tasks view "新建任务").
    effect(move || {
        if store.top_modal_open() {
            untracked(|| {
                if let Some(mode) = store.take_create_request() {
                    let mode_str = match mode {
                        Create::Menu => "menu",
                        Create::Task => "task",
                        Create::Book => "book",
                        Create::Document(_) => "document",
                        Create::Templates => "templates",
                    };
                    cx.emit(LegacyRouteViewEvent::OpenCreate {
                        mode: mode_str.to_owned(),
                    });
                }
            });
        }
    });

    // Observe legacy navigation/date/section/catalog updates and emit back to TSX.
    let last_date = stored(initial_date);
    let last_section = stored((ProjectSection::Overview, None::<i64>));
    let last_catalog_hidden = stored(false);
    effect(move || {
        let (tab_count, tab0_route, tab1_route, tab0_date, tab0_section, tab0_doc, tab0_hidden) =
            store.strip.with(|strip| {
                let first = &strip.tabs[0];
                let second = strip.tabs.get(1).map(|t| t.current.clone());
                (
                    strip.tabs.len(),
                    first.current.clone(),
                    second,
                    first.selected_date,
                    first.project_section,
                    first.project_doc,
                    first.catalog_hidden,
                )
            });

        let (host_tab_id, host_route) = expected_route.with(|pair| pair.clone());

        if tab_count > 1
            && let Some(new_route) = tab1_route
        {
            let (route_kind, entity_id) = encode_route(&new_route);
            untracked(|| {
                store.strip.update(|strip| {
                    strip.tabs.truncate(1);
                    strip.active = 0;
                    strip.tabs[0].id = host_tab_id;
                    strip.tabs[0].current = host_route.clone();
                });
                cx.emit(LegacyRouteViewEvent::Navigate {
                    route_kind,
                    entity_id,
                    new_tab: true,
                });
            });
            return;
        }

        if tab0_route != host_route {
            let (route_kind, entity_id) = encode_route(&tab0_route);
            untracked(|| {
                store.strip.update(|strip| {
                    strip.tabs[0].id = host_tab_id;
                    strip.tabs[0].current = host_route;
                    strip.tabs[0].past.clear();
                    strip.tabs[0].future.clear();
                });
                cx.emit(LegacyRouteViewEvent::Navigate {
                    route_kind,
                    entity_id,
                    new_tab: false,
                });
            });
            return;
        }

        let date_changed = last_date.with(|seen| {
            if *seen != Some(tab0_date) {
                *seen = Some(tab0_date);
                true
            } else {
                false
            }
        });
        if date_changed && matches!(host_route, Route::Today | Route::Calendar) {
            untracked(|| {
                cx.emit(LegacyRouteViewEvent::SelectDate {
                    date: tab0_date.to_string(),
                });
            });
        }

        let section_changed = last_section.with(|seen| {
            let next = (tab0_section, tab0_doc);
            if *seen != next {
                *seen = next;
                true
            } else {
                false
            }
        });
        if section_changed && matches!(host_route, Route::Project(_)) {
            untracked(|| {
                cx.emit(LegacyRouteViewEvent::ProjectSection {
                    section: encode_project_section(tab0_section).to_owned(),
                    document_id: tab0_doc,
                });
            });
        }

        let hidden_changed = last_catalog_hidden.with(|seen| {
            if *seen != tab0_hidden {
                *seen = tab0_hidden;
                true
            } else {
                false
            }
        });
        if hidden_changed {
            untracked(|| {
                cx.emit(LegacyRouteViewEvent::CatalogHidden {
                    hidden: tab0_hidden,
                });
            });
        }
    });

    let active_key = computed(move || {
        (
            u64::from(props.tab_id.get()),
            decode_route(&props.route_kind.get(), props.entity_id.get()),
        )
    });

    view().flex_1().min_h(px(0.0)).child(dynamic(move || {
        let (tab_id, route) = active_key.get();
        untracked(move || match route {
            Route::Today => crate::today::today_view(store).into_element(),
            Route::Upcoming => crate::upcoming::upcoming_view(store).into_element(),
            Route::Tasks => crate::tasks::tasks_view(store, move || {
                store.create_open.set(Some(Create::Task));
            })
            .into_element(),
            Route::Calendar => calendar::calendar_view(store).into_element(),
            Route::Favorites => collections::favorites_view(store).into_element(),
            Route::Tags => collections::tags_view(store, None).into_element(),
            Route::Tag(id) => collections::tags_view(store, Some(id)).into_element(),
            Route::QuickNotes => quick_notes::quick_notes_view(store, None).into_element(),
            Route::QuickNote(id) => quick_notes::quick_notes_view(store, Some(id)).into_element(),
            Route::KnowledgeBases => crate::kb::kb_shelf(store).into_element(),
            Route::Book(book_id) => crate::kb::book_shell(
                store,
                tab_id,
                book_id,
                crate::kb::CatalogFocus::Home,
                crate::kb::CatalogNav::Book,
            )
            .into_element(),
            Route::Document(doc_id) => match store.document(doc_id) {
                Some(document) => crate::kb::book_shell(
                    store,
                    tab_id,
                    document.book_id,
                    crate::kb::CatalogFocus::Document(doc_id),
                    crate::kb::CatalogNav::Book,
                )
                .into_element(),
                None => crate::kb::kb_shelf(store).into_element(),
            },
            Route::Project(project_id) => {
                crate::projects::project_view(store, tab_id, project_id).into_element()
            }
            Route::ProjectEditor(editing) => {
                crate::projects::project_editor_view(store, editing).into_element()
            }
            Route::Trash => crate::kb::trash_view(store).into_element(),
            Route::Settings => appearance::settings_view(store).into_element(),
            Route::Start => view().flex_1().into_element(),
        })
    }))
}

fn decode_route(kind: &str, entity_id: Option<i64>) -> Route {
    match kind {
        "start" => Route::Start,
        "today" => Route::Today,
        "upcoming" => Route::Upcoming,
        "tasks" => Route::Tasks,
        "calendar" => Route::Calendar,
        "quickNotes" => Route::QuickNotes,
        "quickNote" => entity_id.map_or(Route::QuickNotes, Route::QuickNote),
        "favorites" => Route::Favorites,
        "tags" => Route::Tags,
        "tag" => entity_id.map_or(Route::Tags, Route::Tag),
        "knowledgeBases" => Route::KnowledgeBases,
        "book" => entity_id.map_or(Route::KnowledgeBases, Route::Book),
        "document" => entity_id.map_or(Route::KnowledgeBases, Route::Document),
        "project" => entity_id.map_or(Route::Tasks, Route::Project),
        "projectEditor" => Route::ProjectEditor(entity_id),
        "trash" => Route::Trash,
        "settings" => Route::Settings,
        _ => Route::Today,
    }
}

fn encode_route(route: &Route) -> (String, Option<i64>) {
    match *route {
        Route::Start => ("start".to_owned(), None),
        Route::Today => ("today".to_owned(), None),
        Route::Upcoming => ("upcoming".to_owned(), None),
        Route::Tasks => ("tasks".to_owned(), None),
        Route::Calendar => ("calendar".to_owned(), None),
        Route::QuickNotes => ("quickNotes".to_owned(), None),
        Route::QuickNote(id) => ("quickNote".to_owned(), Some(id)),
        Route::Favorites => ("favorites".to_owned(), None),
        Route::Tags => ("tags".to_owned(), None),
        Route::Tag(id) => ("tag".to_owned(), Some(id)),
        Route::KnowledgeBases => ("knowledgeBases".to_owned(), None),
        Route::Book(id) => ("book".to_owned(), Some(id)),
        Route::Document(id) => ("document".to_owned(), Some(id)),
        Route::Project(id) => ("project".to_owned(), Some(id)),
        Route::ProjectEditor(id) => ("projectEditor".to_owned(), id),
        Route::Trash => ("trash".to_owned(), None),
        Route::Settings => ("settings".to_owned(), None),
    }
}

fn decode_project_section(section: &str) -> Option<ProjectSection> {
    match section {
        "overview" => Some(ProjectSection::Overview),
        "tasks" => Some(ProjectSection::Tasks),
        "board" => Some(ProjectSection::Board),
        "documents" => Some(ProjectSection::Documents),
        _ => None,
    }
}

fn encode_project_section(section: ProjectSection) -> &'static str {
    match section {
        ProjectSection::Overview => "overview",
        ProjectSection::Tasks => "tasks",
        ProjectSection::Board => "board",
        ProjectSection::Documents => "documents",
    }
}

fn decode_settings_page(key: &str) -> Option<SettingsPage> {
    match key {
        "general" => Some(SettingsPage::General),
        "appearance" => Some(SettingsPage::Appearance),
        "editor" => Some(SettingsPage::Editor),
        "notifications" => Some(SettingsPage::Notifications),
        "data" => Some(SettingsPage::Data),
        "shortcuts" => Some(SettingsPage::Shortcuts),
        "about" => Some(SettingsPage::About),
        _ => None,
    }
}

fn decode_outline_jump(encoded: &str) -> Option<OutlineRequest> {
    let mut parts = encoded.split(':');
    let tab_id = parts.next()?.parse().ok()?;
    let ordinal = parts.next()?.parse().ok()?;
    let nonce = parts.next()?.parse().ok()?;
    Some(OutlineRequest {
        tab_id,
        ordinal,
        nonce,
    })
}
