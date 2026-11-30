//! Tool results. `structuredContent` always carries the complete result:
//! Codex shows the model only that JSON when it is present
//! (docs/refs/codex-mcp-spec-rmcp-2026-10-12.md §1); the text block repeats it
//! for clients that read content only, as the MCP specification recommends.
//!
//! With an active mask list every string of a result is masked exactly once
//! (plan 2026-11-28, contract 4): a tool that masks its answer itself returns
//! [`masked`] or [`masked_error_with`], whose private `_meta` mark tells the
//! mask layer (`mask_layer::finish`) to pass it on unchanged; every other
//! result is masked there.
use rmcp::model::{CallToolResult, ContentBlock, MetaObject};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicUsize, Ordering};

/// `_meta` key of a result whose strings the tool masked itself. The mask
/// layer removes it before the result leaves the server.
pub(super) const MASKED_META: &str = "smart-explorer/masked";

/// Default payload budget of one answer. Codex cuts every tool result at
/// 10 000 tokens and Claude Code warns above 10 000 tokens; 20 000 bytes stay
/// below both even for dense JSON at about two characters per token.
pub(super) const PAGE_BYTES: usize = 20_000;
/// Smallest budget a caller may request; smaller pages only add round trips.
const MIN_PAGE_BYTES: usize = 1_024;
/// Default and largest budget of one answer to Claude Code (MCP client
/// `claude-code`). It moves a text result above 50 000 characters or 25 000
/// tokens into a file under `~/.claude` (code.claude.com/docs/en/mcp,
/// checked 2026-11-30), which an agent cannot open with its own Read while
/// a mask list locks that folder; 45 000 bytes stay below both, like the
/// host's own Read with its 25 000 tokens (user 2026-11-30: the se tools
/// must work like the agent's own tools, not in 20 000-byte pieces).
pub(super) const CLAUDE_PAGE_BYTES: usize = 45_000;
/// Default and largest budget for the client of this process (one stdio
/// client per `se mcp`), set by [`set_client`].
static CLIENT_DEFAULT: AtomicUsize = AtomicUsize::new(PAGE_BYTES);
static CLIENT_LARGEST: AtomicUsize = AtomicUsize::new(usize::MAX);

/// Takes the budgets of the client a call came from (`clientInfo.name`).
pub(super) fn set_client(name: Option<&str>) {
    let (default, largest) = client_budget(name);
    CLIENT_DEFAULT.store(default, Ordering::Relaxed);
    CLIENT_LARGEST.store(largest, Ordering::Relaxed);
}

/// Default and largest page of a client.
fn client_budget(name: Option<&str>) -> (usize, usize) {
    match name {
        Some("claude-code") => (CLAUDE_PAGE_BYTES, CLAUDE_PAGE_BYTES),
        _ => (PAGE_BYTES, usize::MAX),
    }
}

pub(super) fn ok(value: Value) -> CallToolResult {
    CallToolResult::structured(value)
}

pub(super) fn error(message: impl Into<String>) -> CallToolResult {
    CallToolResult::structured_error(json!({ "error": message.into() }))
}

/// Error with additional machine-readable fields (for example the current
/// `etag` after a failed precondition).
pub(super) fn error_with(message: impl Into<String>, mut details: Value) -> CallToolResult {
    if let Some(object) = details.as_object_mut() {
        object.insert("error".to_string(), Value::String(message.into()));
        CallToolResult::structured_error(details)
    } else {
        error(message)
    }
}

/// A result whose strings the tool already masked with the active mask
/// lists (placeholders in names, paths, content and messages).
pub(super) fn masked(value: Value) -> CallToolResult {
    mark_masked(ok(value))
}

/// An error whose `message` and `details` the tool already masked.
pub(super) fn masked_error_with(message: impl Into<String>, details: Value) -> CallToolResult {
    mark_masked(error_with(message, details))
}

/// Marks `result` as masked by the tool itself.
pub(super) fn mark_masked(result: CallToolResult) -> CallToolResult {
    let mut meta = result.meta.clone().unwrap_or_else(MetaObject::new);
    meta.insert(MASKED_META.into(), json!(true));
    result.with_meta(Some(meta))
}

/// Removes the mark of [`masked`]; returns whether it was there.
pub(super) fn take_masked_mark(result: &mut CallToolResult) -> bool {
    let Some(meta) = result.meta.as_mut() else {
        return false;
    };
    let marked = meta.remove(MASKED_META).is_some();
    if meta.is_empty() {
        result.meta = None;
    }
    marked
}

/// The page budget a call asked for with `max_bytes`, or the default of
/// this process's client; never above what the client keeps inline.
pub(super) fn page_budget(requested: Option<u64>) -> usize {
    budget_within(
        requested,
        CLIENT_DEFAULT.load(Ordering::Relaxed),
        CLIENT_LARGEST.load(Ordering::Relaxed),
    )
}

