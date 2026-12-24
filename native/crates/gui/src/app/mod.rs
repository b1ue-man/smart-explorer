#[path = "access_modules.rs"]
mod access_modules;
pub use access_modules::*;
#[path = "core/agent_update_remote.rs"]
mod agent_update_remote;
#[path = "core/analytics_access.rs"]
mod analytics_access;
#[path = "core/analytics_accessibility.rs"]
mod analytics_accessibility;
#[path = "core/analytics_controls_ui.rs"]
mod analytics_controls_ui;
#[path = "core/analytics_core.rs"]
mod analytics_core;
#[path = "core/analytics_measure.rs"]
mod analytics_measure;
#[path = "os/shared/analytics_measure_store.rs"]
mod analytics_measure_store;
#[path = "core/analytics_mounts.rs"]
mod analytics_mounts;
#[path = "core/analytics_overview_ui.rs"]
mod analytics_overview_ui;
#[path = "core/analytics_paint.rs"]
mod analytics_paint;
#[path = "core/analytics_ui.rs"]
mod analytics_ui;
#[path = "core/analytics_view.rs"]
mod analytics_view;
#[path = "core/app_models.rs"]
mod app_models;
#[path = "core/bisync_conflict_ui.rs"]
mod bisync_conflict_ui;
#[path = "core/bisync_conflicts.rs"]
mod bisync_conflicts;
#[path = "core/bisync_merge.rs"]
mod bisync_merge;
#[path = "core/bisync_ui.rs"]
mod bisync_ui;
#[path = "core/central_tabs.rs"]
mod central_tabs;
#[path = "os/shared/clipboard.rs"]
mod clipboard;
#[path = "core/clipboard_keys.rs"]
mod clipboard_keys;
#[path = "os/shared/clipboard_lifecycle.rs"]
mod clipboard_lifecycle;
#[path = "os/shared/clipboard_materialize.rs"]
mod clipboard_materialize;
#[path = "os/shared/clipboard_provide.rs"]
mod clipboard_provide;
#[path = "core/clipboard_state.rs"]
mod clipboard_state;
#[path = "core/cloud_ui_core.rs"]
mod cloud_ui_core;
#[path = "core/connect_dialog_ui.rs"]
mod connect_dialog_ui;
#[path = "core/connection_cleanup.rs"]
mod connection_cleanup;
#[path = "core/connection_edit_ui.rs"]
mod connection_edit_ui;
#[cfg(all(test, windows))]
#[path = "os/shared/copy_paste_task_tests.rs"]
mod copy_paste_task_tests;
#[cfg(test)]
#[path = "core/windows_analysis_ui_task.rs"]
mod windows_analysis_ui_task;
pub use connection_cleanup::{cleanup_removed_endpoint_state, CleanupReport, RemovedEndpointScope};
#[path = "core/connection_state.rs"]
mod connection_state;
#[path = "core/content_search_dialog.rs"]
mod content_search_dialog;
#[path = "core/content_search_nav.rs"]
mod content_search_nav;
#[path = "core/content_search_panel_menu.rs"]
mod content_search_panel_menu;
#[path = "core/content_search_results.rs"]
mod content_search_results;
#[path = "core/content_search_results_ui.rs"]
mod content_search_results_ui;
#[path = "core/content_search_run.rs"]
mod content_search_run;
#[path = "core/copy_dialog.rs"]
mod copy_dialog;
#[path = "core/delete_actions.rs"]
mod delete_actions;
#[path = "core/delete_drain.rs"]
mod delete_drain;
#[path = "core/delete_hostile_names.rs"]
mod delete_hostile_names;
#[path = "core/delete_lifecycle.rs"]
mod delete_lifecycle;
#[path = "core/delete_status.rs"]
mod delete_status;
#[path = "core/delete_worker.rs"]
mod delete_worker;
#[path = "desktop_modules.rs"]
mod desktop_modules;
pub use desktop_modules::*;
#[path = "core/device_page_layout.rs"]
mod device_page_layout;
#[path = "core/device_rights_model.rs"]
mod device_rights_model;
#[path = "core/device_rights_ui.rs"]
mod device_rights_ui;
#[path = "core/dialog_geometry.rs"]
mod dialog_geometry;
#[path = "os/shared/dialog_geometry_store.rs"]
mod dialog_geometry_store;
#[path = "core/dialogs.rs"]
mod dialogs;
#[path = "os/shared/drag_drop.rs"]
mod drag_drop;
#[path = "core/drains_connect.rs"]
mod drains_connect;
#[path = "drive_modules.rs"]
mod drive_modules;
#[path = "core/folder_conflict_ui.rs"]
mod folder_conflict_ui;
#[path = "core/partial_scan.rs"]
mod partial_scan;
#[path = "core/settings_form.rs"]
mod settings_form;
#[path = "core/settings_navigation.rs"]
mod settings_navigation;
pub use drive_modules::*;
#[path = "os/shared/file_actions.rs"]
mod file_actions;
#[path = "core/filter_scope.rs"]
mod filter_scope;
#[path = "core/filterbar.rs"]
mod filterbar;
#[path = "core/frame_keyboard.rs"]
mod frame_keyboard;
#[path = "core/frame_layout.rs"]
mod frame_layout;
#[path = "core/frame_update.rs"]
mod frame_update;
#[path = "core/index_persistence.rs"]
mod index_persistence;
#[path = "core/init.rs"]
mod init;
#[path = "core/job_editor.rs"]
mod job_editor;
#[path = "core/job_editor_pages.rs"]
mod job_editor_pages;
#[cfg(test)]
#[path = "core/job_editor_pages_tests.rs"]
mod job_editor_pages_tests;
#[path = "core/job_editor_ui.rs"]
mod job_editor_ui;
#[path = "core/job_editor_validation.rs"]
mod job_editor_validation;
#[path = "core/landing.rs"]
mod landing;
#[path = "core/landing_tiles.rs"]
mod landing_tiles;
#[path = "core/licenses_ui.rs"]
mod licenses_ui;
#[path = "core/location_labels.rs"]
mod location_labels;
#[path = "core/md_images.rs"]
mod md_images;
#[path = "core/md_links.rs"]
mod md_links;
#[path = "core/md_render.rs"]
mod md_render;
#[cfg(any(windows, test))]
#[path = "core/media_launch_plan.rs"]
mod media_launch_plan;
#[path = "core/menus_settings.rs"]
mod menus_settings;
#[path = "core/menus_sync.rs"]
mod menus_sync;
#[path = "core/menus_sync_jobs.rs"]
mod menus_sync_jobs;
#[path = "core/merge_ui.rs"]
mod merge_ui;
#[path = "core/mount_peer_roots.rs"]
mod mount_peer_roots;
#[path = "core/mount_runtime_ui.rs"]
mod mount_runtime_ui;
#[path = "core/mount_ui.rs"]
mod mount_ui;
#[path = "core/mount_ui_cache_settings.rs"]
mod mount_ui_cache_settings;
#[path = "core/mount_ui_draft.rs"]
mod mount_ui_draft;
#[path = "core/mount_ui_helpers.rs"]
mod mount_ui_helpers;
#[path = "core/omni_accel.rs"]
mod omni_accel;
#[path = "core/picker_async.rs"]
mod picker_async;
#[path = "os/shared/picker_connections.rs"]
mod picker_connections;
#[path = "core/picker_impl.rs"]
mod picker_impl;
#[path = "core/picker_locations.rs"]
mod picker_locations;
#[path = "core/picker_types.rs"]
mod picker_types;
#[cfg(windows)]
#[path = "os/windows.rs"]
mod platform_helpers;
#[cfg(not(windows))]
#[path = "os/linux_os.rs"]
mod platform_helpers;
#[path = "core/read_access.rs"]
mod read_access;
#[path = "os/shared/recursive_clipboard.rs"]
mod recursive_clipboard;
#[path = "core/recursive_navigation.rs"]
mod recursive_navigation;
#[path = "core/recursive_transfer.rs"]
mod recursive_transfer;
#[path = "core/recursive_tree.rs"]
mod recursive_tree;
#[cfg(test)]
#[path = "core/search_recursive_access_task.rs"]
mod search_recursive_access_task;
#[path = "core/settings_ai_plugin.rs"]
mod settings_ai_plugin;
#[path = "core/settings_background.rs"]
mod settings_background;
#[path = "core/settings_cloud.rs"]
mod settings_cloud;
#[path = "core/settings_languages.rs"]
mod settings_languages;
#[path = "core/settings_ui.rs"]
mod settings_ui;
#[path = "core/settings_updates.rs"]
mod settings_updates;
#[path = "core/update_unsigned_ui.rs"]
mod update_unsigned_ui;
#[cfg(windows)]
const OPEN_WITH_CHOOSER_SUPPORTED: bool = true;
#[cfg(not(windows))]
const OPEN_WITH_CHOOSER_SUPPORTED: bool = false;
#[path = "core/error_log_ui.rs"]
mod error_log_ui;
#[path = "core/error_report.rs"]
mod error_report;
#[cfg(test)]
#[path = "core/gui_design_task_capture.rs"]
mod gui_design_task_capture;
#[cfg(test)]
#[path = "core/gui_design_task_tests.rs"]
mod gui_design_task_tests;
#[cfg(test)]
#[path = "core/gui_design_task_ui.rs"]
mod gui_design_task_ui;
#[path = "core/host_key_ui.rs"]
mod host_key_ui;
#[path = "core/navigation_path.rs"]
mod navigation_path;
#[path = "core/prefs_tabs.rs"]
mod prefs_tabs;
#[path = "core/prelude.rs"]
mod prelude;
#[path = "core/preview_core.rs"]
mod preview_core;
#[path = "core/projects_open.rs"]
mod projects_open;
#[path = "core/projects_state.rs"]
mod projects_state;
#[path = "core/projects_ui.rs"]
mod projects_ui;
#[path = "core/projects_ui_detail.rs"]
mod projects_ui_detail;
#[path = "core/quickshare_modules.rs"]
mod quickshare_modules;
#[path = "core/reclaim_core.rs"]
mod reclaim_core;
#[path = "core/reclaim_remote_trash.rs"]
mod reclaim_remote_trash;
#[path = "core/reclaim_results_ui.rs"]
mod reclaim_results_ui;
#[path = "core/reclaim_ui.rs"]
mod reclaim_ui;
#[path = "core/remote_context_menu.rs"]
mod remote_context_menu;
#[path = "core/remote_context_plan.rs"]
mod remote_context_plan;
#[path = "os/shared/remote_helpers.rs"]
mod remote_helpers;
#[path = "os/shared/remote_open.rs"]
mod remote_open;
#[path = "core/scanning.rs"]
mod scanning;
#[path = "screen_modules.rs"]
mod screen_modules;
pub use screen_modules::*;
use screen_modules::{family_viewer, family_viewer_events, family_viewer_session};
#[path = "core/family_device_ui.rs"]
mod family_device_ui;
#[path = "core/family_picker.rs"]
mod family_picker;
#[path = "core/share.rs"]
mod share;
#[path = "core/share_apps_ui.rs"]
mod share_apps_ui;
#[path = "core/share_discovery_events.rs"]
mod share_discovery_events;
#[path = "core/share_discovery_state.rs"]
mod share_discovery_state;
#[path = "core/share_discovery_ui.rs"]
mod share_discovery_ui;
#[path = "core/share_exec_jobs_ui.rs"]
mod share_exec_jobs_ui;
#[path = "core/share_exec_ui.rs"]
mod share_exec_ui;
#[path = "core/share_login_ui.rs"]
mod share_login_ui;
#[path = "core/share_rdp_ui.rs"]
mod share_rdp_ui;
#[cfg(test)]
#[path = "core/share_remote_task_tests.rs"]
mod share_remote_task_tests;
#[path = "core/share_rights_choice_ui.rs"]
mod share_rights_choice_ui;
#[path = "core/share_rights_core.rs"]
mod share_rights_core;
#[path = "core/share_rights_model.rs"]
mod share_rights_model;
#[path = "core/share_rights_more_ui.rs"]
mod share_rights_more_ui;
#[path = "core/share_rights_rows_ui.rs"]
mod share_rights_rows_ui;
#[path = "core/share_rights_ui.rs"]
mod share_rights_ui;
#[path = "core/share_routes_ui.rs"]
mod share_routes_ui;
#[path = "core/share_tcp_ui.rs"]
mod share_tcp_ui;
#[path = "core/shell_commands.rs"]
mod shell_commands;
#[path = "core/shell_toolbar.rs"]
mod shell_toolbar;
#[path = "core/shutdown.rs"]
mod shutdown;
#[path = "core/sidebar.rs"]
mod sidebar;
#[path = "core/sidebar_locations.rs"]
mod sidebar_locations;
#[path = "core/state.rs"]
mod state;
#[path = "core/status_errors.rs"]
mod status_errors;
#[path = "core/support_paths.rs"]
mod support_paths;
#[path = "core/sync_core.rs"]
mod sync_core;
#[path = "os/shared/sync_exit_gate.rs"]
mod sync_exit_gate;
#[path = "core/sync_job_log_ui.rs"]
mod sync_job_log_ui;
#[path = "core/sync_job_state_ui.rs"]
mod sync_job_state_ui;
#[path = "os/shared/sync_jobs.rs"]
mod sync_jobs;
#[cfg(test)]
#[path = "os/shared/sync_links_task_tests.rs"]
mod sync_links_task_tests;
#[path = "os/shared/sync_manual_project.rs"]
mod sync_manual_project;
#[path = "os/shared/sync_manual_run.rs"]
mod sync_manual_run;
#[path = "os/shared/sync_merge_task.rs"]
mod sync_merge_task;
#[path = "core/sync_merge_types.rs"]
mod sync_merge_types;
#[cfg(test)]
#[path = "os/shared/sync_paths_task_fixture.rs"]
mod sync_paths_task_fixture;
#[cfg(test)]
#[path = "os/shared/sync_paths_task_tests.rs"]
mod sync_paths_task_tests;
#[path = "core/sync_preview_types.rs"]
mod sync_preview_types;
#[path = "core/sync_partner_editor.rs"]
mod sync_partner_editor;
#[cfg(test)]
#[path = "core/sync_partner_tests.rs"]
mod sync_partner_tests;
#[path = "core/sync_partners_model.rs"]
mod sync_partners_model;
#[path = "core/sync_partners_ui.rs"]
mod sync_partners_ui;
#[path = "core/sync_run_state.rs"]
mod sync_run_state;
#[path = "os/shared/sync_versions_task.rs"]
mod sync_versions_task;
#[path = "core/sync_versions_ui.rs"]
mod sync_versions_ui;
#[path = "core/table.rs"]
mod table;
#[path = "core/table_accessibility.rs"]
mod table_accessibility;
#[path = "core/table_interaction.rs"]
mod table_interaction;
#[path = "core/table_scroll.rs"]
mod table_scroll;
#[path = "core/temp_recovery_ui.rs"]
mod temp_recovery_ui;
#[cfg(test)]
#[path = "core/tests.rs"]
mod tests;
#[path = "core/text_tools.rs"]
mod text_tools;
#[cfg(test)]
#[path = "core/text_tools_tests.rs"]
mod text_tools_tests;
#[path = "core/text_view_body.rs"]
mod text_view_body;
#[path = "core/text_view_find.rs"]
mod text_view_find;
#[path = "core/text_view_search.rs"]
mod text_view_search;
#[path = "core/text_view_style.rs"]
mod text_view_style;
#[cfg(test)]
#[path = "core/text_view_tests.rs"]
mod text_view_tests;
#[path = "core/text_view_ui.rs"]
mod text_view_ui;
#[path = "core/text_view_window.rs"]
mod text_view_window;
#[path = "core/text_view_worker.rs"]
mod text_view_worker;
#[path = "core/theme.rs"]
mod theme;
#[path = "core/transfer_center.rs"]
mod transfer_center;
#[path = "core/transfer_clip.rs"]
mod transfer_clip;
#[path = "os/shared/transfer_helpers.rs"]
mod transfer_helpers;
#[path = "core/transfer_jobs.rs"]
mod transfer_jobs;
#[path = "core/transfer_lifecycle.rs"]
mod transfer_lifecycle;
#[path = "core/transfer_recovery_ui.rs"]
mod transfer_recovery_ui;
pub use transfer_recovery_ui::{
    choose as choose_recovery_endpoint, register_commands_panel, CommandsPanel,
};
#[path = "core/transfer_route.rs"]
mod transfer_route;
#[path = "core/transfer_rows.rs"]
mod transfer_rows;
#[path = "core/transfer_selection.rs"]
mod transfer_selection;
#[path = "core/transfer_targets.rs"]
mod transfer_targets;
#[cfg(test)]
#[path = "core/transfer_test_support.rs"]
mod transfer_test_support;
#[path = "core/transfer_window.rs"]
mod transfer_window;
#[path = "core/treemap.rs"]
mod treemap;
#[path = "core/ui_preferences.rs"]
mod ui_preferences;
#[path = "vault_modules.rs"]
mod vault_modules;
pub use vault_modules::*;
#[path = "core/view_refresh.rs"]
mod view_refresh;
#[path = "core/view_selection.rs"]
mod view_selection;
#[path = "core/viewport_policy.rs"]
pub(in crate::app) mod viewport_policy;
#[path = "os/shared/watchers.rs"]
mod watchers;

use app_models::*;
use delete_lifecycle::*;
use job_editor::*;
use mount_ui::*;
use picker_types::*;
use platform_helpers::*;
use remote_helpers::*;
pub use state::App;
use state::ReadyUpdate;
use support_paths::*;
use transfer_helpers::*;
use treemap::*;
