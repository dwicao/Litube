//! Escaping for synthetic manifests and the cast player page.
//! Port of `com.hhst.youtubelite.core.Markup`.

/// Escape a value for XML content/attribute contexts.
pub fn xml(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Escape a value for HTML content.
pub fn html(value: &str) -> String {
    xml(value).replace('\'', "&#39;")
}

/// Quoted JavaScript string literal. `<` is escaped as a JS unicode escape
/// because the call site embeds the result in a `<script>` block: a raw
/// `</script>` (or `<!--`) there would terminate the element.
pub fn js_string(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for c in value.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '<' => out.push_str("\\u003C"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\u{2028}' => out.push_str("\\u2028"),
            '\u{2029}' => out.push_str("\\u2029"),
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xml_escapes_all_four() {
        assert_eq!(xml("a<&b>\"c\""), "a&lt;&amp;b&gt;&quot;c&quot;");
    }

    #[test]
    fn xml_escapes_ampersand_first() {
        assert_eq!(xml("&lt;"), "&amp;lt;");
        assert_eq!(xml(""), "");
        assert_eq!(xml("plain text"), "plain text");
    }

    #[test]
    fn html_also_escapes_apostrophe() {
        assert_eq!(html("it's <fine>"), "it&#39;s &lt;fine&gt;");
    }

    #[test]
    fn js_string_neutralizes_script_breakout() {
        assert_eq!(js_string("</script>"), "\"\\u003C/script>\"");
        assert_eq!(js_string("<!--"), "\"\\u003C!--\"");
    }

    #[test]
    fn js_string_escapes_quotes_backslash_and_controls() {
        assert_eq!(js_string("a\"b\\c"), "\"a\\\"b\\\\c\"");
        assert_eq!(js_string("x\ny\rz"), "\"x\\ny\\rz\"");
        assert_eq!(js_string("\u{2028}\u{2029}"), "\"\\u2028\\u2029\"");
        assert_eq!(js_string(""), "\"\"");
        assert_eq!(js_string("emoji 🎬"), "\"emoji 🎬\"");
    }
}
