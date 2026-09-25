//! Exercise the real ASCII writer and parser, not just Rust's float parser.
use dxf::entities::{Ellipse, Entity, EntityType, Spline};
use dxf::enums::AcadVersion;
use dxf::{Drawing, Point};
use std::io::Cursor;

fn roundtrip(specific: EntityType) -> EntityType {
    let mut drawing = Drawing::new();
    drawing.header.version = AcadVersion::R2013;
    drawing.add_entity(Entity::new(specific));
    let mut bytes = Vec::new();
    drawing.save(&mut bytes).unwrap();
    let loaded = Drawing::load(&mut Cursor::new(bytes)).unwrap();
    let entity = loaded.entities().next().unwrap().specific.clone();
    entity
}

#[test]
fn full_ellipse_end_parameter_survives_ascii_export() {
    let EntityType::Ellipse(ellipse) = roundtrip(EntityType::Ellipse(Ellipse::default())) else {
        panic!("expected ELLIPSE");
    };
    assert_eq!(
        ellipse.end_parameter.to_bits(),
        std::f64::consts::TAU.to_bits()
    );
}

#[test]
fn spline_knots_weights_and_control_points_survive_ascii_export() {
    let mut original = Spline {
        degree_of_curve: 2,
        // Neither a small active domain nor tightly spaced knots may collapse.
        knot_values: vec![0.0, 0.0, 0.0, 1e-13, 2e-13, 2e-13, 2e-13],
        weight_values: vec![1.0, std::f64::consts::FRAC_1_SQRT_2, 1e-13, 1.0],
        control_points: vec![
            Point::new(650_000.123_456_789, 6_000_000.123_456_789, -0.0),
            Point::new(1e-13, -1e-13, 1.0),
            Point::new(f64::from_bits(1.0_f64.to_bits() + 1), 2.0, 3.0),
            Point::new(10.0, 20.0, 30.0),
        ],
        ..Spline::default()
    };
    original.set_is_rational(true);
    let EntityType::Spline(actual) = roundtrip(EntityType::Spline(original.clone())) else {
        panic!("expected SPLINE");
    };
    assert_eq!(actual.degree_of_curve, original.degree_of_curve);
    assert_eq!(actual.knot_values.len(), original.knot_values.len());
    assert_eq!(actual.weight_values.len(), original.weight_values.len());
    assert_eq!(actual.control_points.len(), original.control_points.len());
    for (before, after) in original
        .knot_values
        .iter()
        .zip(&actual.knot_values)
        .chain(original.weight_values.iter().zip(&actual.weight_values))
    {
        assert_eq!(before.to_bits(), after.to_bits());
    }
    for (before, after) in original.control_points.iter().zip(&actual.control_points) {
        for (a, b) in [
            (before.x, after.x),
            (before.y, after.y),
            (before.z, after.z),
        ] {
            assert_eq!(a.to_bits(), b.to_bits());
        }
    }
}
