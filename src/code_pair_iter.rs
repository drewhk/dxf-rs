use std::borrow::Cow;

use crate::{
    CodePair, CodePairSubclassMarker, CodePairTypeString, CodePairValue, DxfError, DxfResult,
    ExpectedType,
};

use crate::code_pair_value::un_escape_ascii_to_unicode;
use crate::helper_functions::*;
use encoding_rs::Encoding;
use memchr::memchr;
use rayon::prelude::*;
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
    fn update(&mut self, pair: CodePair<'_>) {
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
    let looks_like_float = bytes.iter().any(|&b| matches!(b, b'.' | b'e' | b'E'));
    if looks_like_float {
        return Ok(parse_f64_bytes(bytes, offset)? as i16);
    }
    match bytes_to_str_for_parse(bytes)?.parse::<i16>() {
        Ok(value) => Ok(value),
        Err(_) => Ok(parse_f64_bytes(bytes, offset)? as i16),
    }
}

#[derive(Clone, Copy)]
struct CodePairTask {
    code_start: usize,
    code_end: usize,
    value_start: usize,
    value_end: usize,
    code_offset: usize,
}

fn next_line_range_in_bytes(bytes: &[u8], pos: &mut usize) -> Option<(usize, usize)> {
    if *pos >= bytes.len() {
        return None;
    }
    let start = *pos;
    let end = match memchr(b'\n', &bytes[start..]) {
        Some(index) => {
            *pos = start + index + 1;
            start + index
        }
        None => {
            *pos = bytes.len();
            bytes.len()
        }
    };
    Some((start, end))
}

fn parse_code_pair_from_ranges<'a>(
    bytes: &'a [u8],
    string_encoding: &'static Encoding,
    parse_arbitrary_text: bool,
    task: CodePairTask,
) -> DxfResult<CodePair<'a>> {
    let code_line_bytes = trim_ascii_whitespace(&bytes[task.code_start..task.code_end]);
    if code_line_bytes.is_empty() {
        return Err(DxfError::UnexpectedEndOfInput);
    }
    let code = parse_i32_bytes(code_line_bytes, task.code_offset)?;
    parse_code_pair_from_value_bytes(
        &bytes[task.value_start..task.value_end],
        code,
        task.code_offset,
        task.code_offset + 1,
        string_encoding,
        parse_arbitrary_text,
    )
}

fn parse_code_pair_from_value_bytes<'a>(
    line_buffer: &'a [u8],
    code: i32,
    code_offset: usize,
    value_offset: usize,
    string_encoding: &'static Encoding,
    parse_arbitrary_text: bool,
) -> DxfResult<CodePair<'a>> {
    let expected_type =
        ExpectedType::new(code).ok_or(DxfError::UnexpectedEnumValue(value_offset))?;
    let value = match expected_type {
        ExpectedType::Boolean => {
            CodePairValue::Boolean(parse_i16_bytes(line_buffer, value_offset)?)
        }
        ExpectedType::Integer => {
            CodePairValue::Integer(parse_i32_bytes(line_buffer, value_offset)?)
        }
        ExpectedType::Long => CodePairValue::Long(parse_i64_bytes(line_buffer, value_offset)?),
        ExpectedType::Short => CodePairValue::Short(parse_i16_bytes(line_buffer, value_offset)?),
        ExpectedType::Double => CodePairValue::Double(parse_f64_bytes(line_buffer, value_offset)?),
        ExpectedType::Str => {
            if (300..=309).contains(&code) && !parse_arbitrary_text {
                return Ok(CodePair::new(
                    code,
                    CodePairValue::Str(Cow::Borrowed("")),
                    code_offset,
                ));
            }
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
                    return Ok(CodePair::new(code, value, code_offset));
                }
            }
            if ascii_plain {
                let value_line = unsafe { str::from_utf8_unchecked(raw_value_bytes) };
                return Ok(CodePair::new(
                    code,
                    CodePairValue::Str(Cow::Borrowed(value_line)),
                    code_offset,
                ));
            }

            let value_line = decode_line(raw_value_bytes, string_encoding)?;
            let value_line = if string_encoding == encoding_rs::WINDOWS_1252 {
                un_escape_ascii_to_unicode(value_line.as_ref())
            } else {
                value_line
            };
            let value_line = CodePairValue::un_escape_string(value_line.as_ref());
            CodePairValue::Str(Cow::Owned(value_line.into_owned()))
        }
        ExpectedType::Binary => {
            let mut data = vec![];
            let hex_bytes = trim_ascii_whitespace(line_buffer);
            let hex_str = if hex_bytes.is_ascii() {
                unsafe { str::from_utf8_unchecked(hex_bytes) }
            } else {
                match str::from_utf8(hex_bytes) {
                    Ok(v) => v,
                    Err(_) => return Err(DxfError::MalformedString),
                }
            };
            parse_hex_string(hex_str, &mut data, value_offset)?;
            CodePairValue::Binary(Cow::Owned(data))
        }
    };

    Ok(CodePair::new(code, value, code_offset))
}

