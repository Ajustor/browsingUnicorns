//! The side panel's building blocks, shared by its views: the Unicorns
//! apps' kit (cards, switches, segmented choices, list rows, buttons, the
//! search field), and what only the browser draws.

use egui::{Color32, CornerRadius, Sense};

pub use unicorns_ui::kit::*;

/// The violet of the gradient's middle: badges, the choice made.
pub fn accent(ui: &egui::Ui) -> Color32 {
    unicorns_ui::Palette::of(ui).gradient[1]
}

/// A site's initial on a rounded square of a color its host picks: where
/// there is no icon to show.
pub fn site_badge(ui: &mut egui::Ui, host: &str, side: f32) {
    let host = host.trim_start_matches("www.");
    let colors = &domain::GroupColor::ALL[1..];
    let hash = host
        .bytes()
        .fold(0u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32));
    let fill = super::theme::group_color(colors[hash as usize % colors.len()]);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(side, side), Sense::hover());
    ui.painter()
        .rect_filled(rect, CornerRadius::same((side * 0.3) as u8), fill);
    let initial = host
        .chars()
        .find(|c| c.is_alphanumeric())
        .map(|c| c.to_uppercase().collect::<String>())
        .unwrap_or_else(|| "·".into());
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        initial,
        egui::FontId::proportional(side * 0.55),
        super::theme::chrome().night_deep,
    );
}
