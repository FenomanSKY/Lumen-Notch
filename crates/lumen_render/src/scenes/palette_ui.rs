// [Diubah oleh Gemini - 2026-12-08] Render Command Palette (Ctrl+K) cepat native Direct2D

use crate::canvas::{Canvas, TextAlign, TextWeight};
use crate::icons::{draw_icon, IconKind};
use crate::widgets::HitMap;
use lumen_core::i18n::{t, TextKey};
use lumen_core::layout::{solve_palette_layout, RectF};
use lumen_core::navigation::ShellState;
use lumen_core::theme::ThemePalette;

pub fn render_palette_window(
    c: &Canvas<'_>,
    width: f32,
    height: f32,
    state: &ShellState,
    p: &ThemePalette,
    hits: &mut HitMap,
) {
    c.clear_transparent();
    let commands = state.palette_commands();
    let layout = solve_palette_layout(width, height, commands.len().min(7));
    let lang = state.settings.language;

    c.fill_rounded_rect(layout.shell.inset(1.0), 18.0, p.shell_bg);
    c.stroke_rounded_rect(layout.shell.inset(1.0), 18.0, 1.0, p.shell_border);

    // Bilah pencarian
    c.fill_rounded_rect(layout.search_bar, 12.0, p.card_bg);
    c.stroke_rounded_rect(layout.search_bar, 12.0, 1.0, p.card_border);
    draw_icon(
        c,
        IconKind::Search,
        RectF::new(layout.search_bar.x + 12.0, layout.search_bar.center_y() - 8.0, 16.0, 16.0),
        p.text_muted,
    );
    let q_text = if state.palette_query.is_empty() {
        t(lang, TextKey::PalettePlaceholder)
    } else {
        state.palette_query.as_str()
    };
    let q_color = if state.palette_query.is_empty() {
        p.text_muted
    } else {
        p.text_primary
    };
    c.draw_text(
        q_text,
        RectF::new(
            layout.search_bar.x + 36.0,
            layout.search_bar.y,
            layout.search_bar.w - 48.0,
            layout.search_bar.h,
        ),
        13.5,
        TextWeight::Medium,
        TextAlign::Left,
        q_color,
    );

    if commands.is_empty() {
        c.draw_text(
            t(lang, TextKey::PaletteNoResults),
            RectF::new(layout.search_bar.x, layout.search_bar.bottom() + 24.0, layout.search_bar.w, 28.0),
            12.5,
            TextWeight::Regular,
            TextAlign::Center,
            p.text_muted,
        );
        return;
    }

    for (idx, (cmd, &row)) in commands.iter().zip(layout.results.iter()).enumerate() {
        let selected = idx == state.palette_selected || state.hovered_action == Some(cmd.action);
        if selected {
            c.fill_rounded_rect(row, 10.0, p.card_hover_bg);
            c.stroke_rounded_rect(row, 10.0, 1.0, p.accent_blue.with_alpha(0.55));
        }
        c.draw_text(
            &cmd.title,
            RectF::new(row.x + 12.0, row.y, row.w * 0.52, row.h),
            12.5,
            TextWeight::SemiBold,
            TextAlign::Left,
            p.text_primary,
        );
        c.draw_text(
            &cmd.subtitle,
            RectF::new(row.x + row.w * 0.52, row.y, row.w * 0.28, row.h),
            11.0,
            TextWeight::Regular,
            TextAlign::Left,
            p.text_muted,
        );
        if !cmd.shortcut.is_empty() {
            c.draw_text(
                cmd.shortcut,
                RectF::new(row.right() - 88.0, row.y, 76.0, row.h),
                10.5,
                TextWeight::SemiBold,
                TextAlign::Right,
                p.accent_blue,
            );
        }
        hits.push(row, cmd.action);
    }
}
