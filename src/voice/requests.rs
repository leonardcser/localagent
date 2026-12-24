//! Work delegated during a call, and the one spoken line each result gets.
//!
//! Requests run in the background, in order. The engine speaks a result exactly
//! as written, so results go to it one at a time, between turns.
use super::{
    consent::{self, Reply},
    pause,
};
use crate::{coding::Spoken, text};
use serde::Serialize;
use serde_json::{Value as V, json};
use smelt_sdk::CancellationToken;
use std::{
    collections::{BTreeSet, VecDeque},
    time::{Duration, Instant},
};

/// Longest line the engine accepts for speech, in characters. It hangs up on a
/// longer or empty one.
const SPOKEN: usize = 600;
/// Result text the voice model can use for follow-up questions, in characters.
const DETAIL: usize = 3000;
/// Longest part of a question that is read out, in characters.
const QUESTION: usize = 300;
/// Ends every question. The user may answer over it.
const ASK: &str = "Should I go ahead?";
/// How long words the voice model did not answer hold results back. It may be
/// waiting for the user to finish a thought.
const THINKING: Duration = Duration::from_secs(8);
/// How long the engine may take to start a line it has read.
const START: Duration = Duration::from_secs(5);
/// A line cut off this early collided with the user, who did not hear it.
const COLLISION: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Queued,
    Working,
    Done,
    Failed,
    Stopped,
}

#[derive(Serialize)]
struct Request {
    id: u64,
    text: String,
    state: State,
    #[serde(skip)]
    cancel: CancellationToken,
}

/// A result for the voice model. Without a spoken line it only informs the model.
struct Report {
    /// What the model reads as the kind of result, such as `done`.
    status: &'static str,
    detail: String,
    spoken: Option<String>,
    retried: bool,
    /// The confirmation card this is about.
    card: Option<String>,
    /// Whether the user's next words decide that card.
    question: bool,
}
impl Report {
    fn new(status: &'static str, detail: &str, spoken: Option<&str>) -> Self {
        Self {
            status,
            detail: detail.chars().take(DETAIL).collect(),
            spoken: spoken
                .map(|line| brief(line, SPOKEN))
                .filter(|line| !line.is_empty()),
            retried: false,
            card: None,
            question: false,
        }
    }

    fn about(card: Spoken) -> Self {
        let line = headline(&card.line);
        if !card.answerable {
            return Self {
                card: Some(card.id),
                ..Self::new("needs a tap", &card.content, Some(&line))
            };
        }
        let short = brief(&line, QUESTION);
        let rest = if short.len() < line.trim_end().len() {
            " The rest is on the screen."
        } else {
            ""
        };
        Self {
            card: Some(card.id),
            question: true,
            ..Self::new(
                "needs a yes",
                &card.content,
                Some(&format!("{short}{rest} {ASK}")),
            )
        }
    }

    /// The engine hangs up unless the text of a spoken line starts with `result `.
    fn frame(&self, number: u64) -> V {
        let mut frame = json!({
            "type":"input.text", "role":"tool",
            "text":format!("result {}\n{}", self.status, self.detail).trim_end(),
            "agent_event":{"call_id":format!("result-{number}"),"kind":"result"}
        });
        if let Some(line) = &self.spoken {
            frame["spoken"] = json!(line);
        }
        frame
    }

    /// Whether `said`, the letters spoken so far, cover what the user decides on.
    fn conveyed(&self, said: &str) -> bool {
        let line = letters(self.spoken.as_deref().unwrap_or_default());
        !self.question || said.len() >= line.len() - letters(ASK).len()
    }
}

enum Phase {
    /// The engine holds it until the user is quiet.
    Sent,
    /// The engine is about to speak it.
    Read(Instant),
    Speaking {
        since: Instant,
        collided: bool,
    },
}

#[derive(Default)]
pub struct Requests {
    list: Vec<Request>,
    changed: bool,
    reports: VecDeque<Report>,
    current: Option<(Report, Phase)>,
    sent: u64,
    /// After a cancellation, nothing is played until the user speaks again.
    pub quiet: bool,
    /// The user asked for a moment: results wait until they speak again.
    hold: bool,
    replying: bool,
    unanswered: Option<Instant>,
    /// Confirmation cards on screen that this call knows about.
    cards: BTreeSet<String>,
    /// The question the user's next line answers.
    asked: Option<Report>,
    /// What their last line was the reply to.
    replied: Option<String>,
    /// The user's line is not final yet.
    talking: bool,
    /// That line began before the question did, so it cannot answer it.
    earlier: bool,
    decision: Option<(String, bool)>,
}

