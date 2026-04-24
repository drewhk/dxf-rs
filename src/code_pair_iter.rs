use crate::{
    CodePair, CodePairSubclassMarker, CodePairTypeString, CodePairValue, DxfError, DxfResult,
    ExpectedType,
};

use crate::code_pair_value::un_escape_ascii_to_unicode;
use crate::helper_functions::*;
use encoding_rs::Encoding;
use memchr::memchr;
use std::io::{Cursor, Read};
use std::str;

/// A compact sink used for code-pair parsing benchmarks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CodePairSummary {
    pub pair_count: usize,
    pub code_sum: i64,
    pub offset_sum: usize,
    pub string_count: usize,
    pub string_bytes: usize,
    pub binary_bytes: usize,
    pub numeric_bits_xor: u64,
}

impl CodePairSummary {
    fn update(&mut self, pair: CodePair) {
        self.pair_count += 1;
        self.code_sum = self.code_sum.wrapping_add(pair.code as i64);
        self.offset_sum = self.offset_sum.wrapping_add(pair.offset);
        match pair.value {
            CodePairValue::Boolean(value) => {
                self.numeric_bits_xor ^= value as u16 as u64;
            }
            CodePairValue::Integer(value) => {
                self.numeric_bits_xor ^= value as u32 as u64;
            }
            CodePairValue::Long(value) => {
                self.numeric_bits_xor ^= value as u64;
            }
            CodePairValue::Short(value) => {
                self.numeric_bits_xor ^= value as u16 as u64;
            }
            CodePairValue::Double(value) => {
                self.numeric_bits_xor ^= value.to_bits();
            }
            CodePairValue::TypeString(value) => {
                self.string_count += 1;
                self.string_bytes += value.as_str().len();
            }
            CodePairValue::SubclassMarker(value) => {
                self.string_count += 1;
                self.string_bytes += value.as_str().len();
            }
            CodePairValue::Str(value) => {
                self.string_count += 1;
                self.string_bytes += value.len();
            }
            CodePairValue::Binary(value) => {
                self.binary_bytes += value.len();
            }
        }
    }
}

fn trim_ascii_whitespace(bytes: &[u8]) -> &[u8] {
    let mut start = 0;
    let mut end = bytes.len();
    while start < end && bytes[start].is_ascii_whitespace() {
        start += 1;
    }
    while start < end && bytes[end - 1].is_ascii_whitespace() {
        end -= 1;
    }
    &bytes[start..end]
}

fn bytes_to_str_for_parse(bytes: &[u8]) -> DxfResult<&str> {
    let bytes = trim_ascii_whitespace(bytes);
    if bytes.is_ascii() {
        Ok(unsafe { str::from_utf8_unchecked(bytes) })
    } else {
        match str::from_utf8(bytes) {
            Ok(v) => Ok(v),
            Err(_) => Err(DxfError::MalformedString),
        }
    }
}

fn parse_i32_bytes(bytes: &[u8], offset: usize) -> DxfResult<i32> {
    match bytes_to_str_for_parse(bytes)?.parse::<i32>() {
        Ok(value) => Ok(value),
        Err(error) => Err(DxfError::ParseIntError(error, offset)),
    }
}

fn parse_i64_bytes(bytes: &[u8], offset: usize) -> DxfResult<i64> {
    match bytes_to_str_for_parse(bytes)?.parse::<i64>() {
        Ok(value) => Ok(value),
        Err(error) => Err(DxfError::ParseIntError(error, offset)),
    }
}

fn parse_f64_bytes(bytes: &[u8], offset: usize) -> DxfResult<f64> {
    match bytes_to_str_for_parse(bytes)?.parse::<f64>() {
        Ok(value) => Ok(value),
        Err(error) => Err(DxfError::ParseFloatError(error, offset)),
    }
}

fn parse_i16_bytes(bytes: &[u8], offset: usize) -> DxfResult<i16> {
    let bytes = trim_ascii_whitespace(bytes);
    let looks_like_float = bytes
        .iter()
        .any(|&b| matches!(b, b'.' | b'e' | b'E'));
    if looks_like_float {
        return Ok(parse_f64_bytes(bytes, offset)? as i16);
    }
    match bytes_to_str_for_parse(bytes)?.parse::<i16>() {
        Ok(value) => Ok(value),
        Err(_) => Ok(parse_f64_bytes(bytes, offset)? as i16),
    }
}

