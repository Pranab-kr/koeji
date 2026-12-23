//! Deterministic post-formatting for spoken enumerations after LLM cleanup.

const ORDINALS: [&[&str]; 10] = [
    &["first", "firstly", "1st"],
    &["second", "secondly", "2nd"],
    &["third", "thirdly", "3rd"],
    &["fourth", "fourthly", "4th"],
    &["fifth", "5th"],
    &["sixth", "6th"],
    &["seventh", "7th"],
    &["eighth", "8th"],
    &["ninth", "9th"],
    &["tenth", "10th"],
];

const CARDINALS: [&[&str]; 10] = [
    &["one", "1"],
    &["two", "2"],
    &["three", "3"],
    &["four", "4"],
    &["five", "5"],
    &["six", "6"],
    &["seven", "7"],
    &["eight", "8"],
    &["nine", "9"],
    &["ten", "10"],
];

const ITEM_NOUNS: [&str; 5] = ["one", "thing", "point", "step", "item"];
const LABEL_WORDS: [&str; 4] = ["step", "number", "point", "item"];
const EXCLUDED_PREV: [&str; 12] = [
    "the", "a", "an", "my", "our", "your", "his", "her", "their", "in", "on", "at",
];
const EXCLUDED_NEXT: [&str; 16] = [
    "of", "place", "time", "day", "week", "month", "year", "floor", "grade", "class", "half",
    "quarter", "round", "version", "chance", "draft",
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Family {
    Ordinal,
    Labeled,
}

struct Token {
    start: usize,
    end: usize,
    lower: String,
}

struct Marker {
    cut: usize,
    body_start: usize,
}

fn tokenize(text: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut start = None;
    for (i, ch) in text.char_indices() {
        if ch.is_alphanumeric() {
            start.get_or_insert(i);
        } else if let Some(s) = start.take() {
            tokens.push(Token {
                start: s,
                end: i,
                lower: text[s..i].to_ascii_lowercase(),
            });
        }
    }
    if let Some(s) = start {
        tokens.push(Token {
            start: s,
            end: text.len(),
            lower: text[s..].to_ascii_lowercase(),
        });
    }
    tokens
}

fn has_punct(gap: &str) -> bool {
    gap.chars()
        .any(|c| matches!(c, '.' | '!' | '?' | ':' | ';' | ',' | '-' | '—' | '\n'))
}

fn end_with_terminal(text: &str, pos: usize) -> usize {
    match text[pos..].chars().next() {
        Some(ch @ ('.' | '!' | '?' | ':')) => pos + ch.len_utf8(),
        _ => pos,
    }
}

fn is_clause_start(text: &str, tokens: &[Token], idx: usize) -> (bool, usize) {
    if idx == 0 {
        return (true, 0);
    }
    let gap = &text[tokens[idx - 1].end..tokens[idx].start];
    if has_punct(gap) {
        return (true, end_with_terminal(text, tokens[idx - 1].end));
    }
    let prev = tokens[idx - 1].lower.as_str();
    if matches!(prev, "and" | "then" | "like") {
        let cut = if idx >= 2 {
            end_with_terminal(text, tokens[idx - 2].end)
        } else {
            0
        };
        return (true, cut);
    }
    (false, tokens[idx - 1].end)
}

fn consume_connector(text: &str, tokens: &[Token], idx: usize, cut: usize) -> usize {
    if idx > 0 && matches!(tokens[idx - 1].lower.as_str(), "and" | "then" | "like") {
        let gap = &text[tokens[idx - 1].end..tokens[idx].start];
        if !gap.contains('.') && !gap.contains('!') && !gap.contains('?') {
            return if idx >= 2 {
                end_with_terminal(text, tokens[idx - 2].end)
            } else {
                0
            };
        }
    }
    cut
}

fn match_marker(
    text: &str,
    tokens: &[Token],
    idx: usize,
    rank: usize,
    family: Family,
) -> Option<(Marker, usize)> {
    match family {
        Family::Labeled => {
            if idx + 1 >= tokens.len() || !LABEL_WORDS.contains(&tokens[idx].lower.as_str()) {
                return None;
            }
            if !CARDINALS[rank].contains(&tokens[idx + 1].lower.as_str()) {
                return None;
            }
            if has_punct(&text[tokens[idx].end..tokens[idx + 1].start]) {
                return None;
            }
            let (at_clause, raw_cut) = is_clause_start(text, tokens, idx);
            if !at_clause && rank > 0 {
                return None;
            }
            let cut = consume_connector(text, tokens, idx, raw_cut);
            let mut last = idx + 1;
            if last + 1 < tokens.len()
                && tokens[last + 1].lower == "is"
                && !has_punct(&text[tokens[last].end..tokens[last + 1].start])
            {
                last += 1;
            }
            let body_start = advance_past_delim(text, tokens[last].end);
            Some((Marker { cut, body_start }, last + 1))
        }
        Family::Ordinal => {
            if !ORDINALS[rank].contains(&tokens[idx].lower.as_str()) {
                return None;
            }
            let word = tokens[idx].lower.as_str();
            let is_adverb = word.ends_with("ly");
            let mut last = idx;
            let mut has_item_noun = false;
            if last + 1 < tokens.len()
                && !has_punct(&text[tokens[last].end..tokens[last + 1].start])
            {
                let next = tokens[last + 1].lower.as_str();
                if EXCLUDED_NEXT.contains(&next) {
                    return None;
                }
                if ITEM_NOUNS.contains(&next) {
                    has_item_noun = true;
                    last += 1;
                }
            }
            let mut has_is = false;
            if last + 1 < tokens.len()
                && tokens[last + 1].lower == "is"
                && !has_punct(&text[tokens[last].end..tokens[last + 1].start])
            {
                has_is = true;
                last += 1;
            }
            let after = &text[tokens[last].end..];
            let followed_by_delim = after.starts_with(':')
                || after.starts_with(',')
                || after.starts_with(" - ")
                || after.starts_with(" — ");

            // Reject phrases like "the first day", "a second chance", "in my third year".
            let (at_clause, raw_cut) = is_clause_start(text, tokens, idx);
            if idx > 0 {
                let prev = tokens[idx - 1].lower.as_str();
                let gap = &text[tokens[idx - 1].end..tokens[idx].start];
                if !has_punct(gap)
                    && EXCLUDED_PREV.contains(&prev)
                    && !(prev == "the" && has_item_noun)
                {
                    return None;
                }
            }
            let explicit = is_adverb || has_item_noun || has_is || followed_by_delim;
            if !explicit && !at_clause {
                return None;
            }
            let mut cut = if idx > 0
                && tokens[idx - 1].lower == "the"
                && has_item_noun
                && !has_punct(&text[tokens[idx - 1].end..tokens[idx].start])
            {
                let prev_cut = if idx >= 2 { tokens[idx - 2].end } else { 0 };
                consume_connector(text, tokens, idx - 1, prev_cut)
            } else {
                consume_connector(text, tokens, idx, raw_cut)
            };
            if idx > 0 && !at_clause && cut > tokens[idx].start {
                cut = tokens[idx].start;
            }
            let body_start = advance_past_delim(text, tokens[last].end);
            Some((Marker { cut, body_start }, last + 1))
        }
    }
}

fn advance_past_delim(text: &str, mut pos: usize) -> usize {
    let rest = &text[pos..];
    for ch in rest.chars() {
        if ch.is_whitespace() || matches!(ch, ':' | ',' | '-' | '—' | ';') {
            pos += ch.len_utf8();
        } else {
            break;
        }
    }
    pos
}

fn find_sequence(text: &str, tokens: &[Token], family: Family) -> Option<Vec<Marker>> {
    for start_idx in 0..tokens.len() {
        let Some((first, mut next_idx)) = match_marker(text, tokens, start_idx, 0, family) else {
            continue;
        };
        let mut markers = vec![first];
        let mut rank = 1;
        while rank < 10 && next_idx < tokens.len() {
            let mut found = None;
            for j in next_idx..tokens.len() {
                if let Some((m, after)) = match_marker(text, tokens, j, rank, family) {
                    found = Some((m, after));
                    break;
                }
            }
            let Some((m, after)) = found else {
                break;
            };
            markers.push(m);
            next_idx = after;
            rank += 1;
        }
        if markers.len() >= 2 {
            return Some(markers);
        }
    }
    None
}

fn capitalize_first(s: &str) -> String {
    if s.starts_with("[[KOEJI_") {
        return s.to_owned();
    }
    let mut chars = s.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    let mut out = String::with_capacity(s.len());
    for ch in first.to_uppercase() {
        out.push(ch);
    }
    out.push_str(chars.as_str());
    out
}

fn clean_item(raw: &str) -> Option<String> {
    let mut s = raw
        .trim()
        .trim_start_matches([',', ':', ';', '-', '—'])
        .trim();
    s = s.trim_end_matches([',', ';', ':', '-', '—']).trim();
    if s.is_empty() {
        return None;
    }
    let mut out = capitalize_first(s);
    if !out.ends_with(['.', '?', '!']) && !out.ends_with("]]") {
        out.push('.');
    }
    Some(out)
}

fn clean_intro(raw: &str) -> String {
    let s = raw.trim().trim_end_matches([',', ';', '-', '—']).trim();
    if s.is_empty() {
        return String::new();
    }
    if s.ends_with(['.', '?', '!', ':']) {
        s.to_owned()
    } else {
        format!("{s}:")
    }
}

/// Converts inline spoken enumerations ("first one is ..., second one is ..., third one is ...")
/// into a numbered list while leaving plain prose and already-formatted lists untouched.
pub fn structure_lists(text: &str) -> String {
    if text.lines().any(|line| {
        let trimmed = line.trim_start();
        trimmed.starts_with("1. ") || trimmed.starts_with("- ") || trimmed.starts_with("* ")
    }) {
        return text.to_owned();
    }
    let tokens = tokenize(text);
    let markers = find_sequence(text, &tokens, Family::Ordinal)
        .or_else(|| find_sequence(text, &tokens, Family::Labeled));
    let Some(markers) = markers else {
        return text.to_owned();
    };

    let mut items = Vec::with_capacity(markers.len());
    for i in 0..markers.len() {
        let start = markers[i].body_start;
        let end = markers
            .get(i + 1)
            .map_or(text.len(), |next| next.cut.max(start));
        if start >= end {
            return text.to_owned();
        }
        let Some(item) = clean_item(&text[start..end]) else {
            return text.to_owned();
        };
        items.push(format!("{}. {item}", i + 1));
    }

    let intro = clean_intro(&text[..markers[0].cut]);
    if intro.is_empty() {
        items.join("\n")
    } else {
        format!("{intro}\n\n{}", items.join("\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::structure_lists;

    #[test]
    fn formats_spoken_ordinal_lists() {
        let input = "Hello, this is me, Richard, currently testing my new application for speech to voice transcription. Tomorrow, I'm gonna do some work. First one is doing some DSA, second one is eating much water, and third one is playing some games.";
        assert_eq!(
            structure_lists(input),
            "Hello, this is me, Richard, currently testing my new application for speech to voice transcription. Tomorrow, I'm gonna do some work.\n\n1. Doing some DSA.\n2. Eating much water.\n3. Playing some games."
        );

        let remote = "Hello, this is me, Richard. Tomorrow I'm gonna do some work. First one is doing DSN, and second one is playing some game, and third one is drinking much water.";
        assert_eq!(
            structure_lists(remote),
            "Hello, this is me, Richard. Tomorrow I'm gonna do some work.\n\n1. Doing DSN.\n2. Playing some game.\n3. Drinking much water."
        );

        let schedule = "Hey, I want you to plan my next day schedule. First is doing some DS stuff, second is policing my new speech to voice transcription application, and third is getting more sleep.";
        assert_eq!(
            structure_lists(schedule),
            "Hey, I want you to plan my next day schedule.\n\n1. Doing some DS stuff.\n2. Policing my new speech to voice transcription application.\n3. Getting more sleep."
        );

        let two_items =
            "Hey team, we need to do two things first: finish the tests, second, update the docs.";
        assert_eq!(
            structure_lists(two_items),
            "Hey team, we need to do two things:\n\n1. Finish the tests.\n2. Update the docs."
        );

        let steps = "How to run it. Step one, open Notepad. Step two, press the shortcut. Step three, speak.";
        assert_eq!(
            structure_lists(steps),
            "How to run it.\n\n1. Open Notepad.\n2. Press the shortcut.\n3. Speak."
        );
    }

    #[test]
    fn preserves_plain_prose_idioms_existing_lists_and_snippets() {
        for unchanged in [
            "Hey, my name is Richard. Currently using Windows and testing my new application for speech to voice transcription.",
            "First of all, I want to thank everyone for coming today.",
            "We met on the first of May and the second of June.",
            "He won first place and she won second place.",
            "Wait a second, let me check my notes.",
            "Can you grab milk, eggs and bread on the way home?",
            "Hey, I want you to plan my next day schedule.\n\n1. Doing some DS stuff.\n2. Getting more sleep.",
        ] {
            assert_eq!(structure_lists(unchanged), unchanged);
        }

        let with_snippet = "Hey team, first finish the tests, second update the docs [[KOEJI_0]]";
        assert_eq!(
            structure_lists(with_snippet),
            "Hey team:\n\n1. Finish the tests.\n2. Update the docs [[KOEJI_0]]"
        );
    }
}
