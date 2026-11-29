//! Native XIM regression client. Use scripts/test-ime.py on a private display.
#[cfg(target_os = "linux")]
mod linux {
    use std::path::PathBuf;
    use winit::{
        application::ApplicationHandler,
        dpi::{LogicalPosition, LogicalSize},
        event::{ElementState, Ime, WindowEvent},
        event_loop::{ActiveEventLoop, EventLoop},
        keyboard::{Key, NamedKey},
        window::{Window, WindowId},
    };

    pub fn run() {
        struct Probe {
            window: Option<Window>,
            text: String,
            report: PathBuf,
        }
        impl ApplicationHandler for Probe {
            fn resumed(&mut self, event_loop: &ActiveEventLoop) {
                let window = event_loop
                    .create_window(
                        Window::default_attributes()
                            .with_title("Codex Mini XIM regression")
                            .with_inner_size(LogicalSize::new(640., 160.)),
                    )
                    .unwrap();
                window.set_ime_allowed(true);
                window
                    .set_ime_cursor_area(LogicalPosition::new(16., 32.), LogicalSize::new(1., 20.));
                self.window = Some(window);
            }

            fn window_event(
                &mut self,
                event_loop: &ActiveEventLoop,
                _: WindowId,
                event: WindowEvent,
            ) {
                match event {
                    WindowEvent::Ime(Ime::Commit(text)) => self.text.push_str(&text),
                    WindowEvent::KeyboardInput { event, .. }
                        if event.state == ElementState::Pressed =>
                    {
                        match event.logical_key {
                            Key::Named(NamedKey::F12) => {
                                std::fs::write(&self.report, &self.text).unwrap();
                                event_loop.exit();
                                return;
                            }
                            Key::Named(NamedKey::Backspace) => {
                                self.text.pop();
                            }
                            _ => {
                                if let Some(text) = event.text {
                                    self.text.extend(text.chars().filter(|c| !c.is_control()));
                                }
                            }
                        }
                    }
                    WindowEvent::Ime(Ime::Preedit(..)) => {}
                    WindowEvent::CloseRequested => {
                        event_loop.exit();
                        return;
                    }
                    _ => return,
                }
                // Exercise the toolkit's moving-caret request after every edit.
                self.window.as_ref().unwrap().set_ime_cursor_area(
                    LogicalPosition::new(16. + (self.text.chars().count() % 55) as f64 * 10., 32.),
                    LogicalSize::new(1., 20.),
                );
            }
        }
        let report = std::env::args_os().nth(1).expect("report path").into();
        EventLoop::new()
            .unwrap()
            .run_app(&mut Probe {
                window: None,
                text: String::new(),
                report,
            })
            .unwrap();
    }
}

fn main() {
    #[cfg(target_os = "linux")]
    linux::run();
}
