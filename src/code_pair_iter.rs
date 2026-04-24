use crate::{
    CodePair, CodePairSubclassMarker, CodePairTypeString, CodePairValue, DxfError, DxfResult,
    ExpectedType,
};

use crate::code_pair_value::un_escape_ascii_to_unicode;
use crate::helper_functions::*;
use encoding_rs::Encoding;
use std::io::{BufRead, Cursor, Read};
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

/// Returns code pairs as read from text.  Handles the most common DXF files and when parsed from strings.
pub(crate) struct TextCodePairIter<T: BufRead> {
    reader: T,
    string_encoding: &'static Encoding,
    first_line: String,
    read_first_line: bool,
    line_buffer: Vec<u8>,
    offset: usize,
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
    pub fn read_as_utf8(&mut self) {
        self.string_encoding = encoding_rs::UTF_8;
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
                let mut ascii_plain = true;
                for &b in raw_value_bytes {
                    if b >= 0x80 || b == b'^' || b == b'\\' {
                        ascii_plain = false;
                        break;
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

pub(crate) fn new_code_pair_iter_from_reader<T>(
    mut reader: T,
    string_encoding: &'static Encoding,
    first_line: String,
) -> DxfResult<TextCodePairIter<Cursor<Vec<u8>>>>
where
    T: Read,
{
    if first_line == "AutoCAD Binary DXF" {
        return Err(DxfError::InvalidBinaryFile);
    }
    let mut bytes = vec![];
    reader.read_to_end(&mut bytes)?;
    Ok(TextCodePairIter::new(
        Cursor::new(bytes),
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
