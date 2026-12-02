//! Stable identifiers: pattern and song ids are slugs of
//! their names, made unique within a library, and never rewritten afterwards.

use std::collections::HashSet;

/// Maximum slug length.
const MAX_SLUG_LEN: usize = 48;

/// Lowercase alphanumerics and single dashes, no dash at either end, at most 48
/// characters. Accented Latin letters lose their accent (`Ébauche` → `ebauche`);
/// any other character separates words. `""` when nothing is sluggable.
///
/// The fold is Unicode's canonical decomposition with the combining accents
/// (U+0300–U+036F) left out, lowercased, as a table: see `fold_char`.
pub fn slugify(value: &str) -> String {
    let mut slug = String::new();
    let mut pending_dash = false;
    for c in value.chars() {
        match fold_char(c) {
            Fold::Drop => {}
            Fold::Keep(ascii) => {
                if pending_dash && !slug.is_empty() {
                    slug.push('-');
                }
                pending_dash = false;
                slug.push(ascii);
            }
            Fold::Separator => pending_dash = true,
        }
    }
    slug.truncate(MAX_SLUG_LEN);
    // The cut can fall just after a dash.
    if slug.ends_with('-') {
        slug.pop();
    }
    slug
}

/// `candidate`, or the first free `candidate-2`, `candidate-3`…; the result is
/// added to `taken`. An empty candidate becomes `fallback` (`pattern`, `song`).
pub fn unique_id(candidate: &str, fallback: &str, taken: &mut HashSet<String>) -> String {
    let base = if candidate.is_empty() { fallback } else { candidate };
    let id = if taken.contains(base) {
        (2..).map(|n| format!("{base}-{n}")).find(|id| !taken.contains(id)).unwrap_or_default()
    } else {
        base.to_owned()
    };
    taken.insert(id.clone());
    id
}

enum Fold {
    /// A combining accent (U+0300–U+036F): removed without a trace.
    Drop,
    /// Lowercase ASCII letter or digit.
    Keep(char),
    /// Anything else: a word boundary.
    Separator,
}

fn fold_char(c: char) -> Fold {
    if c.is_ascii_alphanumeric() {
        return Fold::Keep(c.to_ascii_lowercase());
    }
    let code = u32::from(c);
    if (0x300..=0x36F).contains(&code) {
        return Fold::Drop;
    }
    let base = FOLD_RANGES.iter().find_map(|&(start, letters)| {
        let offset = code.checked_sub(start)? as usize;
        letters.as_bytes().get(offset).copied()
    });
    match base {
        Some(b) if b != b'.' => Fold::Keep(char::from(b)),
        _ => Fold::Separator,
    }
}

/// Base letter of every precomposed character whose canonical decomposition is
/// one ASCII letter plus U+0300–U+036F accents (`.` = none), by code point from
/// the range start. Generated from the Unicode 15.1 data (Node 22's version):
/// 490 characters, all in these ranges.
const FOLD_RANGES: [(u32, &str); 3] = [
    (
        0x00C0,
        concat!(
            "aaaaaa.ceeeeiiii.nooooo..uuuuy..aaaaaa.ceeeeiiii.nooooo..uuuuy.y", // U+00C0
            "aaaaaaccccccccdd..eeeeeeeeeegggggggghh..iiiiiiiii...jjkk.llllll.", // U+0100
            "...nnnnnn...oooooo..rrrrrrsssssssstttt..uuuuuuuuuuuuwwyyyzzzzzz.", // U+0140
            "................................oo.............uu...............", // U+0180
            ".............aaiioouuuuuuuuuu.aaaa....ggkkoooo..j...gg..nnaa....", // U+01C0
            "aaaaeeeeiiiioooorrrruuuusstt..hh......aaeeooooooooyy............", // U+0200
            "................",                                                 // U+0240
        ),
    ),
    (
        0x1E00,
        concat!(
            "aabbbbbbccddddddddddeeeeeeeeeeffgghhhhhhhhhhiiiikkkkkkllllllllmm", // U+1E00
            "mmmmnnnnnnnnoooooooopppprrrrrrrrssssssssssttttttttuuuuuuuuuuvvvv", // U+1E40
            "wwwwwwwwwwxxxxyyzzzzzzhtwy......aaaaaaaaaaaaaaaaaaaaaaaaeeeeeeee", // U+1E80
            "eeeeeeeeiiiioooooooooooooooooooooooouuuuuuuuuuuuuuyyyyyyyy......", // U+1EC0
        ),
    ),
    (0x212A, "ka"), // KELVIN SIGN, ANGSTROM SIGN
];