impl Requests {
    pub fn add(&mut self, text: &str) -> (u64, CancellationToken) {
        let id = self.list.len() as u64 + 1;
        let cancel = CancellationToken::new();
        self.list.push(Request {
            id,
            text: text.into(),
            state: State::Queued,
            cancel: cancel.clone(),
        });
        self.changed = true;
        (id, cancel)
    }

    pub fn working(&mut self, id: u64) {
        self.set(id, State::Working);
    }

    /// Settles a request. `reply` is the agent's answer in plain speech.
    pub fn finish(&mut self, id: u64, state: State, reply: &str) {
        let Some(request) = self.set(id, state) else {
            return;
        };
        let report = match state {
            State::Done if reply.trim().is_empty() => Report::new("done", "", Some("Done.")),
            State::Done => Report::new("done", reply, Some(reply)),
            State::Stopped => Report::new("stopped", "", None),
            _ => {
                let line = format!("This request failed: {}", request.text);
                Report::new("failed", reply, Some(&line))
            }
        };
        self.reports.push_back(report);
    }

    /// Speaks the first line of news that no request in this call asked for.
    pub fn announce(&mut self, line: &str, notice: &str) {
        let report = Report::new("update", notice, Some(&headline(line)));
        self.reports.push_back(report);
    }

    /// Follows the cards on screen: speaks new ones, drops the ones that are gone.
    pub fn confirm(&mut self, cards: Vec<Spoken>) {
        let open: BTreeSet<_> = cards.iter().map(|card| card.id.clone()).collect();
        let gone = |report: &Report| report.card.as_ref().is_some_and(|id| !open.contains(id));
        self.reports.retain(|report| !gone(report));
        self.asked.take_if(|report| gone(report));
        if let Some((report, _)) = &mut self.current
            && gone(report)
        {
            report.question = false;
        }
        for card in cards {
            if !self.cards.contains(&card.id) {
                // The work it holds up is behind every other result.
                self.reports.push_front(Report::about(card));
            }
        }
        self.cards = open;
    }

    /// The card the user just decided by voice, and how.
    pub fn decision(&mut self) -> Option<(String, bool)> {
        self.decision.take()
    }

    /// Whether the voice model passed on a plain answer to a question. The user's
    /// own words settle it, so it is not a request.
    pub fn is_answer(&self, request: &str) -> bool {
        let reading = self.current.as_ref().map(|(report, _)| report);
        let open = [reading, self.asked.as_ref()].into_iter().flatten();
        open.filter(|report| report.question)
            .filter_map(|report| report.spoken.as_deref())
            .chain(self.replied.as_deref())
            .any(|question| consent::is_plain(request, question))
    }

    fn hear(&mut self, line: &str) {
        self.talking = false;
        if std::mem::take(&mut self.earlier) || line.trim().is_empty() {
            return;
        }
        let Some(question) = self.asked.take() else {
            return;
        };
        let asked = question.spoken.clone().unwrap_or_default();
        match consent::read(line, &asked) {
            Reply::Echo => {
                self.asked = Some(question);
                return;
            }
            // Later words may answer something else, so it has to be asked again.
            Reply::Unclear => self.reports.push_front(question),
            reply => self.decision = question.card.map(|card| (card, reply == Reply::Yes)),
        }
        self.replied = Some(asked);
    }

    /// Tells the voice model that a call it made was not a request.
    pub fn reject(&mut self, reason: &str) {
        self.reports.push_back(Report::new("failed", reason, None));
    }

    /// Stops unfinished work and the line being spoken. Other finished results
    /// stay queued: the user still has to learn what changed.
    pub fn cancel(&mut self) {
        for request in &self.list {
            if matches!(request.state, State::Queued | State::Working) {
                request.cancel.cancel();
            }
        }
        if matches!(self.current, Some((_, Phase::Speaking { .. }))) {
            self.current = None;
        }
        self.quiet = true;
    }

