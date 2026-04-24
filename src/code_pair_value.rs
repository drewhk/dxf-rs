use std::borrow::Cow;
use std::fmt;
use std::fmt::{Debug, Display, Formatter};

/// Contains the data portion of a `CodePair`.
#[derive(PartialEq)]
#[cfg_attr(feature = "serialize", derive(serde::Serialize, serde::Deserialize))]
pub enum CodePairValue {
    Boolean(i16),
    Integer(i32),
    Long(i64),
    Short(i16),
    Double(f64),
    TypeString(CodePairTypeString),
    SubclassMarker(CodePairSubclassMarker),
    Str(String),
    Binary(Vec<u8>),
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serialize", derive(serde::Serialize, serde::Deserialize))]
pub enum CodePairTypeString {
    Eof,
    Section,
    EndSec,
    Table,
    EndTab,
    Block,
    EndBlk,
    Line,
    Point,
    LwPolyline,
    Text,
    MText,
    Insert,
    Vertex,
    SeqEnd,
    Arc,
    Circle,
    Attrib,
    AttDef,
    Polyline,
    Dictionary,
    BlockRecord,
    Image,
    ImageDef,
    XRecord,
    Layer,
    LType,
    Style,
    View,
    VPort,
    AppId,
    DimStyle,
    Ucs,
    MLineStyle,
    Layout,
    Material,
    SunStudy,
    SortEntsTable,
    Other(String),
}

impl CodePairTypeString {
    pub fn as_str(&self) -> &str {
        match self {
            CodePairTypeString::Eof => "EOF",
            CodePairTypeString::Section => "SECTION",
            CodePairTypeString::EndSec => "ENDSEC",
            CodePairTypeString::Table => "TABLE",
            CodePairTypeString::EndTab => "ENDTAB",
            CodePairTypeString::Block => "BLOCK",
            CodePairTypeString::EndBlk => "ENDBLK",
            CodePairTypeString::Line => "LINE",
            CodePairTypeString::Point => "POINT",
            CodePairTypeString::LwPolyline => "LWPOLYLINE",
            CodePairTypeString::Text => "TEXT",
            CodePairTypeString::MText => "MTEXT",
            CodePairTypeString::Insert => "INSERT",
            CodePairTypeString::Vertex => "VERTEX",
            CodePairTypeString::SeqEnd => "SEQEND",
            CodePairTypeString::Arc => "ARC",
            CodePairTypeString::Circle => "CIRCLE",
            CodePairTypeString::Attrib => "ATTRIB",
            CodePairTypeString::AttDef => "ATTDEF",
            CodePairTypeString::Polyline => "POLYLINE",
            CodePairTypeString::Dictionary => "DICTIONARY",
            CodePairTypeString::BlockRecord => "BLOCK_RECORD",
            CodePairTypeString::Image => "IMAGE",
            CodePairTypeString::ImageDef => "IMAGEDEF",
            CodePairTypeString::XRecord => "XRECORD",
            CodePairTypeString::Layer => "LAYER",
            CodePairTypeString::LType => "LTYPE",
            CodePairTypeString::Style => "STYLE",
            CodePairTypeString::View => "VIEW",
            CodePairTypeString::VPort => "VPORT",
            CodePairTypeString::AppId => "APPID",
            CodePairTypeString::DimStyle => "DIMSTYLE",
            CodePairTypeString::Ucs => "UCS",
            CodePairTypeString::MLineStyle => "MLINESTYLE",
            CodePairTypeString::Layout => "LAYOUT",
            CodePairTypeString::Material => "MATERIAL",
            CodePairTypeString::SunStudy => "SUNSTUDY",
            CodePairTypeString::SortEntsTable => "SORTENTSTABLE",
            CodePairTypeString::Other(s) => s.as_str(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serialize", derive(serde::Serialize, serde::Deserialize))]
pub enum CodePairSubclassMarker {
    AcDbEntity,
    AcDbLine,
    AcDbPolyline,
    AcDbPoint,
    AcDbText,
    AcDbMText,
    AcDbProxyObject,
    AcDbDictionary,
    AcDbBlockReference,
    AcDbCircle,
    AcDbArc,
    AcDbSymbolTable,
    AcDbSymbolTableRecord,
    AcDbLayerTableRecord,
    AcDbBlockBegin,
    AcDbBlockEnd,
    AcDbVertex,
    AcDb2dVertex,
    AcDb2dPolyline,
    AcDb3dPolyline,
    AcDb3dPolylineVertex,
    AcDbAlignedDimension,
    AcDbRotatedDimension,
    AcDbRadialDimension,
    AcDbDiametricDimension,
    AcDb3PointAngularDimension,
    AcDbOrdinateDimension,
    AcDbLayout,
    AcDbXrecord,
    AcDbDataTable,
    AcDbLightList,
    AcDbSectionSettings,
    AcDbSunStudy,
    AcDbRasterImageDef,
    AcDbFilter,
    AcDbLayerFilter,
    Other(String),
}

impl CodePairSubclassMarker {
    pub fn as_str(&self) -> &str {
        match self {
            CodePairSubclassMarker::AcDbEntity => "AcDbEntity",
            CodePairSubclassMarker::AcDbLine => "AcDbLine",
            CodePairSubclassMarker::AcDbPolyline => "AcDbPolyline",
            CodePairSubclassMarker::AcDbPoint => "AcDbPoint",
            CodePairSubclassMarker::AcDbText => "AcDbText",
            CodePairSubclassMarker::AcDbMText => "AcDbMText",
            CodePairSubclassMarker::AcDbProxyObject => "AcDbProxyObject",
            CodePairSubclassMarker::AcDbDictionary => "AcDbDictionary",
            CodePairSubclassMarker::AcDbBlockReference => "AcDbBlockReference",
            CodePairSubclassMarker::AcDbCircle => "AcDbCircle",
            CodePairSubclassMarker::AcDbArc => "AcDbArc",
            CodePairSubclassMarker::AcDbSymbolTable => "AcDbSymbolTable",
            CodePairSubclassMarker::AcDbSymbolTableRecord => "AcDbSymbolTableRecord",
            CodePairSubclassMarker::AcDbLayerTableRecord => "AcDbLayerTableRecord",
            CodePairSubclassMarker::AcDbBlockBegin => "AcDbBlockBegin",
            CodePairSubclassMarker::AcDbBlockEnd => "AcDbBlockEnd",
            CodePairSubclassMarker::AcDbVertex => "AcDbVertex",
            CodePairSubclassMarker::AcDb2dVertex => "AcDb2dVertex",
            CodePairSubclassMarker::AcDb2dPolyline => "AcDb2dPolyline",
            CodePairSubclassMarker::AcDb3dPolyline => "AcDb3dPolyline",
            CodePairSubclassMarker::AcDb3dPolylineVertex => "AcDb3dPolylineVertex",
            CodePairSubclassMarker::AcDbAlignedDimension => "AcDbAlignedDimension",
            CodePairSubclassMarker::AcDbRotatedDimension => "AcDbRotatedDimension",
            CodePairSubclassMarker::AcDbRadialDimension => "AcDbRadialDimension",
            CodePairSubclassMarker::AcDbDiametricDimension => "AcDbDiametricDimension",
            CodePairSubclassMarker::AcDb3PointAngularDimension => "AcDb3PointAngularDimension",
            CodePairSubclassMarker::AcDbOrdinateDimension => "AcDbOrdinateDimension",
            CodePairSubclassMarker::AcDbLayout => "AcDbLayout",
            CodePairSubclassMarker::AcDbXrecord => "AcDbXrecord",
            CodePairSubclassMarker::AcDbDataTable => "AcDbDataTable",
            CodePairSubclassMarker::AcDbLightList => "AcDbLightList",
            CodePairSubclassMarker::AcDbSectionSettings => "AcDbSectionSettings",
            CodePairSubclassMarker::AcDbSunStudy => "AcDbSunStudy",
            CodePairSubclassMarker::AcDbRasterImageDef => "AcDbRasterImageDef",
            CodePairSubclassMarker::AcDbFilter => "AcDbFilter",
            CodePairSubclassMarker::AcDbLayerFilter => "AcDbLayerFilter",
            CodePairSubclassMarker::Other(s) => s.as_str(),
        }
    }
}

// internal visibility only
impl CodePairValue {
    pub(crate) fn un_escape_string(val: &'_ str) -> Cow<'_, str> {
        fn needs_un_escaping(c: char) -> bool {
            c == '^'
        }

        if let Some(first) = val.find(needs_un_escaping) {
            let mut result = String::from(&val[0..first]);
            result.reserve(val.len() - first);
            let rest = val[first..].chars();
            let mut do_escape = false;
            for c in rest {
                match c {
                    '^' if !do_escape => do_escape = true,
                    _ => {
                        if do_escape {
                            do_escape = false;
                            let c = match c {
                                '@' => 0x00,
                                'A' => 0x01,
                                'B' => 0x02,
                                'C' => 0x03,
                                'D' => 0x04,
                                'E' => 0x05,
                                'F' => 0x06,
                                'G' => 0x07,
                                'H' => 0x08,
                                'I' => 0x09,
                                'J' => 0x0A,
                                'K' => 0x0B,
                                'L' => 0x0C,
                                'M' => 0x0D,
                                'N' => 0x0E,
                                'O' => 0x0F,
                                'P' => 0x10,
                                'Q' => 0x11,
                                'R' => 0x12,
                                'S' => 0x13,
                                'T' => 0x14,
                                'U' => 0x15,
                                'V' => 0x16,
                                'W' => 0x17,
                                'X' => 0x18,
                                'Y' => 0x19,
                                'Z' => 0x1A,
                                '[' => 0x1B,
                                '\\' => 0x1C,
                                ']' => 0x1D,
                                '^' => 0x1E,
                                '_' => 0x1F,
                                ' ' => b'^',
                                _ => c as u8, // invalid escape sequence, just keep the character
                            };

                            result.push(c as char);
                        } else {
                            result.push(c);
                        }
                    }
                }
            }

            result.into()
        } else {
            val.into()
        }
    }
}

impl Clone for CodePairValue {
    fn clone(&self) -> Self {
        match self {
            CodePairValue::Boolean(b) => CodePairValue::Boolean(*b),
            CodePairValue::Integer(i) => CodePairValue::Integer(*i),
            CodePairValue::Long(l) => CodePairValue::Long(*l),
            CodePairValue::Short(s) => CodePairValue::Short(*s),
            CodePairValue::Double(d) => CodePairValue::Double(*d),
            CodePairValue::TypeString(ref s) => CodePairValue::TypeString(s.clone()),
            CodePairValue::SubclassMarker(ref s) => CodePairValue::SubclassMarker(s.clone()),
            CodePairValue::Str(ref s) => CodePairValue::Str(String::from(s.as_str())),
            CodePairValue::Binary(ref b) => CodePairValue::Binary(b.clone()),
        }
    }
}

impl Debug for CodePairValue {
    fn fmt(&self, f: &mut Formatter) -> fmt::Result {
        match self {
            CodePairValue::Boolean(s) => write!(f, "{s}"),
            CodePairValue::Integer(i) => write!(f, "{i: >9}"),
            CodePairValue::Long(l) => write!(f, "{l}"),
            CodePairValue::Short(s) => write!(f, "{s: >6}"),
            CodePairValue::Double(d) => write!(f, "{}", format_f64(*d)),
            CodePairValue::TypeString(s) => write!(f, "{}", s.as_str()),
            CodePairValue::SubclassMarker(s) => write!(f, "{}", s.as_str()),
            CodePairValue::Str(ref s) => write!(f, "{s}"),
            CodePairValue::Binary(ref b) => {
                let mut line = String::new();
                for s in b {
                    line.push_str(&format!("{s:02X}"));
                }
                write!(f, "{line}")
            }
        }
    }
}

impl Display for CodePairValue {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}") // fall back to debug
    }
}

pub(crate) fn escape_control_characters(val: &str) -> String {
    fn needs_escaping(c: char) -> bool {
        let c = c as u32;
        c <= 0x1F || c == 0x5E
    }

    let mut result = String::from("");
    for c in val.chars() {
        if needs_escaping(c) {
            result.push('^');
            match c as u8 {
                0x00 => result.push('@'),
                0x01 => result.push('A'),
                0x02 => result.push('B'),
                0x03 => result.push('C'),
                0x04 => result.push('D'),
                0x05 => result.push('E'),
                0x06 => result.push('F'),
                0x07 => result.push('G'),
                0x08 => result.push('H'),
                0x09 => result.push('I'),
                0x0A => result.push('J'),
                0x0B => result.push('K'),
                0x0C => result.push('L'),
                0x0D => result.push('M'),
                0x0E => result.push('N'),
                0x0F => result.push('O'),
                0x10 => result.push('P'),
                0x11 => result.push('Q'),
                0x12 => result.push('R'),
                0x13 => result.push('S'),
                0x14 => result.push('T'),
                0x15 => result.push('U'),
                0x16 => result.push('V'),
                0x17 => result.push('W'),
                0x18 => result.push('X'),
                0x19 => result.push('Y'),
                0x1A => result.push('Z'),
                0x1B => result.push('['),
                0x1C => result.push('\\'),
                0x1D => result.push(']'),
                0x1E => result.push('^'),
                0x1F => result.push('_'),
                0x5E => result.push(' '),
                _ => panic!("this should never happen"),
            }
        } else {
            result.push(c);
        }
    }

    result
}

pub(crate) fn escape_unicode_to_ascii(val: &str) -> String {
    let mut result = String::from("");

    for c in val.chars() {
        let b = c as u32;
        if b >= 128 {
            result.push_str(&format!("\\U+{b:04X}"));
        } else {
            result.push(c);
        }
    }

    result
}

pub(crate) fn un_escape_ascii_to_unicode(val: &'_ str) -> Cow<'_, str> {
    if !val.contains("\\U+") {
        return Cow::Borrowed(val);
    }

    let mut result = String::new();
    let mut seq = String::from("");
    let mut in_escape_sequence = false;
    let mut sequence_start = 0;

    for (i, c) in val.chars().enumerate() {
        if !in_escape_sequence {
            if c == '\\' {
                in_escape_sequence = true;
                sequence_start = i;
                seq.clear();
                seq.push(c);
            } else {
                result.push(c);
            }
        } else {
            seq.push(c);
            if i == sequence_start + 6 {
                in_escape_sequence = false;
                if let Some(code_str) = seq.strip_prefix("\\U+") {
                    let decoded = match u32::from_str_radix(code_str, 16) {
                        Ok(code) => std::char::from_u32(code).unwrap_or('?'),
                        Err(_) => '?',
                    };
                    result.push(decoded);
                } else {
                    result.push_str(&seq);
                }

                seq.clear();
            }
        }
    }

    Cow::Owned(result)
}

/// Formats an `f64` value with up to 12 digits of precision, ensuring at least one trailing digit after the decimal.
fn format_f64(val: f64) -> String {
    // format with 12 digits of precision
    let mut val = format!("{val:.12}");

    // trim trailing zeros
    while val.ends_with('0') {
        val.pop();
    }

    // ensure it doesn't end with a decimal
    if val.ends_with('.') {
        val.push('0');
    }

    val
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_escape_control_characters() {
        assert_eq!("a^G^ ^^ b", escape_control_characters("a\u{7}^\u{1E} b"));
    }

    #[test]
    fn test_unicode_escape_1() {
        // values in the middle of a string
        assert_eq!(
            "Rep\\U+00E8re pi\\U+00E8ce",
            escape_unicode_to_ascii("Repère pièce")
        );

        // value is the entire string
        assert_eq!("\\U+4F60\\U+597D", escape_unicode_to_ascii("你好"));
    }

    #[test]
    fn test_unicode_escape_2() {
        assert_eq!(
            "\\U+0410\\U+0430\\U+042F\\U+044F",
            escape_unicode_to_ascii("АаЯя")
        );
    }

    #[test]
    fn test_ascii_unescape() {
        // values in the middle of the string
        assert_eq!(
            "Repère pièce",
            un_escape_ascii_to_unicode("Rep\\U+00E8re pi\\U+00E8ce")
        );

        // value is entire string
        assert_eq!("你好", un_escape_ascii_to_unicode("\\U+4F60\\U+597D"));
    }

    #[test]
    fn test_display_boolean() {
        assert_eq!("0", format!("{}", CodePairValue::Boolean(0)));
        assert_eq!("1", format!("{}", CodePairValue::Boolean(1)));
        assert_eq!("2", format!("{}", CodePairValue::Boolean(2)));
    }

    #[test]
    fn test_display_integer() {
        assert_eq!("        0", format!("{}", CodePairValue::Integer(0)));
        assert_eq!("      500", format!("{}", CodePairValue::Integer(500)));
        assert_eq!("     -500", format!("{}", CodePairValue::Integer(-500)));
    }

    #[test]
    fn test_display_long() {
        assert_eq!("0", format!("{}", CodePairValue::Long(0)));
        assert_eq!("500", format!("{}", CodePairValue::Long(500)));
        assert_eq!("-500", format!("{}", CodePairValue::Long(-500)));
    }

    #[test]
    fn test_display_short() {
        assert_eq!("     0", format!("{}", CodePairValue::Short(0)));
        assert_eq!("   500", format!("{}", CodePairValue::Short(500)));
        assert_eq!("  -500", format!("{}", CodePairValue::Short(-500)));
    }

    #[test]
    fn test_display_double() {
        assert_eq!("0.0", format!("{}", CodePairValue::Double(0.0)));
        assert_eq!("1.0", format!("{}", CodePairValue::Double(1.0)));
        assert_eq!("3.5", format!("{}", CodePairValue::Double(3.5)));
        assert_eq!("-3.5", format!("{}", CodePairValue::Double(-3.5)));
        assert_eq!(
            "1000000000000.0",
            format!("{}", CodePairValue::Double(1e12))
        );
    }

    #[test]
    fn test_display_str() {
        assert_eq!("", format!("{}", CodePairValue::Str("".to_string())));
        assert_eq!(
            "some text",
            format!("{}", CodePairValue::Str("some text".to_string()))
        );
    }

    #[test]
    fn test_display_binary() {
        assert_eq!("", format!("{}", CodePairValue::Binary(vec![])));
        assert_eq!("01", format!("{}", CodePairValue::Binary(vec![0x01])));
        assert_eq!(
            "01020304",
            format!("{}", CodePairValue::Binary(vec![0x01, 0x02, 0x03, 0x04]))
        );
    }
}
