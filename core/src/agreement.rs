//! Decides which words of a phrase in progress are settled.
//!
//! The phrase is transcribed again and again as it grows. A word is settled once
//! two passes in a row agree on it and on everything before it.

#[derive(Debug, Default)]
pub struct Agreement {
    previous: Vec<String>,
    stable: Vec<String>,
}

impl Agreement {
    /// Takes the latest transcript of the whole phrase and returns the settled
    /// words and the ones that may still change.
    pub fn update(&mut self, text: &str) -> (String, String) {
        let words: Vec<String> = text.split_whitespace().map(str::to_owned).collect();
        let agreed = words
            .iter()
            .zip(&self.previous)
            .take_while(|(a, b)| normalize(a) == normalize(b))
            .count();
        if agreed > self.stable.len() {
            self.stable
                .extend_from_slice(&words[self.stable.len()..agreed]);
        }
        let tentative = words.get(self.stable.len()..).unwrap_or_default().join(" ");
        self.previous = words;
        (self.stable.join(" "), tentative)
    }

    /// The words that two passes agreed on.
    pub fn settled(&self) -> String {
        self.stable.join(" ")
    }

    /// The best text so far, for when the final pass fails.
    pub fn latest(&self) -> String {
        let rest = self.previous.get(self.stable.len()..).unwrap_or_default();
        [&self.stable, rest].concat().join(" ")
    }
}

/// Punctuation and capitals shift as more context arrives, so they don't count.
fn normalize(word: &str) -> String {
    word.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pair(stable: &str, tentative: &str) -> (String, String) {
        (stable.into(), tentative.into())
    }

    #[test]
    fn settles_words_that_two_passes_agree_on() {
        let mut a = Agreement::default();
        assert_eq!(a.update("Добрий."), pair("", "Добрий."));
        assert_eq!(a.update("Добрий день ко"), pair("Добрий", "день ко"));
        assert_eq!(
            a.update("Добрий день, колеги"),
            pair("Добрий день,", "колеги")
        );
    }

    #[test]
    fn settled_words_never_change() {
        let mut a = Agreement::default();
        a.update("one two");
        a.update("one two");
        assert_eq!(a.update("won"), pair("one two", ""));
        assert_eq!(a.update("won two three"), pair("one two", "three"));
        assert_eq!(a.latest(), "one two three");
    }
}
