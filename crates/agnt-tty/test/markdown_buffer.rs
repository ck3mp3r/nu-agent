use super::StreamingMarkdownBuffer;

#[test]
fn no_open_construct_returns_entire_delta() {
    let mut buf = StreamingMarkdownBuffer::default();
    assert_eq!(buf.push("hello world"), "hello world");
}

#[test]
fn unclosed_bold_buffers_marker() {
    let mut buf = StreamingMarkdownBuffer::default();
    assert_eq!(buf.push("hello **bold"), "hello ");
}

#[test]
fn closing_bold_releases_buffered_text() {
    let mut buf = StreamingMarkdownBuffer::default();
    assert_eq!(buf.push("hello **bold"), "hello ");
    assert_eq!(buf.push("**"), "**bold**");
}

#[test]
fn open_fence_buffers_until_close() {
    let mut buf = StreamingMarkdownBuffer::default();
    assert_eq!(buf.push("before "), "before ");
    assert_eq!(
        buf.push("```rust\nfn main() {}\n```"),
        "```rust\nfn main() {}\n```"
    );
}

#[test]
fn content_inside_code_block_is_literal() {
    let mut buf = StreamingMarkdownBuffer::default();
    // A fully-closed fence with ** inside: bold markers are not tracked inside
    // a code block, so the whole block is released at once.
    assert_eq!(buf.push("```\n**not bold**\n```"), "```\n**not bold**\n```");
}

#[test]
fn flush_returns_unclosed_construct() {
    let mut buf = StreamingMarkdownBuffer::default();
    assert_eq!(buf.push("text **bold"), "text ");
    assert_eq!(buf.flush(), "**bold");
}

#[test]
fn reset_clears_state() {
    let mut buf = StreamingMarkdownBuffer::default();
    assert_eq!(buf.push("**bold"), "");
    buf.reset();
    assert_eq!(buf.push("fresh"), "fresh");
}

#[test]
fn inline_code_is_buffered() {
    let mut buf = StreamingMarkdownBuffer::default();
    assert_eq!(buf.push("use `code"), "use ");
    assert_eq!(buf.push("` here"), "`code` here");
}

#[test]
fn open_table_is_buffered_until_a_blank_line_closes_it() {
    let mut buf = StreamingMarkdownBuffer::default();
    // Every row of a table re-measures the columns above it, so no row is
    // released while the table is still growing.
    assert_eq!(buf.push("| a | b |\n| --- | --- |\n| 1 | 2 |\n"), "");
    assert_eq!(buf.push("\n"), "| a | b |\n| --- | --- |\n| 1 | 2 |\n\n");
}

#[test]
fn a_table_is_released_whole_when_prose_ends_it() {
    let mut buf = StreamingMarkdownBuffer::default();
    assert_eq!(buf.push("| a |\n| --- |\n"), "");
    assert_eq!(buf.push("text\n"), "| a |\n| --- |\ntext\n");
}

#[test]
fn an_aligned_table_is_buffered_too() {
    let mut buf = StreamingMarkdownBuffer::default();
    assert_eq!(buf.push("| a | b |\n| :-- | --: |\n"), "");
}

#[test]
fn a_line_that_could_open_a_table_is_held_back() {
    let mut buf = StreamingMarkdownBuffer::default();
    // The line carrying cells has no successor yet: the next line decides
    // whether the block is a table.
    assert_eq!(buf.push("| a | b |\n"), "");
    assert_eq!(buf.push("prose\n"), "| a | b |\nprose\n");
}

#[test]
fn a_setext_underline_opens_no_table() {
    let mut buf = StreamingMarkdownBuffer::default();
    assert_eq!(buf.push("title\n---\ntext\n"), "title\n---\ntext\n");
}

#[test]
fn a_blockquoted_table_is_buffered() {
    let mut buf = StreamingMarkdownBuffer::default();
    assert_eq!(buf.push("> | a | b |\n> | --- | --- |\n"), "");
}
