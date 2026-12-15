#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod git;
mod inventory;
mod operations;
mod sources;
mod view;
mod workflow;

use gpui::{
    App, AppContext, Bounds, KeyBinding, QuitMode, TaskExt, WindowBackgroundAppearance,
    WindowBounds, WindowOptions, px, size,
};

fn main() {
    let roots: Vec<_> = std::env::args_os()
        .skip(1)
        .map(std::path::PathBuf::from)
        .filter(|path| path.is_absolute())
        .collect();
    let initial_width = if cfg!(debug_assertions) {
        std::env::var("SKILL_EXPLORER_TEST_WIDTH")
            .ok()
            .and_then(|width| width.parse::<f32>().ok())
            .filter(|width| (900.0..=2560.0).contains(width))
            .unwrap_or(1440.0)
    } else {
        1440.0
    };
    gpui_platform::application()
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(move |cx: &mut App| {
            cx.bind_keys([
                KeyBinding::new("tab", view::Tab, None),
                KeyBinding::new("shift-tab", view::PreviousTab, None),
                KeyBinding::new("ctrl-f", view::Search, None),
                KeyBinding::new("ctrl-k", view::Search, None),
                KeyBinding::new("f5", view::Rescan, None),
                KeyBinding::new("ctrl-r", view::Rescan, None),
                KeyBinding::new("ctrl-b", view::ToggleRail, None),
                KeyBinding::new("delete", view::PreviewRemoval, None),
                KeyBinding::new("escape", view::Escape, None),
                KeyBinding::new("alt-left", view::Escape, None),
            ]);
            let bounds = Bounds::centered(None, size(px(initial_width), px(850.0)), cx);
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    window_min_size: Some(size(px(900.0), px(540.0))),
                    window_background: WindowBackgroundAppearance::MicaAltBackdrop,
                    ..Default::default()
                },
                move |window, cx| {
                    window.set_window_title("Skill Explorer");
                    cx.new(|cx| view::Explorer::new(roots.clone(), window, cx))
                },
            )
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}