/// Directly returns code pairs.
pub(crate) struct DirectCodePairIter<'a> {
    pairs: std::vec::IntoIter<DxfResult<CodePair<'a>>>,
}

impl<'a> Iterator for DirectCodePairIter<'a> {
    type Item = DxfResult<CodePair<'a>>;
    fn next(&mut self) -> Option<DxfResult<CodePair<'a>>> {
        self.pairs.next()
    }
}

impl<'a> DirectCodePairIter<'a> {
    pub(crate) fn new(pairs: Vec<DxfResult<CodePair<'a>>>) -> Self {
        DirectCodePairIter {
            pairs: pairs.into_iter(),
        }
    }
    fn remaining_pairs(&self) -> &[DxfResult<CodePair<'a>>] {
        self.pairs.as_slice()
    }
}

enum ParallelTransition<'a> {
    Disabled,
    ExpectFirstSection,
    ExpectFirstSectionName,
    InHeader,
    Active(DirectCodePairIter<'a>),
}

#[derive(Clone, Copy)]
pub(crate) struct TextCodePairIterOptions {
    pub parse_x_data: bool,
    pub parse_arbitrary_text: bool,
    pub parallelize_after_header: bool,
}

/// Returns code pairs as read from text. Handles the common text DXF path over an in-memory buffer.
pub(crate) struct TextCodePairIter<'a> {
    top: Vec<DxfResult<CodePair<'a>>>,
    bytes: &'a [u8],
    pos: usize,
    string_encoding: &'static Encoding,
    first_line: String,
    read_first_line: bool,
    offset: usize,
    parse_x_data: bool,
    parse_arbitrary_text: bool,
    parallel_transition: ParallelTransition<'a>,
}

impl<'a> TextCodePairIter<'a> {
    pub(crate) fn next(&mut self) -> Option<DxfResult<CodePair<'a>>> {
        if !self.top.is_empty() {
            return Some(self.top.pop().unwrap());
        }

        if let ParallelTransition::Active(iter) = &mut self.parallel_transition {
            loop {
                let pair = iter.next();
                match pair {
                    Some(Ok(CodePair { code: 999, .. })) => (),
                    _ => return pair,
                }
            }
        }

        let pair = loop {
            let pair = self.read_code_pair()?;
            match pair {
                Ok(CodePair { code: 999, .. }) => (),
                _ => break pair,
            }
        };
        let pair = match pair {
            Ok(pair) => pair,
            Err(err) => return Some(Err(err)),
        };

        let mut activate_parallel = false;
        match self.parallel_transition {
            ParallelTransition::Disabled => (),
            ParallelTransition::ExpectFirstSection => {
                if pair.code == 0 {
                    match pair.assert_str() {
                        Ok("SECTION") => {
                            self.parallel_transition = ParallelTransition::ExpectFirstSectionName;
                        }
                        Ok(_) => self.parallel_transition = ParallelTransition::Disabled,
                        Err(err) => return Some(Err(err)),
                    }
                } else {
                    self.parallel_transition = ParallelTransition::Disabled;
                }
            }
            ParallelTransition::ExpectFirstSectionName => {
                if pair.code != 2 {
                    self.parallel_transition = ParallelTransition::Disabled;
                } else {
                    match pair.assert_str() {
                        Ok("HEADER") => {
                            self.parallel_transition = ParallelTransition::InHeader;
                        }
                        Ok(_) => activate_parallel = true,
                        Err(err) => return Some(Err(err)),
                    }
                }
            }
            ParallelTransition::InHeader => {
                if pair.code == 0 {
                    match pair.assert_str() {
                        Ok("ENDSEC") => activate_parallel = true,
                        Ok(_) => (),
                        Err(err) => return Some(Err(err)),
                    }
                }
            }
            ParallelTransition::Active(_) => unreachable!(),
        }

        if activate_parallel {
            if let Err(err) = self.activate_parallel_mode() {
                return Some(Err(err));
            }
        }

