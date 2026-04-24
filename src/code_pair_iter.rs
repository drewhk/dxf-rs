use crate::{
    CodePair, CodePairSubclassMarker, CodePairTypeString, CodePairValue, DxfError, DxfResult,
    ExpectedType,
};

use crate::code_pair_value::un_escape_ascii_to_unicode;
use crate::helper_functions::*;
use encoding_rs::Encoding;
use std::io::{BufRead, Cursor, Read};
use std::str;

pub(crate) trait CodePairIter: Iterator<Item = DxfResult<CodePair>> {
    fn read_as_utf8(&mut self);
}

/// Directly returns code pairs; primarily used in tests.
#[cfg(test)]
pub(crate) struct DirectCodePairIter {
    pairs: Vec<CodePair>,
    offset: usize,
}

#[cfg(test)]
impl CodePairIter for DirectCodePairIter {
    fn read_as_utf8(&mut self) {
        // noop
    }
}

#[cfg(test)]
impl Iterator for DirectCodePairIter {
    type Item = DxfResult<CodePair>;
    fn next(&mut self) -> Option<DxfResult<CodePair>> {
        if self.offset < self.pairs.len() {
            let pair = self.pairs[self.offset].clone();
            self.offset += 1;
            return Some(Ok(pair));
        }

        None
    }
}

#[cfg(test)]
impl DirectCodePairIter {
    pub(crate) fn new(pairs: Vec<CodePair>) -> Self {
        DirectCodePairIter { pairs, offset: 0 }
    }
}

/// Returns code pairs as read from text.  Handles the most common DXF files and when parsed from strings.
pub(crate) struct TextCodePairIter<T: BufRead> {
    reader: T,
    string_encoding: &'static Encoding,
    first_line: String,
    read_first_line: bool,
    line_buffer: Vec<u8>,
    offset: usize,
}

impl<T: BufRead> CodePairIter for TextCodePairIter<T> {
    fn read_as_utf8(&mut self) {
        self.string_encoding = encoding_rs::UTF_8;
    }
}

impl<T: BufRead> Iterator for TextCodePairIter<T> {
    type Item = DxfResult<CodePair>;
    fn next(&mut self) -> Option<DxfResult<CodePair>> {
        self.read_code_pair()
    }
}

