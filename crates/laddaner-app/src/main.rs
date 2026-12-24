#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod graphics;
mod icons;
mod text_field;
mod theme;
mod views;

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::sync::{Arc, Mutex};

use anyhow::Result;
use gpui::{AppContext, Bounds, Size, TitlebarOptions, WindowBounds, WindowOptions, px};
#[cfg(target_os = "macos")]
use gpui::{KeyBinding, Menu, MenuItem};
use laddaner_core::Config;
use tracing_subscriber::EnvFilter;
use tracing_subscriber::fmt::MakeWriter;

use crate::app::LaddanerApp;
use crate::icons::LaddanerAssets;

#[cfg(target_os = "macos")]
gpui::actions!(laddaner, [Quit]);

#[derive(Clone)]
struct LogSink {
    file: Option<Arc<Mutex<File>>>,
}

struct LogWriter {
    file: Option<Arc<Mutex<File>>>,
}

impl Write for LogWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let _ = io::stderr().write_all(buf);
        if let Some(f) = &self.file
            && let Ok(mut guard) = f.lock()
        {
            let _ = guard.write_all(buf);
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        let _ = io::stderr().flush();
        if let Some(f) = &self.file
            && let Ok(mut guard) = f.lock()
        {
            let _ = guard.flush();
        }
        Ok(())
    }
}

impl<'a> MakeWriter<'a> for LogSink {
    type Writer = LogWriter;

    fn make_writer(&'a self) -> Self::Writer {
        LogWriter {
            file: self.file.clone(),
        }
    }
}

fn init_logging() {
    let log_path = Config::log_file_path();
    if let Some(parent) = log_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(meta) = fs::metadata(&log_path)
        && meta.len() > 2 * 1024 * 1024
    {
        let _ = fs::rename(&log_path, log_path.with_extension("log.old"));
    }
    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log_path)
        .ok()
        .map(|f| Arc::new(Mutex::new(f)));

    let filter = EnvFilter::try_from_env("LADDANER_LOG")
        .or_else(|_| EnvFilter::try_from_default_env())
        .unwrap_or_else(|_| EnvFilter::new("info"));

    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_ansi(false)
        .with_writer(LogSink { file })
        .init();

    tracing::info!(log = %log_path.display(), "Laddaner started");
}

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args_os().collect();
    if args.len() == 2 && matches!(args[1].to_str(), Some("--version" | "-V")) {
        println!("Laddaner {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }

    init_logging();

    let initial_arg = std::env::args().nth(1);
    let app = gpui_platform::application().with_assets(LaddanerAssets);
    app.run(move |cx| {
        #[cfg(target_os = "macos")]
        {
            cx.on_action(|_: &Quit, cx| cx.quit());
            cx.bind_keys([KeyBinding::new("cmd-q", Quit, None)]);
            cx.set_menus(vec![
                Menu::new("Laddaner").items([MenuItem::action("Quit Laddaner", Quit)]),
            ]);
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
            cx.activate(true);
        }

        let bounds = Bounds::centered(
            None,
            Size {
                width: px(1280.),
                height: px(820.),
            },
            cx,
        );
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(Size {
                width: px(960.),
                height: px(620.),
            }),
            titlebar: Some(TitlebarOptions {
                title: Some("Laddaner".into()),
                appears_transparent: !cfg!(target_os = "macos"),
                traffic_light_position: None,
            }),
            app_id: Some("com.chipichapa.Laddaner".into()),
            focus: true,
            show: true,
            ..Default::default()
        };

        let arg = initial_arg.clone();
        cx.open_window(options, move |window, cx| {
            cx.new(|cx| LaddanerApp::new(arg, window, cx))
        })
        .expect("failed opening Laddaner window");
    });

    Ok(())
}
