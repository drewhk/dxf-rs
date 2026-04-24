use crate::{Handle, Point};

#[derive(Clone, Debug, PartialEq)]
pub enum DataTableValue {
    Boolean(bool),
    Integer(i32),
    Double(f64),
    Str(String),
    Point2D(Point),
    Point3D(Point),
    Handle(Handle),
}
