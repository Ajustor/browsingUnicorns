//! The browser's look: the Unicorns apps' (`unicorns-ui`), night purple and
//! cyan. The chrome (tab strip, toolbar, bookmarks bar) is always dark,
//! anthracite in a private window; panels and banners follow the system's
//! light or dark theme.

use egui::{Color32, CornerRadius, Frame, Margin, Painter, Rect, Stroke, Theme, ThemePreference};
use unicorns_ui::color::rgb;
use unicorns_ui::{Palette, Palettes};

pub use unicorns_ui::HAIRLINE;
pub use unicorns_ui::kit::hover_fill;

/// The chrome's colors: the family's dark palette, whatever the theme.
pub fn chrome() -> Palette {
    Palette::family(Theme::Dark)
}

/// The chrome of a window: night purple, or anthracite in a private one.
pub fn chrome_of(private: bool) -> Palette {
    let normal = chrome();
    if !private {
        return normal;
    }
    Palette {
        gradient: [rgb(0x2b2b33), rgb(0x3a3a46), rgb(0x2b2b33)],
        night: rgb(0x1f1f26),
        night_hover: rgb(0x34343f),
        ..normal
    }
}

/// A tab group's colour: its label, the line under its tabs. Light enough
/// for the chrome's `night_deep` text on it.
pub fn group_color(color: domain::GroupColor) -> Color32 {
    use domain::GroupColor as G;
    match color {
        G::Grey => rgb(0xbdc1c6),
        G::Blue => rgb(0x8ab4f8),
        G::Red => rgb(0xf28b82),
        G::Yellow => rgb(0xfdd663),
        G::Green => rgb(0x81c995),
        G::Pink => rgb(0xff8bcb),
        G::Purple => rgb(0xc58af9),
        G::Cyan => rgb(0x78d9ec),
        G::Orange => rgb(0xfcad70),
    }
}

/// Fonts and both themes' visuals; egui follows the system's theme.
pub fn install(ctx: &egui::Context) {
    unicorns_ui::install(ctx, &Palettes::family(), ThemePreference::System);
    // The kit's roomier spacing would push the chrome's hand-placed bars
    // and panels out of line: the browser keeps egui's. The kit's scroll
    // bars (easier to see and to grab) stay.
    let egui_spacing = egui::style::Spacing::default();
    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = egui_spacing.item_spacing;
        style.spacing.button_padding = egui_spacing.button_padding;
        style.spacing.interact_size = egui_spacing.interact_size;
    });
}

/// Paints the tab strip's gradient over `rect` (left to right).
pub fn gradient(painter: &Painter, rect: Rect, chrome: &Palette) {
    unicorns_ui::title_bar::paint_gradient(painter, rect, &chrome.gradient);
}

/// The dark frame of the toolbar and the bookmarks bar.
pub fn chrome_frame(chrome: &Palette) -> Frame {
    Frame::NONE
        .fill(chrome.night)
        .inner_margin(Margin::symmetric(8, 5))
}

/// A section pill of the side panel, clicked to choose it; the selected
/// one is violet, the gradient's middle.
pub fn pill(ui: &mut egui::Ui, selected: bool, text: impl Into<String>) -> egui::Response {
    let p = Palette::of(ui);
    let text_color = if selected {
        p.chrome_text
    } else {
        ui.visuals().text_color()
    };
    let button = egui::Button::new(egui::RichText::new(text.into()).color(text_color))
        .corner_radius(CornerRadius::same(255))
        .fill(if selected {
            p.gradient[1]
        } else {
            ui.visuals().faint_bg_color
        })
        .stroke(Stroke::NONE);
    ui.add(button)
}

/// Chrome widgets (toolbar, tab strip, bookmarks bar): always dark, lavender
/// text, rounded hover, cyan focus. Call at the start of their `ui`.
pub fn chrome_style(ui: &mut egui::Ui, chrome: &Palette) {
    unicorns_ui::chrome_style(ui, chrome);
}