        Some(Ok(pair))
    }
    pub fn new(
        bytes: &'a [u8],
        pos: usize,
        string_encoding: &'static Encoding,
        first_line: String,
        offset: usize,
        options: TextCodePairIterOptions,
    ) -> Self {
        TextCodePairIter {
            top: Vec::new(),
            bytes,
            pos,
            string_encoding,
            first_line,
            read_first_line: false,
            offset,
            parse_x_data: options.parse_x_data,
            parse_arbitrary_text: options.parse_arbitrary_text,
            parallel_transition: if options.parallelize_after_header {
                ParallelTransition::ExpectFirstSection
            } else {
                ParallelTransition::Disabled
            },
        }
    }
    pub fn read_as_utf8(&mut self) {
        self.string_encoding = encoding_rs::UTF_8;
    }
    pub fn put_back(&mut self, item: DxfResult<CodePair<'a>>) {
        self.top.push(item);
    }
    pub fn parse_x_data(&self) -> bool {
        self.parse_x_data
    }
    pub(crate) fn estimate_remaining_zero_code_pairs_until_endsec(
        &self,
    ) -> DxfResult<Option<usize>> {
        let ParallelTransition::Active(iter) = &self.parallel_transition else {
            return Ok(None);
        };

        let mut count = 0;
        for pair in iter.remaining_pairs() {
            let pair = match pair {
                Ok(pair) => pair,
                Err(_) => return Ok(None),
            };
            if pair.code != 0 {
                continue;
            }

            match pair.assert_str()? {
                "ENDSEC" => return Ok(Some(count)),
                _ => count += 1,
            }
        }

        Ok(Some(count))
    }
    fn activate_parallel_mode(&mut self) -> DxfResult<()> {
        let next_code_offset = if self.read_first_line {
            self.offset + 1
        } else {
            self.offset
        };
        let pairs = parse_remaining_code_pairs_parallel(
            self.bytes,
            self.pos,
            self.string_encoding,
            next_code_offset,
            self.parse_arbitrary_text,
        );
        self.parallel_transition = ParallelTransition::Active(DirectCodePairIter::new(pairs));
        self.pos = self.bytes.len();
        Ok(())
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
    fn read_code_pair(&mut self) -> Option<DxfResult<CodePair<'a>>> {
        // Read code.  If no line is available, fail gracefully.
        if self.read_first_line {
            self.offset += 1;
            let code_offset = self.offset;
            let (start, end) = self.next_line_range()?;
            let code_line_bytes = &self.bytes[start..end];
            let code_line_bytes = trim_ascii_whitespace(code_line_bytes);
            if code_line_bytes.is_empty() {
                // might be an empty file only containing a newline
                return None;
            }
            let code = try_into_option!(parse_i32_bytes(code_line_bytes, code_offset));
            self.read_value_code_pair(code, code_offset)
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
            self.read_value_code_pair(code, code_offset)
        }
    }
    fn read_value_code_pair(
        &mut self,
        code: i32,
        code_offset: usize,
    ) -> Option<DxfResult<CodePair<'a>>> {
        // Read value.  If no line is available die horribly.
        self.offset += 1;
        let value_offset = self.offset;
        let string_encoding = self.string_encoding;
        let (start, end) = match self.next_line_range() {
            Some(range) => range,
            None => return Some(Err(DxfError::UnexpectedEndOfInput)),
        };
        let line_buffer = &self.bytes[start..end];
        Some(parse_code_pair_from_value_bytes(
            line_buffer,
            code,
            code_offset,
            value_offset,
            string_encoding,
            self.parse_arbitrary_text,
        ))
    }
}

pub(crate) fn new_code_pair_iter_from_bytes<'a>(
    bytes: &'a [u8],
    string_encoding: &'static Encoding,
    parse_x_data: bool,
    parse_arbitrary_text: bool,
    parallelize_after_header: bool,
) -> DxfResult<TextCodePairIter<'a>> {
    let (first_line, start_pos) = {
        let mut cursor = Cursor::new(bytes);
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
        TextCodePairIterOptions {
            parse_x_data,
            parse_arbitrary_text,
            parallelize_after_header,
        },
    ))
}

fn parse_remaining_code_pairs_parallel<'a>(
    bytes: &'a [u8],
    start_pos: usize,
    string_encoding: &'static Encoding,
    next_code_offset: usize,
    parse_arbitrary_text: bool,
) -> Vec<DxfResult<CodePair<'a>>> {
    let mut pos = start_pos;
    let mut tasks = Vec::new();
    let mut code_offset = next_code_offset;
    while let Some((code_start, code_end)) = next_line_range_in_bytes(bytes, &mut pos) {
        let Some((value_start, value_end)) = next_line_range_in_bytes(bytes, &mut pos) else {
            return vec![Err(DxfError::UnexpectedEndOfInput)];
        };
        tasks.push(CodePairTask {
            code_start,
            code_end,
            value_start,
            value_end,
            code_offset,
        });
        code_offset += 2;
    }

    tasks
        .into_par_iter()
        .map(|task| parse_code_pair_from_ranges(bytes, string_encoding, parse_arbitrary_text, task))
        .collect()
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
    let mut bytes = Vec::new();
    reader.read_to_end(&mut bytes)?;
    let mut iter = TextCodePairIter::new(
        &bytes,
        0,
        encoding,
        first_line,
        1,
        TextCodePairIterOptions {
            parse_x_data: true,
            parse_arbitrary_text: false,
            parallelize_after_header: false,
        },
    );
    let mut summary = CodePairSummary::default();
    while let Some(pair) = iter.next() {
        summary.update(pair?);
    }
    Ok(summary)
}

