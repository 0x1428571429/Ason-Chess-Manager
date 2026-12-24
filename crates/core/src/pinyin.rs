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

/// "Zhang, Weiming" for 张伟明; `None` when the name is not all Chinese.
pub fn latin_name(name: &str) -> Option<String> {
    let name: Vec<char> = name.chars().filter(|c| !c.is_whitespace() && !"·・•".contains(*c)).collect();
    let first = *name.first()?;
    let start: String = name.iter().take(2).collect();
    let (surname, rest) = match COMPOUND.iter().find(|(c, _)| *c == start) {
        Some((_, latin)) if name.len() > 2 => ((*latin).to_owned(), &name[2..]),
        _ => {
            let latin = SURNAMES.iter().find(|(c, _)| *c == first).map(|(_, s)| *s).or_else(|| table().get(&first).copied())?;
            (latin.to_owned(), &name[1..])
        }
    };
    let given = rest.iter().map(|c| table().get(c).copied()).collect::<Option<String>>()?;
    Some(if given.is_empty() { capitalised(&surname) } else { format!("{}, {}", capitalised(&surname), capitalised(&given)) })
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
