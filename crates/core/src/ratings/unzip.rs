//! Reads the list out of a downloaded zip: one stored or deflated file.

fn number(bytes: &[u8], at: usize, length: usize) -> Option<usize> {
    let part = bytes.get(at..at.checked_add(length)?)?;
    Some(part.iter().rev().fold(0, |sum, &b| (sum << 8) | usize::from(b)))
}

/// The first `.txt` file inside; None when the zip is not whole.
pub fn text_file(zip: &[u8]) -> Option<Vec<u8>> {
    entry(zip, |name| name.to_ascii_lowercase().ends_with(b".txt"), usize::MAX)
}

/// The first file inside whose name is wanted, of no more than `most` bytes.
pub fn entry(zip: &[u8], wanted: impl Fn(&[u8]) -> bool, most: usize) -> Option<Vec<u8>> {
    // The record at the end says where the directory of the files is.
    let end = (0..=zip.len().checked_sub(22)?).rev().take(65_536).find(|&i| zip[i..].starts_with(b"PK\x05\x06"))?;
    let count = number(zip, end + 10, 2)?;
    let mut at = number(zip, end + 16, 4)?;
    for _ in 0..count {
        if !zip.get(at..)?.starts_with(b"PK\x01\x02") {
            return None;
        }
        let (method, packed, size) = (number(zip, at + 10, 2)?, number(zip, at + 20, 4)?, number(zip, at + 24, 4)?);
        let (name_length, extra, comment) = (number(zip, at + 28, 2)?, number(zip, at + 30, 2)?, number(zip, at + 32, 2)?);
        let name = zip.get(at + 46..at + 46 + name_length)?;
        if wanted(name) {
            if size > most {
                return None;
            }
            let local = number(zip, at + 42, 4)?;
            let start = local + 30 + number(zip, local + 26, 2)? + number(zip, local + 28, 2)?;
            let data = zip.get(start..start.checked_add(packed)?)?;
            let out = match method {
                0 => data.to_vec(),
                8 => miniz_oxide::inflate::decompress_to_vec_with_limit(data, size).ok()?,
                _ => return None,
            };
            return (out.len() == size).then_some(out);
        }
        at += 46 + name_length + extra + comment;
    }
    None
}
