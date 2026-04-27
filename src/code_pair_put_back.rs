use crate::code_pair_iter::TextCodePairIter;
use crate::dxf_result::DxfResult;
use crate::CodePair;

/// Parser-facing cursor with a small explicit put-back stack.
///
/// This is intentionally not modeled as a generic iterator adapter anymore.
/// The DXF reader relies on parser control operations (`put_back`,
/// `read_as_utf8`) that fit a tokenizer/parser cursor better than an
/// arbitrary iterator wrapper.
pub(crate) struct CodePairPutBack {
    top: Vec<DxfResult<CodePair>>,
    iter: TextCodePairIter,
}

impl CodePairPutBack {
    pub fn from_code_pair_iter(iter: TextCodePairIter) -> Self {
        CodePairPutBack { top: vec![], iter }
    }

    pub fn put_back(&mut self, item: DxfResult<CodePair>) {
        self.top.push(item);
    }

    pub fn read_as_utf8(&mut self) {
        self.iter.read_as_utf8()
    }

    pub fn next(&mut self) -> Option<DxfResult<CodePair>> {
        if self.top.is_empty() {
            loop {
                let pair = self.iter.next();
                match pair {
                    Some(Ok(CodePair { code: 999, .. })) => (), // a 999 comment code, try again
                    _ => return pair,
                }
            }
        } else {
            Some(self.top.pop().unwrap())
        }
    }
}