#[doc(hidden)]
pub fn parse_code_pairs_from_bytes_with_encoding(
    bytes: Vec<u8>,
    encoding: &'static Encoding,
) -> DxfResult<CodePairSummary> {
    let mut iter = new_code_pair_iter_from_bytes(&bytes, encoding, true, false, false)?;
    let mut summary = CodePairSummary::default();
    while let Some(pair) = iter.next() {
        summary.update(pair?);
    }
    Ok(summary)
}

#[doc(hidden)]
pub fn parse_code_pairs_from_bytes_parallel_after_header_with_encoding(
    bytes: Vec<u8>,
    encoding: &'static Encoding,
) -> DxfResult<CodePairSummary> {
    parse_code_pairs_from_bytes_parallel_after_header_with_min_len(bytes, encoding, 1)
}

#[doc(hidden)]
pub fn parse_code_pairs_from_bytes_parallel_after_header_with_min_len(
    bytes: Vec<u8>,
    encoding: &'static Encoding,
    min_len: usize,
) -> DxfResult<CodePairSummary> {
    let mut iter = new_code_pair_iter_from_bytes(&bytes, encoding, true, false, false)?;
    let mut summary = CodePairSummary::default();
    let mut in_header = false;
    let mut consumed_first_section = false;

    while let Some(result) = iter.next() {
        let pair = result?;
        let is_section = pair.code == 0 && pair.assert_str()? == "SECTION";
        let is_endsec = pair.code == 0 && pair.assert_str()? == "ENDSEC";
        summary.update(pair);

        if !consumed_first_section && is_section {
            let section_pair = match iter.next() {
                Some(result) => result?,
                None => return Ok(summary),
            };
            if section_pair.code != 2 {
                return Err(DxfError::UnexpectedCode(
                    section_pair.code,
                    section_pair.offset,
                ));
            }
            let section_name = section_pair.assert_str()?;
            in_header = section_name == "HEADER";
            consumed_first_section = true;
            summary.update(section_pair);
            if !in_header {
                break;
            }
            continue;
        }

        if in_header && is_endsec {
            break;
        }
    }

    let next_code_offset = if iter.read_first_line {
        iter.offset + 1
    } else {
        iter.offset
    };
    let mut pos = iter.pos;
    let bytes = iter.bytes;
    let string_encoding = iter.string_encoding;
    let parse_arbitrary_text = iter.parse_arbitrary_text;

    let mut tasks = Vec::new();
    let mut code_offset = next_code_offset;
    while let Some((code_start, code_end)) = next_line_range_in_bytes(bytes, &mut pos) {
        let Some((value_start, value_end)) = next_line_range_in_bytes(bytes, &mut pos) else {
            return Err(DxfError::UnexpectedEndOfInput);
        };
        tasks.push(CodePairTask {
            code_start,
            code_end,
            value_start,
            value_end,
            code_offset,
        });
        code_offset += 2;
    }

    let results = tasks
        .into_par_iter()
        .with_min_len(min_len)
        .map(|task| parse_code_pair_from_ranges(bytes, string_encoding, parse_arbitrary_text, task))
        .collect::<Vec<_>>();

    for result in results {
        summary.update(result?);
    }

    Ok(summary)
}

fn tokenized_string_code_pair_value(code: i32, value: &str) -> Option<CodePairValue<'static>> {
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

    use super::{DirectCodePairIter, ParallelTransition};

    fn read_in_text(data: &str) -> CodePair<'_> {
        let mut reader = TextCodePairIter {
            top: Vec::new(),
            bytes: data.as_bytes(),
            pos: 0,
            string_encoding: encoding_rs::WINDOWS_1252,
            first_line: String::from("not-important"),
            read_first_line: true,
            offset: 0,
            parse_x_data: true,
            parse_arbitrary_text: true,
            parallel_transition: ParallelTransition::Disabled,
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
            Ok(CodePair::new_f64(10, 1.0)),
            Ok(CodePair::new_str(1, "abc")),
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
