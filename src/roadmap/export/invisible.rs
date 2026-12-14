//! Invisibility policy for blocks that render nothing.
//!
//! Roadmaps carry tooling directives such as
//! `<!-- markdownlint-disable-next-line MD013 -->` before a link that cannot be
//! wrapped, or section markers such as `<!-- roadmap:end -->`. Those comments
//! have no rendered content, so the export skips them exactly as it already
//! skips a thematic break.
//!
//! The policy is deliberately narrow. HTML that renders content, and a comment
//! mixed with markup, stay visible so the caller fails with a source location
//! rather than silently dropping content from the export. It also lives only in
//! this export adapter: the shared parser, dependency scanner and renderer keep
//! every comment byte for byte, which is what lets the rewriting commands
//! preserve them.

use markdown::mdast::Node;

/// Report whether a block renders nothing and so contributes no JSON value.
///
/// A thematic break is invisible by definition. An HTML block is invisible only
/// when every byte of it is a comment. For example, `---` and
/// `<!-- roadmap:end -->` are both invisible, while `<div>content</div>` is not.
pub(super) fn is_invisible_block(node: &Node) -> bool {
    matches!(node, Node::ThematicBreak(_)) || is_comment_only_html(node)
}

/// Report whether a node is an HTML block made only of comments.
pub(super) fn is_comment_only_html(node: &Node) -> bool {
    matches!(node, Node::Html(html) if is_html_comment_block(&html.value))
}

/// Report whether HTML source consists solely of complete comments and whitespace.
///
/// The scan consumes one comment at a time, so `<!-- one --> <!-- two -->` is
/// accepted while `<!-- one --><div>` and an unterminated `<!-- open` are not.
/// A whole comment is required: an abrupt empty comment such as `<!-->` stays
/// unsupported and keeps failing closed.
fn is_html_comment_block(source: &str) -> bool {
    let mut remainder = source.trim_start();
    let mut has_comment = false;
    while let Some(body) = remainder.strip_prefix("<!--") {
        // HTML closes an abrupt empty comment at once: `<!-->` and `<!--->`
        // are empty comments, so any markup after them renders. Scanning past
        // such a comment would find a later `-->` and wrongly treat the whole
        // block as invisible, so treat the block as visible instead.
        if body.starts_with('>') || body.starts_with("->") {
            return false;
        }
        let Some(end) = body.find("-->") else {
            return false;
        };
        // HTML also closes a comment on `--!>`. When that terminator comes
        // first, the comment ends there and the markup that follows renders,
        // so the `-->` this scan selected belongs to a later comment. Treat
        // the block as visible rather than assert over content in between.
        if body.get(..end).is_some_and(|head| head.contains("--!>")) {
            return false;
        }
        has_comment = true;
        remainder = body.get(end + 3..).unwrap_or_default().trim_start();
    }
    has_comment && remainder.is_empty()
}
