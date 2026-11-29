//! Owned message widgets let Iced retain Markdown and text layout between edits.
use crate::{
    i18n::Language,
    icons::{self, Kind},
    preferences::Theme,
    state,
    ui::Message,
};
use iced::{
    Element,
    Length::Fill,
    widget::{self, button, column, container, markdown, row, space, text},
};

struct Card {
    message: state::Message,
    markdown: Vec<markdown::Item>,
    theme: Theme,
    language: Language,
    expanded: bool,
}

// Iced 0.14's owned Component supplies the lifetime boundary needed by Lazy:
// parsed Markdown is owned by this card rather than borrowed from App::view.
#[allow(deprecated)]
pub fn view(
    message: state::Message,
    markdown: Vec<markdown::Item>,
    theme: Theme,
    language: Language,
    expanded: bool,
) -> Element<'static, Message> {
    widget::component(Card {
        message,
        markdown,
        theme,
        language,
        expanded,
    })
}

#[allow(deprecated)]
impl widget::Component<Message> for Card {
    type State = ();
    type Event = Message;
    fn update(&mut self, _: &mut (), event: Message) -> Option<Message> {
        Some(event)
    }
    fn view(&self, _: &()) -> Element<'_, Message> {
        self.body()
    }
    fn size_hint(&self) -> iced::Size<iced::Length> {
        iced::Size::new(Fill, iced::Length::Shrink)
    }
}

impl Card {
    fn label<'a>(&self, ko: &'a str, en: &'a str) -> &'a str {
        if self.language == Language::English {
            en
        } else {
            ko
        }
    }
    fn icon(&self, kind: Kind, label: &'static str, message: Message) -> Element<'static, Message> {
        widget::tooltip(
            button(icons::view(kind, self.theme.colors().muted, 18.))
                .padding(8)
                .style(button::text)
                .on_press(message),
            text(label).size(12),
            widget::tooltip::Position::Bottom,
        )
        .into()
    }
    fn surface(&self, radius: f32) -> impl Fn(&iced::Theme) -> container::Style + use<> {
        let colors = self.theme.colors();
        move |_| container::Style {
            background: Some(colors.surface.into()),
            text_color: Some(colors.text),
            border: iced::Border {
                radius: radius.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    }
    fn actions(&self) -> Element<'static, Message> {
        let m = &self.message;
        row![
            self.icon(
                Kind::Copy,
                self.label("복사", "Copy"),
                Message::Copy(m.body.clone())
            ),
            self.icon(
                Kind::Source,
                self.label("원문 선택", "Select source"),
                Message::Raw(m.id.clone())
            ),
        ]
        .spacing(2)
        .into()
    }
    fn body(&self) -> Element<'_, Message> {
        let m = &self.message;
        let colors = self.theme.colors();
        let user = m.title == "나";
        let mut content = column![].spacing(12);
        if m.tool {
            let title = m.body.lines().next().unwrap_or(&m.title);
            let failed = m.title.contains("failed") || m.title.contains("error");
            content = content.push(
                button(
                    row![
                        icons::view(Kind::Terminal, colors.muted, 16.),
                        text(title.chars().take(76).collect::<String>())
                            .size(13)
                            .color(colors.muted),
                        space().width(Fill),
                        text(if failed {
                            self.label("실패", "Failed")
                        } else {
                            ""
                        })
                        .size(12),
                        icons::view(Kind::Chevron, colors.muted, 12.),
                    ]
                    .spacing(8)
                    .align_y(iced::Center),
                )
                .width(Fill)
                .padding([8, 0])
                .style(button::text)
                .on_press(Message::Expand(m.id.clone())),
            );
            if self.expanded {
                content = content
                    .push(
                        container(text(&m.body).font(iced::Font::MONOSPACE).size(13))
                            .width(Fill)
                            .padding(14)
                            .style(self.surface(10.)),
                    )
                    .push(self.actions());
            } else if failed {
                let tail = m
                    .body
                    .lines()
                    .rev()
                    .take(6)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect::<Vec<_>>()
                    .join("\n");
                content = content.push(text(tail).font(iced::Font::MONOSPACE).size(13));
            }
        } else if user || self.markdown.is_empty() {
            content = content.push(text(&m.body).size(16).line_height(1.5));
        } else {
            content =
                content.push(markdown::view(&self.markdown, self.theme.iced()).map(Message::Link));
        }
        if !m.tool {
            if user {
                return container(
                    column![
                        container(content)
                            .max_width(540)
                            .padding([12, 18])
                            .style(self.surface(20.)),
                        self.actions(),
                    ]
                    .spacing(4)
                    .align_x(iced::Right),
                )
                .width(Fill)
                .align_x(iced::Right)
                .into();
            }
            content = content.push(self.actions());
        }
        content.width(Fill).into()
    }
}
