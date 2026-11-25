use crate::config::Theme;

pub fn css(theme: &Theme) -> String {
    format!(
        r#"
window {{
    background: {background};
    color: {foreground};
    border-radius: {radius}px;
}}
.emoji-cell {{
    background: transparent;
    border: none;
    border-radius: 8px;
    padding: 2px;
    font-size: 26px;
    font-family: "Apple Color Emoji", "Noto Color Emoji";
}}
.emoji-cell:hover {{
    background: alpha({foreground}, 0.10);
}}
.emoji-cell.selected {{
    background: alpha({accent}, 0.28);
    outline: 2px solid {accent};
}}
.emoji-glyph {{
    font-size: 26px;
    font-family: "Apple Color Emoji", "Noto Color Emoji";
}}
.result-name {{
    color: {foreground};
    font-size: 14px;
}}
.result-meta {{
    color: alpha({foreground}, 0.55);
    font-size: 12px;
}}
.result-row {{
    background: transparent;
    border: none;
    border-radius: 8px;
    padding: 6px 8px;
}}
.result-row:hover {{
    background: alpha({foreground}, 0.08);
}}
.footer {{
    color: alpha({foreground}, 0.55);
    font-size: 12px;
    padding: 2px 8px;
}}
.chip {{
    background: transparent;
    border: 1px solid alpha({foreground}, 0.18);
    border-radius: 999px;
    padding: 2px 10px;
    font-size: 12px;
    color: alpha({foreground}, 0.75);
}}
.chip-active {{
    background: alpha({accent}, 0.25);
    border-color: {accent};
    color: {foreground};
}}
searchentry {{
    background: transparent;
    border: none;
    box-shadow: none;
    font-size: 16px;
    padding: 6px 8px;
}}
"#,
        background = theme.background,
        foreground = theme.foreground,
        accent = theme.accent,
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
        assert!(css.contains("#1e1e24"));
        assert!(css.contains("border-radius: 14px"));
    }
}
