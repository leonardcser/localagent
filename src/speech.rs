//! Plain speech for read-aloud and delegated replies. Never rewrite chat history.
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};
use regex::Regex;
use std::sync::LazyLock;

static DECORATION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i:https?://|www\.)\S+|[0-9#*]\u{fe0f}?\u{20e3}|",
        r"[\p{Extended_Pictographic}\p{Emoji_Modifier}\p{Regional_Indicator}",
        r"\u{fe0f}\u{fe0e}\u{200d}\u{e0020}-\u{e007f}*`_~|•▪→←]+"
    ))
    .unwrap()
});

pub fn plain(markdown: &str) -> String {
    let options =
        Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS;
    let mut out = String::new();
    let mut events = Parser::new_ext(markdown, options);
    while let Some(event) = events.next() {
        match event {
            Event::Start(tag @ (Tag::CodeBlock(_) | Tag::Strikethrough)) => {
                let end = Event::End(tag.to_end());
                events.by_ref().find(|event| *event == end);
                out.push(' ');
            }
            Event::Text(s) | Event::Code(s) => out.push_str(&s),
            Event::SoftBreak => out.push(' '),
            Event::HardBreak
            | Event::Rule
            | Event::End(
                TagEnd::Paragraph
                | TagEnd::Heading(_)
                | TagEnd::Item
                | TagEnd::TableRow
                | TagEnd::TableCell,
            ) => out.push('\n'),
            _ => {}
        }
    }
    let cleaned = DECORATION.replace_all(&out, " ");
    let mut speech = String::new();
    for line in cleaned
        .lines()
        .filter(|s| s.chars().any(char::is_alphanumeric))
    {
        // Give adjacent headings, list items and table cells a spoken pause.
        if !speech.is_empty() && !speech.ends_with(['.', ',', ':', ';', '!', '?', '。', '！', '？'])
        {
            speech.push('.');
        }
        for word in line.split_whitespace() {
            if !speech.is_empty() && !matches!(word, "." | "," | ":" | ";" | "!" | "?") {
                speech.push(' ');
            }
            speech.push_str(word);
        }
    }
    speech
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_labels_and_prose_not_formatting() {
        let reply = "## **Today**\n- [ ] [*Call Alex*](task:0123456789abcdef) ✅\n- ~~old~~ Buy `coffee` ☕️.\n\n```rust\nfoo();\n```\nSee [details](https://example.com).";
        assert_eq!(plain(reply), "Today. Call Alex. Buy coffee. See details.");
    }

    #[test]
    fn emoji_sequences_do_not_consume_numbers_or_accents() {
        assert_eq!(
            plain("👩🏽‍💻 **Café** 🇨🇭 at 10:30, 20% off! 1️⃣"),
            "Café at 10:30, 20% off!"
        );
        assert_eq!(plain("✅ 🎉 ⭐️"), "");
        assert_eq!(
            plain(
                "**Important:** Your tasks are: ⭐ *Call Alex* ✅ and **buy coffee**. 🎉 See [details](https://example.com)."
            ),
            "Important: Your tasks are: Call Alex and buy coffee. See details."
        );
    }
}
