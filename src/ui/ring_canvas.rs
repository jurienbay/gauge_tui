use crate::models::ModelTelemetry;
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Style},
    widgets::{Block, Borders, Gauge},
    Frame,
};
use std::f64::consts::PI;

pub const RING_RADIUS: f64 = 68.0;
pub const SITE_RADIUS: f64 = 16.0;

/// Site coordinates around a ring centered at (0, 0), starting at 12 o'clock (S0) clockwise.
pub fn site_pos(i: usize, n: usize) -> (f64, f64) {
    let angle = PI / 2.0 - (2.0 * PI * (i as f64) / (n as f64));
    (RING_RADIUS * angle.cos(), RING_RADIUS * angle.sin())
}

/// Trimmed line endpoints between site `i` and `next` so lines stop cleanly at site borders.
pub fn trimmed_link_segment(i: usize, next: usize, n: usize) -> ((f64, f64), (f64, f64), (f64, f64)) {
    let (x0, y0) = site_pos(i, n);
    let (x1, y1) = site_pos(next, n);
    let dx = x1 - x0;
    let dy = y1 - y0;
    let dist = (dx * dx + dy * dy).sqrt().max(1.0);
    let ux = dx / dist;
    let uy = dy / dist;

    let start = (x0 + ux * (SITE_RADIUS + 2.0), y0 + uy * (SITE_RADIUS + 2.0));
    let end = (x1 - ux * (SITE_RADIUS + 2.0), y1 - uy * (SITE_RADIUS + 2.0));
    let mid = ((x0 + x1) * 0.5, (y0 + y1) * 0.5);
    (start, end, mid)
}

/// Smooth ease-in-out interpolation (x, y) for parallel transport ghost along link `from_site`.
pub fn transport_pos(from_site: usize, n: usize, progress: f64) -> (f64, f64) {
    let (x0, y0) = site_pos(from_site, n);
    let (x1, y1) = site_pos((from_site + 1) % n, n);
    let t = progress.clamp(0.0, 1.0);
    let ease = t * t * (3.0 - 2.0 * t);
    (x0 + (x1 - x0) * ease, y0 + (y1 - y0) * ease)
}

/// Shared side-by-side Naive vs. Covariant tension gauge bars used by every mode.
pub fn render_tension_bars(f: &mut Frame, area: Rect, tel: &ModelTelemetry) {
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(area);

    let naive_bar = Gauge::default()
        .block(
            Block::default()
                .title(format!(" {} ", tel.naive_title))
                .borders(Borders::ALL),
        )
        .gauge_style(Style::default().fg(Color::Red))
        .ratio(tel.naive_ratio.clamp(0.0, 1.0))
        .label(tel.naive_label.clone());

    let cov_bar = Gauge::default()
        .block(
            Block::default()
                .title(format!(" {} ", tel.covariant_title))
                .borders(Borders::ALL),
        )
        .gauge_style(Style::default().fg(Color::Green))
        .ratio(tel.covariant_ratio.clamp(0.0, 1.0))
        .label(tel.covariant_label.clone());

    f.render_widget(naive_bar, cols[0]);
    f.render_widget(cov_bar, cols[1]);
}
