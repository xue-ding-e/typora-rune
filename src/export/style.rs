//! Standalone HTML, PDF input and the desktop editor use one color source.
use std::fmt::Write;

use crate::theme::{ThemeName, named_theme};

pub(super) fn theme_css(name: ThemeName) -> String {
    let t = named_theme(name);
    let scheme = if t.dark { "dark" } else { "light" };
    let mut css = format!(":root{{color-scheme:{scheme};");
    for (key, color) in [
        ("page", t.editor_bg),
        ("body", t.text),
        ("heading", t.heading),
        ("strong", t.strong),
        ("link", t.link),
        ("muted", t.muted),
        ("rule", t.rule),
        ("quote-rule", t.quote_rule),
        ("quote", t.quote_text),
        ("inline-bg", t.inline_code_bg),
        ("inline", t.inline_code_text),
        ("code-bg", t.code_bg),
        ("code", t.code_text),
        ("code-border", t.code_border),
        ("grid", t.table_border),
        ("head-bg", t.table_head_fill),
        ("head", t.table_head_text),
        ("accent", t.file_active_border),
        ("selection", t.selection),
    ] {
        let hex = color.hex().to_ascii_uppercase();
        let value = if color.a == 1.0 { &hex[..7] } else { &hex };
        write!(css, "--{key}:{value};").unwrap();
    }
    css.push_str("}\n");
    css.push_str(COMMON);
    css.push_str(if t.dark { DARK } else { LIGHT });
    css.push_str(match name {
        ThemeName::Night => r#"body{font:16px/1.625 "Helvetica Neue",Helvetica,Arial,sans-serif}
h1,h2,h3,h4,h5,h6{font-family:"Lucida Grande",Corbel,sans-serif}h4,h6{color:#fff}
pre{padding:10px 10px 10px 30px}::selection{color:white}article{max-width:914px}"#,
        ThemeName::GitHub => r#"body{font:16px/1.6 "Open Sans","Clear Sans","Helvetica Neue",Helvetica,Arial,sans-serif}
article{max-width:860px}h1{line-height:1.2}h2{line-height:1.225}h3{line-height:1.43}
h4,h5,h6{font-weight:bold;line-height:1.4}h6{font-size:16px}
th,td{padding:6px 13px}code{padding:0 2px;border:1px solid var(--code-border)}pre code{border:0}"#,
        ThemeName::Newsprint => r#"body{font:16px/1.5 "PT Serif","Times New Roman",Times,serif}
article{max-width:640px}h1{font-size:30px;font-weight:normal;line-height:1.3;border-color:var(--rule)}
h2,h3{font-size:21px;line-height:1.15;border:0}h3{font-weight:normal}blockquote{border-width:5px}"#,
        ThemeName::Pixyll => r#"body{font:18px/24px Merriweather,"PT Serif",Georgia,serif}
article{max-width:914px}h1,h2,h3,h4,h5,h6{font-family:Lato,Helvetica,Arial,sans-serif;border:0}
h1{font-size:32px}h2{font-size:24px}h3{font-size:20px}blockquote{border-width:5px}"#,
        ThemeName::Whitey => r#"body{font:19px/1.53 Vollkorn,Palatino,Times,serif}
article{max-width:960px}h1{font-size:3em;font-weight:normal;border:0}h2,h3{font-weight:normal}blockquote{border-width:1px}"#,
        ThemeName::Parchment | ThemeName::Sky => "body{font-family:Georgia,'Times New Roman',serif}",
        ThemeName::Reed => "body{font:18px/1.5 Georgia,Cambria,serif}",
        ThemeName::Ink | ThemeName::Pearl => "",
    });
    css.push_str(match name {
        ThemeName::GitHub | ThemeName::Night => "@media(min-width:1400px){article{max-width:1024px}}@media(min-width:1800px){article{max-width:1200px}}",
        ThemeName::Newsprint => "@media(min-width:1400px){article{max-width:914px}}",
        ThemeName::Pixyll => "@media(min-width:1400px){article{max-width:1100px}}@media(min-width:1800px){article{max-width:1200px}}",
        ThemeName::Whitey => "@media(min-width:1400px){article{max-width:1100px}}",
        _ => "",
    });
    css
}

const COMMON: &str = r#"
html,body{margin:0;background:var(--page);color:var(--body);font:400 16px/1.6 "Segoe UI","Microsoft YaHei UI",Helvetica,Arial,sans-serif}
article{box-sizing:border-box;max-width:1000px;margin:0 auto;padding:30px 30px 96px}
::selection{background:var(--selection)}
h1,h2,h3,h4,h5,h6{color:var(--heading);line-height:1.25;margin:1.2em 0 .6em}
h1{margin-top:0}p{margin:0 0 16px}a{color:var(--link);text-decoration:underline}
strong{font-weight:700;color:var(--strong)}em{font-style:italic}del{text-decoration:line-through;color:var(--muted)}
code{font:400 .875em Consolas,"Cascadia Mono",monospace;background:var(--inline-bg);color:var(--inline);padding:1px 5px;border-radius:3px}
pre{background:var(--code-bg);border:1px solid var(--code-border);color:var(--code);padding:16px 20px;margin:16px 0 20px;overflow:auto;font:400 14px/22px Consolas,"Cascadia Mono",monospace}
pre code{background:none;padding:0;font:inherit;color:inherit}
blockquote{margin:16px 0;padding:2px 0 2px 15px;border-left:4px solid var(--quote-rule);color:var(--quote)}
blockquote p{margin:0}
.alert{border-left:3px solid;padding:10px 16px;margin:16px 0}.alert p{margin:8px 0 0}.alert-note{border-color:#0969DA}.alert-tip{border-color:#1A7F37}.alert-important{border-color:#8250DF}.alert-warning{border-color:#9A6700}.alert-caution{border-color:#CF222E}.footnote{margin:12px 0}
hr{border:0;border-top:1px solid var(--rule);margin:32px 0}
ul,ol{padding-left:30px;margin:8px 0 16px}li{margin:4px 0}
li.task-item{list-style:none;margin-left:-24px}li.task-item input{margin-right:8px;accent-color:var(--accent);vertical-align:middle}
table{border-collapse:collapse;width:100%;margin:12px 0 16px;font-size:16px}
th,td{border:1px solid var(--grid);padding:5px 10px;text-align:left;vertical-align:top}
th{font-weight:700;color:var(--head);background:var(--head-bg)}
img{display:block;max-width:100%;height:auto;border-radius:4px;margin:24px 0}
.mermaid-diagram{margin:16px 0}.mermaid-diagram img{margin:0 auto}
.mermaid-diagram figcaption{margin-top:12px;text-align:left;overflow-wrap:anywhere}
.mermaid-diagram figcaption ul{margin:4px 0;padding-left:1.5em}
.math-inline,.math-display{font-family:Consolas,"Cambria Math",monospace;color:var(--body)}
.math-display{display:block;text-align:center;padding:18px 12px;margin:16px 0;font-size:15px;white-space:pre-wrap}
footer{max-width:1000px;margin:0 auto;padding:0 40px 36px;color:var(--muted);font-size:12px}
@page{size:A4;margin:15mm 13mm}
@page{background-color:var(--page)}
@media print{html,body{-webkit-print-color-adjust:exact;print-color-adjust:exact}article{padding-top:18px;padding-bottom:12px}h1,h2,h3,h4,h5,h6,.mermaid-diagram img{break-after:avoid}footer{display:none}}
"#;

const DARK: &str = r#"
h1{font-size:40px;font-weight:400;line-height:44px;letter-spacing:-1.5px}
h2{font-size:26px;font-weight:700;line-height:30px;letter-spacing:-1px;margin-top:34px}
h3{font-size:18.7px;font-weight:700;line-height:24px;letter-spacing:-1px;margin-top:30px}
h4{font-size:17.9px;font-weight:400;line-height:22px;margin-top:24px}
h5{font-size:15.5px;font-weight:700;line-height:20px}
h6{font-size:14.9px;font-weight:400;line-height:16px;color:var(--muted)}
p{margin-bottom:24px}blockquote{padding-left:30px;border-left-width:2px}
a{text-decoration-color:rgba(224,224,224,.45);text-underline-offset:3px}
.tok-kw{color:#C792EA}.tok-str{color:#C3E88D}.tok-num{color:#F78C6C}.tok-com{color:#7F848E;font-style:italic}.tok-fn{color:#82AAFF}.tok-type{color:#FFCB6B}.tok-key{color:#82AAFF}
"#;

const LIGHT: &str = r#"
h1{font-size:36px;border-bottom:1px solid #EEE;padding-bottom:10px}
h2{font-size:28px;border-bottom:1px solid #EEE;padding-bottom:8px;margin-top:32px}
h3{font-size:24px}h4{font-size:20px;font-weight:400}h5{font-size:16px}
h6{font-size:14px;font-weight:400;color:var(--muted)}
pre{border-radius:3px}tr:nth-child(2n){background:var(--head-bg)}
.tok-kw{color:#CF222E}.tok-str{color:#0A3069}.tok-num{color:#0550AE}.tok-com{color:#6E7781;font-style:italic}.tok-fn{color:#8250DF}.tok-type{color:#953800}.tok-key{color:#0550AE}
"#;
