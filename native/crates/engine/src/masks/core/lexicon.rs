//! Ordinary words a fuzzy variant may not be (plan
//! docs/plaene/2026-11-29-namen-sperre-mcp D8, K2): a variant that matches
//! only through the tolerance and is a keyword of a common programming
//! language or a frequent German or English word is no variant, unless a
//! user entered exactly that word as a value. Such a word at a fixed place
//! (`protected override void Dispose`) tells the agent the variant and so
//! the shape of the value.
//!
//! Size: the keyword list holds the reserved words of C, C++, C#, Java,
//! JavaScript/TypeScript, Python, Rust, Go, PowerShell and the POSIX shell
//! with Bash (about 400 words). The two word lists hold about 750 English
//! and 700 German words: the function words (articles, pronouns,
//! prepositions, conjunctions, auxiliaries) and the most frequent nouns,
//! verbs, adjectives and adverbs with their common forms. They stay at the
//! head of the frequency list on purpose: those words follow from grammar
//! and context, which is the inference K2 describes; every further word
//! would also exempt a real misspelling of a value that happens to be that
//! word, which a full dictionary (100 000 words and more) would do for
//! almost every short value. Built in as text (`include_str!`), no
//! dependency.
use std::collections::HashSet;
use std::sync::OnceLock;

use super::fold::fold_pattern;

const KEYWORDS: &str = include_str!("lexicon/keywords.txt");
const WORDS_EN: &str = include_str!("lexicon/words_en.txt");
const WORDS_DE: &str = include_str!("lexicon/words_de.txt");

/// The folded words of the three lists.
fn words() -> &'static HashSet<String> {
    static WORDS: OnceLock<HashSet<String>> = OnceLock::new();
    WORDS.get_or_init(|| {
        let mut words = HashSet::new();
        for list in [KEYWORDS, WORDS_EN, WORDS_DE] {
            for line in list.lines() {
                let line = line.split('#').next().unwrap_or_default();
                for word in line.split_whitespace() {
                    let folded: String = fold_pattern(word).into_iter().collect();
                    if !folded.is_empty() {
                        words.insert(folded);
                    }
                }
            }
        }
        words
    })
}

/// Whether the folded word `folded` is a keyword or a frequent word.
pub(crate) fn is_common(folded: &str) -> bool {
    words().contains(folded)
}

#[cfg(test)]
mod tests {
    use super::is_common;

    #[test]
    fn masks_placeholder_task_lexicon_knows_keywords_and_frequent_words() {
        for word in [
            "protected",
            "override",
            "void",
            "fn",
            "elif",
            "func",
            "foreach",
            "esac",
            "the",
            "people",
            "und",
            "haus",
            "strasse",
            "muessen",
        ] {
            assert!(is_common(word), "{word}");
        }
        for word in ["mustermann", "schweinsbraten", "weinbraten", "torem"] {
            assert!(!is_common(word), "{word}");
        }
    }
}
