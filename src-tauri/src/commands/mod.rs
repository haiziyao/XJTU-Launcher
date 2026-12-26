//! Command layer grouped by feature domain.

pub(crate) mod accounts;
pub(crate) mod admin;
pub(crate) mod agent;
pub(crate) mod capture;
pub(crate) mod community;
pub(crate) mod config;
pub(crate) mod expose;
pub(crate) mod fonts;
pub(crate) mod http_panel;
pub(crate) mod library;
pub(crate) mod lms;
pub(crate) mod lms_drive;
pub(crate) mod mcp;
pub(crate) mod network;
pub(crate) mod personal;
pub(crate) mod pet;
pub(crate) mod providers;
pub(crate) mod school;
pub(crate) mod session;
pub(crate) mod storage;
pub(crate) mod system;
pub(crate) mod teamwork;
pub(crate) mod timetable;
pub(crate) mod updates;
pub(crate) mod workbench;

// These helpers are also used by agent tools, cache and other core modules, so
// they stay reachable as `crate::<name>` even though their commands live under
// `commands::<domain>`.
pub(crate) use providers::providers_path;
pub(crate) use school::{
    download_lms_file, fitness_appoint_inner, fitness_cancel_inner, leave_apply_inner,
    leave_cancel_inner, leave_withdraw_inner, library_write, prepare_evaluations, run_lms_homework,
    run_school_query, submit_evaluations, venue_book_inner,
};
pub(crate) use timetable::{
    apply_timetable_edit, merge_cached_timetable, run_timetable, timetable_customizations,
};
pub(crate) use workbench::{run_workbench_edit, run_workbench_read};
