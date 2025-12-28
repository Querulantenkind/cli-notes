use ansi_to_tui::IntoText;

fn main() {
    let ansi_string = "\x1b[31mRed\x1b[0m";
    let text = ansi_string.into_text().unwrap();
    println!("{:?}", text);
}

