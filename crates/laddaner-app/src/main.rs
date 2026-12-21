mod app;
mod graphics;
mod icons;
mod text_field;
mod theme;
mod views;

use anyhow::Result;
use gpui::{AppContext, Bounds, Size, TitlebarOptions, WindowBounds, WindowOptions, px};
use tracing_subscriber::EnvFilter;

use crate::app::LaddanerApp;
use crate::icons::LaddanerAssets;

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let initial_arg = std::env::args().nth(1);
    let app = gpui_platform::application().with_assets(LaddanerAssets);
    app.run(move |cx| {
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
                appears_transparent: true,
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
