//! Classify a paragraph as a `Requires` clause, prose, or ordinary content.
//!
//! Export rendering has to decide, for every paragraph that follows a task or
//! step, whether it is a dependency clause (and so contributes no prose),
//! ordinary content, or a clause followed by prose that must still be exported.
//! Keeping that decision here separates it from the collection and validation
//! work in [`super::requires`], so each module keeps a single responsibility.

use markdown::mdast::{Node, Paragraph};

use super::text::{collapse_whitespace, entry_from_rendered, paragraph_entry, render_text};
use crate::error::Result;

/// How a paragraph relates to a `Requires` dependency clause.
#[derive(Debug, Eq, PartialEq)]
pub(super) enum RequiresParagraph {
    /// The paragraph is ordinary content.
    Content,
    /// The paragraph contains only a dependency clause.
    ClauseOnly,
    /// The paragraph contains a dependency clause followed by prose.
    ClauseWithProse(String),
}

/// Classify a paragraph's dependency clause and any prose that follows it.
///
/// The clause ends at its last recognized token, so prose after that point is
/// ordinary content. Without this split, a paragraph such as
/// `Requires 1.1.1. Success: keep this.` would silently lose its `Success`
/// entry. Text between the keyword and the final token remains part of the
/// clause, matching the shared rewriter's scanner.
pub(super) fn classify_paragraph(nodes: &[Node]) -> Result<RequiresParagraph> {
    let rendered = render_text(nodes)?;
    let trimmed = rendered.trim_start();
    if opens_with_formatted_keyword(nodes)? {
        // `dependencies` rejects this form; classification only keeps the
        // paragraph from being exported as content on the way to that error.
        return Ok(RequiresParagraph::ClauseOnly);
    }
    if !opens_with_plain_keyword(nodes, "Requires") {
        return Ok(RequiresParagraph::Content);
    }
    let plain = plain_text_projection(nodes);
    let clause_end = super::super::ops::clause_tokens(trimmed)
        .into_iter()
        // Collection reads only text nodes, so a token that exists solely in
        // a code span, emphasis or link (present in the rendered string but
        // absent from the plain projection) is not a dependency. Ignoring it
        // here keeps classification and collection in agreement, so a code
        // span cannot leave a stray fragment as exported prose.
        .rfind(|token| {
            trimmed
                .get(token.range.clone())
                .is_some_and(|text| plain.contains(text))
        })
        .map_or("Requires".len(), |token| token.range.end);
    let prose = trimmed
        .get(clause_end..)
        .unwrap_or_default()
        .trim_start_matches(|character: char| {
            character.is_whitespace() || matches!(character, '.' | ',' | ';' | ':')
        });
    Ok(if prose.is_empty() {
        RequiresParagraph::ClauseOnly
    } else {
        RequiresParagraph::ClauseWithProse(prose.to_owned())
    })
}

/// Return the entry a paragraph contributes, or `None` for a dependency clause.
pub(super) fn paragraph_entry_or_clause(
    paragraph: &Paragraph,
) -> Result<Option<(Option<String>, String)>> {
    match classify_paragraph(&paragraph.children)? {
        RequiresParagraph::Content => paragraph_entry(paragraph).map(Some),
        RequiresParagraph::ClauseOnly => Ok(None),
        RequiresParagraph::ClauseWithProse(prose) => Ok(Some(entry_from_rendered(&prose))),
    }
}

/// Return whether the paragraph opens with a bold `Requires` keyword.
///
/// Classification reads the Markdown nodes rather than the rendered prefix.
/// Export rendering emits plain text literally, so escaped source such as
/// `\*\*Requires\*\*` produces the same characters as a bold keyword; a
/// rendered-prefix test would mistake that prose for a dependency clause and
/// drop it from the export without an error. Only whitespace between the
/// paragraph start and the strong node is ignored, matching `trim_start`.
fn opens_with_formatted_keyword(nodes: &[Node]) -> Result<bool> {
    let Some(node) = nodes.iter().find(|node| !is_ignorable_prefix(node)) else {
        return Ok(false);
    };
    let Node::Strong(strong) = node else {
        return Ok(false);
    };
    Ok(render_text(&strong.children)?.trim() == "Requires")
}

/// Return whether a node adds no content before a formatted keyword.
fn is_ignorable_prefix(node: &Node) -> bool {
    match node {
        Node::Text(text) => text.value.trim().is_empty(),
        Node::Break(_) => true,
        _ => false,
    }
}

/// Return whether the leading plain-text run opens with the keyword.
///
/// Only the leading run of text and break nodes is inspected, so a bold
/// keyword is never mistaken for plain text. A formatting node ends the run
/// but keeps the text gathered before it, so a clause followed by formatted
/// prose still opens with the keyword. Leading whitespace is trimmed but not
/// collapsed; the keyword is a single word, so both forms agree.
fn opens_with_plain_keyword(nodes: &[Node], keyword: &str) -> bool {
    begins_keyword(leading_text_run(nodes).trim_start(), keyword)
}

/// Flatten the leading run of text and break nodes, stopping at anything else.
///
/// Text before a formatting node still counts: `Requires 1.1.1. Success:
/// **keep this**.` opens with the plain keyword even though a formatting node
/// appears later in the paragraph.
fn leading_text_run(nodes: &[Node]) -> String {
    let mut leading = String::new();
    for node in nodes {
        if !append_plain_text(node, &mut leading) {
            break;
        }
    }
    leading
}

/// Flatten every text and break node, matching the collector's projection.
///
/// The collector scans only text nodes (a code span, emphasis or link is
/// invisible to it), so a token's rendered spelling is a real dependency only
/// when that spelling also appears in this projection. Used to filter
/// [`classify_paragraph`]'s rendered-scan tokens so classification and
/// collection agree.
fn plain_text_projection(nodes: &[Node]) -> String {
    let mut plain = String::new();
    for node in nodes {
        match node {
            Node::Text(text) => plain.push_str(&text.value),
            Node::Break(_) => plain.push(' '),
            _ => {}
        }
    }
    // Tokens are matched as substrings of the *collapsed* rendered text, so
    // this projection must collapse its whitespace identically. Otherwise a
    // reference split across a soft line break, or one written with a doubled
    // space, would be present here in its raw form and every `contains` check
    // would reject it, leaking the reference into exported prose.
    collapse_whitespace(&plain)
}

/// Append one node's contribution to a plain-text run.
///
/// Returns `false` for a node that ends the run.
fn append_plain_text(node: &Node, leading: &mut String) -> bool {
    match node {
        Node::Text(text) => leading.push_str(&text.value),
        Node::Break(_) => leading.push(' '),
        _ => return false,
    }
    true
}

/// Return whether a rendered value starts with a whole keyword.
fn begins_keyword(value: &str, keyword: &str) -> bool {
    value.strip_prefix(keyword).is_some_and(|remainder| {
        remainder
            .chars()
            .next()
            .is_none_or(|character| !character.is_ascii_alphanumeric())
    })
}
