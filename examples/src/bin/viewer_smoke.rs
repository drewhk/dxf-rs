use std::env;
use std::path::PathBuf;

use dxf::entities::{
    Arc, Circle, Entity, EntityType, Insert, Line, LwPolyline, ModelPoint, Text,
};
use dxf::enums::AcadVersion;
use dxf::tables::Layer;
use dxf::{Block, Color, Drawing, LayerId, LineTypeId, LwPolylineVertex, Point};

fn main() -> dxf::DxfResult<()> {
    let output_path = env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("viewer_smoke_r2000.dxf"));

    let drawing = build_viewer_smoke_drawing();
    drawing.save_file(&output_path)?;

    println!("Wrote {}", output_path.display());
    Ok(())
}

fn build_viewer_smoke_drawing() -> Drawing {
    let mut drawing = Drawing::new();
    drawing.header.version = AcadVersion::R2000;

    drawing.add_layer(Layer {
        name: "MAIN".to_string(),
        color: Color::from_index(7),
        ..Default::default()
    });
    drawing.add_layer(Layer {
        name: "ANNOTATION".to_string(),
        color: Color::from_index(2),
        ..Default::default()
    });
    drawing.add_layer(Layer {
        name: "SYMBOLS".to_string(),
        color: Color::from_index(3),
        ..Default::default()
    });

    let mut dashed = dxf::tables::LineType {
        name: "DASH_LINES".to_string(),
        description: "simple dash-gap".to_string(),
        total_pattern_length: 1.0,
        element_count: 2,
        ..Default::default()
    };
    dashed.dash_dot_space_lengths.push(0.75);
    dashed.dash_dot_space_lengths.push(-0.25);
    drawing.add_line_type(dashed);

    let mut block = Block {
        name: "SURVEY_MARK".to_string(),
        ..Default::default()
    };
    block.entities.push(Entity::new(EntityType::Circle(Circle::new(
        Point::origin(),
        0.3,
    ))));
    block.entities.push(Entity::new(EntityType::Line(Line::new(
        Point::new(-0.4, 0.0, 0.0),
        Point::new(0.4, 0.0, 0.0),
    ))));
    block.entities.push(Entity::new(EntityType::Line(Line::new(
        Point::new(0.0, -0.4, 0.0),
        Point::new(0.0, 0.4, 0.0),
    ))));
    drawing.add_block(block);

    let mut base_line = Entity::new(EntityType::Line(Line::new(
        Point::new(0.0, 0.0, 0.0),
        Point::new(20.0, 0.0, 0.0),
    )));
    base_line.common.layer = LayerId::named("MAIN");
    base_line.common.color = Color::from_index(1);
    base_line.common.line_type_name = LineTypeId::named("DASH_LINES");
    drawing.add_entity(base_line);

    let mut open_polyline = LwPolyline::default();
    open_polyline.vertices.push(LwPolylineVertex {
        x: 0.0,
        y: 2.0,
        ..Default::default()
    });
    open_polyline.vertices.push(LwPolylineVertex {
        x: 5.0,
        y: 4.0,
        ..Default::default()
    });
    open_polyline.vertices.push(LwPolylineVertex {
        x: 10.0,
        y: 2.5,
        ..Default::default()
    });
    let mut open_polyline = Entity::new(EntityType::LwPolyline(open_polyline));
    open_polyline.common.layer = LayerId::named("MAIN");
    open_polyline.common.color = Color::from_index(4);
    drawing.add_entity(open_polyline);

    let mut closed_polyline = LwPolyline::default();
    closed_polyline.vertices.push(LwPolylineVertex {
        x: 12.0,
        y: 2.0,
        ..Default::default()
    });
    closed_polyline.vertices.push(LwPolylineVertex {
        x: 15.0,
        y: 5.0,
        ..Default::default()
    });
    closed_polyline.vertices.push(LwPolylineVertex {
        x: 18.0,
        y: 2.0,
        ..Default::default()
    });
    closed_polyline.set_is_closed(true);
    let mut closed_polyline = Entity::new(EntityType::LwPolyline(closed_polyline));
    closed_polyline.common.layer = LayerId::named("MAIN");
    closed_polyline.common.color = Color::from_index(6);
    drawing.add_entity(closed_polyline);

    let mut circle = Entity::new(EntityType::Circle(Circle::new(
        Point::new(4.0, 8.0, 0.0),
        1.5,
    )));
    circle.common.layer = LayerId::named("MAIN");
    circle.common.color = Color::from_index(5);
    drawing.add_entity(circle);

    let mut arc = Entity::new(EntityType::Arc(Arc::new(
        Point::new(9.0, 8.0, 0.0),
        1.5,
        0.0,
        std::f64::consts::PI * 0.75,
    )));
    arc.common.layer = LayerId::named("MAIN");
    arc.common.color = Color::from_index(30);
    drawing.add_entity(arc);

    let mut point = Entity::new(EntityType::ModelPoint(ModelPoint::new(Point::new(
        14.0, 8.0, 0.0,
    ))));
    point.common.layer = LayerId::named("SYMBOLS");
    point.common.color = Color::from_index(2);
    drawing.add_entity(point);

    let mut text = Text::default();
    text.location = Point::new(0.0, 11.0, 0.0);
    text.text_height = 0.7;
    text.value = "Navtron DXF smoke".to_string();
    let mut text = Entity::new(EntityType::Text(text));
    text.common.layer = LayerId::named("ANNOTATION");
    text.common.color = Color::from_index(2);
    drawing.add_entity(text);

    let mut insert = Insert::default();
    insert.name = "SURVEY_MARK".to_string();
    insert.location = Point::new(17.0, 8.0, 0.0);
    let mut insert = Entity::new(EntityType::Insert(insert));
    insert.common.layer = LayerId::named("SYMBOLS");
    insert.common.color = Color::from_index(3);
    drawing.add_entity(insert);

    drawing
}
