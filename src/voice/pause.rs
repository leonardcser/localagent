//! Recognizes a request for time, such as "let me think", from the user's own words.

/// Words that ask for time, in English, French, German, Italian and Spanish.
const PAUSE: &[&str] = &[
    "wait",
    "hold",
    "hang",
    "think",
    "listen",
    "moment",
    "second",
    "sec",
    "minute",
    "attends",
    "attendez",
    "réfléchir",
    "écoute",
    "instant",
    "seconde",
    "warte",
    "nachdenken",
    "überlegen",
    "sekunde",
    "aspetta",
    "pensare",
    "ascolta",
    "momento",
    "attimo",
    "espera",
    "pensar",
    "escucha",
    "segundo",
];
/// Words around them that ask for nothing else.
const FILLER: &[&str] = &[
    "a", "about", "actually", "for", "give", "i", "it", "just", "let", "me", "need", "no", "ok",
    "okay", "on", "one", "please", "so", "this", "to", "uh", "um", "well", "yeah", "laisse", "moi",
    "un", "une", "bitte", "eine", "einen", "kurz", "lass", "mal", "mich", "fammi", "solo",
    "déjame",
];

/// Whether `line` only asks for time. "Wait, add milk" is a request.
pub fn asks_for_time(line: &str) -> bool {
    let line = line.to_lowercase();
    let words = || {
        line.split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
    };
    words().any(|w| PAUSE.contains(&w))
        && words().all(|w| PAUSE.contains(&w) || FILLER.contains(&w))
}

#[cfg(test)]
mod tests {
    use super::asks_for_time;

    #[test]
    fn only_a_plain_request_for_time_pauses() {
        for pause in [
            "Wait.",
            "Uh, let me think about it for a moment.",
            "Okay, just listen",
            "Hold on",
            "Laisse-moi réfléchir",
            "Warte mal kurz",
        ] {
            assert!(asks_for_time(pause), "{pause}");
        }
        for request in [
            "",
            "Okay",
            "Wait, add milk",
            "Remind me in a minute",
            "The second one",
        ] {
            assert!(!asks_for_time(request), "{request}");
        }
    }
}
