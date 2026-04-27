use crate::code_pair_iter::TextCodePairIter;
use crate::objects::Object;

pub(crate) struct ObjectIter<'a> {
    pub iter: &'a mut TextCodePairIter,
}

impl Iterator for ObjectIter<'_> {
    type Item = Object;

    fn next(&mut self) -> Option<Object> {
        match Object::read(self.iter) {
            Ok(Some(o)) => Some(o),
            Ok(None) | Err(_) => None,
        }
    }
}
