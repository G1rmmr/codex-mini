//! Headless reviews use the application's actual software renderer and fonts.
use super::*;
use iced::advanced::{
    Layout, Renderer as _, graphics::Viewport, layout, mouse, renderer, widget::Tree,
};

#[test]
#[ignore = "writes workspace PNGs for visual review; no window or Codex connection"]
fn render_desktop_review() {
    crate::typography::initialize();
    let directory = std::env::var_os("CODEX_MINI_REVIEW_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("codex-mini-desktop-review"));
    std::fs::create_dir_all(&directory).unwrap();
    for (theme, name) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
        for (state, width, height, scale) in [
            ("startup", 900, 600, 1.0),
            ("startup-zoom", 900, 600, 1.5),
            ("startup-hidpi", 1843, 1152, 7. / 3.),
            ("desktop", 1120, 720, 1.0),
            ("compact", 560, 440, 1.0),
            ("zoom", 1120, 720, 1.5),
            ("hidpi", 1680, 1080, 1.5),
            ("minimum-zoom", 560, 440, 1.5),
            ("approval", 560, 440, 1.5),
            ("empty", 1120, 720, 1.0),
            ("settings", 1120, 720, 1.0),
            ("long-navigation", 1120, 720, 1.0),
        ] {
            let mut app = super::tests::fixture();
            app.width = width as f32;
            app.height = height as f32;
            app.core.settings.theme = theme;
            app.core.settings.zoom_percent = (scale * 100.) as u16;
            populate_preview(&mut app.core);
            match state {
                "approval" => app.core.server_request(json!({"id":"review","method":"item/commandExecution/requestApproval","params":{"command":"cargo test --locked","reason":"프로젝트 테스트 실행","availableDecisions":["accept","decline"]}})),
                "empty" => {
                    app.core.transcript = Default::default();
                    app.core.thread_id = None;
                }
                "settings" => app.page = Page::Settings,
                "long-navigation" => {
                    app.core.settings.projects[0].name = "한글 프로젝트 이름과 아주 긴 개발 작업 폴더".into();
                    app.core.settings.cwd = "/workspace/문서/매우 긴 프로젝트 이름/desktop/workspace/codex-mini".into();
                    for index in 0..100 {
                        app.core.settings.remember(&format!("review-{index}"), "긴 대화 이름과 한글을 포함한 탐색 목록의 밀도 검사");
                    }
                }
                _ => {}
            }
            app.sync();
            let viewport = Viewport::with_physical_size(iced::Size::new(width, height), scale);
            let size = viewport.logical_size();
            let bounds = iced::Rectangle::with_size(size);
            let theme = theme.iced();
            let mut renderer = iced::Renderer::new(iced::Font::DEFAULT, iced::Pixels(14.));
            let mut element = app.view(app.window);
            let mut tree = Tree::new(element.as_widget());
            let node = element.as_widget_mut().layout(
                &mut tree,
                &renderer,
                &layout::Limits::new(iced::Size::ZERO, size),
            );
            assert_eq!(
                node.size(),
                size,
                "{name}/{state}: root must fit the window"
            );
            // Fixed workspace regions must remain reachable. Scroll content may
            // intentionally extend past its viewport, so do not test its descendants.
            for region in node.children() {
                let rect = region.bounds();
                assert!(
                    rect.x >= 0.
                        && rect.y >= 0.
                        && rect.x + rect.width <= size.width + 0.5
                        && rect.y + rect.height <= size.height + 0.5,
                    "{name}/{state}: workspace region outside the window: {rect:?}"
                );
            }
            renderer.reset(bounds);
            element.as_widget().draw(
                &tree,
                &mut renderer,
                &theme,
                &renderer::Style {
                    text_color: theme.palette().text,
                },
                Layout::new(&node),
                mouse::Cursor::Unavailable,
                &bounds,
            );
            let mut pixels = tiny_skia::Pixmap::new(width, height).unwrap();
            let mut mask = tiny_skia::Mask::new(width, height).unwrap();
            renderer.draw(
                &mut pixels.as_mut(),
                &mut mask,
                &viewport,
                &[bounds],
                theme.palette().background,
            );
            // The compositor stores BGRA; PNG uses RGBA.
            let mut rgba = pixels.data().to_vec();
            for pixel in rgba.chunks_exact_mut(4) {
                pixel.swap(0, 2);
            }
            let path = directory.join(format!("{name}-{state}.png"));
            let mut encoder =
                png::Encoder::new(std::fs::File::create(&path).unwrap(), width, height);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            encoder
                .write_header()
                .unwrap()
                .write_image_data(&rgba)
                .unwrap();
            eprintln!("{}", path.display());
        }
    }
}
