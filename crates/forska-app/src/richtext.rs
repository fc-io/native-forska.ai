//! Article text preparation.
//!
//! forska.ai stores titles and summaries as HTML fragments, sometimes
//! entity-escaped (`&lt;i&gt;`), and the web app decodes entities once,
//! sanitizes, and inserts the result. Here the same input becomes Markdown,
//! because GPUI Kit's text view only supports range highlights (used for
//! judgment quotes) and scrolling to a range on Markdown content. Inline
//! `<b>`/`<i>`/`<u>` stay as inline HTML, which the Markdown parser renders;
//! `<sup>`/`<sub>` become Unicode super/subscripts where they exist.

use std::ops::Range;

/// Elements whose content is never shown.
const DROPPED_ELEMENTS: [&str; 9] = [
    "script", "style", "head", "title", "noscript", "template", "svg", "iframe", "object",
];
const BLOCK_ELEMENTS: [&str; 12] = [
    "p",
    "div",
    "section",
    "article",
    "header",
    "footer",
    "blockquote",
    "figure",
    "figcaption",
    "body",
    "main",
    "aside",
];
const KEPT_INLINE_ELEMENTS: [&str; 6] = ["b", "strong", "i", "em", "u", "s"];

#[derive(Debug, PartialEq)]
enum Token<'a> {
    Text(&'a str),
    Open(String),
    Close(String),
}

/// Splits decoded HTML into text and tags. Comments, doctypes and processing
/// instructions are dropped; a `<` that does not start a tag is text.
fn tokenize(html: &str) -> Vec<Token<'_>> {
    let bytes = html.as_bytes();
    let mut tokens = Vec::new();
    let mut text_start = 0;
    let mut ix = 0;
    while ix < bytes.len() {
        if bytes[ix] != b'<' {
            ix += 1;
            continue;
        }
        let next = bytes.get(ix + 1).copied().unwrap_or(b' ');
        if !(next.is_ascii_alphabetic() || matches!(next, b'/' | b'!' | b'?')) {
            ix += 1;
            continue;
        }
        if text_start < ix {
            tokens.push(Token::Text(&html[text_start..ix]));
        }
        if html[ix..].starts_with("<!--") {
            let end = html[ix + 4..]
                .find("-->")
                .map_or(html.len(), |end| ix + 4 + end + 3);
            ix = end;
            text_start = ix;
            continue;
        }
        let end = tag_end(bytes, ix);
        let inner = &html[ix + 1..end.saturating_sub(1).max(ix + 1)];
        if let Some(name) = inner.strip_prefix('/') {
            tokens.push(Token::Close(tag_name(name)));
        } else if !matches!(next, b'!' | b'?') {
            let name = tag_name(inner);
            let self_closing = inner.ends_with('/') || matches!(name.as_str(), "br" | "hr" | "img");
            tokens.push(Token::Open(name.clone()));
            if self_closing {
                tokens.push(Token::Close(name));
            }
        }
        ix = end;
        text_start = ix;
    }
    if text_start < html.len() {
        tokens.push(Token::Text(&html[text_start..]));
    }
    tokens
}

/// The index just past the `>` closing the tag at `start`, skipping `>`
/// inside quoted attribute values.
fn tag_end(bytes: &[u8], start: usize) -> usize {
    let mut quote = None;
    for (ix, &byte) in bytes.iter().enumerate().skip(start + 1) {
        match (quote, byte) {
            (None, b'"' | b'\'') => quote = Some(byte),
            (Some(q), b) if b == q => quote = None,
            (None, b'>') => return ix + 1,
            _ => {}
        }
    }
    bytes.len()
}

fn tag_name(inner: &str) -> String {
    inner
        .trim_start()
        .split(|c: char| c.is_whitespace() || c == '/' || c == '>')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase()
}

fn decode_entities(text: &str) -> String {
    html_escape::decode_html_entities(text).into_owned()
}

fn superscript(ch: char) -> Option<char> {
    Some(match ch {
        '0' => '⁰',
        '1' => '¹',
        '2' => '²',
        '3' => '³',
        '4' => '⁴',
        '5' => '⁵',
        '6' => '⁶',
        '7' => '⁷',
        '8' => '⁸',
        '9' => '⁹',
        '+' => '⁺',
        '-' | '−' => '⁻',
        '=' => '⁼',
        '(' => '⁽',
        ')' => '⁾',
        'n' => 'ⁿ',
        'i' => 'ⁱ',
        _ => return None,
    })
}