impl<T: BufRead> TextCodePairIter<T> {
    pub fn new(
        reader: T,
        string_encoding: &'static Encoding,
        first_line: String,
        offset: usize,
    ) -> Self {
        TextCodePairIter {
            reader,
            string_encoding,
            first_line,
            read_first_line: false,
            line_buffer: Vec::new(),
            offset,
        }
    }
    fn read_code_pair(&mut self) -> Option<DxfResult<CodePair>> {
        // Read code.  If no line is available, fail gracefully.
        let code_line;
        if self.read_first_line {
            self.offset += 1;
            if let Err(e) = read_line_bytes_into(&mut self.reader, true, &mut self.line_buffer) {
                return Some(Err(e));
            }
            code_line = match str::from_utf8(&self.line_buffer) {
                Ok(v) => v.trim(),
                Err(_) => return Some(Err(DxfError::MalformedString)),
            };
        } else {
            self.read_first_line = true;

            // .clone() is fine because it'll only ever be called once and the only valid
            // values that might be cloned are: "0" and "999"; all others are errors.
            code_line = self.first_line.trim();
        };
        if code_line.is_empty() {
            // might be an empty file only containing a newline
            return None;
        }

        let code_offset = self.offset;
        let code = try_into_option!(parse_i32(code_line, code_offset));

        // Read value.  If no line is available die horribly.
        self.offset += 1;
        if let Err(e) = read_line_bytes_into(&mut self.reader, false, &mut self.line_buffer) {
            return Some(Err(e));
        }

        // construct the value pair
        let expected_type = match ExpectedType::new(code) {
            Some(t) => t,
            None => return Some(Err(DxfError::UnexpectedEnumValue(self.offset))),
        };
        let value_str = || match str::from_utf8(&self.line_buffer) {
            Ok(v) => Ok(v),
            Err(_) => Err(DxfError::MalformedString),
        };
        let value = match expected_type {
            ExpectedType::Boolean => CodePairValue::Boolean(try_into_option!(parse_i16(
                try_into_option!(value_str()),
                self.offset
            ))),
            ExpectedType::Integer => CodePairValue::Integer(try_into_option!(parse_i32(
                try_into_option!(value_str()),
                self.offset
            ))),
            ExpectedType::Long => CodePairValue::Long(try_into_option!(parse_i64(
                try_into_option!(value_str()),
                self.offset
            ))),
            ExpectedType::Short => CodePairValue::Short(try_into_option!(parse_i16(
                try_into_option!(value_str()),
                self.offset
            ))),
            ExpectedType::Double => CodePairValue::Double(try_into_option!(parse_f64(
                try_into_option!(value_str()),
                self.offset
            ))),
            ExpectedType::Str => {
                let raw_value_bytes = self
                    .line_buffer
                    .strip_suffix(b"\r")
                    .unwrap_or(&self.line_buffer);
                if let Ok(raw_value) = str::from_utf8(raw_value_bytes) {
                    if let Some(value) = tokenized_string_code_pair_value(code, raw_value) {
                        return Some(Ok(CodePair::new(code, value, code_offset)));
                    }
                }
                if raw_value_bytes.is_ascii()
                    && !raw_value_bytes.contains(&b'^')
                    && !raw_value_bytes.contains(&b'\\')
                {
                    let value_line = match str::from_utf8(raw_value_bytes) {
                        Ok(v) => v.to_owned(),
                        Err(_) => return Some(Err(DxfError::MalformedString)),
                    };
                    return Some(Ok(CodePair::new(
                        code,
                        CodePairValue::Str(value_line),
                        code_offset,
                    )));
                }

                let value_line = match decode_line(raw_value_bytes, self.string_encoding) {
                    Ok(v) => v,
                    Err(e) => return Some(Err(e)),
                };
                let value_line = if self.string_encoding == encoding_rs::WINDOWS_1252 {
                    un_escape_ascii_to_unicode(value_line.as_ref())
                } else {
                    value_line
                };
                let value_line = CodePairValue::un_escape_string(value_line.as_ref());
                CodePairValue::Str(value_line.into_owned())
            }
            ExpectedType::Binary => {
                let mut data = vec![];
                match parse_hex_string(try_into_option!(value_str()).trim(), &mut data, self.offset)
                {
                    Ok(()) => CodePairValue::Binary(data),
                    Err(e) => return Some(Err(e)),
                }
            }
        };

        Some(Ok(CodePair::new(code, value, code_offset)))
    }
}

/// Returns code pairs as read from a binary file.  Usually created _after_ the first line of a file has been read.
pub(crate) struct BinaryCodePairIter<T: Read> {
    reader: T,
    code_size_detection_complete: bool,
    codes_are_two_bytes: bool,
    offset: usize,
}

impl<T: Read> CodePairIter for BinaryCodePairIter<T> {
    fn read_as_utf8(&mut self) {
        // noop
    }
}

impl<T: Read> Iterator for BinaryCodePairIter<T> {
    type Item = DxfResult<CodePair>;
    fn next(&mut self) -> Option<DxfResult<CodePair>> {
        self.read_code_pair()
    }
}