#[cfg(test)]
mod tests {
    use super::*;

    /// Names and their slugs: ASCII, every accented Latin letter folded,
    /// letters with no ASCII form, combining accents, look-alike signs, other
    /// scripts and emoji, separators only, the 48-character cut.
    const SLUGS: [(&str, &str); 19] = [
        ("Rock 8a", "rock-8a"),
        ("  Bossa Nova  ", "bossa-nova"),
        ("Ébauche n°1", "ebauche-n-1"),
        ("Ça déménage à Noël", "ca-demenage-a-noel"),
        ("ÀÁÂÃÄÅàáâãäåÇçÈÉÊËèéêëÌÍÎÏìíîïÑñÒÓÔÕÖòóôõöÙÚÛÜùúûüÝýÿ", "aaaaaaaaaaaacceeeeeeeeiiiiiiiinnoooooooooouuuuuu"),
        (
            "ĀāĂăĄąĆćĈĉĊċČčĎďĒēĔĕĖėĘęĚěĜĝĞğĠġĢģĤĥĨĩĪīĬĭĮįİĴĵĶķĹĺĻļĽľŃńŅņŇňŌōŎŏŐőŔŕŖŗŘřŚśŜŝŞşŠšŢţŤťŨũŪūŬŭŮůŰűŲųŴŵŶŷŸŹźŻżŽž",
            "aaaaaaccccccccddeeeeeeeeeegggggggghhiiiiiiiiijjk",
        ),
        ("Ǎǎǐǒǔǖǘǚǜǧǩǫǭǰǵǹȁȃȅȇȉȋȍȏȑȓȕȗșțȟȧȩȫȭȯȱȳ", "aaiouuuuugkoojgnaaeeiioorruusthaeooooy"),
        (
            "ḀḁḂḃḄḅḆḇẠạẢảẤấẦầẪẫẬậẮắẰằẲẳẴẵẶặẸẹẺẻẼẽẾếỀềỂểỄễỆệỈỉỊịỌọỎỏỐốỒồỔổỖỗỘộỚớỜờỞởỠỡỢợỤụỦủỨứỪừỬửỮữỰựỲỳỴỵỶỷỸỹ",
            "aabbbbbbaaaaaaaaaaaaaaaaaaaaaaeeeeeeeeeeeeeeeeii",
        ),
        ("Straße Œuvre Æsir Øresund Łódź Đà Nẵng ıi", "stra-e-uvre-sir-resund-odz-a-nang-i"),
        ("e\u{0301}te\u{0300} combining", "ete-combining"),
        ("Kelvin \u{212A} Ångström \u{212B}", "kelvin-k-angstrom-a"),
        ("Ωmega Δelta 漢字 🥁 drums", "mega-elta-drums"),
        ("***", ""),
        ("", ""),
        ("---a---b---", "a-b"),
        (
            "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx",
            "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx",
        ),
        (
            "ÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉÉ",
            "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee",
        ),
        ("TR-808 / TR-909 (2026)", "tr-808-tr-909-2026"),
        ("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa b", "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"),
    ];

    #[test]
    fn slugify_folds_accents_and_separates_words() {
        for (name, slug) in SLUGS {
            assert_eq!(slugify(name), slug, "slugify({name:?})");
        }
    }

    #[test]
    fn fold_table_covers_490_characters() {
        let count: usize = FOLD_RANGES.iter().map(|(_, letters)| letters.bytes().filter(|&b| b != b'.').count()).sum();
        assert_eq!(count, 490);
    }

    #[test]
    fn unique_id_appends_the_first_free_suffix() {
        let mut taken = HashSet::new();
        assert_eq!(unique_id("rock", "pattern", &mut taken), "rock");
        assert_eq!(unique_id("rock", "pattern", &mut taken), "rock-2");
        assert_eq!(unique_id("rock", "pattern", &mut taken), "rock-3");
        assert_eq!(unique_id("", "pattern", &mut taken), "pattern");
        assert_eq!(unique_id("", "pattern", &mut taken), "pattern-2");
        assert_eq!(unique_id("", "song", &mut taken), "song");
    }
}
