//! Splits text into the few kinds of token the phrases are built from.

use std::ops::Range;

use logos::Logos;

/// One piece of the text.
#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
#[logos(skip r"\s+")]
pub(crate) enum Tok<'a> {
    /// A run of digits.
    #[regex(r"[0-9]+", |lex| lex.slice().parse::<u32>().ok())]
    Num(u32),
    /// A run of ASCII letters.
    #[regex(r"[A-Za-z]+")]
    Word(&'a str),
    #[token(":")]
    Colon,
    #[token("-")]
    Dash,
    /// Anything else, such as a comma or an accented letter.
    #[regex(r"[^\sA-Za-z0-9:\-]")]
    Other,
}

/// A token and where it sits in the text.
#[derive(Clone, Debug)]
pub(crate) struct Token<'a> {
    pub(crate) tok: Tok<'a>,
    /// The byte range in the text.
    pub(crate) span: Range<usize>,
}

/// Splits `text`. It never fails: what logos cannot read, such as a number too
/// large to hold, becomes [`Tok::Other`].
pub(crate) fn lex(text: &str) -> Vec<Token<'_>> {
    Tok::lexer(text)
        .spanned()
        .map(|(tok, span)| Token {
            tok: tok.unwrap_or(Tok::Other),
            span,
        })
        .collect()
}
