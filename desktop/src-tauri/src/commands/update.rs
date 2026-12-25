//! 桌面端更新信息查询命令 / Desktop update info commands（自定义：仅查询信息，禁用应用内更新）
//!
//! 自定义版本策略：保留「获取上游更新信息」——查询最新 Release 的版本号、
//! 发布日期与更新日志，供关于页与版本检查通知展示；**禁用应用内下载与安装**：
//! 不再调用 tauri-plugin-updater 安装，也不再交接独立 updater 替换程序文件，
//! 用户需自行前往 GitHub Releases 手动下载新版本。
//!
//! Custom policy: keep fetching upstream update *information* (latest release
//! version, publish date and changelog for the About page and the version-check
//! notification), while disabling in-app download and installation — neither
//! tauri-plugin-updater installation nor the standalone updater handover runs;
//! users download new versions manually from GitHub Releases.
//!
//! 信息查询按分发形态在编译期分流：
//! - 安装版（NSIS/deb/AppImage/dmg）：走 tauri-plugin-updater 的版本检查
//!   （正式版/beta 版端点选择、代理、强制模式），见 [`installer::check_installer`]。
//! - Windows 便携版（`--no-bundle` + `portable` feature 的裸 exe）：直接查询
//!   GitHub Release 并匹配 `-portable.zip` asset，见 [`portable::check_portable`]。
//!
//! The info check is selected at compile time by distribution shape:
//! - Installed builds: version check via tauri-plugin-updater (stable/beta
//!   endpoint selection, proxy, force mode), see [`installer::check_installer`].
//! - Windows portable builds: query the GitHub release directly and match the
//!   `-portable.zip` asset, see [`portable::check_portable`].

mod installer;
mod portable;

use super::CmdResult;
use crate::state::DesktopState;
use tauri::State;

/// 是否使用便携版 zip 更新信息查询流程。
/// 仅 Windows 便携版为 true：`portable` feature 同时覆盖 Windows 裸 exe 与
/// Linux AppImage 两种形态，而 AppImage 由 tauri-plugin-updater 原生支持，
/// 只有 Windows 便携版需要走 GitHub Release 直查流程。
/// Whether to use the portable zip update-info flow. True only for Windows
/// portable builds: the `portable` feature covers both the Windows bare exe
/// and the Linux AppImage, but the AppImage is natively supported by
/// tauri-plugin-updater — only Windows portable needs the direct GitHub query.
pub(crate) const PORTABLE_ZIP_UPDATE: bool =
	cfg!(feature = "portable") && cfg!(target_os = "windows");

/// 检查桌面端更新信息（仅查询，不下载不安装）。
///
/// 便携版（Windows）直接查询 GitHub Release 匹配 `-portable.zip` asset；
/// 其余形态走 tauri-plugin-updater 的版本检查（正式版/beta 版端点选择、代理、
/// 强制模式），详见 [`installer::check_installer`] 与 [`portable::check_portable`]。
///
/// Check for desktop update information (query only — no download, no install).
///
/// Portable builds (Windows) query the GitHub release directly for the
/// `-portable.zip` asset; every other shape goes through tauri-plugin-updater's
/// version check (stable/beta endpoint selection, proxy, force mode). See
/// [`installer::check_installer`] and [`portable::check_portable`] docs.
///
/// Params：
/// - `app` (`tauri::AppHandle`)：Tauri 应用句柄 / Tauri application handle
/// - `state` (`State<'_, DesktopState>`)：桌面端全局状态 / Desktop global state
/// - `force` (`Option<bool>`)：是否启用强制模式（跳过版本比较），缺省 false /
///   Whether to use force mode (skip version comparison); defaults to false
#[tauri::command]
pub async fn check_for_updates_cmd(
	app: tauri::AppHandle,
	state: State<'_, DesktopState>,
	force: Option<bool>,
) -> CmdResult<serde_json::Value> {
	if PORTABLE_ZIP_UPDATE {
		portable::check_portable(&state, force.unwrap_or(false)).await
	} else {
		installer::check_installer(app, &state, force).await
	}
}

/// 应用内下载并安装更新（自定义：已禁用）。
///
/// 保留该命令只为在旧前端或误调用时给出明确错误，不再执行任何下载/替换逻辑。
/// 上游新版本信息仍可通过 [`check_for_updates_cmd`] 获取。
///
/// Download and install an update in-app (custom: disabled).
///
/// The command is kept only to return a clear error for stale frontends or
/// accidental calls; it no longer downloads or replaces anything. Upstream
/// release info remains available through [`check_for_updates_cmd`].
#[tauri::command]
pub async fn apply_update_cmd() -> CmdResult<serde_json::Value> {
	Err(
		"应用内更新已禁用，请前往 GitHub Releases 手动下载新版本 / In-app update is disabled; please download the new version from GitHub Releases"
			.to_string(),
	)
}
