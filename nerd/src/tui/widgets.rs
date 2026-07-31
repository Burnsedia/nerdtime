// SPDX-License-Identifier: AGPL-3.0-only
use ratatui::{
    layout::{Constraint, Layout, Rect},
    style::{Color, Style},
    widgets::Wrap,
    Frame,
};

pub fn centered_rect(area: Rect, percent_x: u16, percent_y: u16) -> Rect {
    let popup = Layout::vertical([
        Constraint::Length((area.height * (100 - percent_y)) / 200),
        Constraint::Length((area.height * percent_y) / 100),
        Constraint::Length((area.height * (100 - percent_y)) / 200),
    ])
    .split(area)[1];
    Layout::horizontal([
        Constraint::Length((area.width * (100 - percent_x)) / 200),
        Constraint::Length((area.width * percent_x) / 100),
        Constraint::Length((area.width * (100 - percent_x)) / 200),
    ])
    .split(popup)[1]
}

pub fn truncate(s: &str, max_len: usize) -> String {
    if s.len() <= max_len {
        s.to_string()
    } else {
        format!("{}…", &s[..max_len.saturating_sub(1)])
    }
}

pub struct Toast;

impl Toast {
    pub fn render(f: &mut Frame, area: ratatui::layout::Rect, toast: &super::app::Toast) {
        let style = match toast.style {
            super::app::ToastStyle::Info => Style::new().fg(Color::Green),
            super::app::ToastStyle::Success => Style::new().fg(Color::Green),
            super::app::ToastStyle::Error => Style::new().fg(Color::Red),
        };

        let text = format!(" {} ", toast.message);
        let width = text.len() as u16 + 2;
        let x = area.width.saturating_sub(width);
        let y = area.height.saturating_sub(1);
        let rect = Rect::new(x, y, width.min(area.width), 1);

        let paragraph = ratatui::widgets::Paragraph::new(text)
            .style(style)
            .wrap(Wrap { trim: true });
        f.render_widget(paragraph, rect);
    }
}
