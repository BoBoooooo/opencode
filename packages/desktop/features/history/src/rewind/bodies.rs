//! Message bodies read by the message action menu ([`super::message_items`]) and quoting.

use opencode_kit::model::{self, Message, SessionInfo};

use super::RewindHost;

/// A reply's words: its text parts, a blank line apart.
pub(super) fn reply_body(host: &dyn RewindHost, session: &str, mid: &str) -> Option<String> {
    let t = host.transcript(session)?;
    t.messages.iter().find_map(|m| match m {
        Message::Assistant(a) if a.id == mid => {
            let texts: Vec<String> = a
                .parts
                .iter()
                .filter_map(|p| match p {
                    model::Part::Text { text } if !text.is_blank() => Some(text.with_str(|s| s.trim().to_owned())),
                    _ => None,
                })
                .collect();
            Some(texts.join("\n\n"))
        }
        _ => None,
    })
}

/// An undelivered steer's words.
pub(super) fn pending_body(host: &dyn RewindHost, session: &str, mid: &str) -> Option<String> {
    host.inbox(session)?.items.iter().find(|i| i.id == mid).map(|i| i.text.clone())
}

pub(super) fn message_body(host: &dyn RewindHost, session: &str, mid: &str) -> Option<String> {
    let revert = host.session(session).and_then(SessionInfo::revert);
    let t = host.transcript(session)?;
    let shown = t.visible_len(revert);
    t.messages[..shown].iter().find_map(|m| match m {
        Message::User { id, text } if id == mid => Some(text.as_cow().into_owned()),
        _ => None,
    })
}