    /// Follows the conversation. Returns how a spoken result ended.
    pub fn observe(&mut self, v: &V) -> Option<&'static str> {
        match text(v, "type") {
            "user.text" if v["final"] == true => {
                self.hold = pause::asks_for_time(text(v, "text"));
                self.hear(text(v, "text"));
            }
            "user.text" if !text(v, "delta").trim().is_empty() => {
                if !std::mem::replace(&mut self.talking, true) {
                    self.replied = None;
                }
                self.quiet = false;
                self.hold = false;
                if !self.replying {
                    self.unanswered = Some(Instant::now());
                }
            }
            "tool_call" => self.unanswered = None,
            "input.read" if v["role"] == "tool" => {
                if let Some((_, phase @ Phase::Sent)) = &mut self.current {
                    *phase = Phase::Read(Instant::now());
                }
            }
            "reply.started" => {
                self.replying = true;
                self.unanswered = None;
                if let Some((_, phase @ Phase::Read(_))) = &mut self.current {
                    *phase = Phase::Speaking {
                        since: Instant::now(),
                        collided: false,
                    };
                    self.earlier = self.talking;
                }
            }
            "yield" => {
                if let Some((_, Phase::Speaking { since, collided })) = &mut self.current {
                    *collided = since.elapsed() < COLLISION;
                }
            }
            "reply.done" => {
                self.replying = false;
                let interrupted = v["reason"] == "yield";
                if interrupted {
                    self.unanswered = Some(Instant::now());
                }
                let Some((report, phase)) = &mut self.current else {
                    return None;
                };
                let Phase::Speaking { collided, .. } = *phase else {
                    return None;
                };
                let said = letters(text(v, "text"));
                let line = letters(report.spoken.as_deref().unwrap_or_default());
                if said.is_empty() || !line.starts_with(&said) {
                    // The model's own reply came first.
                    *phase = Phase::Read(Instant::now());
                    return None;
                }
                let (report, _) = self.current.take()?;
                if self.quiet || collided || !report.conveyed(&said) {
                    self.reports.push_front(report);
                    return Some("unheard");
                }
                if report.question {
                    self.asked = Some(report);
                }
                return Some(if interrupted { "interrupted" } else { "played" });
            }
            _ => {}
        }
        None
    }

    /// The next result to send, once the previous one is settled and nobody is
    /// mid-turn. Silent ones also pass after a cancellation.
    pub fn due(&mut self) -> Option<V> {
        if let Some((_, Phase::Read(at))) = &self.current
            && !self.replying
            && at.elapsed() >= START
            && let Some((mut report, _)) = self.current.take()
            && !std::mem::replace(&mut report.retried, true)
        {
            self.reports.push_front(report);
        }
        if self.current.is_some() || self.replying {
            return None;
        }
        let silent = self.reports.front()?.spoken.is_none();
        let thinking = self.unanswered.is_some_and(|at| at.elapsed() < THINKING);
        if !silent && (self.quiet || self.hold || thinking || self.asked.is_some()) {
            return None;
        }
        let report = self.reports.pop_front()?;
        self.sent += 1;
        let frame = report.frame(self.sent);
        if report.spoken.is_some() {
            self.current = Some((report, Phase::Sent));
        }
        Some(frame)
    }

    /// The request list for the call screen, when it changed.
    pub fn update(&mut self) -> Option<V> {
        std::mem::take(&mut self.changed).then(|| json!({"type":"requests","items":self.list}))
    }

    fn set(&mut self, id: u64, state: State) -> Option<&Request> {
        let request = self.list.iter_mut().find(|r| r.id == id)?;
        request.state = state;
        self.changed = true;
        Some(request)
    }
}

/// A line made for the screen, as it is spoken.
fn headline(line: &str) -> String {
    crate::speech::plain(line).replace(" · ", ", ")
}

/// As many whole sentences as fit in `limit` characters.
fn brief(reply: &str, limit: usize) -> String {
    // Angle brackets could spell the engine's control tokens.
    let line = reply.replace(['<', '>'], " ");
    let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
    let Some((limit, _)) = line.char_indices().nth(limit) else {
        return line;
    };
    let line = &line[..limit];
    let end = line
        .rfind(". ")
        .or_else(|| line.rfind(' '))
        .map_or(limit, |at| at + 1);
    line[..end].trim_end().into()
}

