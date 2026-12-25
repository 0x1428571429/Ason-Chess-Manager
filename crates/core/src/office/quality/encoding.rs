//! P44 and P45: text read in the wrong code page, and characters nobody sees.

/// Control characters and the zero-width ones that carry no meaning. The
/// joiners of Persian and Indian names (U+200C, U+200D) stay.
pub fn invisible(c: char) -> bool {
    c.is_control() || matches!(c, '\u{200b}' | '\u{2060}' | '\u{feff}')
}

pub fn visible(text: &str) -> String {
    text.chars().filter(|&c| !invisible(c)).collect()
}

fn high(c: char) -> bool {
    ('\u{80}'..='\u{ff}').contains(&c)
}

/// One word put right, and the code page it had been read in.
fn word(word: &str) -> Option<(String, &'static str)> {
    if word.is_ascii() {
        return None;
    }
    let (bytes, _, lost) = encoding_rs::WINDOWS_1252.encode(word);
    if lost {
        return None;
    }
    // UTF-8 read as Windows-1252: a real name in Latin letters is not UTF-8 again.
    if let Ok(read) = std::str::from_utf8(&bytes) {
        return (read != word && !read.chars().any(invisible)).then(|| (read.to_owned(), "Windows-1252"));
    }
    // GBK read as Windows-1252: nothing but high characters that make Chinese.
    if word.chars().count() < 4 || !word.chars().all(high) {
        return None;
    }
    let read = encoding_rs::GB18030.decode_without_bom_handling_and_without_replacement(&bytes)?;
    read.chars().all(super::text::han).then(|| (read.into_owned(), "GBK"))
}

/// The text decoded again, where some of it had been read wrongly.
pub fn redecode(text: &str) -> Option<(String, &'static str)> {
    let mut from = None;
    let words: Vec<String> = text
        .split(' ')
        .map(|w| match word(w) {
            Some((read, page)) => {
                from = Some(page);
                read
            }
            None => w.to_owned(),
        })
        .collect();
    from.map(|page| (words.join(" "), page))
}

/// What is left where a character could not be read at all.
pub fn lost(text: &str) -> bool {
    text.contains('\u{fffd}') || text.contains("锟斤拷")
}
