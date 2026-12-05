//! 西安交大校园服务的登录与数据访问内核。
//!
//! ```no_run
//! # async fn demo() -> Result<(), xjtu_login_core::Error> {
//! use xjtu_login_core::ContextLogin;
//!
//! let mut ctx = ContextLogin::new("student-id", Some("password".into()));
//! ctx.login().await?;
//! let _courses = ctx.api().lms().courses().await?;
//!
//! let _direct = ctx.api_direct().lms().courses().await;
//! if let Ok(vpn) = ctx.api_webvpn() {
//!     let _vpn = vpn.lms().courses().await;
//! }
//! # Ok(()) }
//! ```

pub mod api;
pub mod large;
mod auth;
pub mod constants;
pub mod context;
pub mod error;
pub mod http;
pub mod launcher;
mod session;
mod transport;
mod webvpn;

pub use context::{AccessMode, ContextLogin, Service};
pub use error::{Error, Result};
pub use launcher::{apihub, campus_api as campus};
