// Domain folders group related modules; the re-exports keep the long-standing
// `crate::<module>` paths used by command modules and Tauri registration.
mod agent;
mod campus;
mod commands;
mod core;
mod features;
mod identity;
mod plugins;
mod school;
mod state;
mod workbench;

pub(crate) use agent::{expose, mcp, providers};
pub(crate) use campus::{browser as campus_browser, timetable_custom, tool_names};
pub(crate) use core::{cache, config, entrypoints, network, storage, vault};
pub(crate) use features::{fonts, icons, personal_image, pet_desktop, updates};
pub(crate) use identity::{accounts, auth, context};
pub(crate) use plugins::settings as plugin_settings;

use tauri::Manager;

pub(crate) use commands::expose::remember_expose_port;
pub(crate) use commands::mcp::mcp_path;
pub(crate) use commands::workbench::{WorkbenchEdit, WorkbenchRead};
pub(crate) use commands::{
    apply_timetable_edit, download_lms_file, fitness_appoint_inner, fitness_cancel_inner,
    leave_apply_inner, leave_cancel_inner, leave_withdraw_inner, library_write,
    merge_cached_timetable, prepare_evaluations, providers_path, run_lms_homework,
    run_school_query, run_timetable, run_workbench_edit, run_workbench_read, submit_evaluations,
    timetable_customizations, venue_book_inner,
};
pub(crate) use state::{accounts_path, config_path, device_visitor, main_only, AppState};

