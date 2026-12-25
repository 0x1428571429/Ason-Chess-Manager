//! Telling two events apart by their titles.

/// Full-width letters as half-width, no case, no punctuation, single spaces.
pub fn normalise(title: &str) -> String {
    let folded: String = title
        .chars()
        .map(|c| match c {
            '\u{3000}' => ' ',
            '\u{ff01}'..='\u{ff5e}' => char::from_u32(c as u32 - 0xfee0).unwrap_or(c),
            _ => c,
        })
        .flat_map(char::to_lowercase)
        .filter(|c| c.is_alphanumeric() || c.is_whitespace())
        .collect();
    folded.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Whether the title says which year or which edition it is.
pub fn dated(title: &str) -> bool {
    let normal = normalise(title);
    let digits: Vec<&str> = normal.split(|c: char| !c.is_ascii_digit()).collect();
    if digits.iter().any(|d| d.len() == 4 && (d.starts_with("19") || d.starts_with("20"))) {
        return true;
    }
    if normal.contains('第') && (normal.contains('届') || normal.contains('屆') || normal.contains('期')) {
        return true;
    }
    normal.split(' ').any(|word| {
        let rest = word.trim_start_matches(|c: char| c.is_ascii_digit());
        rest.len() < word.len() && matches!(rest, "st" | "nd" | "rd" | "th")
    })
}

/// The number of letters to change to make one of the other.
pub fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.chars().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, &y) in b.iter().enumerate() {
            let next = (diagonal + usize::from(x != y)).min(row[j] + 1).min(row[j + 1] + 1);
            diagonal = row[j + 1];
            row[j + 1] = next;
        }
    }
    row[b.len()]
}
