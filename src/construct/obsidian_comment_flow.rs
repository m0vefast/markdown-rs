//! Obsidian comment (flow) occurs in the [flow][] content type.
//!
//! A line beginning with `%%` (up to three spaces in) opens a comment that ends at
//! the next `%%`, wherever it stands; the rest of that line belongs to the comment.
//! Closed on its opening line, it is no block. Unclosed, it runs to the end of its
//! container. It interrupts a paragraph, so it is no lazy continuation line.
//!
//! Twin of Glyph's `web/src/syntax/glyph/comment.ts` (`tokenizeBlock`), held to
//! Glyph's `test-fixtures/algorithm/comment/percent.json`.
//!
//! ## Tokens
//!
//! * [`ObsidianCommentFlow`][Name::ObsidianCommentFlow]
//! * [`ObsidianCommentFlowFence`][Name::ObsidianCommentFlowFence]
//! * [`ObsidianCommentFlowValue`][Name::ObsidianCommentFlowValue]
//! * [`ObsidianCommentFlowTail`][Name::ObsidianCommentFlowTail]
//!
//! ## References
//!
//! * [*Comments* in Obsidian help](https://help.obsidian.md/syntax#Comments)
//!
//! [flow]: crate::construct::flow

use crate::construct::partial_space_or_tab::space_or_tab_min_max;
use crate::event::Name;
use crate::state::{Name as StateName, State};
use crate::tokenizer::Tokenizer;
use crate::util::{
    constant::TAB_SIZE,
    slice::{Position, Slice},
};

/// Start of comment.
///
/// ```markdown
/// > | %%
///     ^
/// ```
pub fn start(tokenizer: &mut Tokenizer) -> State {
    if !tokenizer.parse_state.options.constructs.obsidian_comment_flow {
        return State::Nok;
    }
    if matches!(tokenizer.current, Some(b'\t' | b' ')) {
        tokenizer.attempt(
            State::Next(StateName::ObsidianCommentFlowBeforeOpen),
            State::Nok,
        );
        return State::Retry(space_or_tab_min_max(
            tokenizer,
            0,
            if tokenizer.parse_state.options.constructs.code_indented {
                TAB_SIZE - 1
            } else {
                usize::MAX
            },
        ));
    }
    State::Retry(StateName::ObsidianCommentFlowBeforeOpen)
}

/// After prefix, at the opening `%%`.
pub fn before_open(tokenizer: &mut Tokenizer) -> State {
    if tokenizer.current != Some(b'%') {
        return State::Nok;
    }
    let mut prefix = 0;
    if let Some(event) = tokenizer.events.last() {
        if event.name == Name::SpaceOrTab {
            prefix = Slice::from_position(
                tokenizer.parse_state.bytes,
                &Position::from_exit_event(&tokenizer.events, tokenizer.events.len() - 1),
            )
            .len();
        }
    }
    tokenizer.tokenize_state.size_c = prefix;
    tokenizer.enter(Name::ObsidianCommentFlow);
    tokenizer.enter(Name::ObsidianCommentFlowFence);
    tokenizer.consume();
    State::Next(StateName::ObsidianCommentFlowOpenSecond)
}

/// In the opening `%%`, at its second `%`.
pub fn open_second(tokenizer: &mut Tokenizer) -> State {
    if tokenizer.current != Some(b'%') {
        tokenizer.tokenize_state.size_c = 0;
        return State::Nok;
    }
    tokenizer.consume();
    tokenizer.exit(Name::ObsidianCommentFlowFence);
    State::Next(StateName::ObsidianCommentFlowOpenLine)
}

/// After the opening `%%`, on its line.
pub fn open_line(tokenizer: &mut Tokenizer) -> State {
    match tokenizer.current {
        None | Some(b'\n') => State::Retry(StateName::ObsidianCommentFlowAfterOpenLine),
        _ => {
            tokenizer.enter(Name::ObsidianCommentFlowValue);
            State::Retry(StateName::ObsidianCommentFlowOpenValue)
        }
    }
}

/// In the opening line's value: a `%%` here makes it inline, no block.
pub fn open_value(tokenizer: &mut Tokenizer) -> State {
    match tokenizer.current {
        None | Some(b'\n') => {
            tokenizer.exit(Name::ObsidianCommentFlowValue);
            State::Retry(StateName::ObsidianCommentFlowAfterOpenLine)
        }
        Some(b'%') => {
            tokenizer.check(
                State::Next(StateName::ObsidianCommentFlowClosedOnOpenLine),
                State::Next(StateName::ObsidianCommentFlowOpenMore),
            );
            State::Retry(StateName::ObsidianCommentFlowTwoPercentStart)
        }
        _ => State::Retry(StateName::ObsidianCommentFlowOpenMore),
    }
}

/// In the opening line's value, at a byte of it.
pub fn open_more(tokenizer: &mut Tokenizer) -> State {
    tokenizer.consume();
    State::Next(StateName::ObsidianCommentFlowOpenValue)
}

/// A `%%` closed the comment on its opening line.
pub fn closed_on_open_line(tokenizer: &mut Tokenizer) -> State {
    tokenizer.tokenize_state.size_c = 0;
    State::Nok
}

/// At the end of the opening line.
pub fn after_open_line(tokenizer: &mut Tokenizer) -> State {
    tokenizer.concrete = true;
    tokenizer.check(
        State::Next(StateName::ObsidianCommentFlowAtNonLazyBreak),
        State::Next(StateName::ObsidianCommentFlowAfter),
    );
    State::Retry(StateName::NonLazyContinuationStart)
}