/// A label of the chrome or of a colored bar, cut to the room there is; a
/// cut one shows its whole text on hover.
///
/// Not egui's own tooltip: it keeps the label's color, made for the bar,
/// on the popup's background (white on white in the light theme).
pub fn cut_label(ui: &mut egui::Ui, label: egui::Label) -> egui::Response {
    let whole = label.text().to_owned();
    let response = ui.add(label.truncate().show_tooltip_when_elided(false));
    // Half a point: sizes are rounded to the screen's pixels.
    let cut = response
        .intrinsic_size()
        .is_some_and(|size| size.x > response.rect.width() + 0.5);
    if cut {
        response.on_hover_text(whole)
    } else {
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use unicorns_ui::color::contrast;

    #[test]
    fn text_is_readable_on_both_chromes() {
        for chrome in [chrome_of(false), chrome_of(true)] {
            assert!(contrast(chrome.chrome_text, chrome.night) >= 4.5);
            assert!(contrast(chrome.chrome_text, chrome.night_hover) >= 4.5);
            assert!(contrast(chrome.night, chrome.cyan) >= 4.5);
            // Inactive tab titles on the gradient.
            for stop in chrome.gradient {
                let ratio = contrast(chrome.chrome_text, stop);
                assert!(ratio >= 3.0, "{ratio}");
            }
        }
    }

    #[test]
    fn group_labels_are_readable() {
        let ink = chrome().night_deep;
        for color in domain::GroupColor::ALL {
            assert!(contrast(ink, group_color(color)) >= 4.5);
        }
        let p = Palette::family(Theme::Light);
        assert!(contrast(p.chrome_text, p.gradient[1]) >= 4.5);
    }

    #[test]
    fn a_private_window_keeps_the_familys_text_and_accents() {
        let (normal, private) = (chrome_of(false), chrome_of(true));
        assert_ne!(normal.gradient, private.gradient);
        assert_eq!(normal.chrome_text, private.chrome_text);
        assert_eq!(normal.cyan, private.cyan);
    }

    #[test]
    fn install_keeps_eguis_spacing() {
        let ctx = egui::Context::default();
        install(&ctx);
        let spacing = egui::style::Spacing::default();
        let style = ctx.global_style();
        assert_eq!(style.spacing.item_spacing, spacing.item_spacing);
        assert_eq!(style.spacing.interact_size, spacing.interact_size);
        assert_eq!(style.spacing.scroll.bar_width, 12.0);
        assert_eq!(
            Palette::of_ctx(&ctx, Theme::Dark),
            Palette::family(Theme::Dark)
        );
    }

    /// The color of the tooltip of a white title on a bar `width` wide,
    /// hovered in `theme`, and the popup's background.
    fn title_tooltip(theme: Theme, width: f32) -> Option<(Color32, Color32)> {
        const TITLE: &str = "A page title far too long for its tab";
        let ctx = egui::Context::default();
        install(&ctx);
        ctx.set_theme(theme);
        ctx.all_styles_mut(|style| style.interaction.tooltip_delay = 0.0);
        let mut shapes = Vec::new();
        for pass in 0..5 {
            let mut input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(800.0, 600.0),
                )),
                time: Some(f64::from(pass)),
                ..Default::default()
            };
            if pass == 0 {
                input
                    .events
                    .push(egui::Event::PointerMoved(egui::pos2(15.0, 8.0)));
            }
            let mut output = ctx.run_ui(input, |ui| {
                ui.scope(|ui| {
                    ui.set_max_width(width);
                    let title = egui::RichText::new(TITLE).color(Color32::WHITE);
                    cut_label(ui, egui::Label::new(title).selectable(false));
                });
            });
            output.textures_delta.clear();
            shapes = output.shapes;
        }
        // The title is drawn first, its tooltip on a layer over it.
        let texts: Vec<_> = shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.job.text == TITLE => Some(t),
                _ => None,
            })
            .collect();
        let tooltip = texts.get(1)?;
        let color = match tooltip.galley.job.sections[0].format.color {
            Color32::PLACEHOLDER => tooltip.fallback_color,
            color => color,
        };
        Some((color, ctx.style_of(theme).visuals.window_fill))
    }

    #[test]
    fn a_cut_titles_tooltip_is_readable_in_both_themes() {
        for theme in [Theme::Light, Theme::Dark] {
            let (text, background) = title_tooltip(theme, 80.0).expect("a tooltip");
            let ratio = contrast(text, background);
            assert!(ratio >= 4.5, "{theme:?}: {ratio}");
        }
    }

    #[test]
    fn a_title_shown_whole_has_no_tooltip() {
        assert!(title_tooltip(Theme::Light, 700.0).is_none());
    }
}
