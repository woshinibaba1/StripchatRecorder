//! 系统托盘与后台驻留 / System tray and background residency
//!
//! 提供托盘图标与托盘菜单（显示主窗口 / 退出）：关闭主窗口时仅隐藏窗口，
//! 录制与轮询等后台任务继续运行；单击/双击托盘图标或点击「显示主窗口」可
//! 还原窗口，点击「退出」才真正结束进程。
//!
//! Provides the tray icon and menu (show main window / quit): closing the main
//! window only hides it while recording and polling keep running in the
//! background; clicking/double-clicking the tray icon or choosing "Show Window"
//! restores the window, and only "Quit" actually terminates the process.

use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

/// 托盘图标 ID / Tray icon id
const TRAY_ID: &str = "stripchat-recorder-tray";
/// 托盘菜单项 ID：显示主窗口 / Tray menu id: show main window
const MENU_SHOW: &str = "tray-show";
/// 托盘菜单项 ID：退出程序 / Tray menu id: quit
const MENU_QUIT: &str = "tray-quit";

/// 初始化系统托盘：菜单、图标与点击事件。
/// 托盘图标由 Tauri 资源表持有引用，函数返回后仍会保留。
///
/// Initialize the system tray: menu, icon and click handlers.
/// The tray icon is kept alive by Tauri's resource table after this returns.
///
/// Params：
/// - `app` (`&AppHandle`)：Tauri 应用句柄 / Tauri application handle
pub fn setup(app: &AppHandle) -> tauri::Result<()> {
	// 菜单项：显示主窗口 / 退出（中英双语，跟随界面语言变化无关紧要）
	let show_item =
		MenuItem::with_id(app, MENU_SHOW, "显示主窗口 / Show Window", true, None::<&str>)?;
	let quit_item = MenuItem::with_id(app, MENU_QUIT, "退出 / Quit", true, None::<&str>)?;
	let menu = Menu::with_items(app, &[&show_item, &quit_item])?;

	let mut builder = TrayIconBuilder::with_id(TRAY_ID)
		.tooltip("StripchatRecorder")
		.menu(&menu)
		// 左键单击用于唤起窗口，菜单只在右键时弹出
		.show_menu_on_left_click(false)
		.on_menu_event(|app, event| match event.id().as_ref() {
			MENU_SHOW => show_main_window(app),
			// 托盘菜单「退出」：走 app.exit 直接结束进程（不触发窗口 CloseRequested）
			MENU_QUIT => app.exit(0),
			_ => {}
		})
		.on_tray_icon_event(|tray, event| match event {
			// 左键单击或双击托盘图标：还原并聚焦主窗口
			TrayIconEvent::Click {
				button: MouseButton::Left,
				button_state: MouseButtonState::Up,
				..
			}
			| TrayIconEvent::DoubleClick {
				button: MouseButton::Left,
				..
			} => show_main_window(tray.app_handle()),
			_ => {}
		});

	// 使用应用默认窗口图标作为托盘图标
	if let Some(icon) = app.default_window_icon() {
		builder = builder.icon(icon.clone());
	}

	builder.build(app)?;
	Ok(())
}

/// 从托盘还原并聚焦主窗口（若窗口已最小化则先取消最小化）。
///
/// Restore and focus the main window from the tray (unminimizing first if needed).
///
/// Params：
/// - `app` (`&AppHandle`)：Tauri 应用句柄 / Tauri application handle
pub fn show_main_window(app: &AppHandle) {
	if let Some(window) = app.get_webview_window("main") {
		let _ = window.unminimize();
		let _ = window.show();
		let _ = window.set_focus();
	}
}
