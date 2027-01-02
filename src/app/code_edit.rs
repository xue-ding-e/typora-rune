//! Code tools use real parser code-block ranges, not fence-shaped prose.
use super::*;
use rune_markdown::{Event, Options, Parser, Tag, TagEnd};

fn code_at(text: &str, caret: usize) -> Option<(Range<usize>, String)> {
    let mut current: Option<(Range<usize>, String)> = None;
    let mut containers = 0usize;
    for (event, range) in Parser::new_ext(text, crate::markdown::document_options()).into_offset_iter() {
        match event {
            Event::Start(Tag::BlockQuote(_) | Tag::List(_) | Tag::Item) => containers += 1,
            Event::End(TagEnd::BlockQuote(_) | TagEnd::List(_) | TagEnd::Item) => containers = containers.saturating_sub(1),
            Event::Start(Tag::CodeBlock(_)) if containers == 0 && range.start <= caret && caret <= range.end => {
                current = Some((range, String::new()));
            }
            Event::Text(value) if current.is_some() => current.as_mut().unwrap().1.push_str(&value),
            Event::End(TagEnd::CodeBlock) => {
                if current.is_some() { return current; }
            }
            _ => {}
        }
    }
    None
}

impl State {
    pub fn has_code_at_caret(&self) -> bool {
        self.structural_source().is_some_and(|(source, caret)| code_at(&source, caret).is_some())
    }

    pub fn copy_code_at_caret(&mut self, tx: &mut Tx) -> bool {
        let Some((source, caret)) = self.structural_source() else { return false; };
        let Some((_, code)) = code_at(&source, caret) else { return false; };
        tx.copy(code);
        self.status = "已复制代码".into();
        true
    }

    pub fn unwrap_code_at_caret(&mut self, tx: &mut Tx) -> bool {
        if self.read_only { return false; }
        let Some((source, caret)) = self.structural_source() else { return false; };
        let Some((range, code)) = code_at(&source, caret) else { return false; };
        let start = range.start;
        let code = if source[range.clone()].ends_with('\n') { code } else { code.strip_suffix('\n').unwrap_or(&code).to_owned() };
        self.apply_structural_edit(range, &code, start, "已移除代码块格式", tx);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parser_code_tools_exclude_fences_and_inline_code() {
        let text = "正文\n\n```rust\nlet x = 1;\n```\n\n尾部";
        assert_eq!(code_at(text, text.find("let").unwrap()).unwrap().1, "let x = 1;\n");
        assert!(code_at("`inline`", 2).is_none());
    }
}

#[derive(Clone, Copy)]
pub enum MathTool { CopyLatex, Inline, Display }

fn math_at(text: &str, caret: usize) -> Option<(Range<usize>, String, bool)> {
    Parser::new_ext(text, Options::ENABLE_MATH).into_offset_iter().find_map(|(event, range)| {
        if caret < range.start || caret > range.end { return None; }
        match event {
            Event::InlineMath(tex) => Some((range, tex.into_owned(), false)),
            Event::DisplayMath(tex) => Some((range, tex.into_owned(), true)),
            _ => None,
        }
    })
}

impl State {
    pub fn can_math_tool(&self, tool: MathTool) -> bool {
        let Some((source, caret)) = self.structural_source() else { return false; };
        let Some((_, tex, display)) = math_at(&source, caret) else { return false; };
        match tool {
            MathTool::CopyLatex => true,
            MathTool::Inline => !self.read_only && display && !tex.trim().contains(['\n', '\r']),
            MathTool::Display => !self.read_only && !display,
        }
    }

    pub fn math_tool(&mut self, tool: MathTool, tx: &mut Tx) -> bool {
        if !self.can_math_tool(tool) { return false; }
        let Some((source, caret)) = self.structural_source() else { return false; };
        let Some((range, tex, _)) = math_at(&source, caret) else { return false; };
        let at = range.start;
        match tool {
            MathTool::CopyLatex => { tx.copy(tex); self.status = "已复制 LaTeX".into(); }
            MathTool::Inline => {
                if tex.contains(['\n', '\r']) && tex.trim().contains(['\n', '\r']) { return false; }
                let body = tex.trim();
                self.apply_structural_edit(range, &format!("${body}$"), at + 1, "已转换为内联公式", tx);
            }
            MathTool::Display => {
                let newline = if source.contains("\r\n") { "\r\n" } else { "\n" };
                let lead = if at > 0 && !source[..at].ends_with(&newline.repeat(2)) { newline.repeat(2) } else { String::new() };
                let tail = if range.end < source.len() && !source[range.end..].starts_with(&newline.repeat(2)) { newline.repeat(2) } else { String::new() };
                let replacement = format!("{lead}$${newline}{tex}{newline}$${tail}");
                let caret = at + lead.len() + 2 + newline.len();
                self.apply_structural_edit(range, &replacement, caret, "已转换为公式块", tx);
            }
        }
        true
    }
}
