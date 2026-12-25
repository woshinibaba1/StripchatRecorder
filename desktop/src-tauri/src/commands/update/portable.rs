//! Windows 便携版更新信息查询 / Windows portable update info check
//!
//! 直接查询 GitHub Release 并匹配本平台的 `-portable.zip` asset，返回新版本号、
//! 发布日期、更新日志与发布页链接供关于页展示。
//! 自定义策略下仅做信息查询：不再缓存下载 URL、不再交接独立 updater 执行
//! 下载/替换/重启（应用内更新已禁用，见 `update.rs` 文档）。
//!
//! Queries the GitHub release directly and matches this platform's
//! `-portable.zip` asset, returning the new version, publish date, changelog and
//! release page link for the About page. Under the custom policy this is
//! info-only: the download URL is no longer cached and the standalone updater
//! handover (download/replace/relaunch) is gone — in-app updates are disabled
//! (see `update.rs` docs).

use super::CmdResult;
use crate::state::DesktopState;
use stripchat_recorder_lib::update::{
	AssetKind, fetch_latest_release_with_assets, semver_gt,
};
use tauri::State;

/// 便携版更新信息检查：直接查询 GitHub Release，匹配本平台的 `-portable.zip` asset。
///
/// 版本比较用 lib 的 `semver_gt`（与 Server 一致）；`force = true` 时跳过比较，
/// 远端有 release 即视为可更新。仅返回信息，不缓存下载地址。
///
/// Portable update info check: queries the GitHub release directly for this
/// platform's `-portable.zip` asset.
///
/// Version comparison uses the lib's `semver_gt` (same as the Server);
/// `force = true` skips the comparison — any remote release counts. Info only;
/// no download URL is cached.
///
/// Params：
/// - `state` (`&State<'_, DesktopState>`)：桌面端全局状态 / Desktop global state
/// - `force` (`bool`)：是否跳过版本比较 / Whether to skip version comparison
pub(super) async fn check_portable(
	state: &State<'_, DesktopState>,
	force: bool,
) -> CmdResult<serde_json::Value> {
	let settings = state.app_state.get_settings();
	// GitHub 访问代理解析：community_proxy_url，空则直连（语义见 lib resolve_github_proxy）/
	// GitHub proxy resolution: community_proxy_url, direct when empty (see lib resolve_github_proxy)
	let proxy_url = stripchat_recorder_lib::update::resolve_github_proxy(
		settings.community_proxy_url.as_deref(),
	);
	// beta 版本强制检查预发布，否则读取用户配置（与 Server / 安装版一致）
	// Force check_prerelease on beta builds; otherwise respect the user setting
	// (same as Server / installed builds)
	let check_prerelease =
		stripchat_recorder_lib::update::is_beta_version() || settings.check_prerelease;

	let (release, _asset_names) = fetch_latest_release_with_assets(
		proxy_url.as_deref(),
		check_prerelease,
		AssetKind::DesktopPortable,
		settings.community_mirror_url.as_deref(),
	)
	.await
	.map_err(|e| format!("获取最新 Release 信息失败: {}", e))?;

	let current = stripchat_recorder_lib::update::APP_VERSION;
	if !force && !semver_gt(&release.latest_version, current) {
		return Ok(serde_json::json!({
			"available": false,
			"portable": true,
			"current_version": current,
		}));
	}

	// 仅返回上游更新信息（版本、日期、日志、发布页链接），不再缓存下载地址，
	// 也不再触发任何下载/替换流程
	// Return upstream update info only (version, date, changelog, release page
	// link); no download URL is cached and no download/replace flow is triggered
	Ok(serde_json::json!({
		"available": true,
		"portable": true,
		"version": release.latest_version,
		// published_at 是 ISO 8601 字符串（如 2025-01-01T12:00:00Z），
		// 前端自行解析；与安装版流程的 unix 秒数类型不同，前端需兼容两种
		// published_at is an ISO 8601 string (e.g. 2025-01-01T12:00:00Z) parsed
		// by the frontend; unlike the installer flow's unix seconds — the
		// frontend handles both
		"date": release.published_at,
		"body": release.release_notes,
		"current_version": current,
		"download_url": release.download_url,
		"download_size": release.download_size,
		"release_url": release.release_url,
	}))
}
