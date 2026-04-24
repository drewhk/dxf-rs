use std::fmt::{self, Display, Formatter};

use crate::{Drawing, Handle};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serialize", derive(serde::Serialize, serde::Deserialize))]
pub enum LineTypeId {
    #[default]
    ByLayer,
    ByBlock,
    Named(String),
    Handle(Handle),
}

impl LineTypeId {
    pub fn by_layer() -> Self {
        LineTypeId::ByLayer
    }
    pub fn by_block() -> Self {
        LineTypeId::ByBlock
    }
    pub fn named(name: impl Into<String>) -> Self {
        match name.into().as_str() {
            "BYLAYER" => LineTypeId::ByLayer,
            "BYBLOCK" => LineTypeId::ByBlock,
            name => LineTypeId::Named(name.to_string()),
        }
    }
    pub fn handle(handle: Handle) -> Self {
        if handle.is_empty() {
            LineTypeId::ByLayer
        } else {
            LineTypeId::Handle(handle)
        }
    }
    pub fn name<'a>(&'a self, drawing: &'a Drawing) -> Option<&'a str> {
        drawing.line_type_name(self)
    }
}

impl Display for LineTypeId {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            LineTypeId::ByLayer => f.write_str("BYLAYER"),
            LineTypeId::ByBlock => f.write_str("BYBLOCK"),
            LineTypeId::Named(name) => f.write_str(name),
            LineTypeId::Handle(handle) => f.write_str(&handle.as_string()),
        }
    }
}
