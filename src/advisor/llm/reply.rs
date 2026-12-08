//! The envelope of a Messages API reply, shared by every request: why Claude stopped, and
//! the text of a finished reply. No I/O here.

use std::fmt;

use serde::Deserialize;

use crate::advisor::AdvisorError;

/// Why Claude stopped. Only `EndTurn` means a finished reply.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StopReason {
    EndTurn,
    MaxTokens,
    Refusal,
    /// Any other reason, a missing one, or a finished reply with no text.
    #[serde(other)]
    Other,
}

impl fmt::Display for StopReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::EndTurn => "end_turn",
            Self::MaxTokens => "max_tokens",
            Self::Refusal => "refusal",
            Self::Other => "unexpected reply",
        })
    }
}

/// The parts of a Messages API reply that matter here.
#[derive(Deserialize)]
struct MessageReply {
    content: Vec<Block>,
    stop_reason: Option<StopReason>,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Block {
    Text {
        text: String,
    },
    /// Thinking and any other block kinds.
    #[serde(other)]
    Other,
}

/// The JSON text of a successful reply.
///
/// # Errors
/// [`AdvisorError::BadJson`] if the body isn't a Messages reply; [`AdvisorError::Incomplete`]
/// if Claude stopped for any reason other than finishing (a refusal, the token cap) or sent
/// no text.
pub(super) fn reply_text(body: &[u8]) -> Result<String, AdvisorError> {
    let reply: MessageReply = serde_json::from_slice(body).map_err(AdvisorError::BadJson)?;
    match reply.stop_reason.unwrap_or(StopReason::Other) {
        StopReason::EndTurn => {}
        other => return Err(AdvisorError::Incomplete(other)),
    }
    reply
        .content
        .into_iter()
        .find_map(|block| match block {
            Block::Text { text } => Some(text),
            Block::Other => None,
        })
        .ok_or(AdvisorError::Incomplete(StopReason::Other))
}
