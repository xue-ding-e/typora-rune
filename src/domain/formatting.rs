use std::ops::Range;

#[derive(Clone, Copy, Debug)]
pub enum FormatAction {
    Bold,
    Italic,
    Underline,
    Strikethrough,
    InlineCode,
    InlineMath,
    Highlight,
    Comment,
    ClearFormat,
    Link,
    Heading(u8),
    Paragraph,
    Quote,
    CodeBlock,
    MathBlock,
    Table,
    BulletList,
    NumberedList,
    TaskList,
    HorizontalRule,
    IncreaseHeading,
    DecreaseHeading,
    TaskComplete,
    TaskIncomplete,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InlineSpan {
    pub(crate) full: Range<usize>,
    pub(crate) content: Range<usize>,
}

impl FormatAction {
    pub fn label(self) -> &'static str {
        match self {
            FormatAction::Bold => "已加粗",
            FormatAction::Italic => "已切换斜体",
            FormatAction::Underline => "已添加下划线",
            FormatAction::Strikethrough => "已添加删除线",
            FormatAction::InlineCode => "已设为行内代码",
            FormatAction::InlineMath => "已插入内联公式",
            FormatAction::Highlight => "已切换高亮",
            FormatAction::Comment => "已添加注释",
            FormatAction::ClearFormat => "已清除格式",
            FormatAction::Link => "已插入链接",
            FormatAction::Heading(1) => "已设为一级标题",
            FormatAction::Heading(2) => "已设为二级标题",
            FormatAction::Heading(3) => "已设为三级标题",
            FormatAction::Heading(4) => "已设为四级标题",
            FormatAction::Heading(5) => "已设为五级标题",
            FormatAction::Heading(_) => "已设为标题",
            FormatAction::Paragraph => "已设为段落",
            FormatAction::Quote => "已切换引用",
            FormatAction::CodeBlock => "已插入代码块",
            FormatAction::MathBlock => "已插入公式块",
            FormatAction::Table => "已插入表格",
            FormatAction::BulletList => "已切换无序列表",
            FormatAction::NumberedList => "已切换有序列表",
            FormatAction::TaskList => "已插入任务项",
            FormatAction::HorizontalRule => "已插入水平分割线",
            FormatAction::IncreaseHeading => "已提升标题级别",
            FormatAction::DecreaseHeading => "已降低标题级别",
            FormatAction::TaskComplete => "已标记为已完成",
            FormatAction::TaskIncomplete => "已标记为未完成",
        }
    }
}
