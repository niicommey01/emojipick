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
    let background = rgba(&theme.background, 0.84);
    let surface = rgba(&theme.foreground, 0.09);
    let hairline = rgba(&theme.foreground, 0.08);
    let muted = rgba(&theme.foreground, 0.46);
    let muted_strong = rgba(&theme.foreground, 0.68);
    let accent = rgba(&theme.accent, 0.32);
    let accent_line = rgba(&theme.accent, 0.9);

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
    padding: 10px 12px 12px 12px;
}}
searchentry {{
    background: {surface};
    border: 1px solid {hairline};
    border-radius: 11px;
    box-shadow: none;
    font-size: 17px;
    padding: 5px 8px;
    color: {foreground};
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
    border-radius: 10px;
    padding: 0;
    min-width: 44px;
    min-height: 44px;
    font-size: 28px;
    font-family: "Apple Color Emoji", "Noto Color Emoji";
}}
.emoji-cell:hover {{
    background: {surface};
}}
.emoji-cell.selected {{
    background: {accent};
    box-shadow: inset 0 0 0 2px {accent_line};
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
    padding: 3px;
}}
.category-button {{
    background: transparent;
    border: none;
    border-radius: 10px;
    padding: 8px;
    color: {muted_strong};
    min-width: 38px;
    min-height: 38px;
}}
.category-button:hover {{
    background: {surface};
    color: {foreground};
}}
.category-button.active {{
    background: {accent};
    color: {foreground};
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
        accent_line = accent_line,
        radius = theme.radius,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Theme;

    #[test]
    fn theme_css_uses_configured_values() {
        let css = css(&Theme::default());
        assert!(css.contains("rgba(30, 30, 36, 0.84)"));
        assert!(css.contains("border-radius: 14px"));
    }
}
