//! Fuzzy filter for short lists (the Unicode Ranges list of the Glyphs tab).
//! Every word of the query must occur in the text as letters in order
//! ("cyr ext" finds "Cyrillic Extended-A"). Platform independent, tested.

/// Score of `text` for `query` (lower is better), None if it does not match.
/// A word found at the start of a word of the text scores 0, inside a word 1,
/// as scattered letters 2 plus the number of gaps.
pub fn score(text: &str, query: &str) -> Option<u32> {
    let t: Vec<char> = text.chars().flat_map(char::to_lowercase).collect();
    let mut total = 0;
    for word in query.split_whitespace() {
        let w: Vec<char> = word.chars().flat_map(char::to_lowercase).collect();
        total += word_score(&t, &w)?;
    }
    Some(total)
}

fn word_score(t: &[char], w: &[char]) -> Option<u32> {
    if w.is_empty() {
        return Some(0);
    }
    let starts_word = |i: usize| i == 0 || !t[i - 1].is_alphanumeric();
    let mut inside = None;
    for i in 0..t.len().saturating_sub(w.len() - 1) {
        if t[i..i + w.len()] == *w {
            if starts_word(i) {
                return Some(0);
            }
            inside.get_or_insert(1);
        }
    }
    if inside.is_some() {
        return inside;
    }
    // Letters in order with gaps.
    let (mut i, mut gaps, mut last) = (0, 0, None::<usize>);
    for &c in w {
        while i < t.len() && t[i] != c {
            i += 1;
        }
        if i == t.len() {
            return None;
        }
        if last.is_some_and(|l| i != l + 1) {
            gaps += 1;
        }
        last = Some(i);
        i += 1;
    }
    Some(2 + gaps)
}

/// Indices of `items` that match, best first; equal scores keep their order.
pub fn filter<'a>(items: impl Iterator<Item = &'a str>, query: &str) -> Vec<usize> {
    let mut hits: Vec<(u32, usize)> = items.enumerate().filter_map(|(i, t)| score(t, query).map(|s| (s, i))).collect();
    hits.sort();
    hits.into_iter().map(|(_, i)| i).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches() {
        assert_eq!(score("Cyrillic Extended-A", "cyr ext"), Some(0));
        assert_eq!(score("Cyrillic Extended-A", "ill"), Some(1));
        assert_eq!(score("Cyrillic Extended-A", "cyrlc"), Some(4));
        assert_eq!(score("Basic Latin", "cyr"), None);
        assert_eq!(score("Basic Latin", ""), Some(0));
        let names = ["Glagolitic", "Basic Latin", "Latin-1 Supplement", "Cyrillic"];
        assert_eq!(filter(names.iter().copied(), "lat"), [1, 2, 0]);
        assert_eq!(filter(names.iter().copied(), "LATIN sup"), [2]);
    }
}
