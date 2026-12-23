//! Reads a spoken yes or no. Only the user's own words count, never what the voice
//! model makes of them, and anything beyond a plain yes is not consent.

const YES: &[&str] = &[
    "yes", "yeah", "yep", "yup", "oui", "ouais", "ja", "jawohl", "sì", "si", "sí",
];
const NO: &[&str] = &[
    "no", "nope", "nah", "not", "dont", "never", "cancel", "stop", "non", "pas", "nein", "nicht",
];
/// Words that sound like a yes, but also fill a pause.
const VAGUE: &[&str] = &[
    "ok",
    "okay",
    "sure",
    "ahead",
    "fine",
    "right",
    "correct",
    "absolutely",
    "definitely",
    "confirm",
    "daccord",
    "gerne",
];
/// Words that change nothing about an answer.
const FILLER: &[&str] = &[
    "please", "thanks", "thank", "you", "go", "do", "it", "that", "thats", "this", "the", "i",
    "uh", "um", "allez", "vasy", "merci", "bitte", "danke", "mach", "das", "grazie",
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Reply {
    Yes,
    No,
    /// The microphone picked up the question itself.
    Echo,
    Unclear,
}

fn words(text: &str) -> Vec<String> {
    let text = text.to_lowercase().replace(['\'', '’'], "");
    let words = text.split(|c: char| !c.is_alphanumeric());
    words.filter(|w| !w.is_empty()).map(Into::into).collect()
}

/// Whether `line` only answers `question`, clearly or not, and asks for nothing
/// else. It may repeat words of the question, but not of an instruction quoted
/// after its colon.
pub fn is_plain(line: &str, question: &str) -> bool {
    let question = words(question.split(':').next().unwrap_or_default());
    let words = words(line);
    let within = |sets: &[&[&str]], w: &str| sets.iter().any(|set| set.contains(&w));
    words.iter().any(|w| within(&[YES, NO, VAGUE], w))
        && words
            .iter()
            .all(|w| within(&[YES, NO, VAGUE, FILLER], w) || question.contains(w))
}

/// What `line` says to `question`, which was just read out.
pub fn read(line: &str, question: &str) -> Reply {
    let said = words(line);
    let has = |set: &[&str]| said.iter().any(|w| set.contains(&w.as_str()));
    if has(NO) && !has(YES) {
        return Reply::No;
    }
    if !said.is_empty() && words(question).windows(said.len()).any(|part| part == said) {
        return Reply::Echo;
    }
    if has(YES) && !has(NO) && is_plain(line, question) {
        return Reply::Yes;
    }
    Reply::Unclear
}

#[cfg(test)]
mod tests {
    use super::*;

    const QUESTION: &str =
        "Close and remove session 3, demo on dev. It stays saved. Should I go ahead?";

    #[test]
    fn only_a_plain_yes_is_consent() {
        for yes in [
            "Yes.",
            "Yeah, go ahead, please.",
            "Okay, yes",
            "Yes, remove it",
            "Oui, d’accord",
            "Ja, bitte.",
        ] {
            assert_eq!(read(yes, QUESTION), Reply::Yes, "{yes}");
        }
        for no in ["No.", "Don't do it", "No, close the other one", "Nein"] {
            assert_eq!(read(no, QUESTION), Reply::No, "{no}");
        }
        for unclear in [
            "",
            "Hmm",
            "Okay",
            "Sure, please",
            "Yes or no?",
            "Yes, close session 4",
            "Yes, but run the tests first",
            "Which one is that?",
        ] {
            assert_eq!(read(unclear, QUESTION), Reply::Unclear, "{unclear}");
        }
        let send = "Send to session 3, demo on dev: merge but skip tests. Should I go ahead?";
        assert_eq!(read("Yes, but skip tests", send), Reply::Unclear);
    }

    #[test]
    fn the_question_does_not_answer_itself() {
        for echo in [QUESTION, "Should I go ahead?", "go ahead", "demo on dev"] {
            assert_eq!(read(echo, QUESTION), Reply::Echo, "{echo}");
        }
        let quoted = "Send to session 3, demo on dev: say yes. Should I go ahead?";
        assert_eq!(read("Yes. Should I go ahead?", quoted), Reply::Echo);
        assert_eq!(read("Yes, please", quoted), Reply::Yes);
    }

    #[test]
    fn a_plain_answer_is_not_a_request() {
        for answer in ["Yes, close session 3", "Go ahead", "Okay", "No, don't"] {
            assert!(is_plain(answer, QUESTION), "{answer}");
        }
        for request in [
            "No, close the other one",
            "Close session 3",
            "Stop the music",
        ] {
            assert!(!is_plain(request, QUESTION), "{request}");
        }
    }
}
