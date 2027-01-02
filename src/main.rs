#![forbid(unsafe_code)]
#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod app;
mod domain;
mod markdown;
mod commands;
mod services;
mod platform;
mod theme;
mod ui;
mod export;

/// Visible build label in the window title, About card and `--version`.
pub const BUILD_LABEL: &str = "v67";
pub const PROJECT_HOME: &str = env!("CARGO_PKG_HOMEPAGE");
pub const PROJECT_ISSUES: &str = concat!(env!("CARGO_PKG_HOMEPAGE"), "/issues");
pub const PROJECT_RELEASES: &str = concat!(env!("CARGO_PKG_HOMEPAGE"), "/releases");
pub const WINDOW_TITLE: &str = "Typora Rune v67";

use rune::{AppSpec, CloseResponse, QuitResponse, Tx, WindowPlacement};
use app::{ExitIntent, SidebarTab, State, ViewMode};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().skip(1).take_while(|arg| arg.as_str() != "--").any(|arg| arg == "--version") {
        println!("Typora Rune {BUILD_LABEL}");
        return;
    }
    if args.len() >= 4 && args[1] == "--export-html" {
        let dark = args.get(4).is_some_and(|theme| matches!(theme.as_str(), "dark" | "night"));
        match app::export_file_to_html(
            std::path::Path::new(&args[2]),
            std::path::Path::new(&args[3]),
            dark,
        ) {
            Ok(()) => {
                println!("exported HTML -> {}", args[3]);
                return;
            }
            Err(err) => {
                eprintln!("export failed: {err}");
                std::process::exit(1);
            }
        }
    }
    if args.len() >= 4 && args[1] == "--export-pdf" {
        let dark = args.get(4).is_some_and(|theme| matches!(theme.as_str(), "dark" | "night"));
        match app::export_file_to_pdf(
            std::path::Path::new(&args[2]),
            std::path::Path::new(&args[3]),
            dark,
        ) {
            Ok(()) => {
                println!("exported PDF -> {}", args[3]);
                return;
            }
            Err(err) => {
                eprintln!("PDF export failed: {err}");
                std::process::exit(1);
            }
        }
    }
    if let Err(err) = rune::set_app_icon(include_bytes!("../assets/logo/app.png").as_slice()) {
        eprintln!("typora-rune: {err}");
    }
    let spec = AppSpec::<State> {
        min_size: Some((860.0, 560.0)),
        on_key: Some(commands::on_key),
        setup: Some(setup_math),
        poll: Some(poll_math),
        families: ("Segoe UI, Microsoft YaHei UI, Helvetica Neue, Arial", "Consolas"),
        scenes: &[
            ("default", |_: &mut State| {}),
            ("blank", |_: &mut State| {}),
            ("restored", |_: &mut State| {}),
            ("block-edit", |s: &mut State| {
                s.begin_block(3);
            }),
            ("block-edit-code", |s: &mut State| {
                s.begin_block(5);
            }),
            ("block-edit-paragraph", |s: &mut State| {
                s.begin_block(10);
            }),
            ("rich-paragraph", |s: &mut State| {
                s.doc_mut().text.text = "hello 世界".into();
                s.begin_block(0);
            }),
            ("source", |s: &mut State| s.view_mode = ViewMode::Source),
            ("outline", |s: &mut State| s.sidebar_tab = SidebarTab::Outline),
            ("theme-parchment", |s: &mut State| {
                s.set_theme(crate::theme::ThemeName::Parchment);
                s.doc_mut().text.text = "# 暖纸\n\nA newspaper-style paragraph.".into();
            }),
            ("theme-reed", |s: &mut State| {
                s.set_theme(crate::theme::ThemeName::Reed);
                s.doc_mut().text.text = "# 青苇\n\nA typography-focused paragraph.".into();
            }),
            ("theme-sky", |s: &mut State| {
                s.set_theme(crate::theme::ThemeName::Sky);
                s.doc_mut().text.text = "# 浅蓝\n\nA simple white document.".into();
            }),
            ("light", |s: &mut State| s.theme_name = theme::ThemeName::GitHub),
            ("night", |s: &mut State| s.theme_name = theme::ThemeName::Night),
            ("menu", |s: &mut State| s.menu = Some(0)),
            ("theme-menu", |s: &mut State| s.menu = Some(5)),
            ("about", |s: &mut State| s.about_open = true),
            ("close-dialog", |s: &mut State| {
                s.doc_mut().dirty = true;
                s.request_close_active(&mut Tx::default());
            }),
            ("no-sidebar", |s: &mut State| s.sidebar_open = false),
            ("guide", |s: &mut State| {
                s.active = 1;
            }),
            ("guide-outline", |s: &mut State| {
                s.active = 1;
                s.sidebar_tab = SidebarTab::Outline;
            }),
            ("shortcuts", |s: &mut State| {
                s.active = 2;
            }),
            ("math", |s: &mut State| {
                s.active = 3;
            }),
            ("find", |s: &mut State| {
                s.find_bar_open = true;
                s.find_query = rune::TextEdit::new("Typora");
                s.find_query_changed();
                s.find_started = true;
                s.find_index = 1;
                s.status = format!("查找：第 2/{} 处匹配", s.find_matches().len());
            }),
            ("replace", |s: &mut State| {
                s.find_bar_open = true;
                s.replace_open = true;
                s.find_query = rune::TextEdit::new("Typora");
                s.replace_query = rune::TextEdit::new("Rune");
                s.find_query_changed();
            }),
        ],
        ..AppSpec::new(
            WINDOW_TITLE,
            (2115.0, 1225.0),
            app::init_app,
            ui::view,
        )
    };
    let mut app = editor_app(spec);
    #[cfg(target_os = "macos")]
    {
        app = platform::macos::configure(app);
    }
    if let Some(saved) = app::initial_window_placement() {
        app = app.window_placement(saved);
    }
    app.run();
}

fn editor_app(spec: AppSpec<State>) -> rune::App<State> {
    let app = rune::App::new(spec);
    // Opaque UI text uses Windows DirectWrite/ClearType, with the backend's
    // grayscale fallback on displays without a supported subpixel layout.
    #[cfg(target_os = "windows")]
    let app = app.font_smoothing(rune::FontSmoothing::ClearType);
    let handle = app.handle();
    app.on_ready(move |window| {
        let window = window.clone();
        handle.update(move |s, tx| {
            s.window_handle = Some(window);
            s.sync_title(tx);
            s.focus_empty_page(tx);
        })
    })
        .on_placement(on_placement)
        .on_close_request(on_close_request)
        .on_quit_request(on_quit_request)
        .on_quit(on_quit)
}

fn on_placement(s: &mut State, placement: WindowPlacement, _tx: &mut Tx) -> bool {
    s.window_placement = Some(placement);
    false
}

fn on_close_request(s: &mut State, tx: &mut Tx) -> CloseResponse {
    if s.request_exit(ExitIntent::CloseWindow, tx) {
        CloseResponse::Close
    } else {
        CloseResponse::Defer
    }
}

fn on_quit_request(s: &mut State, tx: &mut Tx) -> QuitResponse {
    if s.request_exit(ExitIntent::QuitApp, tx) {
        QuitResponse::Quit
    } else {
        QuitResponse::Defer
    }
}

fn on_quit(s: &mut State, _tx: &mut Tx) {
    s.save_prefs();
}

fn setup_math(s: &mut State, waker: rune::Waker) {
    s.math.set_waker(waker);
}

fn poll_math(s: &mut State, _: f64, _: &mut Tx) -> bool {
    s.math.changed()
}