impl<T: Read> BinaryCodePairIter<T> {
    pub fn new(reader: T, offset: usize) -> Self {
        BinaryCodePairIter {
            reader,
            code_size_detection_complete: false,
            codes_are_two_bytes: false,
            offset,
        }
    }
    fn read_code_pair(&mut self) -> Option<DxfResult<CodePair>> {
        // Read code.  If no data is available, fail gracefully.
        let mut code = match read_u8(&mut self.reader) {
            Some(Ok(c)) => i32::from(c),
            Some(Err(e)) => return Some(Err(DxfError::IoError(e))),
            None => return None,
        };
        self.offset += 1;

        // If reading a larger code and no data is available, die horribly.
        if self.codes_are_two_bytes {
            // post R13 codes are 2 bytes, read the second byte of the code
            let high_byte = i32::from(try_from_dxf_result!(read_u8_strict(&mut self.reader)));
            code += high_byte << 8;
            self.offset += 1;
        } else if code == 255 {
            // pre R13 codes are either 1 or 3 bytes
            code = i32::from(try_from_dxf_result!(read_i16(&mut self.reader)));
            self.offset += 2;
        }

        // Read value.  If no data is available die horribly.
        let expected_type = match ExpectedType::new(code) {
            Some(t) => t,
            None => return Some(Err(DxfError::UnexpectedEnumValue(self.offset))),
        };
        let (value, read_bytes) = match expected_type {
            ExpectedType::Boolean => {
                // after R13 bools are encoded as a single byte
                let (b_value, read_bytes) = if self.codes_are_two_bytes {
                    (
                        i16::from(try_from_dxf_result!(read_u8_strict(&mut self.reader))),
                        1,
                    )
                } else {
                    (try_from_dxf_result!(read_i16(&mut self.reader)), 2)
                };
                (CodePairValue::Boolean(b_value), read_bytes)
            }
            ExpectedType::Integer => (
                CodePairValue::Integer(try_from_dxf_result!(read_i32(&mut self.reader))),
                4,
            ),
            ExpectedType::Long => (
                CodePairValue::Long(try_from_dxf_result!(read_i64(&mut self.reader))),
                8,
            ),
            ExpectedType::Short => (
                CodePairValue::Short(try_from_dxf_result!(read_i16(&mut self.reader))),
                2,
            ),
            ExpectedType::Double => (
                CodePairValue::Double(try_from_dxf_result!(read_f64(&mut self.reader))),
                8,
            ),
            ExpectedType::Str => {
                let mut value = try_from_dxf_result!(self.read_string_binary());
                if !self.code_size_detection_complete && code == 0 && value.is_empty() {
                    // If this is the first pair being read and the code is 0, the only valid string value is "SECTION".
                    // If the read value is instead empty, that means the string reader found a single 0x00 byte which
                    // indicates that this is a post R13 binary file where codes are always read as 2 bytes.  The 0x00
                    // byte was really the second byte of {0x00, 0x00}, so we need to do one more string read to catch
                    // the reader up.
                    self.codes_are_two_bytes = true;
                    self.offset += 1; // account for the NULL byte that was interpreted as an empty string
                    value = try_from_dxf_result!(self.read_string_binary()); // now read the actual value
                }
                let value = if let Some(value) = tokenized_string_code_pair_value(code, &value) {
                    value
                } else {
                    CodePairValue::Str(CodePairValue::un_escape_string(&value).into_owned())
                };
                let read_bytes = value_string_len(&value); // +1 to account for the NULL terminator
                (value, read_bytes)
            }
            ExpectedType::Binary => {
                let length = try_from_dxf_result!(read_u8_strict(&mut self.reader)) as usize;
                let mut data = vec![];
                for _ in 0..length {
                    data.push(try_from_dxf_result!(read_u8_strict(&mut self.reader)));
                }

                (CodePairValue::Binary(data), length + 1) // +1 to account for initial length byte
            }
        };
        self.offset += read_bytes;
        self.code_size_detection_complete = true;

        Some(Ok(CodePair::new(code, value, self.offset)))
    }
    fn read_string_binary(&mut self) -> DxfResult<String> {
        let mut s = String::new();
        loop {
            match read_u8(&mut self.reader) {
                Some(Ok(0)) => break,
                Some(Ok(c)) => s.push(c as char),
                Some(Err(e)) => return Err(DxfError::IoError(e)),
                None => return Err(DxfError::UnexpectedEndOfInput),
            }
        }

        Ok(s)
    }
}

//---------------------------

pub(crate) fn new_code_pair_iter_from_reader<T>(
    mut reader: T,
    string_encoding: &'static Encoding,
    first_line: String,
) -> DxfResult<Box<dyn CodePairIter>>
where
    T: Read,
{
    let mut bytes = vec![];
    reader.read_to_end(&mut bytes)?;
    let mut cursor = Cursor::new(bytes);
    let iter: Box<dyn CodePairIter> = match &*first_line {
        "AutoCAD Binary DXF" => {
            // swallow 0x1A,0x00
            assert_or_err!(
                try_option_io_result_into_err!(read_u8(&mut cursor)),
                0x1A,
                18
            );
            assert_or_err!(
                try_option_io_result_into_err!(read_u8(&mut cursor)),
                0x00,
                19
            );
            Box::new(BinaryCodePairIter::new(cursor, 20))
        }
        _ => Box::new(TextCodePairIter::new(
            cursor,
            string_encoding,
            first_line,
            1,
        )),
    };
    Ok(iter)
}

fn tokenized_string_code_pair_value(code: i32, value: &str) -> Option<CodePairValue> {
    match code {
        0 => Some(CodePairValue::TypeString(tokenize_type_string(value))),
        100 => Some(CodePairValue::SubclassMarker(tokenize_subclass_marker(
            value,
        ))),
        _ => None,
    }
}