/// At a line ending that continues the comment.
pub fn at_non_lazy_break(tokenizer: &mut Tokenizer) -> State {
    tokenizer.enter(Name::LineEnding);
    tokenizer.consume();
    tokenizer.exit(Name::LineEnding);
    State::Next(StateName::ObsidianCommentFlowContentStart)
}

/// At the start of a content line, before the opening line's indent.
pub fn content_start(tokenizer: &mut Tokenizer) -> State {
    if matches!(tokenizer.current, Some(b'\t' | b' ')) {
        tokenizer.attempt(
            State::Next(StateName::ObsidianCommentFlowBeforeChunk),
            State::Nok,
        );
        State::Retry(space_or_tab_min_max(
            tokenizer,
            0,
            tokenizer.tokenize_state.size_c,
        ))
    } else {
        State::Retry(StateName::ObsidianCommentFlowBeforeChunk)
    }
}

/// Before a chunk of content.
pub fn before_chunk(tokenizer: &mut Tokenizer) -> State {
    match tokenizer.current {
        None => State::Retry(StateName::ObsidianCommentFlowAfter),
        Some(b'\n') => {
            tokenizer.check(
                State::Next(StateName::ObsidianCommentFlowAtNonLazyBreak),
                State::Next(StateName::ObsidianCommentFlowAfter),
            );
            State::Retry(StateName::NonLazyContinuationStart)
        }
        Some(b'%') => {
            tokenizer.check(
                State::Next(StateName::ObsidianCommentFlowClose),
                State::Next(StateName::ObsidianCommentFlowStartChunk),
            );
            State::Retry(StateName::ObsidianCommentFlowTwoPercentStart)
        }
        _ => State::Retry(StateName::ObsidianCommentFlowStartChunk),
    }
}

/// At the first byte of a chunk.
pub fn start_chunk(tokenizer: &mut Tokenizer) -> State {
    tokenizer.enter(Name::ObsidianCommentFlowValue);
    State::Retry(StateName::ObsidianCommentFlowChunkMore)
}

/// In a chunk.
pub fn chunk(tokenizer: &mut Tokenizer) -> State {
    match tokenizer.current {
        None | Some(b'\n') => {
            tokenizer.exit(Name::ObsidianCommentFlowValue);
            State::Retry(StateName::ObsidianCommentFlowBeforeChunk)
        }
        Some(b'%') => {
            tokenizer.check(
                State::Next(StateName::ObsidianCommentFlowCloseInChunk),
                State::Next(StateName::ObsidianCommentFlowChunkMore),
            );
            State::Retry(StateName::ObsidianCommentFlowTwoPercentStart)
        }
        _ => State::Retry(StateName::ObsidianCommentFlowChunkMore),
    }
}

/// In a chunk, at a byte of it.
pub fn chunk_more(tokenizer: &mut Tokenizer) -> State {
    tokenizer.consume();
    State::Next(StateName::ObsidianCommentFlowChunk)
}

/// In a chunk, at the closing `%%`.
pub fn close_in_chunk(tokenizer: &mut Tokenizer) -> State {
    tokenizer.exit(Name::ObsidianCommentFlowValue);
    State::Retry(StateName::ObsidianCommentFlowClose)
}

/// At the closing `%%`.
pub fn close(tokenizer: &mut Tokenizer) -> State {
    tokenizer.enter(Name::ObsidianCommentFlowFence);
    tokenizer.consume();
    State::Next(StateName::ObsidianCommentFlowCloseSecond)
}

/// At the closing `%%`'s second `%`.
pub fn close_second(tokenizer: &mut Tokenizer) -> State {
    tokenizer.consume();
    tokenizer.exit(Name::ObsidianCommentFlowFence);
    State::Next(StateName::ObsidianCommentFlowTailStart)
}

/// After the closing `%%`: the rest of its line.
pub fn tail_start(tokenizer: &mut Tokenizer) -> State {
    match tokenizer.current {
        None | Some(b'\n') => State::Retry(StateName::ObsidianCommentFlowAfter),
        _ => {
            tokenizer.enter(Name::ObsidianCommentFlowTail);
            State::Retry(StateName::ObsidianCommentFlowTail)
        }
    }
}

/// In the rest of the closing line.
pub fn tail(tokenizer: &mut Tokenizer) -> State {
    match tokenizer.current {
        None | Some(b'\n') => {
            tokenizer.exit(Name::ObsidianCommentFlowTail);
            State::Retry(StateName::ObsidianCommentFlowAfter)
        }
        _ => {
            tokenizer.consume();
            State::Next(StateName::ObsidianCommentFlowTail)
        }
    }
}

/// After the comment.
pub fn after(tokenizer: &mut Tokenizer) -> State {
    tokenizer.exit(Name::ObsidianCommentFlow);
    tokenizer.tokenize_state.size_c = 0;
    // Feel free to interrupt.
    tokenizer.interrupt = false;
    // No longer concrete.
    tokenizer.concrete = false;
    State::Ok
}

/// `%%` right here (a check: nothing is kept).
pub fn two_percent_start(tokenizer: &mut Tokenizer) -> State {
    tokenizer.consume();
    State::Next(StateName::ObsidianCommentFlowTwoPercentSecond)
}

/// At the second `%` of a check.
pub fn two_percent_second(tokenizer: &mut Tokenizer) -> State {
    if tokenizer.current == Some(b'%') {
        tokenizer.consume();
        State::Ok
    } else {
        State::Nok
    }
}
