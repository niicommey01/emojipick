use crate::config::Theme;

fn rgba(hex: &str, alpha: f64) -> String {
    let hex = hex.trim_start_matches('#');
    let parse = |range: std::ops::Range<usize>| u8::from_str_radix(&hex[range], 16).unwrap_or(255);
    if hex.len() < 6 {
        return format!("rgba(30, 30, 36, {alpha})");
    }
    format!(
        "rgba({}, {}, {}, {alpha})",
        parse(0..2),
        parse(2..4),
        parse(4..6)
    )
}

pub fn css(theme: &Theme) -> String {
    let background = rgba(&theme.background, 0.68);
    let surface = rgba(&theme.foreground, 0.07);
    let hairline = rgba(&theme.foreground, 0.06);
    let muted = rgba(&theme.foreground, 0.52);
    let muted_strong = rgba(&theme.foreground, 0.72);
    let accent = rgba(&theme.accent, 0.24);
    let focus_ring = rgba(&theme.accent, 0.55);

    format!(
        r#"
window,
window.background {{
    background-color: {background};
    color: {foreground};
    border-radius: {radius}px;
    border: 1px solid {hairline};
}}
.panel {{
    padding: 8px 10px 10px 10px;
}}
searchentry {{
    background: {surface};
    border: 1px solid {hairline};
    border-radius: 12px;
    outline: none;
    box-shadow: none;
    font-size: 17px;
    padding: 4px 8px;
    color: {foreground};
}}
searchentry:focus-within {{
    border-color: {accent};
}}
searchentry image {{
    color: {muted};
}}
searchentry text {{
    color: {foreground};
}}
.emoji-cell {{
    background: transparent;
    border: none;
    border-radius: 12px;
    outline: none;
    box-shadow: none;
    padding: 0;
    min-width: 58px;
    min-height: 58px;
    font-size: 32px;
    font-family: "Apple Color Emoji", "Noto Color Emoji";
    transition: background-color 120ms ease-out;
}}
.emoji-cell:hover {{
    background: {surface};
}}
.emoji-cell.selected {{
    background: {accent};
    box-shadow: none;
}}
.emoji-glyph {{
    font-size: 28px;
    font-family: "Apple Color Emoji", "Noto Color Emoji";
}}
.result-row {{
    background: transparent;
    border: none;
    border-radius: 10px;
    padding: 6px 8px;
}}
.result-row:hover {{
    background: {surface};
}}
.result-name {{
    color: {foreground};
    font-size: 15px;
}}
.result-meta {{
    color: {muted};
    font-size: 12px;
}}
.category-bar {{
    background: {surface};
    border-radius: 12px;
    padding: 2px;
}}
.category-button {{
    background: transparent;
    border: none;
    border-radius: 8px;
    outline: none;
    box-shadow: none;
    padding: 3px;
    color: {muted_strong};
    min-width: 22px;
    min-height: 22px;
    transition: background-color 120ms ease-out, color 120ms ease-out;
}}
.category-button:hover {{
    background: {surface};
    color: {foreground};
}}
.category-button.active {{
    background: {accent};
    color: {foreground};
}}
.emoji-cell:focus-visible,
.category-button:focus-visible {{
    box-shadow: inset 0 0 0 1px {focus_ring};
}}
.footer {{
    color: {muted};
    font-size: 11px;
    padding: 0 4px;
}}
"#,
        background = background,
        foreground = theme.foreground,
        hairline = hairline,
        surface = surface,
        muted = muted,
        muted_strong = muted_strong,
        accent = accent,
        focus_ring = focus_ring,
        radius = theme.radius,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Theme;

    #[test]
    fn theme_css_uses_soft_compact_grid() {
        let css = css(&Theme::default());
        assert!(css.contains("rgba(30, 30, 36, 0.68)"));
        assert!(css.contains("border-radius: 14px"));
        assert!(css.contains("color: #e8e8ea"));

        let cell = css.split(".emoji-cell {").nth(1).unwrap();
        let cell = cell.split('}').next().unwrap();
        assert!(cell.contains("border-radius: 12px"));
        assert!(cell.contains("min-width: 58px"));
        assert!(cell.contains("min-height: 58px"));
        assert!(cell.contains("font-size: 32px"));

        let selected = css.split(".emoji-cell.selected {").nth(1).unwrap();
        let selected = selected.split('}').next().unwrap();
        assert!(!selected.contains("box-shadow: inset"));

        let category = css.split(".category-button {").nth(1).unwrap();
        let category = category.split('}').next().unwrap();
        assert!(category.contains("padding: 3px"));
        assert!(category.contains("min-width: 22px"));
        assert!(category.contains("min-height: 22px"));

        assert!(css.contains(".emoji-cell:focus-visible,\n.category-button:focus-visible {"));
        assert!(css.contains("box-shadow: inset 0 0 0 1px rgba(10, 132, 255, 0.55)"));
    }
}