fn subscript(ch: char) -> Option<char> {
    Some(match ch {
        '0' => '₀',
        '1' => '₁',
        '2' => '₂',
        '3' => '₃',
        '4' => '₄',
        '5' => '₅',
        '6' => '₆',
        '7' => '₇',
        '8' => '₈',
        '9' => '₉',
        '+' => '₊',
        '-' | '−' => '₋',
        '=' => '₌',
        '(' => '₍',
        ')' => '₎',
        'a' => 'ₐ',
        'e' => 'ₑ',
        'o' => 'ₒ',
        'x' => 'ₓ',
        _ => return None,
    })
}

/// Maps Unicode super/subscripts back to ASCII, so a quote that says `PM2.5`
/// matches text rendered as `PM₂.₅`.
fn fold_script(ch: char) -> char {
    match ch {
        '⁰' | '₀' => '0',
        '¹' | '₁' => '1',
        '²' | '₂' => '2',
        '³' | '₃' => '3',
        '⁴' | '₄' => '4',
        '⁵' | '₅' => '5',
        '⁶' | '₆' => '6',
        '⁷' | '₇' => '7',
        '⁸' | '₈' => '8',
        '⁹' | '₉' => '9',
        '⁺' | '₊' => '+',
        '⁻' | '₋' => '-',
        '⁼' | '₌' => '=',
        '⁽' | '₍' => '(',
        '⁾' | '₎' => ')',
        'ⁿ' => 'n',
        'ⁱ' => 'i',
        'ₐ' => 'a',
        'ₑ' => 'e',
        'ₒ' => 'o',
        'ₓ' => 'x',
        '‘' | '’' | '′' => '\'',
        '“' | '”' | '″' => '"',
        '–' | '—' | '−' => '-',
        other => other,
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Script {
    None,
    Super,
    Sub,
}

fn apply_script(text: &str, script: Script) -> String {
    match script {
        Script::None => text.to_string(),
        Script::Super => text.chars().map(|c| superscript(c).unwrap_or(c)).collect(),
        Script::Sub => text.chars().map(|c| subscript(c).unwrap_or(c)).collect(),
    }
}

/// Plain single-line text, for table cells.
pub fn html_to_plain(html: &str) -> String {
    let decoded = decode_entities(html);
    let mut out = String::with_capacity(decoded.len());
    let mut dropped_depth = 0usize;
    let mut script = Script::None;
    for token in tokenize(&decoded) {
        match token {
            Token::Open(name) if DROPPED_ELEMENTS.contains(&name.as_str()) => dropped_depth += 1,
            Token::Close(name) if DROPPED_ELEMENTS.contains(&name.as_str()) => {
                dropped_depth = dropped_depth.saturating_sub(1)
            }
            _ if dropped_depth > 0 => {}
            Token::Open(name) => match name.as_str() {
                "sup" => script = Script::Super,
                "sub" => script = Script::Sub,
                "br" | "p" | "div" | "li" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                    out.push(' ')
                }
                _ => {}
            },
            Token::Close(name) => {
                if matches!(name.as_str(), "sup" | "sub") {
                    script = Script::None;
                }
            }
            Token::Text(text) => out.push_str(&apply_script(text, script)),
        }
    }
    collapse_whitespace(&out)
}

fn collapse_whitespace(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Escapes text so Markdown shows it literally. `at_line_start` also guards
/// characters that would start a list, heading or block quote.
fn escape_markdown(text: &str, mut at_line_start: bool, out: &mut String) {
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if at_line_start {
            if ch == ' ' {
                continue;
            }
            if matches!(ch, '-' | '+' | '=') {
                out.push('\\');
            } else if ch.is_ascii_digit() {
                // `1.` or `1)` at a line start would begin an ordered list.
                let mut digits = String::from(ch);
                while let Some(&next) = chars.peek().filter(|c| c.is_ascii_digit()) {
                    digits.push(next);
                    chars.next();
                }
                out.push_str(&digits);
                if let Some(&next @ ('.' | ')')) = chars.peek() {
                    out.push('\\');
                    out.push(next);
                    chars.next();
                }
                at_line_start = false;
                continue;
            }
            at_line_start = false;
        }
        if matches!(
            ch,
            '\\' | '`' | '*' | '_' | '[' | ']' | '<' | '>' | '#' | '|' | '~' | '$' | '&' | '!'
        ) {
            out.push('\\');
        }
        out.push(ch);
    }
}

/// Builds Markdown block by block. Inline text accumulates in `line` with
/// HTML whitespace collapsing, and a block element flushes it.
struct MarkdownWriter {
    out: String,
    line: String,
    /// The pending space between inline runs, emitted before the next text.
    pending_space: bool,
    convert_newlines: bool,
    last_was_list_item: bool,
}

impl MarkdownWriter {
    fn text(&mut self, text: &str, script: Script) {
        let text = apply_script(text, script);
        let mut first = true;
        for segment in text.split('\n') {
            if !first {
                if self.convert_newlines {
                    self.hard_break();
                } else {
                    self.pending_space = true;
                }
            }
            first = false;
            let starts_with_space = segment.starts_with(char::is_whitespace);
            let ends_with_space = segment.ends_with(char::is_whitespace);
            let words = collapse_whitespace(segment);
            if words.is_empty() {
                self.pending_space |= starts_with_space || ends_with_space;
                continue;
            }
            if (self.pending_space || starts_with_space) && !self.line_is_empty_or_broken() {
                self.line.push(' ');
            }
            let at_line_start = self.line_is_empty_or_broken();
            escape_markdown(&words, at_line_start, &mut self.line);
            self.pending_space = ends_with_space;
        }
    }

    fn line_is_empty_or_broken(&self) -> bool {
        self.line.is_empty() || self.line.ends_with('\n')
    }

    fn inline_tag(&mut self, tag: &str) {
        if self.pending_space && !self.line_is_empty_or_broken() && !tag.starts_with("</") {
            self.line.push(' ');
            self.pending_space = false;
        }
        self.line.push_str(tag);
    }

    fn hard_break(&mut self) {
        if !self.line_is_empty_or_broken() {
            self.line.push_str("\\\n");
        }
        self.pending_space = false;
    }

    fn end_block(&mut self) {
        let line = self.line.trim_end_matches(['\\', '\n', ' ']);
        if !line.is_empty() {
            if !self.out.is_empty() {
                self.out.push_str("\n\n");
            }
            self.out.push_str(line);
            self.last_was_list_item = false;
        }
        self.line.clear();
        self.pending_space = false;
    }

    fn block(&mut self, prefix: &str, body: &str) {
        self.end_block();
        if !self.out.is_empty() {
            self.out.push_str("\n\n");
        }
        self.out.push_str(prefix);
        self.out.push_str(body);
        self.last_was_list_item = false;
    }

    /// Consecutive items are separated by one newline so they form one list.
    fn list_item(&mut self, marker: &str, body: &str) {
        self.end_block();
        if !self.out.is_empty() {
            self.out.push_str(if self.last_was_list_item {
                "\n"
            } else {
                "\n\n"
            });
        }
        self.out.push_str(marker);
        self.out.push_str(body);
        self.last_was_list_item = true;
    }
}

/// Converts an HTML fragment (or entity-escaped HTML) to Markdown.
///
/// With `convert_newlines`, a newline in text is a line break, as the web
/// app does for summaries; otherwise it is whitespace.
pub fn html_to_markdown(html: &str, convert_newlines: bool) -> String {
    let decoded = decode_entities(html);
    let mut writer = MarkdownWriter {
        out: String::with_capacity(decoded.len()),
        line: String::new(),
        pending_space: false,
        convert_newlines,
        last_was_list_item: false,
    };
    let mut dropped_depth = 0usize;
    let mut script = Script::None;
    let mut list_stack: Vec<Option<usize>> = Vec::new();
    let mut table: Option<Vec<Vec<String>>> = None;

    for token in tokenize(&decoded) {
        match token {
            Token::Open(name) if DROPPED_ELEMENTS.contains(&name.as_str()) => dropped_depth += 1,
            Token::Close(name) if DROPPED_ELEMENTS.contains(&name.as_str()) => {
                dropped_depth = dropped_depth.saturating_sub(1)
            }
            _ if dropped_depth > 0 => {}
            Token::Text(text) => writer.text(text, script),
            Token::Open(name) => match name.as_str() {
                "br" => writer.hard_break(),
                "sup" => script = Script::Super,
                "sub" => script = Script::Sub,
                "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => writer.end_block(),
                "ul" => {
                    writer.end_block();
                    list_stack.push(None);
                }
                "ol" => {
                    writer.end_block();
                    list_stack.push(Some(1));
                }
                "li" => writer.end_block(),
                "table" => {
                    writer.end_block();
                    table = Some(Vec::new());
                }
                "tr" => {
                    if let Some(rows) = table.as_mut() {
                        rows.push(Vec::new());
                    }
                }
                "td" | "th" => writer.end_block(),
                tag if KEPT_INLINE_ELEMENTS.contains(&tag) => {
                    writer.inline_tag(&format!("<{tag}>"))
                }
                tag if BLOCK_ELEMENTS.contains(&tag) => writer.end_block(),
                _ => {}
            },
            Token::Close(name) => match name.as_str() {
                "sup" | "sub" => script = Script::None,
                level @ ("h1" | "h2" | "h3" | "h4" | "h5" | "h6") => {
                    let hashes = "#".repeat(level[1..].parse().unwrap_or(4));
                    let body = std::mem::take(&mut writer.line);
                    let body = body
                        .trim_end_matches(['\\', '\n', ' '])
                        .replace("\\\n", " ");
                    if !body.is_empty() {
                        writer.block(&format!("{hashes} "), &body);
                    }
                }
                "li" => {
                    let body = std::mem::take(&mut writer.line);
                    let body = body
                        .trim_end_matches(['\\', '\n', ' '])
                        .replace("\\\n", " ");
                    let marker = match list_stack.last_mut() {
                        Some(Some(number)) => {
                            *number += 1;
                            format!("{}. ", *number - 1)
                        }
                        _ => "- ".to_string(),
                    };
                    if !body.is_empty() {
                        writer.list_item(&marker, &body);
                    }
                }
                "ul" | "ol" => {
                    list_stack.pop();
                    writer.end_block();
                }
                "td" | "th" => {
                    let cell = std::mem::take(&mut writer.line);
                    let cell = cell
                        .trim_end_matches(['\\', '\n', ' '])
                        .replace("\\\n", " ");
                    if let Some(row) = table.as_mut().and_then(|rows| rows.last_mut()) {
                        row.push(cell);
                    }
                    writer.pending_space = false;
                }
                "table" => {
                    if let Some(rows) = table.take() {
                        let rows: Vec<_> = rows.into_iter().filter(|row| !row.is_empty()).collect();
                        if !rows.is_empty() {
                            writer.block("", &markdown_table(&rows));
                        }
                    }
                }
                tag if KEPT_INLINE_ELEMENTS.contains(&tag) => {
                    writer.inline_tag(&format!("</{tag}>"))
                }
                tag if BLOCK_ELEMENTS.contains(&tag) => writer.end_block(),
                _ => {}
            },
        }
    }
    writer.end_block();
    writer.out
}

fn markdown_table(rows: &[Vec<String>]) -> String {
    let columns = rows.iter().map(Vec::len).max().unwrap_or(0).max(1);
    let mut out = String::new();
    for (ix, row) in rows.iter().enumerate() {
        out.push('|');
        for col in 0..columns {
            out.push(' ');
            out.push_str(row.get(col).map(String::as_str).unwrap_or(""));
            out.push_str(" |");
        }
        out.push('\n');
        if ix == 0 {
            out.push('|');
            out.push_str(&" --- |".repeat(columns));
            out.push('\n');
        }
    }
    out.trim_end().to_string()
}

/// Folds text for quote matching: lowercase, Unicode scripts and typographic
/// punctuation folded to ASCII, whitespace runs collapsed to one space. Each
/// folded char records the byte range it came from in `text`.
fn fold_for_matching(text: &str) -> (Vec<char>, Vec<Range<usize>>) {
    let mut chars = Vec::with_capacity(text.len());
    let mut spans = Vec::with_capacity(text.len());
    let mut last_was_space = true;
    for (ix, ch) in text.char_indices() {
        let range = ix..ix + ch.len_utf8();
        if ch.is_whitespace() {
            if !last_was_space {
                chars.push(' ');
                spans.push(range);
            }
            last_was_space = true;
            continue;
        }
        for lower in fold_script(ch).to_lowercase() {
            chars.push(lower);
            spans.push(range.clone());
        }
        last_was_space = false;
    }
    if chars.last() == Some(&' ') {
        chars.pop();
        spans.pop();
    }
    (chars, spans)
}

/// Byte ranges in `rendered` where `quote` occurs, ignoring case, whitespace
/// differences and typographic punctuation. A quote elided with `...` or `…`
/// matches each of its fragments separately.
pub fn find_quote_ranges(rendered: &str, quote: &str) -> Vec<Range<usize>> {
    let (haystack, spans) = fold_for_matching(rendered);
    let mut ranges = Vec::new();
    for fragment in quote.split("...").flat_map(|part| part.split('…')) {
        let fragment = fragment.trim_matches(|c: char| {
            c.is_whitespace() || matches!(c, '"' | '\'' | '“' | '”' | '‘' | '’' | '.' | ',' | ';')
        });
        let (needle, _) = fold_for_matching(fragment);
        // Very short fragments would match all over the text.
        if needle.len() < 4 {
            continue;
        }
        let mut start = 0;
        while start + needle.len() <= haystack.len() {
            match haystack[start..]
                .windows(needle.len())
                .position(|w| w == needle.as_slice())
            {
                Some(offset) => {
                    let first = start + offset;
                    let last = first + needle.len() - 1;
                    ranges.push(spans[first].start..spans[last].end);
                    start = last + 1;
                }
                None => break,
            }
        }
    }
    ranges.sort_by_key(|range| range.start);
    ranges.dedup();
    ranges
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_text_decodes_once_and_converts_scripts() {
        assert_eq!(html_to_plain("PM<sub>2.5</sub> levels"), "PM₂.₅ levels");
        assert_eq!(html_to_plain("<sup>18</sup>F-FDG  PET"), "¹⁸F-FDG PET");
        assert_eq!(
            html_to_plain("&lt;i&gt;E. coli&lt;/i&gt; growth"),
            "E. coli growth"
        );
        assert_eq!(html_to_plain("p &lt; 0.05 &amp; more"), "p < 0.05 & more");
        assert_eq!(html_to_plain("a<script>alert(1)</script>b"), "ab");
    }

    #[test]
    fn markdown_keeps_inline_emphasis_and_escapes_text() {
        assert_eq!(
            html_to_markdown("Effect of <i>in vitro</i> *stars* [x]", false),
            "Effect of <i>in vitro</i> \\*stars\\* \\[x\\]"
        );
        assert_eq!(html_to_markdown("p &lt; 0.05", false), "p \\< 0.05");
        assert_eq!(html_to_markdown("1. Not a list", false), "1\\. Not a list");
        assert_eq!(html_to_markdown("- Not a list", false), "\\- Not a list");
    }

    #[test]
    fn markdown_structured_abstract() {
        let html =
            "<h4>Objectives</h4><p>We studied PM<sub>2.5</sub>.</p><h4>Results</h4>Rates fell.";
        assert_eq!(
            html_to_markdown(html, true),
            "#### Objectives\n\nWe studied PM₂.₅.\n\n#### Results\n\nRates fell."
        );
    }

    #[test]
    fn markdown_newlines_and_breaks() {
        assert_eq!(
            html_to_markdown("line one\nline two", true),
            "line one\\\nline two"
        );
        assert_eq!(
            html_to_markdown("line one\nline two", false),
            "line one line two"
        );
        assert_eq!(html_to_markdown("a<br>b<br/>", false), "a\\\nb");
    }

    #[test]
    fn markdown_lists_and_tables() {
        assert_eq!(
            html_to_markdown("<ul><li>one</li><li>two</li></ul><p>after</p>", false),
            "- one\n- two\n\nafter"
        );
        assert_eq!(
            html_to_markdown(
                "<table><tr><th>A</th><th>B</th></tr><tr><td>1</td><td>2</td></tr></table>",
                false
            ),
            "| A | B |\n| --- | --- |\n| 1 | 2 |"
        );
    }

    #[test]
    fn markdown_drops_scripts_comments_and_images() {
        assert_eq!(
            html_to_markdown(
                "<!-- c --><p>a<img src=\"data:x\">b</p><style>p{}</style>",
                false
            ),
            "ab"
        );
    }

    #[test]
    fn quotes_match_across_case_whitespace_and_scripts() {
        let text = "Exposure to PM₂.₅ above 25 µg/m³ modified\nthe effect.";
        let ranges =
            find_quote_ranges(text, "exposure to pm2.5 above 25 µg/m3 modified the effect");
        assert_eq!(ranges.len(), 1);
        assert_eq!(
            &text[ranges[0].clone()],
            "Exposure to PM₂.₅ above 25 µg/m³ modified\nthe effect"
        );
    }

    #[test]
    fn elided_quotes_match_each_fragment() {
        let text = "Spirometry was done at baseline. Later, adherence exceeded 85% in both arms.";
        let ranges = find_quote_ranges(text, "\"Spirometry was done ... adherence exceeded 85%\"");
        let found: Vec<_> = ranges.iter().map(|r| &text[r.clone()]).collect();
        assert_eq!(found, ["Spirometry was done", "adherence exceeded 85%"]);
    }

    #[test]
    fn short_or_missing_quotes_match_nothing() {
        assert!(find_quote_ranges("abc abc", "ab").is_empty());
        assert!(find_quote_ranges("abc abc", "not here").is_empty());
    }
}
