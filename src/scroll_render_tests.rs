//! Compare the software compositor's partial updates with a fresh render.
use super::*;
use iced::advanced::{
    Layout, Renderer as _,
    graphics::{Viewport, damage},
    layout, mouse, renderer,
    widget::{
        Tree,
        operation::scrollable::{AbsoluteOffset, scroll_to},
    },
};

#[test]
fn fast_scroll_incremental_pixels_match_a_full_redraw() {
    crate::typography::initialize();
    for (theme, width, height, scale) in [
        (Theme::Dark, 560, 440, 1.0),
        (Theme::Light, 800, 560, 1.0),
        (Theme::Dark, 560, 440, 1.5),
        (Theme::Light, 800, 560, 1.5),
    ] {
        // A surface may return an older buffer, not just the last frame.
        for buffer_count in [1, 3] {
            check_scroll(theme, width, height, scale, buffer_count);
        }
    }
}

fn check_scroll(theme: Theme, width: u32, height: u32, scale: f32, buffer_count: usize) {
    let theme_name = if theme == Theme::Dark {
        "dark"
    } else {
        "light"
    };
    let mut app = super::tests::fixture();
    app.sidebar = false;
    app.width = width as f32;
    app.height = height as f32;
    app.core.settings.theme = theme;
    app.core.settings.zoom_percent = (scale * 100.) as u16;
    populate_preview(&mut app.core);
    for index in 0..12 {
        app.core.transcript.put(
            &format!("scroll-{index}"),
            if index % 3 == 0 { "나" } else { "CODEX" },
            &format!(
                "## 스크롤 검사 {index}\n\n{}\n\n- 목록과 [링크](https://example.com)\n\n```rust\nlet offset = 120;\n```",
                "긴 한글 응답과 **강조**를 빠르게 스크롤합니다. Rendering test.\n\n".repeat(3)
            ),
            false,
            false,
        );
    }
    app.sync();
    let viewport = Viewport::with_physical_size(iced::Size::new(width, height), scale);
    let size = viewport.logical_size();
    let bounds = iced::Rectangle::with_size(size);
    let theme = theme.iced();
    let background = theme.palette().background;
    let mut renderer = iced::Renderer::new(iced::Font::DEFAULT, iced::Pixels(14.));
    let mut tree = Tree::new(app.view(app.window).as_widget());
    let mut buffers =
        vec![(tiny_skia::Pixmap::new(width, height).unwrap(), Vec::new()); buffer_count];
    let mut mask = tiny_skia::Mask::new(width, height).unwrap();
    for (frame, offset) in [
        0., 120., 430., 950., 1710., 2390., 100., 0., 860., 3240., 3240., 0.,
    ]
    .into_iter()
    .enumerate()
    {
        let mut element = app.view(app.window);
        tree.diff(element.as_widget());
        let node = element.as_widget_mut().layout(
            &mut tree,
            &renderer,
            &layout::Limits::new(iced::Size::ZERO, size),
        );
        let layout = Layout::new(&node);
        element.as_widget_mut().operate(
            &mut tree,
            layout,
            &renderer,
            &mut scroll_to::<()>(
                app.scroll.clone(),
                AbsoluteOffset {
                    x: None,
                    y: Some(offset),
                },
            ),
        );
        renderer.reset(bounds);
        element.as_widget().draw(
            &tree,
            &mut renderer,
            &theme,
            &renderer::Style {
                text_color: theme.palette().text,
            },
            layout,
            mouse::Cursor::Unavailable,
            &bounds,
        );
        let current = renderer.layers().to_vec();
        let (pixels, previous) = &mut buffers[frame % buffer_count];
        let regions = if previous.is_empty() {
            vec![bounds]
        } else {
            damage::group(
                damage::diff(
                    previous,
                    &current,
                    |layer| vec![layer.bounds],
                    iced_tiny_skia::Layer::damage,
                ),
                bounds,
            )
        };
        renderer.draw(
            &mut pixels.as_mut(),
            &mut mask,
            &viewport,
            &regions,
            background,
        );
        let mut full = tiny_skia::Pixmap::new(width, height).unwrap();
        renderer.draw(
            &mut full.as_mut(),
            &mut mask,
            &viewport,
            &[bounds],
            background,
        );
        // tiny-skia's clipped/unclipped rounded-edge paths can round a channel
        // differently by 1/255. Missing text and accumulated strokes exceed it.
        let different = pixels
            .data()
            .chunks_exact(4)
            .zip(full.data().chunks_exact(4))
            .filter(|(a, b)| a.iter().zip(*b).any(|(a, b)| a.abs_diff(*b) > 1))
            .count();
        if different > 0 {
            save_review(pixels, "/tmp/codex-scroll-incremental.png");
            save_review(&full, "/tmp/codex-scroll-full.png");
        }
        assert_eq!(
            different, 0,
            "scroll redraw mismatch: frame={frame}, offset={offset}, size={width}x{height}, scale={scale}, buffers={buffer_count}, theme={theme:?}; review /tmp/codex-scroll-{{incremental,full}}.png"
        );
        if frame == 3
            && buffer_count == 1
            && let Some(directory) = std::env::var_os("CODEX_MINI_SCROLL_REVIEW_DIR")
        {
            let path = std::path::PathBuf::from(directory)
                .join(format!("scroll-{width}-{scale}-{theme_name}.png"));
            save_review(pixels, path.to_str().unwrap());
        }
        *previous = current;
    }
}