fn value_string_len(value: &CodePairValue) -> usize {
    match value {
        CodePairValue::TypeString(s) => s.as_str().len() + 1,
        CodePairValue::SubclassMarker(s) => s.as_str().len() + 1,
        CodePairValue::Str(s) => s.len() + 1,
        _ => unreachable!("expected string value"),
    }
}

fn tokenize_type_string(value: &str) -> CodePairTypeString {
    match value {
        "EOF" => CodePairTypeString::Eof,
        "SECTION" => CodePairTypeString::Section,
        "ENDSEC" => CodePairTypeString::EndSec,
        "TABLE" => CodePairTypeString::Table,
        "ENDTAB" => CodePairTypeString::EndTab,
        "BLOCK" => CodePairTypeString::Block,
        "ENDBLK" => CodePairTypeString::EndBlk,
        "LINE" => CodePairTypeString::Line,
        "POINT" => CodePairTypeString::Point,
        "LWPOLYLINE" => CodePairTypeString::LwPolyline,
        "TEXT" => CodePairTypeString::Text,
        "MTEXT" => CodePairTypeString::MText,
        "INSERT" => CodePairTypeString::Insert,
        "VERTEX" => CodePairTypeString::Vertex,
        "SEQEND" => CodePairTypeString::SeqEnd,
        "ARC" => CodePairTypeString::Arc,
        "CIRCLE" => CodePairTypeString::Circle,
        "ATTRIB" => CodePairTypeString::Attrib,
        "ATTDEF" => CodePairTypeString::AttDef,
        "POLYLINE" => CodePairTypeString::Polyline,
        "DICTIONARY" => CodePairTypeString::Dictionary,
        "BLOCK_RECORD" => CodePairTypeString::BlockRecord,
        "IMAGE" => CodePairTypeString::Image,
        "IMAGEDEF" => CodePairTypeString::ImageDef,
        "XRECORD" => CodePairTypeString::XRecord,
        "LAYER" => CodePairTypeString::Layer,
        "LTYPE" => CodePairTypeString::LType,
        "STYLE" => CodePairTypeString::Style,
        "VIEW" => CodePairTypeString::View,
        "VPORT" => CodePairTypeString::VPort,
        "APPID" => CodePairTypeString::AppId,
        "DIMSTYLE" => CodePairTypeString::DimStyle,
        "UCS" => CodePairTypeString::Ucs,
        "MLINESTYLE" => CodePairTypeString::MLineStyle,
        "LAYOUT" => CodePairTypeString::Layout,
        "MATERIAL" => CodePairTypeString::Material,
        "SUNSTUDY" => CodePairTypeString::SunStudy,
        "SORTENTSTABLE" => CodePairTypeString::SortEntsTable,
        _ => CodePairTypeString::Other(value.to_owned()),
    }
}

