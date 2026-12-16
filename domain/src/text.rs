//! Text as the user types it and as recipes name things: folding (case, accents, ligatures),
//! plurals, the words of a query, and the order of recipe names. Used by the search of the
//! server and by the conversion tables.

/// Words that say nothing about a recipe ("tarte aux pommes" is found by "tarte pommes",
/// "recette de crêpes" by "crêpes"). Not "the": "thé" folds to it.
const SMALL_WORDS: [&str; 24] = [
    "a", "au", "aux", "d", "de", "des", "du", "en", "et", "l", "la", "le", "les", "un", "une",
    "avec", "of", "and", "with", "an", "recette", "recettes", "recipe", "recipes",
];

/// Lowercase, without accents (also when stored as separate combining marks), ligatures spelled
/// out ("crème brûlée" → "creme brulee", "œuf" → "oeuf"), anything else than letters and
/// digits turned into spaces.
pub fn fold(text: &str) -> String {
    let mut folded = String::with_capacity(text.len());
    for c in text.chars().flat_map(char::to_lowercase) {
        match c {
            'à' | 'â' | 'ä' | 'á' | 'ã' | 'å' => folded.push('a'),
            'é' | 'è' | 'ê' | 'ë' => folded.push('e'),
            'î' | 'ï' | 'í' | 'ì' => folded.push('i'),
            'ô' | 'ö' | 'ó' | 'ò' | 'õ' => folded.push('o'),
            'ù' | 'û' | 'ü' | 'ú' => folded.push('u'),
            'ç' => folded.push('c'),
            'ñ' => folded.push('n'),
            'ÿ' => folded.push('y'),
            'œ' => folded.push_str("oe"),
            'æ' => folded.push_str("ae"),
            // Combining accents of decomposed text ("e" + U+0300): dropped
            '\u{0300}'..='\u{036F}' => {}
            c if c.is_alphanumeric() => folded.push(c),
            _ => folded.push(' '),
        }
    }
    folded
}

/// A folded word without its plural ending, applied to the query and to the recipes alike:
/// "pommes" → "pomme", "choux" → "chou", "gateaux" → "gateau", "tomatoes" → "tomato",
/// "cherries" → "cherry". Short words stay as they are ("riz", "noix" → "noi" on both sides).
pub fn singular(word: &str) -> String {
    if word.chars().count() <= 3 {
        return word.to_string();
    }
    if let Some(stem) = word.strip_suffix("ies") {
        return format!("{stem}y");
    }
    if let Some(stem) = word.strip_suffix("oes") {
        return format!("{stem}o");
    }
    if word.ends_with("ss") {
        return word.to_string();
    }
    word.strip_suffix('s')
        .or_else(|| word.strip_suffix('x'))
        .unwrap_or(word)
        .to_string()
}

/// The words of a query worth looking for: folded, singular, without small words and single
/// letters.
pub fn query_words(query: &str) -> Vec<String> {
    fold(query)
        .split_whitespace()
        .filter(|word| !SMALL_WORDS.contains(word) && word.chars().count() > 1)
        .map(singular)
        .collect()
}

/// The alphabetical order of recipe names, as a reader expects it: case and accents ignored
/// ("Éclair" between "Crumble" and "Flan"), numbers by value ("Tarte (2)" before "Tarte (10)"),
/// then the exact spelling.
pub fn compare_names(a: &str, b: &str) -> std::cmp::Ordering {
    let key = |name: &str| fold(name).split_whitespace().collect::<Vec<_>>().join(" ");
    natural_order(&key(a), &key(b)).then_with(|| a.cmp(b))
}

/// Compares two texts with their runs of digits by value.
fn natural_order(a: &str, b: &str) -> std::cmp::Ordering {
    let (mut a, mut b) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (a.peek().copied(), b.peek().copied()) {
            (None, None) => return std::cmp::Ordering::Equal,
            (None, Some(_)) => return std::cmp::Ordering::Less,
            (Some(_), None) => return std::cmp::Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let number = |chars: &mut std::iter::Peekable<std::str::Chars<'_>>| {
                    let mut digits = String::new();
                    while let Some(digit) = chars.next_if(char::is_ascii_digit) {
                        digits.push(digit);
                    }
                    digits.trim_start_matches('0').to_string()
                };
                let (x, y) = (number(&mut a), number(&mut b));
                let order = x.len().cmp(&y.len()).then_with(|| x.cmp(&y));
                if order != std::cmp::Ordering::Equal {
                    return order;
                }
            }
            (Some(x), Some(y)) => {
                if x != y {
                    return x.cmp(&y);
                }
                a.next();
                b.next();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folding_drops_case_accents_and_ligatures() {
        assert_eq!(fold("Crème Brûlée"), "creme brulee");
        assert_eq!(fold("Œufs, sucre & farine"), "oeufs  sucre   farine");
        assert_eq!(
            fold("Cre\u{0300}me"),
            "creme",
            "decomposed accents fold too"
        );
    }

    #[test]
    fn plurals_and_small_words() {
        for (plural, one) in [
            ("pommes", "pomme"),
            ("choux", "chou"),
            ("tomatoes", "tomato"),
            ("cherries", "cherry"),
            ("riz", "riz"),
            ("mass", "mass"),
        ] {
            assert_eq!(singular(plural), one, "{plural:?}");
        }
        assert_eq!(query_words("Tarte aux Pommes"), ["tarte", "pomme"]);
        assert_eq!(query_words("recette de crêpes"), ["crepe"]);
    }

    #[test]
    fn names_sort_like_a_reader_expects() {
        let mut names = vec![
            "Zébu",
            "tarte (10)",
            "Tarte (2)",
            "Tarte",
            "Éclair",
            "crêpes",
            "Crumble",
            "abricots",
            "Flan",
        ];
        names.sort_by(|a, b| compare_names(a, b));
        assert_eq!(
            names,
            [
                "abricots",
                "crêpes",
                "Crumble",
                "Éclair",
                "Flan",
                "Tarte",
                "Tarte (2)",
                "tarte (10)",
                "Zébu"
            ]
        );
        assert_eq!(
            compare_names("tarte", "Tarte"),
            "tarte".cmp("Tarte"),
            "then the spelling"
        );
    }
}