/// Directly returns code pairs; primarily used in tests.
#[cfg(test)]
pub(crate) struct DirectCodePairIter {
    pairs: Vec<CodePair>,
    offset: usize,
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

/// Returns code pairs as read from text. Handles the common text DXF path over an in-memory buffer.
pub(crate) struct TextCodePairIter {
    bytes: Vec<u8>,
    pos: usize,
    string_encoding: &'static Encoding,
    first_line: String,
    read_first_line: bool,
    offset: usize,
}

impl Iterator for TextCodePairIter {
    type Item = DxfResult<CodePair>;
    fn next(&mut self) -> Option<DxfResult<CodePair>> {
        self.read_code_pair()
    }
}

impl TextCodePairIter {
    pub fn new(
        bytes: Vec<u8>,
        pos: usize,
        string_encoding: &'static Encoding,
        first_line: String,
        offset: usize,
    ) -> Self {
        TextCodePairIter {
            bytes,
            pos,
            string_encoding,
            first_line,
            read_first_line: false,
            offset,
        }
    }
    pub fn read_as_utf8(&mut self) {
        self.string_encoding = encoding_rs::UTF_8;
    }
    fn next_line_range(&mut self) -> Option<(usize, usize)> {
        if self.pos >= self.bytes.len() {
            return None;
        }
        let start = self.pos;
        let end = match memchr(b'\n', &self.bytes[start..]) {
            Some(index) => {
                self.pos = start + index + 1;
                start + index
            }
            None => {
                self.pos = self.bytes.len();
                self.bytes.len()
            }
        };
        Some((start, end))
    }
    fn read_code_pair(&mut self) -> Option<DxfResult<CodePair>> {
        // Read code.  If no line is available, fail gracefully.
        if self.read_first_line {
            self.offset += 1;
            let code_offset = self.offset;
            let (start, end) = match self.next_line_range() {
                Some(range) => range,
                None => return None,
            };
            let code_line_bytes = &self.bytes[start..end];
            let code_line_bytes = trim_ascii_whitespace(code_line_bytes);
            if code_line_bytes.is_empty() {
                // might be an empty file only containing a newline
                return None;
            }
            let code = try_into_option!(parse_i32_bytes(code_line_bytes, code_offset));
            return self.read_value_code_pair(code, code_offset);
        } else {
            self.read_first_line = true;

            // .clone() is fine because it'll only ever be called once and the only valid
            // values that might be cloned are: "0" and "999"; all others are errors.
            let code_line = self.first_line.trim();
            if code_line.is_empty() {
            // might be an empty file only containing a newline
                return None;
            }
            let code_offset = self.offset;
            let code = try_into_option!(parse_i32(code_line, code_offset));
            return self.read_value_code_pair(code, code_offset);
        }
    }
    fn read_value_code_pair(&mut self, code: i32, code_offset: usize) -> Option<DxfResult<CodePair>> {
        // Read value.  If no line is available die horribly.
        self.offset += 1;
        let value_offset = self.offset;
        let string_encoding = self.string_encoding;
        let (start, end) = match self.next_line_range() {
            Some(range) => range,
            None => return Some(Err(DxfError::UnexpectedEndOfInput)),
        };
        let line_buffer = &self.bytes[start..end];

        // construct the value pair
        let expected_type = match ExpectedType::new(code) {
            Some(t) => t,
            None => return Some(Err(DxfError::UnexpectedEnumValue(value_offset))),
        };
        let value = match expected_type {
            ExpectedType::Boolean => {
                CodePairValue::Boolean(try_into_option!(parse_i16_bytes(line_buffer, value_offset)))
            }
            ExpectedType::Integer => {
                CodePairValue::Integer(try_into_option!(parse_i32_bytes(line_buffer, value_offset)))
            }
            ExpectedType::Long => {
                CodePairValue::Long(try_into_option!(parse_i64_bytes(line_buffer, value_offset)))
            }
            ExpectedType::Short => {
                CodePairValue::Short(try_into_option!(parse_i16_bytes(line_buffer, value_offset)))
            }
            ExpectedType::Double => {
                CodePairValue::Double(try_into_option!(parse_f64_bytes(line_buffer, value_offset)))
            }
            ExpectedType::Str => {
                let raw_value_bytes = line_buffer.strip_suffix(b"\r").unwrap_or(line_buffer);
                let mut ascii_only = true;
                let mut ascii_plain = true;
                for &b in raw_value_bytes {
                    if b >= 0x80 {
                        ascii_only = false;
                        ascii_plain = false;
                        break;
                    }
                    if b == b'^' || b == b'\\' {
                        ascii_plain = false;
                    }
                }
                if ascii_only {
                    let raw_value = unsafe { str::from_utf8_unchecked(raw_value_bytes) };
                    if let Some(value) = tokenized_string_code_pair_value(code, raw_value) {
                        return Some(Ok(CodePair::new(code, value, code_offset)));
                    }
                }
                if ascii_plain {
                    let value_line =
                        unsafe { str::from_utf8_unchecked(raw_value_bytes) }.to_owned();
                    return Some(Ok(CodePair::new(
                        code,
                        CodePairValue::Str(value_line),
                        code_offset,
                    )));
                }

                let value_line = match decode_line(raw_value_bytes, string_encoding) {
                    Ok(v) => v,
                    Err(e) => return Some(Err(e)),
                };
                let value_line = if string_encoding == encoding_rs::WINDOWS_1252 {
                    un_escape_ascii_to_unicode(value_line.as_ref())
                } else {
                    value_line
                };
                let value_line = CodePairValue::un_escape_string(value_line.as_ref());
                CodePairValue::Str(value_line.into_owned())
            }
            ExpectedType::Binary => {
                let mut data = vec![];
                let hex_bytes = trim_ascii_whitespace(line_buffer);
                let hex_str = if hex_bytes.is_ascii() {
                    unsafe { str::from_utf8_unchecked(hex_bytes) }
                } else {
                    match str::from_utf8(hex_bytes) {
                        Ok(v) => v,
                        Err(_) => return Some(Err(DxfError::MalformedString)),
                    }
                };
                match parse_hex_string(hex_str, &mut data, value_offset) {
                    Ok(()) => CodePairValue::Binary(data),
                    Err(e) => return Some(Err(e)),
                }
            }
        };

        Some(Ok(CodePair::new(code, value, code_offset)))
    }
}

pub(crate) fn new_code_pair_iter_from_reader<T>(
    mut reader: T,
    string_encoding: &'static Encoding,
    first_line: String,
) -> DxfResult<TextCodePairIter>
where
    T: Read,
{
    if first_line == "AutoCAD Binary DXF" {
        return Err(DxfError::InvalidBinaryFile);
    }
    let mut bytes = vec![];
    reader.read_to_end(&mut bytes)?;
    Ok(TextCodePairIter::new(bytes, 0, string_encoding, first_line, 1))
}

pub(crate) fn new_code_pair_iter_from_bytes(
    bytes: Vec<u8>,
    string_encoding: &'static Encoding,
) -> DxfResult<TextCodePairIter> {
    let (first_line, start_pos) = {
        let mut cursor = Cursor::new(bytes.as_slice());
        let first_line = read_line(&mut cursor, true, string_encoding)?;
        (first_line, cursor.position() as usize)
    };
    if first_line == "AutoCAD Binary DXF" {
        return Err(DxfError::InvalidBinaryFile);
    }
    Ok(TextCodePairIter::new(
        bytes,
        start_pos,
        string_encoding,
        first_line,
        1,
    ))
}

#[doc(hidden)]
pub fn parse_code_pairs_with_encoding<T>(
    reader: &mut T,
    encoding: &'static Encoding,
) -> DxfResult<CodePairSummary>
where
    T: Read + ?Sized,
{
    let first_line = read_line(reader, true, encoding)?;
    let iter = new_code_pair_iter_from_reader(reader, encoding, first_line)?;
    let mut summary = CodePairSummary::default();
    for pair in iter {
        summary.update(pair?);
    }
    Ok(summary)
}

#[doc(hidden)]
pub fn parse_code_pairs_from_bytes_with_encoding(
    bytes: Vec<u8>,
    encoding: &'static Encoding,
) -> DxfResult<CodePairSummary> {
    let iter = new_code_pair_iter_from_bytes(bytes, encoding)?;
    let mut summary = CodePairSummary::default();
    for pair in iter {
        summary.update(pair?);
    }
    Ok(summary)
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
    use crate::code_pair_iter::TextCodePairIter;
    use crate::CodePair;

    use super::DirectCodePairIter;

    fn read_in_text(data: &str) -> CodePair {
        let mut reader = TextCodePairIter {
            bytes: data.as_bytes().to_vec(),
            pos: 0,
            string_encoding: encoding_rs::WINDOWS_1252,
            first_line: String::from("not-important"),
            read_first_line: true,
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
