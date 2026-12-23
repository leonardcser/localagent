//! The node's side of smelt's session control. Only these operations are
//! reachable from the gateway. Paths, provider settings and other controllers'
//! receipts stay local.
use super::{Change, Read, clipped, session::Details};
use serde_json::{Value, json};
use smelt_control::{Client, SessionError, SubmissionState};

fn submission(mut state: SubmissionState) -> Value {
    if let SubmissionState::Complete(answer) = &mut state {
        answer.text = answer.text.take().map(|s| clipped(s, 4000));
    }
    json!(state)
}

pub async fn read(target: String, read: Read) -> Result<Value, SessionError> {
    let client = Client::new(target);
    Ok(match read {
        Read::Get {} => json!(Details::from(client.status().await?)),
        Read::Last {} => json!(client.last().await?.map(|s| clipped(s, 16000))),
        Read::Turn { turn } => {
            let mut record = client.turn(turn).await?;
            record.text = record.text.map(|s| clipped(s, 4000));
            json!(record)
        }
        Read::Turns { after } => json!(client.turns(after, 128).await?),
        Read::Requests {} => json!(client.requests().await?),
        Read::Messages { limit } => {
            let page = client.messages(limit.unwrap_or(6).into(), None).await?;
            let rows: Vec<_> = page
                .rows
                .into_iter()
                .map(|row| json!({"role":row.role,"text":clipped(row.text, 1200)}))
                .collect();
            json!({"rows":rows,"skipped":page.skipped,"more":page.before.is_some()})
        }
        Read::Ask { text } => json!(clipped(client.ask(text).await?, 8000)),
        Read::Submission { submission: id } => submission(client.submission(&id).await?),
        Read::Wait { submission: id } => submission(match client.wait(&id).await {
            Ok(answer) => SubmissionState::Complete(answer),
            Err(error @ SessionError::Turn { .. }) => SubmissionState::Failed { error },
            Err(error) => return Err(error),
        }),
        Read::Lookup { key } => {
            let sent = client.submissions().await?;
            let ours = sent.into_iter().find(|s| s.key.as_ref() == Some(&key));
            json!(ours.map(|s| s.submission))
        }
    })
}

pub async fn change(target: String, key: String, change: Change) -> Result<Value, SessionError> {
    let client = Client::new(target);
    Ok(match change {
        Change::Send { text } => json!(client.submit_keyed(text, key).await?.id()),
        Change::Steer { turn, text } => json!(client.steer(turn, text).await?),
        Change::Cancel { turn } => json!(client.cancel(turn).await?),
        Change::Withdraw { submission } => json!(client.withdraw(&submission).await?),
        // smelt refuses while the session has work or unsaved changes.
        Change::Close {} => json!(client.stop().await?),
    })
}

/// Relay a decision the gateway signed. Its key never reaches this machine.
pub async fn answer(
    target: String,
    request: String,
    allow: bool,
    signature: String,
) -> Result<Value, SessionError> {
    let client = Client::new(target);
    Ok(json!(client.answer(request, allow, signature).await?))
}