pub fn run() {
    if let Err(error) = storage::init_profile() {
        eprintln!("{error}");
        std::process::exit(2);
    }
    tauri::Builder::default()
        .manage(AppState::default())
        .manage(commands::school::seats::Desk::default())
        .manage(pet_desktop::State::default())
        .manage(updates::State::default())
        .manage(expose::State::default())
        .manage(features::http_panel::State::default())
        .setup(|app| {
            let home = storage::home(app.handle())?;
            if let Err(error) = features::home_guide::initialize(&home) {
                eprintln!("无法初始化主页引导记录：{}", error.kind());
            }
            vault::initialize(home)?;
            // Moves the agent data and MCP config older builds wrote to
            // ~/.xjtu-launcher into the single data folder; the credentials
            // file next to them stays where the convention says it lives.
            let _ = storage::adopt_legacy(app.handle());
            // One login runtime for every page. Loading here means the first
            // query does not have to read and decrypt auth.json again. A broken
            // data path disables auth instead of blocking app startup.
            let login = match accounts_path(app.handle()) {
                Ok(path) => context::LoginContext::bootstrap(path),
                Err(error) => context::LoginContext::unavailable(error),
            };
            if app
                .state::<AppState>()
                .auth_context
                .set(std::sync::Arc::new(login))
                .is_err()
            {
                return Err("登录上下文重复初始化".into());
            }
            // The plugin resource folder is part of the visible file area, so
            // it exists even before a plugin asks for a file.
            if let Ok(dir) = storage::file_path(app.handle(), "plugin") {
                let _ = std::fs::create_dir_all(dir);
            }
            campus_browser::install_menu(app.handle())?;
            if let Some(profile) = storage::profile() {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.set_title(&format!("XJTU Launcher · {profile}"));
                }
            }
            pet_desktop::initialize(app.handle())?;
            // Resume the endpoint only if the user left it on; a bind failure is
            // kept in the shared state so the personal page can show the reason.
            if let Ok(config) = config_path(app.handle()).and_then(|path| config::load(&path)) {
                if config.mcp_server_enabled {
                    let state = app.state::<expose::State>();
                    if let Ok(port) =
                        expose::start(app.handle(), state.inner(), config.mcp_server_port)
                    {
                        remember_expose_port(app.handle(), port);
                    }
                }
            }
            // Local WebDAV gateway for 思源网盘. Off unless the user left it on.
            features::lms_drive::webdav::init(app.handle());
            Ok(())
        })
        .on_menu_event(|app, event| {
            let id = event.id().as_ref();
            if id == "campus.autofill" {
                commands::network::fill_focused_login(app);
            } else {
                campus_browser::menu_event(app, id);
            }
        })
        .on_window_event(|window, event| {
            if window.label() == "main" && matches!(event, tauri::WindowEvent::Destroyed) {
                let _ = campus_browser::close_all(window.app_handle());
                // The hidden pet window would otherwise keep the process alive
                // after the main window is closed.
                if let Some(pet) = window.app_handle().get_webview_window(pet_desktop::LABEL) {
                    let _ = pet.destroy();
                }
            }
            if window.label() == pet_desktop::LABEL {
                if let tauri::WindowEvent::Moved(position) = event {
                    pet_desktop::remember_moved(window.app_handle(), *position);
                }
            }
        })
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            commands::config::plugin_settings,
            commands::config::save_plugin_settings,
            commands::fonts::fonts_state,
            commands::fonts::font_download,
            commands::fonts::font_download_cancel,
            commands::fonts::font_add_local,
            commands::fonts::font_remove,
            commands::fonts::font_data,
            commands::updates::update_status,
            commands::updates::check_app_update,
            commands::updates::install_app_update,
            commands::updates::restart_after_update,
            commands::school::school_catalog,
            commands::school::actions::venue_cancel,
            commands::school::seats::library_prepare,
            commands::school::seats::library_confirm,
            commands::school::evaluations::school_gste_list,
            commands::school::evaluations::school_gste_preview,
            commands::school::evaluations::school_gste_submit,
            commands::school::evaluations::school_gste_cancel,
            commands::school::evaluations::school_gste_login,
            commands::school::actions::school_leave_apply,
            commands::school::actions::school_leave_withdraw,
            commands::school::actions::school_leave_cancel,
            commands::school::actions::school_leave_upload,
            commands::school::actions::venue_captcha,
            commands::school::actions::venue_book,
            commands::school::actions::fitness_appoint,
            commands::school::actions::fitness_cancel,
            commands::system::entry_icons,
            commands::school::school_query,
            commands::school::calendar_image,
            commands::network::campus_notices,
            commands::system::cache_read,
            commands::pet::pet_view,
            commands::pet::pet_restore,
            commands::pet::pet_open_settings,
            commands::pet::pet_set_bar_hidden,
            commands::pet::pet_push_notification,
            commands::pet::pet_preview,
            commands::lms::lms_open_file,
            commands::lms::lms_save_file,
            commands::lms::lms_replay_videos,
            commands::lms::lms_open_replay,
            commands::lms_drive::lms_drive_list,
            commands::lms_drive::lms_drive_storage,
            commands::lms_drive::lms_drive_limits,
            commands::lms_drive::lms_drive_probe,
            commands::lms_drive::lms_drive_create_folder,
            commands::lms_drive::lms_drive_upload,
            commands::lms_drive::lms_drive_upload_data,
            commands::lms_drive::lms_drive_download,
            commands::lms_drive::lms_drive_rename,
            commands::lms_drive::lms_drive_delete,
            commands::lms_drive::lms_drive_references,
            commands::lms_drive::lms_drive_webdav_status,
            commands::lms_drive::lms_drive_webdav_start,
            commands::lms_drive::lms_drive_webdav_stop,
            commands::lms_drive::lms_drive_webdav_mount,
            commands::lms_drive::lms_drive_webdav_refresh,
            commands::system::save_export,
            commands::capture::capture_session_load,
            commands::capture::capture_session_save,
            commands::capture::capture_page_add,
            commands::capture::capture_pages_read,
            commands::capture::capture_pages_delete,
            commands::capture::capture_pages_order,
            commands::capture::capture_session_clear,
            commands::workbench::workbench_overview,
            commands::workbench::workbench_folder,
            commands::workbench::workbench_create_folder,
            commands::workbench::workbench_import,
            commands::workbench::workbench_update,
            commands::workbench::workbench_delete,
            commands::workbench::workbench_open,
            commands::workbench::workbench_reveal,
            commands::workbench::workbench_sync,
            commands::workbench::workbench_submit_preview,
            commands::workbench::workbench_submit,
            commands::school::evaluations::school_prepare_evaluations,
            commands::school::evaluations::school_submit_evaluations,
            commands::school::evaluations::school_cancel_evaluations,
            commands::providers::list_model_providers,
            commands::providers::list_provider_models,
            commands::providers::save_model_provider,
            commands::providers::remove_model_provider,
            commands::providers::select_model_provider,
            commands::providers::save_provider_models,
            commands::providers::set_provider_model,
            commands::providers::provider_balance,
            commands::providers::test_provider,
            commands::providers::reveal_provider_key,
            commands::mcp::list_mcp_servers,
            commands::mcp::save_mcp_server,
            commands::mcp::remove_mcp_server,
            commands::mcp::set_mcp_server_enabled,
            commands::mcp::probe_mcp_server,
            commands::agent::agent_list,
            commands::agent::agent_workspaces,
            commands::agent::agent_create_workspace,
            commands::agent::agent_set_workspace,
            commands::agent::agent_get,
            commands::agent::agent_new,
            commands::agent::agent_last_opened,
            commands::agent::agent_set_last_opened,
            commands::agent::agent_delete,
            commands::agent::agent_rename,
            commands::agent::agent_send,
            commands::agent::agent_cancel,
            commands::agent::agent_tools,
            commands::community::agent_search_status,
            commands::community::community_agent_search,
            commands::community::community_auth_status,
            commands::community::community_login,
            commands::community::community_register,
            commands::community::community_logout,
            commands::community::community_pack,
            commands::community::forum_posts,
            commands::community::forum_post,
            commands::community::forum_meta,
            commands::library::library_overview,
            commands::library::library_facets,
            commands::library::library_search,
            commands::library::library_refresh,
            commands::library::library_file_url,
            commands::library::library_save_file,
            commands::community::resource_sites,
            commands::http_panel::http_panel_refresh_profile,
            commands::http_panel::http_panel_read_doc,
            commands::http_panel::http_panel_status,
            commands::http_panel::http_panel_clear,
            commands::http_panel::http_panel_request,
            commands::admin::admin_me,
            commands::admin::admin_users,
            commands::admin::admin_set_user_disabled,
            commands::admin::admin_delete_user,
            commands::admin::admin_tokens,
            commands::admin::admin_revoke_token,
            commands::admin::admin_status,
            commands::admin::admin_content,
            commands::admin::admin_admins,
            commands::admin::admin_bind,
            commands::admin::admin_unbind,
            commands::teamwork::teamwork_organizations,
            commands::teamwork::teamwork_create_org,
            commands::teamwork::teamwork_delete_org,
            commands::teamwork::teamwork_members,
            commands::teamwork::teamwork_add_member,
            commands::teamwork::teamwork_remove_member,
            commands::teamwork::teamwork_last_org,
            commands::teamwork::teamwork_set_last_org,
            commands::teamwork::teamwork_project,
            commands::teamwork::teamwork_experiments,
            commands::teamwork::teamwork_experiment,
            commands::teamwork::teamwork_create_experiment,
            commands::teamwork::teamwork_update_experiment,
            commands::teamwork::teamwork_delete_experiment,
            commands::teamwork::teamwork_todos,
            commands::teamwork::teamwork_create_todo,
            commands::teamwork::teamwork_patch_todo,
            commands::teamwork::teamwork_files,
            commands::teamwork::teamwork_storage,
            commands::teamwork::teamwork_upload_file,
            commands::teamwork::teamwork_download_file,
            commands::teamwork::teamwork_delete_file,
            commands::teamwork::teamwork_bind_storage,
            commands::teamwork::teamwork_check_storage,
            commands::expose::expose_status,
            commands::expose::expose_tools,
            commands::expose::expose_set_enabled,
            commands::expose::expose_set_port,
            commands::expose::expose_probe,
            commands::agent::agent_presets,
            commands::agent::agent_save_preset,
            commands::agent::agent_remove_preset,
            commands::agent::agent_memories,
            commands::agent::agent_save_memory,
            commands::agent::agent_remove_memory,
            commands::agent::agent_set_role,
            commands::agent::agent_pin,
            commands::personal::personal_image_source,
            commands::personal::read_personal_image,
            commands::config::load_config,
            commands::config::take_home_guide,
            commands::config::save_config,
            commands::config::list_plugins,
            commands::accounts::account_status,
            commands::accounts::account_login_state,
            commands::accounts::forget_account_password,
            commands::accounts::start_account_login,
            commands::accounts::advance_account_login,
            commands::accounts::account_login_captcha,
            commands::accounts::account_login_qr,
            commands::accounts::cancel_account_login,
            commands::accounts::list_accounts,
            commands::accounts::switch_account,
            commands::accounts::remove_account,
            commands::accounts::set_account_avatar,
            commands::accounts::logout,
            commands::accounts::save_api_key,
            commands::timetable::query_timetable,
            commands::timetable::edit_timetable,
            commands::session::refresh_direct_session,
            commands::session::refresh_portal_session,
            commands::session::refresh_textbook_session,
            commands::session::refresh_coupon_session,
            commands::session::refresh_fitness_session,
            commands::session::refresh_profile_session,
            commands::session::refresh_lms_session,
            commands::session::refresh_library_session,
            commands::session::refresh_venue_session,
            commands::network::check_network,
            commands::network::open_external,
            commands::storage::storage_status,
            commands::storage::storage_preview,
            commands::storage::storage_migrate,
            commands::storage::storage_reveal,
            commands::storage::storage_display_path,
            commands::storage::storage_download_path
        ])
        .run(tauri::generate_context!())
        .expect("无法启动 XJTU Launcher");
}