fn tokenize_subclass_marker(value: &str) -> CodePairSubclassMarker {
    match value {
        "AcDbEntity" => CodePairSubclassMarker::AcDbEntity,
        "AcDbLine" => CodePairSubclassMarker::AcDbLine,
        "AcDbPolyline" => CodePairSubclassMarker::AcDbPolyline,
        "AcDbPoint" => CodePairSubclassMarker::AcDbPoint,
        "AcDbText" => CodePairSubclassMarker::AcDbText,
        "AcDbMText" => CodePairSubclassMarker::AcDbMText,
        "AcDbProxyObject" => CodePairSubclassMarker::AcDbProxyObject,
        "AcDbDictionary" => CodePairSubclassMarker::AcDbDictionary,
        "AcDbBlockReference" => CodePairSubclassMarker::AcDbBlockReference,
        "AcDbCircle" => CodePairSubclassMarker::AcDbCircle,
        "AcDbArc" => CodePairSubclassMarker::AcDbArc,
        "AcDbSymbolTable" => CodePairSubclassMarker::AcDbSymbolTable,
        "AcDbSymbolTableRecord" => CodePairSubclassMarker::AcDbSymbolTableRecord,
        "AcDbLayerTableRecord" => CodePairSubclassMarker::AcDbLayerTableRecord,
        "AcDbBlockBegin" => CodePairSubclassMarker::AcDbBlockBegin,
        "AcDbBlockEnd" => CodePairSubclassMarker::AcDbBlockEnd,
        "AcDbVertex" => CodePairSubclassMarker::AcDbVertex,
        "AcDb2dVertex" => CodePairSubclassMarker::AcDb2dVertex,
        "AcDb2dPolyline" => CodePairSubclassMarker::AcDb2dPolyline,
        "AcDb3dPolyline" => CodePairSubclassMarker::AcDb3dPolyline,
        "AcDb3dPolylineVertex" => CodePairSubclassMarker::AcDb3dPolylineVertex,
        "AcDbAlignedDimension" => CodePairSubclassMarker::AcDbAlignedDimension,
        "AcDbRotatedDimension" => CodePairSubclassMarker::AcDbRotatedDimension,
        "AcDbRadialDimension" => CodePairSubclassMarker::AcDbRadialDimension,
        "AcDbDiametricDimension" => CodePairSubclassMarker::AcDbDiametricDimension,
        "AcDb3PointAngularDimension" => CodePairSubclassMarker::AcDb3PointAngularDimension,
        "AcDbOrdinateDimension" => CodePairSubclassMarker::AcDbOrdinateDimension,
        "AcDbLayout" => CodePairSubclassMarker::AcDbLayout,
        "AcDbXrecord" => CodePairSubclassMarker::AcDbXrecord,
        "AcDbDataTable" => CodePairSubclassMarker::AcDbDataTable,
        "AcDbLightList" => CodePairSubclassMarker::AcDbLightList,
        "AcDbSectionSettings" => CodePairSubclassMarker::AcDbSectionSettings,
        "AcDbSunStudy" => CodePairSubclassMarker::AcDbSunStudy,
        "AcDbRasterImageDef" => CodePairSubclassMarker::AcDbRasterImageDef,
        "AcDbFilter" => CodePairSubclassMarker::AcDbFilter,
        "AcDbLayerFilter" => CodePairSubclassMarker::AcDbLayerFilter,
        _ => CodePairSubclassMarker::Other(value.to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use crate::code_pair_iter::{BinaryCodePairIter, TextCodePairIter};
    use crate::CodePair;

    use super::DirectCodePairIter;

    fn read_in_binary(codes_are_two_bytes: bool, data: Vec<u8>) -> CodePair {
        let mut reader = BinaryCodePairIter {
            reader: data.as_slice(),
            code_size_detection_complete: true,
            codes_are_two_bytes,
            offset: 0,
        };
        reader.read_code_pair().unwrap().unwrap()
    }

    #[test]
    fn read_string_in_binary() {
        // code 0x0001, value 0x41 = "A", NUL
        let pair = read_in_binary(true, vec![0x01, 0x00, 0x41, 0x00]);
        assert_eq!(1, pair.code);
        assert_eq!("A", pair.assert_string().expect("should be a string"));
    }

    #[test]
    fn read_binary_chunk_in_binary() {
        // code 0x136, length 2, data [0x01, 0x02]
        let pair = read_in_binary(true, vec![0x36, 0x01, 0x02, 0x01, 0x02]);
        assert_eq!(310, pair.code);
        assert_eq!(
            vec![0x01, 0x02],
            pair.assert_binary().expect("should be binary")
        );
    }

    fn read_in_text(data: &str) -> CodePair {
        let mut reader = TextCodePairIter::<&[u8]> {
            reader: data.as_bytes(),
            string_encoding: encoding_rs::WINDOWS_1252,
            first_line: String::from("not-important"),
            read_first_line: true,
            line_buffer: Vec::new(),
            offset: 0,
        };
        reader.read_code_pair().unwrap().unwrap()
    }

    #[test]
    fn read_binary_chunk_in_ascii() {
        let pair = read_in_text("310\r\n0102");
        assert_eq!(310, pair.code);
        assert_eq!(
            vec![0x01, 0x02],
            pair.assert_binary().expect("should be binary")
        );
    }

    #[test]
    fn read_code_450_in_binary() {
        // code 450 = 0x1C2, value = 37 (0x25)
        let pair = read_in_binary(true, vec![0xC2, 0x01, 0x25, 0x00, 0x00, 0x00]);
        assert_eq!(450, pair.code);
        assert_eq!(37, pair.assert_i32().expect("should be int"));
    }

    #[test]
    fn read_code_pairs_directly() {
        // really just a smoke test to verify the direct code pair reader
        let mut reader = DirectCodePairIter::new(vec![
            CodePair::new_f64(10, 1.0),
            CodePair::new_str(1, "abc"),
        ]);
        assert_eq!(
            Some(CodePair::new_f64(10, 1.0)),
            reader.next().unwrap().ok()
        );
        assert_eq!(
            Some(CodePair::new_str(1, "abc")),
            reader.next().unwrap().ok()
        );
        assert!(reader.next().is_none());
    }
}
