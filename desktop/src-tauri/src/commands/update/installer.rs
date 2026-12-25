//! 安装版更新信息查询（tauri-plugin-updater）/ Installed-build update info check (tauri-plugin-updater)
//!
//! 基于 tauri-plugin-updater 检查更新信息（正式版/beta 版端点选择、代理、强制模式），
//! 返回最新版本号、发布日期与更新日志供前端展示。
//! 自定义策略下仅做信息查询：不缓存 Update 对象、不下载也不安装（见 `update.rs` 文档）。
//! 适用形态：Windows NSIS 安装版、Linux deb/AppImage（含便携 AppImage）、macOS。
//!
//! Checks update information via tauri-plugin-updater (stable/beta endpoint
//! selection, proxy, force mode) and returns the latest version, date and
//! changelog for the frontend. Under the custom policy this is info-only: no
//! Update object is cached and nothing is downloaded or installed (see
//! `update.rs` docs).
//! Applies to: Windows NSIS installed builds, Linux deb/AppImage (including the
//! portable AppImage), macOS.

use super::CmdResult;
use crate::state::DesktopState;
use tauri::State;

/// 安装版更新检查：根据 `check_prerelease`（beta 版强制开启）选择端点。
/// Installed-build update check: endpoint selection follows `check_prerelease`
/// (forced on for beta builds).
///
/// - `check_prerelease = false`：使用 `/releases/latest/download/latest.json`（仅正式版）
/// - `check_prerelease = true` ：先通过 GitHub API 找到最新 Release（含 prerelease），
///   再构造对应的 `latest.json` 下载 URL 用于 tauri-plugin-updater 检查。
///
/// - `check_prerelease = false`: uses `/releases/latest/download/latest.json` (stable only)
/// - `check_prerelease = true` : queries GitHub API for the latest release (including prerelease),
///   then constructs the corresponding `latest.json` URL for tauri-plugin-updater.
///
/// `force = true`（关于页点版本号 5 次激活的强制模式）时跳过版本比较，
/// 只要远端存在 release 即视为可更新，便于验证更新信息展示。
/// With `force = true` (force mode armed by tapping the version 5× on the About
/// page), version comparison is skipped — any remote release counts as
/// available, for exercising the update info UI.
///
/// Params：
/// - `app` (`tauri::AppHandle`)：Tauri 应用句柄 / Tauri application handle
/// - `state` (`&State<'_, DesktopState>`)：桌面端全局状态 / Desktop global state
/// - `force` (`Option<bool>`)：是否启用强制模式（跳过版本比较）/ Whether to skip version comparison
pub(super) async fn check_installer(
	app: tauri::AppHandle,
	state: &State<'_, DesktopState>,
	force: Option<bool>,
) -> CmdResult<serde_json::Value> {
	use tauri_plugin_updater::UpdaterExt;

	let settings = state.app_state.get_settings();
	// GitHub 访问代理解析：community_proxy_url，空则直连（语义见 lib resolve_github_proxy）。
	// api_proxy_url 是 Stripchat API 专用代理，与 GitHub 无关，绝不可混用。
	// GitHub proxy resolution: community_proxy_url, direct when empty (see lib
	// resolve_github_proxy). api_proxy_url is Stripchat-API-specific and
	// unrelated to GitHub and must never be mixed in.
	let proxy_url = stripchat_recorder_lib::update::resolve_github_proxy(
		settings.community_proxy_url.as_deref(),
	);
	let check_prerelease =
		stripchat_recorder_lib::update::is_beta_version() || settings.check_prerelease;

	/// GitHub 仓库所有者 / GitHub repository owner
	const OWNER: &str = "ChanTrail";
	/// GitHub 仓库名 / GitHub repository name
	const REPO: &str = "StripchatRecorder";

	// 通过 GitHub API 抓取最新 Release（含 prerelease 时取数组第一个）：
	// 一是 prerelease 模式需要 tag 构造 latest.json URL；二是取其 release_notes
	// 作为更新日志——latest.json 的 notes 字段只是发版脚本写入的一句占位符
	// （"See ... for release notes"），直接展示会与 GitHub release 页面内容不一致。
	// 非 prerelease 模式下 API 抓取失败不阻断检查（notes 回退占位符），
	// prerelease 模式则因端点构造依赖而必须成功。
	//
	// Fetch the latest release through the GitHub API (array first-element when
	// including prereleases) for two reasons: prerelease mode needs the tag to
	// build the latest.json URL, and its release_notes supply the changelog —
	// latest.json's notes field is only a placeholder line written by the
	// release workflow ("See ... for release notes"), which would not match the
	// GitHub release page. In non-prerelease mode an API failure does not block
	// the check (notes fall back to the placeholder); in prerelease mode the
	// fetch is mandatory because the endpoint construction depends on it.
	let release_info = match stripchat_recorder_lib::update::fetch_latest_release_with_assets(
		proxy_url.as_deref(),
		check_prerelease,
		stripchat_recorder_lib::update::AssetKind::Server,
		settings.community_mirror_url.as_deref(),
	)
	.await
	{
		Ok((release, _)) => Some(release),
		Err(e) => {
			if check_prerelease {
				return Err(format!("获取最新 Release 信息失败: {}", e));
			}
			None
		}
	};

	let endpoint_url: String = if check_prerelease {
		// release_info 在 prerelease 模式下必然存在（失败已在上方返回）/
		// release_info is guaranteed present in prerelease mode (failure returns above)
		let release = release_info.as_ref().expect(
			"prerelease 模式下 release_info 必有值 / release_info must exist in prerelease mode",
		);
		let tag = format!("v{}", release.latest_version);
		format!(
			"https://github.com/{}/{}/releases/download/{}/latest.json",
			OWNER, REPO, tag
		)
	} else {
		format!(
			"https://github.com/{}/{}/releases/latest/download/latest.json",
			OWNER, REPO
		)
	};

	let url = endpoint_url
		.parse::<url::Url>()
		.map_err(|e| e.to_string())?;

	let mut builder = app
		.updater_builder()
		.endpoints(vec![url])
		.map_err(|e| e.to_string())?;

	// 强制模式：比较器恒真，远端有 release 即「有更新」
	// Force mode: comparator always true — any remote release counts as an update
	if force.unwrap_or(false) {
		builder = builder.version_comparator(|_current, _remote| true);
	}

	if let Some(proxy) = proxy_url.as_deref().filter(|s| !s.is_empty())
		&& let Ok(proxy_url_parsed) = proxy.parse::<url::Url>()
	{
		builder = builder.proxy(proxy_url_parsed);
	}

	let updater = builder.build().map_err(|e| e.to_string())?;
	match updater.check().await.map_err(|e| e.to_string())? {
		Some(update) => {
			// 更新日志优先采用 GitHub API 的完整 release notes；
			// API 不可用（非 prerelease 模式的容错路径）时回退 latest.json 的 notes
			// Prefer the full release notes from the GitHub API; fall back to
			// latest.json's notes when the API was unavailable (the tolerated
			// failure path of non-prerelease mode)
			let body = release_info
				.as_ref()
				.map(|r| r.release_notes.clone())
				.filter(|notes| !notes.is_empty())
				.or(update.body.clone());
			let info = serde_json::json!({
				"available": true,
				"portable": false,
				"version": update.version,
				"date": update.date.map(|d| d.unix_timestamp()),
				"body": body,
				"current_version": update.current_version,
			});
			// 自定义：仅返回更新信息，不再缓存 Update 对象（应用内安装已禁用）
			// Custom: only return update info; the Update object is no longer
			// cached because in-app installation is disabled
			Ok(info)
		}
		None => Ok(serde_json::json!({ "available": false, "portable": false })),
	}
}