fn save_review(pixmap: &tiny_skia::Pixmap, path: &str) {
    let mut encoder = png::Encoder::new(
        std::fs::File::create(path).unwrap(),
        pixmap.width(),
        pixmap.height(),
    );
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut rgba = pixmap.data().to_vec();
    for pixel in rgba.chunks_exact_mut(4) {
        pixel.swap(0, 2);
    }
    encoder
        .write_header()
        .unwrap()
        .write_image_data(&rgba)
        .unwrap();
}

#[test]
fn long_editor_clips_partial_lines_at_the_text_boundary() {
    crate::typography::initialize();
    let content = text_editor::Content::with_text(&"경계에서 잘리는 한글 문장\n".repeat(30));
    let mut renderer = iced::Renderer::new(iced::Font::DEFAULT, iced::Pixels(14.));
    let viewport = Viewport::with_physical_size(iced::Size::new(240, 100), 1.);
    let bounds = iced::Rectangle::with_size(viewport.logical_size());
    let mut editor: Element<'_, Message> = text_editor(&content)
        .on_action(Message::GlobalEdit)
        .height(59)
        .padding(4)
        .line_height(iced::Pixels(20.))
        .style(|_, _| text_editor::Style {
            background: iced::Color::BLACK.into(),
            border: Default::default(),
            value: iced::Color::WHITE,
            placeholder: iced::Color::WHITE,
            selection: iced::Color::WHITE,
        })
        .into();
    let mut tree = Tree::new(editor.as_widget());
    let node = editor.as_widget_mut().layout(
        &mut tree,
        &renderer,
        &layout::Limits::new(iced::Size::ZERO, bounds.size()),
    );
    renderer.reset(bounds);
    editor.as_widget().draw(
        &tree,
        &mut renderer,
        &iced::Theme::Dark,
        &renderer::Style {
            text_color: iced::Color::WHITE,
        },
        Layout::new(&node),
        mouse::Cursor::Unavailable,
        &bounds,
    );
    let mut pixels = tiny_skia::Pixmap::new(240, 100).unwrap();
    renderer.draw(
        &mut pixels.as_mut(),
        &mut tiny_skia::Mask::new(240, 100).unwrap(),
        &viewport,
        &[bounds],
        iced::Color::BLACK,
    );
    let lit = |y: usize| {
        pixels.pixels()[y * 240..(y + 1) * 240]
            .iter()
            .any(|p| p.red() > 0)
    };
    assert!((4..55).any(lit));
    assert!(!(55..100).any(lit), "glyphs escaped the editor clip");
}
