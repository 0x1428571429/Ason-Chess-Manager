//! Latin spellings of Chinese names, for reports that take Latin letters only.
//! `pinyin.txt` has one line per syllable: the syllable and the characters read
//! that way (the first reading of each, from the Unicode Han-Latin transform;
//! ü is written yu, as in passports).

use std::collections::HashMap;
use std::sync::OnceLock;

/// Surnames read differently from the character's usual reading.
const SURNAMES: [(char, &str); 12] = [
    ('曾', "zeng"), ('单', "shan"), ('仇', "qiu"), ('解', "xie"), ('区', "ou"), ('查', "zha"),
    ('朴', "piao"), ('翟', "zhai"), ('华', "hua"), ('任', "ren"), ('盖', "gai"), ('缪', "miao"),
];

const COMPOUND: [(&str, &str); 14] = [
    ("欧阳", "ouyang"), ("上官", "shangguan"), ("司马", "sima"), ("诸葛", "zhuge"), ("东方", "dongfang"),
    ("皇甫", "huangfu"), ("尉迟", "yuchi"), ("公孙", "gongsun"), ("慕容", "murong"), ("长孙", "zhangsun"),
    ("宇文", "yuwen"), ("司徒", "situ"), ("夏侯", "xiahou"), ("令狐", "linghu"),
];

fn table() -> &'static HashMap<char, &'static str> {
    static TABLE: OnceLock<HashMap<char, &'static str>> = OnceLock::new();
    TABLE.get_or_init(|| {
        include_str!("pinyin.txt")
            .lines()
            .filter_map(|line| line.split_once(' '))
            .flat_map(|(syllable, characters)| characters.chars().map(move |c| (c, syllable)))
            .collect()
    })
}

fn capitalised(word: &str) -> String {
    let mut chars = word.chars();
    chars.next().map(|c| c.to_ascii_uppercase().to_string() + chars.as_str()).unwrap_or_default()
}

/// Characters that are read two ways in given names, the usual reading first.
const TWO_WAYS: [(char, [&str; 2]); 16] = [
    ('乐', ["le", "yue"]), ('朝', ["chao", "zhao"]), ('长', ["chang", "zhang"]), ('重', ["zhong", "chong"]),
    ('行', ["xing", "hang"]), ('茜', ["qian", "xi"]), ('莘', ["shen", "xin"]), ('柏', ["bai", "bo"]),
    ('覃', ["tan", "qin"]), ('还', ["hai", "huan"]), ('藏', ["cang", "zang"]), ('调', ["diao", "tiao"]),
    ('传', ["chuan", "zhuan"]), ('参', ["can", "shen"]), ('车', ["che", "ju"]), ('弹', ["dan", "tan"]),
];

/// "Zhang, Weiming" for 张伟明; `None` when the name is not all Chinese.
pub fn latin_name(name: &str) -> Option<String> {
    spell(name, &[])
}

fn letters(name: &str) -> Vec<char> {
    name.chars().filter(|c| !c.is_whitespace() && !"·・•".contains(*c)).collect()
}

/// How many characters the surname takes.
fn surname_length(name: &[char]) -> usize {
    let start: String = name.iter().take(2).collect();
    if name.len() > 2 && COMPOUND.iter().any(|(c, _)| *c == start) { 2 } else { 1 }
}

/// The characters of the surname, two for the compound ones.
pub(crate) fn surname(name: &str) -> String {
    let name = letters(name);
    name.iter().take(surname_length(&name).min(name.len())).collect()
}

/// `latin_name`, with the given-name characters in `picked` read as said.
pub(crate) fn spell(name: &str, picked: &[(char, &str)]) -> Option<String> {
    let name = letters(name);
    let first = *name.first()?;
    let split = surname_length(&name);
    let surname = if split == 2 {
        let start: String = name[..2].iter().collect();
        COMPOUND.iter().find(|(c, _)| *c == start)?.1.to_owned()
    } else {
        SURNAMES.iter().find(|(c, _)| *c == first).map(|(_, s)| *s).or_else(|| table().get(&first).copied())?.to_owned()
    };
    let read = |c: &char| {
        let chosen = picked.iter().find(|(p, _)| p == c).map(|(_, r)| *r);
        chosen.or_else(|| TWO_WAYS.iter().find(|(w, _)| w == c).map(|(_, r)| r[0])).or_else(|| table().get(c).copied())
    };
    let given = name[split..].iter().map(read).collect::<Option<String>>()?;
    Some(if given.is_empty() { capitalised(&surname) } else { format!("{}, {}", capitalised(&surname), capitalised(&given)) })
}

/// The given-name characters that can be read two ways, once each.
pub(crate) fn readings(name: &str) -> Vec<(char, Vec<String>)> {
    let name = letters(name);
    let mut found: Vec<(char, Vec<String>)> = Vec::new();
    for c in name.iter().skip(surname_length(&name)) {
        if let Some((_, two)) = TWO_WAYS.iter().find(|(w, _)| w == c) {
            if !found.iter().any(|(f, _)| f == c) {
                found.push((*c, two.map(str::to_owned).to_vec()));
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::latin_name;

    #[test]
    fn chinese_names_are_spelt_surname_first() {
        for (name, latin) in [
            ("张伟明", "Zhang, Weiming"), ("曾小鱼", "Zeng, Xiaoyu"), ("欧阳修远", "Ouyang, Xiuyuan"),
            ("吕略", "Lyu, Lue"), ("罗 女", "Luo, Nyu"),
        ] {
            assert_eq!(latin_name(name).as_deref(), Some(latin), "{name}");
        }
        assert_eq!(latin_name("Zhang, Wei"), None);
        assert_eq!(latin_name("Иванов"), None);
    }
}
