use regex::Regex;
use syntect::easy::HighlightLines;
use syntect::parsing::SyntaxSet;
use syntect::highlighting::{ThemeSet, Color};
use syntect::util::LinesWithEndings;

pub struct SyntaxHighlighter {
    pub ps: SyntaxSet,
    pub ts: ThemeSet,
}

impl SyntaxHighlighter {
    pub fn new() -> Self {
        Self {
            ps: SyntaxSet::load_defaults_newlines(),
            ts: ThemeSet::load_defaults(),
        }
    }

    pub fn highlight_code_blocks(&self, markdown: &str) -> String {
        // Regex to find code blocks: ```lang ... ```
        // We use a non-greedy match for content
        let re = Regex::new(r"(?ms)^```(\w*)\n(.*?)^```").unwrap();

        re.replace_all(markdown, |caps: &regex::Captures| {
            let lang = &caps[1];
            let code = &caps[2];
            
            // Find syntax or fallback to plain text
            let syntax = self.ps.find_syntax_by_token(lang)
                .unwrap_or_else(|| self.ps.find_syntax_plain_text());
                
            // Use a light theme for "White-Out"
            // "InspiredGitHub" is usually good for light themes
            let theme = &self.ts.themes.get("InspiredGitHub").unwrap_or_else(|| &self.ts.themes["base16-ocean.light"]); 
            let mut h = HighlightLines::new(syntax, theme);
            
            let mut highlighted_code = String::new();
            
            for line in LinesWithEndings::from(code) {
                let ranges: Vec<(syntect::highlighting::Style, &str)> = h.highlight_line(line, &self.ps).unwrap_or_default();
                for (style, text) in ranges {
                    // Convert syntect color to ANSI Foreground code manually
                    // Avoid \x1b[0m (Reset) to preserve Termimad's background
                    let fg = style.foreground;
                    let ansi_color = format!("\x1b[38;2;{};{};{}m", fg.r, fg.g, fg.b);
                    highlighted_code.push_str(&ansi_color);
                    highlighted_code.push_str(text);
                }
            }
            // Reset foreground color at the end of the block
            highlighted_code.push_str("\x1b[39m"); 

            // Reconstruct the block. We keep the fences so Termimad knows it's a block
            format!("```\n{}\n```", highlighted_code)
        }).to_string()
    }
}
