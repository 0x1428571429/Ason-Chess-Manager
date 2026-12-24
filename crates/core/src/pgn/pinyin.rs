//! The Latin spelling of Chinese names, from a table made by
//! `scripts/pinyin.swift`.

const SYLLABLES: &str = include_str!("pinyin.txt");
const TABLE: &[u8] = include_bytes!("pinyin.bin");

/// Read differently as a surname than as a word.
const SURNAMES: [(char, &str); 15] = [
    ('单', "shan"), ('解', "xie"), ('区', "ou"), ('仇', "qiu"), ('朴', "piao"), ('查', "zha"), ('曾', "zeng"), ('翟', "zhai"),
    ('任', "ren"), ('华', "hua"), ('盖', "ge"), ('秘', "bi"), ('缪', "miao"), ('乐', "yue"), ('种', "chong"),
];
const COMPOUND: [&str; 12] = ["欧阳", "司马", "上官", "诸葛", "东方", "皇甫", "尉迟", "长孙", "公孙", "令狐", "夏侯", "慕容"];

fn syllable(c: char) -> Option<&'static str> {
    let at = (c as u32).checked_sub(0x4E00)? as usize * 2;
    let number = u16::from_le_bytes([*TABLE.get(at)?, *TABLE.get(at + 1)?]);
    SYLLABLES.split(' ').nth(number as usize).filter(|s| !s.is_empty())
}

fn capitalized(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map(|c| c.to_ascii_uppercase()).into_iter().chain(chars).collect()
}

/// "王小明" as ("Wang", "Xiaoming"); `None` for a name with anything but
/// Chinese characters in it.
pub fn name(text: &str) -> Option<(String, String)> {
    let chars: Vec<char> = text.chars().filter(|c| !c.is_whitespace() && *c != '·').collect();
    if chars.len() < 2 || chars.len() > 8 {
        return None;
    }
    let head: String = chars.iter().take(2).collect();
    let split = if chars.len() > 2 && COMPOUND.contains(&head.as_str()) { 2 } else { 1 };
    let mut surname = String::new();
    for (i, &c) in chars[..split].iter().enumerate() {
        let special = SURNAMES.iter().find(|(s, _)| split == 1 && i == 0 && *s == c).map(|(_, p)| *p);
        surname.push_str(special.or_else(|| syllable(c))?);
    }
    let given = chars[split..].iter().map(|&c| syllable(c)).collect::<Option<String>>()?;
    Some((capitalized(&surname), capitalized(&given)))
}

#[cfg(test)]
mod tests {
    #[test]
    fn surnames_and_given_names() {
        let is = |text: &str, surname: &str, given: &str| assert_eq!(super::name(text), Some((surname.into(), given.into())));
        is("张三", "Zhang", "San");
        is("单小明", "Shan", "Xiaoming");
        is("欧阳明", "Ouyang", "Ming");
        is("吕绿", "Lv", "Lv");
        assert_eq!(super::name("Wang Hao"), None);
    }
}
