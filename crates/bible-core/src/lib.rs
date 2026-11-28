//! Core Bible types shared by the app and the data pipeline.

/// A Bible translation (e.g. WEB, KJV).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Translation {
    pub id: String,
    pub abbreviation: String,
    pub name: String,
    pub language: String,
}

/// A parsed chapter, preserving USFM paragraph markers so the renderer can
/// reproduce the reader markup exactly.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chapter {
    pub book_usfm: String,
    pub book_name: String,
    pub number: u16,
    pub blocks: Vec<Block>,
}

/// One USFM paragraph/poetry/heading block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    /// USFM marker without the backslash, e.g. `p`, `pi`, `li1`, `s1`, `b`.
    pub marker: String,
    /// Verse spans inside the block.
    pub verses: Vec<Verse>,
    /// Heading text for `s*` blocks.
    pub heading: Option<String>,
}

/// A single verse span.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verse {
    /// USFM verse id, e.g. `GEN.1.1`.
    pub usfm: String,
    /// Printed verse number, if this span starts a verse.
    pub label: Option<u16>,
    pub text: String,
}
