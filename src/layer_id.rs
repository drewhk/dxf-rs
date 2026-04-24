use std::fmt::{self, Display, Formatter};

use crate::{Drawing, Handle};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serialize", derive(serde::Serialize, serde::Deserialize))]
pub enum LayerId {
    #[default]
    Zero,
    Named(String),
    Handle(Handle),
}

impl LayerId {
    pub fn zero() -> Self {
        LayerId::Zero
    }
    pub fn named(name: impl Into<String>) -> Self {
        let name = name.into();
        if name.is_empty() || name == "0" {
            LayerId::Zero
        } else {
            LayerId::Named(name)
        }
    }
    pub fn handle(handle: Handle) -> Self {
        if handle.is_empty() {
            LayerId::Zero
        } else {
            LayerId::Handle(handle)
        }
    }
    pub fn is_zero(&self) -> bool {
        matches!(self, LayerId::Zero)
    }
    pub fn name<'a>(&'a self, drawing: &'a Drawing) -> Option<&'a str> {
        drawing.layer_name(self)
    }
}

impl Display for LayerId {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            LayerId::Zero => f.write_str("0"),
            LayerId::Named(name) => f.write_str(name),
            LayerId::Handle(handle) => f.write_str(&handle.as_string()),
        }
    }
}