fn letters(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn done(requests: &mut Requests, reply: &str) {
        let (id, _) = requests.add("Do it");
        requests.finish(id, State::Done, reply);
    }
    fn reply(requests: &mut Requests, line: &str, reason: &str) -> Option<&'static str> {
        requests.observe(&json!({"type":"reply.started"}));
        requests.observe(&json!({"type":"reply.done","text":line,"reason":reason}))
    }
    fn read(requests: &mut Requests) {
        requests.observe(&json!({"type":"input.read","role":"tool"}));
    }

    #[test]
    fn results_are_spoken_one_at_a_time_and_once() {
        let mut requests = Requests::default();
        done(&mut requests, "Added milk.");
        done(&mut requests, "Moved the dentist.");
        assert_eq!(requests.due().unwrap()["spoken"], "Added milk.");
        assert!(requests.due().is_none());
        read(&mut requests);
        // The model answered the user before it got to the result.
        assert_eq!(reply(&mut requests, "Sure.", "eos"), None);
        assert!(requests.due().is_none());
        assert_eq!(reply(&mut requests, "Added milk.", "eos"), Some("played"));
        assert_eq!(requests.due().unwrap()["spoken"], "Moved the dentist.");
        read(&mut requests);
        requests.observe(&json!({"type":"reply.started"}));
        let (_, phase) = requests.current.as_mut().unwrap();
        *phase = Phase::Speaking {
            since: Instant::now() - COLLISION,
            collided: false,
        };
        requests.observe(&json!({"type":"yield"}));
        let cut = json!({"type":"reply.done","text":"Moved","reason":"yield"});
        assert_eq!(requests.observe(&cut), Some("interrupted"));
        assert!(requests.reports.is_empty() && requests.current.is_none());
    }

    #[test]
    fn results_wait_for_the_turn_to_end() {
        let mut requests = Requests::default();
        done(&mut requests, "Added milk.");
        requests.observe(&json!({"type":"user.text","delta":"And also"}));
        assert!(requests.due().is_none());
        requests.observe(&json!({"type":"reply.started"}));
        assert!(requests.due().is_none());
        requests.observe(&json!({"type":"reply.done","text":"Yes?","reason":"eos"}));
        assert!(requests.due().is_some());
    }

    #[test]
    fn results_wait_while_the_user_thinks() {
        let mut requests = Requests::default();
        done(&mut requests, "Added milk.");
        say(&mut requests, "Let me think.");
        reply(&mut requests, "Sure.", "eos");
        assert!(requests.due().is_none());
        say(&mut requests, "And eggs.");
        reply(&mut requests, "On it.", "eos");
        assert_eq!(requests.due().unwrap()["spoken"], "Added milk.");
    }

    #[test]
    fn a_result_that_collides_with_the_user_is_spoken_after_their_turn() {
        let mut requests = Requests::default();
        done(&mut requests, "Added milk.");
        requests.due().unwrap();
        read(&mut requests);
        requests.observe(&json!({"type":"reply.started"}));
        requests.observe(&json!({"type":"yield"}));
        let cut = json!({"type":"reply.done","text":"Added","reason":"yield"});
        assert_eq!(requests.observe(&cut), Some("unheard"));
        assert!(requests.due().is_none());
        assert_eq!(reply(&mut requests, "Yes?", "eos"), None);
        assert_eq!(requests.due().unwrap()["spoken"], "Added milk.");
    }

    #[test]
    fn a_result_muted_by_a_cancellation_is_spoken_later() {
        let mut requests = Requests::default();
        done(&mut requests, "Added milk.");
        requests.due().unwrap();
        read(&mut requests);
        requests.cancel();
        assert_eq!(reply(&mut requests, "Added milk.", "eos"), Some("unheard"));
        assert!(requests.due().is_none());
        requests.observe(&json!({"type":"user.text","delta":"So"}));
        assert_eq!(reply(&mut requests, "Yes?", "eos"), None);
        assert_eq!(requests.due().unwrap()["spoken"], "Added milk.");
    }

    #[test]
    fn a_line_the_engine_never_starts_is_sent_once_more() {
        let mut requests = Requests::default();
        done(&mut requests, "Added milk.");
        let mut ids = Vec::new();
        for _ in 0..2 {
            ids.push(requests.due().unwrap()["agent_event"]["call_id"].clone());
            let (_, phase) = requests.current.as_mut().unwrap();
            *phase = Phase::Read(Instant::now() - START);
        }
        assert_ne!(ids[0], ids[1]);
        assert!(requests.due().is_none());
        assert!(requests.current.is_none());
    }

    fn ask(requests: &mut Requests) -> String {
        requests.confirm(vec![Spoken {
            id: "card".into(),
            line: "Close session 1, demo on dev.".into(),
            content: "Close session".into(),
            answerable: true,
        }]);
        requests.due().unwrap()["spoken"].as_str().unwrap().into()
    }
    fn say(requests: &mut Requests, line: &str) -> Option<(String, bool)> {
        requests.observe(&json!({"type":"user.text","delta":line}));
        requests.observe(&json!({"type":"user.text","text":line,"final":true}));
        requests.decision()
    }

    #[test]
    fn only_the_first_words_after_a_question_answer_it() {
        let mut requests = Requests::default();
        assert_eq!(say(&mut requests, "Yes"), None);
        reply(&mut requests, "Hello.", "eos");
        let question = ask(&mut requests);
        assert_eq!(question, "Close session 1, demo on dev. Should I go ahead?");
        done(&mut requests, "Added milk.");
        read(&mut requests);
        assert_eq!(say(&mut requests, "Yes"), None);
        assert_eq!(reply(&mut requests, &question, "eos"), Some("played"));
        assert_eq!(say(&mut requests, "Should I go ahead?"), None);
        // Nothing else is said while the question is open.
        assert!(requests.due().is_none());
        assert_eq!(say(&mut requests, "Sure, go ahead."), None);
        assert!(requests.is_answer("Go ahead"));
        assert_eq!(reply(&mut requests, "Yes or no?", "eos"), None);
        assert_eq!(say(&mut requests, "Yes"), None);
        reply(&mut requests, "One moment.", "eos");
        assert_eq!(requests.due().unwrap()["spoken"], question);
        read(&mut requests);
        reply(&mut requests, &question, "eos");
        assert!(requests.is_answer("Yes, close it"));
        let yes = Some(("card".into(), true));
        assert_eq!(say(&mut requests, "Yes, please."), yes);
        assert!(requests.is_answer("Yes"));
        assert!(!requests.is_answer("Close session 2"));
        reply(&mut requests, "Okay.", "eos");
        assert_eq!(requests.due().unwrap()["spoken"], "Added milk.");
        say(&mut requests, "And");
        assert!(!requests.is_answer("Yes"));
    }

    #[test]
    fn a_question_is_answered_only_once_the_user_heard_what_it_is_about() {
        let mut requests = Requests::default();
        let question = ask(&mut requests);
        let interrupt = |requests: &mut Requests, line: &str, said: &str| {
            read(requests);
            requests.observe(&json!({"type":"reply.started"}));
            let (_, phase) = requests.current.as_mut().unwrap();
            *phase = Phase::Speaking {
                since: Instant::now() - COLLISION,
                collided: false,
            };
            requests.observe(&json!({"type":"user.text","delta":line}));
            requests.observe(&json!({"type":"yield"}));
            requests.observe(&json!({"type":"reply.done","text":said,"reason":"yield"}))
        };
        let end = interrupt(&mut requests, "Yes", "Close session");
        assert_eq!(end, Some("unheard"));
        assert_eq!(say(&mut requests, "Yes"), None);
        reply(&mut requests, "One moment.", "eos");
        assert_eq!(requests.due().unwrap()["spoken"], question);
        let said = "Close session 1, demo on dev. Should";
        let end = interrupt(&mut requests, "No", said);
        assert_eq!(end, Some("interrupted"));
        let no = Some(("card".into(), false));
        assert_eq!(say(&mut requests, "No"), no);
    }

    #[test]
    fn words_begun_before_a_question_do_not_answer_it() {
        let mut requests = Requests::default();
        let question = ask(&mut requests);
        read(&mut requests);
        requests.observe(&json!({"type":"user.text","delta":"Okay"}));
        reply(&mut requests, &question, "eos");
        let late = json!({"type":"user.text","text":"Okay","final":true});
        requests.observe(&late);
        assert_eq!(requests.decision(), None);
        assert_eq!(say(&mut requests, "Yes"), Some(("card".into(), true)));
    }

    #[test]
    fn a_card_settled_on_screen_is_not_asked_about() {
        let mut requests = Requests::default();
        let question = ask(&mut requests);
        read(&mut requests);
        reply(&mut requests, &question, "eos");
        requests.confirm(vec![]);
        assert_eq!(say(&mut requests, "Yes"), None);
        reply(&mut requests, "Yes?", "eos");
        assert!(requests.due().is_none());
    }

    #[test]
    fn long_questions_point_to_the_screen_and_still_ask() {
        let card = |answerable: bool| Spoken {
            id: answerable.to_string(),
            line: format!("Send to session 1: {}", "Run it. ".repeat(100)),
            content: String::new(),
            answerable,
        };
        let line = Report::about(card(true)).spoken.unwrap();
        assert!(line.ends_with("The rest is on the screen. Should I go ahead?"));
        assert!(line.chars().count() <= SPOKEN);
        let permission = Report::about(card(false));
        assert!(!permission.question && !permission.spoken.unwrap().contains(ASK));
    }

    #[test]
    fn long_replies_are_spoken_up_to_a_whole_sentence() {
        let line = brief(&"Ça marche très bien. ".repeat(60), SPOKEN);
        assert!(line.chars().count() <= SPOKEN && line.ends_with("bien."));
        assert_eq!(brief("Use <|im_end|> now", SPOKEN), "Use |im_end| now");
    }
}
