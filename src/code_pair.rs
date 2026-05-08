use std::fmt;
use std::fmt::{Debug, Display, Formatter};
use std::borrow::Cow;

use byteorder::{BigEndian, ByteOrder};

use crate::{CodePairValue, DxfError, DxfResult, Handle};

use crate::helper_functions::parse_hex_string;

/// The basic primitive of a DXF file; a code indicating the type of the data contained, and the
/// data itself.
#[derive(Clone)]
pub struct CodePair<'a> {
    pub code: i32,
    pub value: CodePairValue<'a>,
    pub offset: usize,
}

impl<'a> CodePair<'a> {
    pub fn new(code: i32, value: CodePairValue<'a>, offset: usize) -> Self {
        CodePair {
            code,
            value,
            offset,
        }
    }
    pub fn new_str(code: i32, val: &str) -> Self {
        CodePair::new(code, CodePairValue::Str(Cow::Owned(val.to_string())), 0)
    }
    pub fn new_string(code: i32, val: &str) -> Self {
        CodePair::new(code, CodePairValue::Str(Cow::Owned(val.to_string())), 0)
    }
    pub fn new_binary(code: i32, val: Vec<u8>) -> Self {
        CodePair::new(code, CodePairValue::Binary(Cow::Owned(val)), 0)
    }
    pub fn new_i16(code: i32, val: i16) -> Self {
        CodePair::new(code, CodePairValue::Short(val), 0)
    }
    pub fn new_f64(code: i32, val: f64) -> Self {
        CodePair::new(code, CodePairValue::Double(val), 0)
    }
    pub fn new_i64(code: i32, val: i64) -> Self {
        CodePair::new(code, CodePairValue::Long(val), 0)
    }
    pub fn new_i32(code: i32, val: i32) -> Self {
        CodePair::new(code, CodePairValue::Integer(val), 0)
    }
    pub fn new_bool(code: i32, val: bool) -> Self {
        CodePair::new(code, CodePairValue::Boolean(if val { 1 } else { 0 }), 0)
    }
    pub fn assert_bool(&self) -> DxfResult<bool> {
        match self.value {
            CodePairValue::Boolean(s) => Ok(s != 0),
            _ => Err(DxfError::WrongValueType(self.offset)),
        }
    }
    pub fn assert_i64(&self) -> DxfResult<i64> {
        match self.value {
            CodePairValue::Long(l) => Ok(l),
            _ => Err(DxfError::WrongValueType(self.offset)),
        }
    }
    pub fn assert_i32(&self) -> DxfResult<i32> {
        match self.value {
            CodePairValue::Integer(i) => Ok(i),
            _ => Err(DxfError::WrongValueType(self.offset)),
        }
    }
    pub fn assert_f64(&self) -> DxfResult<f64> {
        match self.value {
            CodePairValue::Double(f) => Ok(f),
            _ => Err(DxfError::WrongValueType(self.offset)),
        }
    }
    pub fn assert_string(&self) -> DxfResult<String> {
        match self.value {
            CodePairValue::TypeString(ref s) => Ok(s.as_str().to_string()),
            CodePairValue::SubclassMarker(ref s) => Ok(s.as_str().to_string()),
            CodePairValue::Str(ref s) => Ok(s.as_ref().to_string()),
            _ => Err(DxfError::WrongValueType(self.offset)),
        }
    }
    pub fn into_string(self) -> DxfResult<String> {
        match self.value {
            CodePairValue::TypeString(s) => Ok(s.as_str().to_string()),
            CodePairValue::SubclassMarker(s) => Ok(s.as_str().to_string()),
            CodePairValue::Str(s) => Ok(s.into_owned()),
            _ => Err(DxfError::WrongValueType(self.offset)),
        }
    }
    pub fn assert_str(&self) -> DxfResult<&str> {
        match self.value {
            CodePairValue::TypeString(ref s) => Ok(s.as_str()),
            CodePairValue::SubclassMarker(ref s) => Ok(s.as_str()),
            CodePairValue::Str(ref s) => Ok(s.as_ref()),
            _ => Err(DxfError::WrongValueType(self.offset)),
        }
    }
    pub fn assert_binary(&self) -> DxfResult<Vec<u8>> {
        match self.value {
            CodePairValue::Binary(ref b) => Ok(b.as_ref().to_vec()),
            _ => Err(DxfError::WrongValueType(self.offset)),
        }
    }
    pub fn assert_i16(&self) -> DxfResult<i16> {
        match self.value {
            CodePairValue::Boolean(s) => Ok(s),
            CodePairValue::Short(s) => Ok(s),
            _ => Err(DxfError::WrongValueType(self.offset)),
        }
    }
    pub(crate) fn into_owned(self) -> CodePair<'static> {
        let value = match self.value {
            CodePairValue::Boolean(v) => CodePairValue::Boolean(v),
            CodePairValue::Integer(v) => CodePairValue::Integer(v),
            CodePairValue::Long(v) => CodePairValue::Long(v),
            CodePairValue::Short(v) => CodePairValue::Short(v),
            CodePairValue::Double(v) => CodePairValue::Double(v),
            CodePairValue::TypeString(v) => CodePairValue::TypeString(v),
            CodePairValue::SubclassMarker(v) => CodePairValue::SubclassMarker(v),
            CodePairValue::Str(v) => CodePairValue::Str(Cow::Owned(v.into_owned())),
            CodePairValue::Binary(v) => CodePairValue::Binary(Cow::Owned(v.into_owned())),
        };
        CodePair::new(self.code, value, self.offset)
    }
}

impl CodePair<'_> {
    pub(crate) fn as_handle(&self) -> DxfResult<Handle> {
        let mut bytes = vec![];
        parse_hex_string(self.assert_str()?.trim(), &mut bytes, self.offset)?;
        while bytes.len() < 8 {
            bytes.insert(0, 0);
        }
        Ok(Handle(BigEndian::read_u64(&bytes)))
    }
}

impl Debug for CodePair<'_> {
    fn fmt(&self, f: &mut Formatter) -> fmt::Result {
        write!(f, "[@{}]{}/{:?}", self.offset, self.code, &self.value)
    }
}

impl Display for CodePair<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.code, &self.value)
    }
}

impl PartialEq for CodePair<'_> {
    fn eq(&self, other: &CodePair<'_>) -> bool {
        // not comparing offsets
        self.code == other.code && self.value == other.value
    }
}

#[cfg(test)]
mod tests {
    use crate::{CodePair, Handle};

    #[test]
    fn as_handle() {
        assert_eq!(Handle(0x00), CodePair::new_str(0, "0").as_handle().unwrap());
        assert_eq!(Handle(0x01), CodePair::new_str(0, "1").as_handle().unwrap());
        assert_eq!(
            Handle(0xABCD),
            CodePair::new_str(0, "ABCD").as_handle().unwrap()
        );
        assert_eq!(
            Handle(0xABCDABCD),
            CodePair::new_str(0, "ABCDABCD").as_handle().unwrap()
        );
        assert_eq!(
            Handle(0xABCDABCDABCDABCD),
            CodePair::new_str(0, "ABCDABCDABCDABCD")
                .as_handle()
                .unwrap()
        );
        assert_eq!(
            Handle(0xAB),
            CodePair::new_str(0, "  AB  ").as_handle().unwrap()
        );
    }

    #[test]
    fn impl_debug() {
        assert_eq!("[@0]0/str", format!("{:?}", CodePair::new_str(0, "str")));
    }

    #[test]
    fn impl_display() {
        assert_eq!("0/str", format!("{}", CodePair::new_str(0, "str")));
    }
}