fn budget_within(requested: Option<u64>, default: usize, largest: usize) -> usize {
    requested
        .map(|value| usize::try_from(value).unwrap_or(usize::MAX))
        .unwrap_or(default)
        .min(largest)
        .max(MIN_PAGE_BYTES)
}

/// A page of file text as the agent's own Read shows it: the other fields of
/// `value` as one JSON line, then the text of `field` itself, unescaped (a
/// JSON string doubles every line end, tab, backslash and quote, and the
/// agent has to undo that for every `edit`). `structuredContent` keeps the
/// complete result for clients that read it (Codex).
pub(super) fn text_page(value: Value, field: &str) -> CallToolResult {
    let text = value
        .get(field)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let mut head = value.clone();
    if let Some(fields) = head.as_object_mut() {
        fields.remove(field);
    }
    let mut result = CallToolResult::structured(value);
    result.content = vec![ContentBlock::text(format!("{head}\n{text}"))];
    result
}

/// [`text_page`] whose strings the tool already masked.
pub(super) fn masked_text_page(value: Value, field: &str) -> CallToolResult {
    mark_masked(text_page(value, field))
}

#[cfg(test)]
mod tests {
    use super::{
        budget_within, client_budget, error_with, masked, masked_error_with, masked_text_page, ok,
        page_budget, take_masked_mark, text_page, CLAUDE_PAGE_BYTES, PAGE_BYTES,
    };
    use rmcp::model::ContentBlock;
    use serde_json::json;

    #[test]
    fn mcp_masks_task_masked_results_carry_a_private_mark() {
        let mut plain = ok(json!({"path": "/a"}));
        assert!(!take_masked_mark(&mut plain));
        assert!(plain.meta.is_none());
        let mut done = masked(json!({"path": "/a"}));
        assert!(take_masked_mark(&mut done));
        // The mark never reaches the client; the answer is unchanged.
        assert!(done.meta.is_none());
        assert_eq!(done.structured_content, Some(json!({"path": "/a"})));
        assert_eq!(done.is_error, Some(false));
        let mut failed = masked_error_with("changed", json!({"etag": "e"}));
        assert!(take_masked_mark(&mut failed));
        assert_eq!(failed.is_error, Some(true));
        assert_eq!(
            failed.structured_content,
            Some(json!({"etag": "e", "error": "changed"}))
        );
    }

    #[test]
    fn mcp_task_results_carry_structured_and_text_json() {
        let result = ok(json!({"path": "/a"}));
        assert_eq!(result.structured_content, Some(json!({"path": "/a"})));
        assert_eq!(result.is_error, Some(false));
        let failed = error_with("changed", json!({"etag": "e2"}));
        assert_eq!(failed.is_error, Some(true));
        assert_eq!(
            failed.structured_content,
            Some(json!({"etag": "e2", "error": "changed"}))
        );
        assert_eq!(page_budget(None), PAGE_BYTES);
        assert_eq!(page_budget(Some(10)), 1_024);
        assert_eq!(page_budget(Some(64_000)), 64_000);
    }

    #[test]
    fn mcp_task_file_pages_read_like_the_host_tool() {
        // Claude Code keeps 45 000 bytes inline by default and never gets
        // more (above 50 000 characters it moves the answer into a file).
        let (default, largest) = client_budget(Some("claude-code"));
        assert_eq!((default, largest), (CLAUDE_PAGE_BYTES, CLAUDE_PAGE_BYTES));
        assert_eq!(budget_within(None, default, largest), 45_000);
        assert_eq!(budget_within(Some(60_000), default, largest), 45_000);
        assert_eq!(budget_within(Some(8_000), default, largest), 8_000);
        // Every other client keeps the 20 000 bytes and may ask for more.
        for client in [Some("codex-mcp-client"), Some("claude-ai"), None] {
            let (default, largest) = client_budget(client);
            assert_eq!(budget_within(None, default, largest), PAGE_BYTES);
            assert_eq!(budget_within(Some(64_000), default, largest), 64_000);
        }
        // The text block shows the file text unescaped after one JSON line
        // of the other fields; the structured result is complete.
        let value = json!({"path": "/a.c", "etag": "e1", "content": "int a = \"x\";\n\tb\\c\n", "next_offset": null});
        let page = text_page(value.clone(), "content");
        assert_eq!(page.structured_content, Some(value.clone()));
        let ContentBlock::Text(text) = &page.content[0] else {
            panic!("text block");
        };
        let (head, body) = text.text.split_once('\n').unwrap();
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(head).unwrap(),
            json!({"path": "/a.c", "etag": "e1", "next_offset": null})
        );
        assert_eq!(body, "int a = \"x\";\n\tb\\c\n");
        assert_eq!(page.content.len(), 1);
        let mut masked = masked_text_page(value, "content");
        assert!(take_masked_mark(&mut masked));
    }
}
