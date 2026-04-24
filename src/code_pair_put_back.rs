use crate::code_pair_iter::TextCodePairIter;
use crate::dxf_result::DxfResult;
use crate::CodePair;
use std::io::{BufRead, Cursor};

pub(crate) struct GenericCodePairPutBack<I> {
    top: Vec<DxfResult<CodePair>>,
    iter: I,
}

pub(crate) type CodePairPutBack = GenericCodePairPutBack<TextCodePairIter<Cursor<Vec<u8>>>>;

impl GenericCodePairPutBack<TextCodePairIter<Cursor<Vec<u8>>>> {
    pub fn from_code_pair_iter(iter: TextCodePairIter<Cursor<Vec<u8>>>) -> Self {
        GenericCodePairPutBack { top: vec![], iter }
    }
}

impl<I> GenericCodePairPutBack<I>
where
    I: Iterator<Item = DxfResult<CodePair>>,
{
    pub fn put_back(&mut self, item: DxfResult<CodePair>) {
        self.top.push(item);
    }
}

impl<T: BufRead> GenericCodePairPutBack<TextCodePairIter<T>> {
    pub fn read_as_utf8(&mut self) {
        self.iter.read_as_utf8()
    }
}

impl<I> Iterator for GenericCodePairPutBack<I>
where
    I: Iterator<Item = DxfResult<CodePair>>,
{
    type Item = DxfResult<CodePair>;

    fn next(&mut self) -> Option<DxfResult<CodePair>> {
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
