//! Validate the exact proposed action before presenting it for human confirmation.
use super::{
    Call, Change, Instruction, Read, approval::confirm, discovery, launch, session::Details,
    tracking,
};
use crate::Shared;
use anyhow::{Result, ensure};
use serde_json::Value;
use smelt_sdk::CancellationToken;

pub(super) async fn request(
    app: &Shared,
    instruction: Instruction,
    cancel: CancellationToken,
) -> Result<Value> {
    let (session, change, wait) = match instruction {
        Instruction::Existing {
            session,
            change,
            wait,
        } => (session, change, wait),
        Instruction::Start { start } => return launch::start(app, start, cancel).await,
    };
    let (node, target) = discovery::resolve(app, session)?;
    ensure!(app.nodes.can_control(&node), "node offline or read-only");
    let Details {
        session: live,
        read_only,
        ..
    } = super::read(app, &node, &target, Read::Get {}).await?;
    if matches!(change, Change::Send { .. } | Change::Steer { .. }) {
        ensure!(!read_only, "session is read-only");
    }
    if let Change::Cancel { turn } | Change::Steer { turn, .. } = &change {
        ensure!(live.turn == Some(*turn), "turn is no longer active");
    }
    let identity = format!("#{session} · {node}");
    let label = std::iter::once(identity.as_str())
        .chain(
            [&live.project, &live.branch, &live.title]
                .into_iter()
                .map(String::as_str)
                .filter(|s| !s.is_empty()),
        )
        .collect::<Vec<_>>()
        .join(" · ");
    let action = match &change {
        Change::Send { text } => format!("Queue instruction\n\n{text}"),
        Change::Steer { turn, text } => format!("Steer turn {turn}\n\n{text}"),
        Change::Cancel { turn } => format!("Interrupt turn {turn}"),
        Change::Withdraw { submission } => format!("Withdraw submission\n{submission}"),
    };
    let id = uuid::Uuid::new_v4().simple().to_string();
    let send = matches!(change, Change::Send { .. });
    let call = Call::Control {
        target: target.clone(),
        request: id.clone(),
        change,
    };
    call.validate()?;
    confirm(app, &id, format!("{label}\n{action}"), cancel).await?;
    if !send {
        return app.nodes.call(&node, call).await;
    }
    let receipt = tracking::Receipt::new(&node, &target, id, label);
    tracking::send(app, receipt, call, wait).await
}
