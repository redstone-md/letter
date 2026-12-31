use pulldown_cmark::{Event, Parser, Tag, TagEnd};

/// A piece of release notes, in the order it is read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    Heading(String),
    Text(String),
    /// With the depth of its list, from 0.
    Item(usize, String),
}

/// Release notes as plain text. They come from the internet: nothing of them is
/// loaded, opened or run, and an address behind a link is left out.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Notes(Vec<Block>);

impl Notes {
    pub fn read(markdown: &str) -> Self {
        let mut writer = Writer::default();
        for event in Parser::new(markdown) {
            writer.take(event);
        }
        writer.end_block();
        Self(writer.blocks)
    }

    pub fn blocks(&self) -> &[Block] {
        &self.0
    }
}

#[derive(Default)]
struct Writer {
    blocks: Vec<Block>,
    text: String,
    depth: usize,
    is_heading: bool,
}

impl Writer {
    fn take(&mut self, event: Event) {
        match event {
            Event::Start(Tag::List(_)) => {
                // The text of the item around it ends here.
                self.end_block();
                self.depth += 1;
            }
            Event::End(TagEnd::List(_)) => {
                self.end_block();
                self.depth = self.depth.saturating_sub(1);
            }
            Event::Start(Tag::Heading { .. }) => {
                self.end_block();
                self.is_heading = true;
            }
            Event::End(TagEnd::Heading(_)) => {
                self.end_block();
                self.is_heading = false;
            }
            Event::End(TagEnd::Paragraph | TagEnd::Item | TagEnd::CodeBlock) => self.end_block(),
            Event::Text(text) | Event::Code(text) => self.text.push_str(&text),
            Event::SoftBreak | Event::HardBreak => self.text.push(' '),
            // Among them HTML.
            _ => {}
        }
    }

    fn end_block(&mut self) {
        let text = std::mem::take(&mut self.text).trim().to_owned();
        if text.is_empty() {
            return;
        }
        self.blocks.push(match self.depth {
            _ if self.is_heading => Block::Heading(text),
            0 => Block::Text(text),
            depth => Block::Item(depth - 1, text),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_become_text_and_nothing_else() {
        let notes = "An **early**\nversion.\n\n### Added\n\n- Search with `Ctrl+K`\n  - and F1\n\
                     - [A link](https://example.com/x?y)\n\n<script>run()</script>\n\n\
                     ![A picture](https://example.com/p.png)\n";
        assert_eq!(
            Notes::read(notes).blocks(),
            [
                Block::Text("An early version.".into()),
                Block::Heading("Added".into()),
                Block::Item(0, "Search with Ctrl+K".into()),
                Block::Item(1, "and F1".into()),
                Block::Item(0, "A link".into()),
                Block::Text("A picture".into()),
            ]
        );
    }
}
