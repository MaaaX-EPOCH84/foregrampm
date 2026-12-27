// ForegramPM — tests of the pictures: layers in colour, SVG groups and RGB pixels.
// Copyright (C) 2026 Maxime MARCONATO (MaaaX / EPOCH84)
// SPDX-License-Identifier: GPL-3.0-or-later

// A failing test must stop dead: the product's rules do not apply here.
#![allow(clippy::unwrap_used, clippy::panic)]

use foregram_graph::{Point, Rect, Segment};
use foregram_render::{
    Color, Layer, Mark, PIXELS_MAX, Paint, Picture, SCALE_MAX, Shape, Stroke, Text, Weight,
};

const RED: Color = Color::hex(0xff0000);
const BLUE: Color = Color::hex(0x0000ff);
const SHEET: Color = Color::hex(0xfafbfc);

fn view(width: i64, height: i64) -> Rect {
    Rect {
        x: 0,
        y: 0,
        width,
        height,
    }
}

fn paint(fill: Option<Color>, stroke: Option<(Color, i64)>) -> Paint {
    Paint {
        fill,
        stroke: stroke.map(|(color, width)| Stroke { color, width }),
    }
}

fn layer(class: &'static str, paint: Paint, shapes: Vec<Shape>) -> Layer {
    let marks = shapes.into_iter();
    Layer {
        class,
        paint,
        marks: marks.map(|shape| Mark { shape, title: None }).collect(),
    }
}

/// A picture of 10 × 10 px.
fn picture(layers: Vec<Layer>) -> Picture {
    Picture {
        title: "a & b".to_string(),
        view: view(1000, 1000),
        sheet: SHEET,
        layers,
    }
}

fn square(from: i64, side: i64) -> Rect {
    Rect {
        x: from,
        y: from,
        width: side,
        height: side,
    }
}

fn point(x: i64, y: i64) -> Point {
    Point { x, y }
}

/// The same square as a polygon and as a closed route.
fn outlines(rect: Rect) -> [Shape; 3] {
    let (r, b) = (rect.x + rect.width, rect.y + rect.height);
    let points = vec![
        point(rect.x, rect.y),
        point(r, rect.y),
        point(r, b),
        point(rect.x, b),
    ];
    let mut round = points.clone();
    round.push(points[0]);
    [
        Shape::Rect(rect),
        Shape::Polygon(points),
        Shape::Route(round.into_iter().map(Segment::Line).collect()),
    ]
}

fn text(x: i64, y: i64, text: &str) -> Shape {
    Shape::Text(Text {
        origin: point(x, y),
        size: 900,
        weight: Weight::Bold,
        text: text.to_string(),
    })
}

/// The pixels of a picture, read back as RGB.
fn pixels(picture: &Picture, scale: i64) -> (usize, Vec<[u8; 3]>) {
    let bytes = picture.png(scale).unwrap();
    let decoder = ::png::Decoder::new(std::io::Cursor::new(&bytes));
    let mut reader = decoder.read_info().unwrap();
    let mut buffer = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut buffer).unwrap();
    assert_eq!(info.color_type, ::png::ColorType::Rgb);
    assert_eq!(info.bit_depth, ::png::BitDepth::Eight);
    let (chunks, _) = buffer.as_chunks::<3>();
    (info.width.try_into().unwrap(), chunks.to_vec())
}

#[test]
fn a_colour_is_read_from_its_three_bytes() {
    let expected = Color {
        red: 0x3b,
        green: 0x6e,
        blue: 0xa5,
    };
    assert_eq!(Color::hex(0x3b6ea5), expected);
    assert_eq!(Color::hex(0xff3b6ea5), expected);
}

#[test]
fn a_layer_is_a_group_that_carries_its_class_and_its_paint() {
    let mut picture = picture(vec![
        layer("empty", paint(Some(RED), None), Vec::new()),
        layer(
            "box",
            paint(Some(RED), Some((BLUE, 150))),
            vec![Shape::Rect(square(200, 600))],
        ),
        layer(
            "line",
            paint(None, Some((BLUE, 100))),
            vec![Shape::Route(vec![
                Segment::Line(point(0, 0)),
                Segment::Line(point(1000, 1000)),
            ])],
        ),
        layer("name", paint(Some(BLUE), None), vec![text(200, 800, "<a>")]),
    ]);
    picture.layers[1].marks[0].title = Some("x<y".to_string());
    let svg = picture.svg().unwrap();
    let lines: Vec<&str> = svg
        .lines()
        .filter(|l| !l.starts_with("@font-face"))
        .collect();
    assert_eq!(
        lines,
        [
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>",
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"10\" height=\"10\" viewBox=\"0 0 10 10\">",
            "<title>a &amp; b</title>",
            "<style>",
            ".text{stroke:none;font-family:\"Lato\",sans-serif;font-kerning:none;font-variant-ligatures:none}",
            "</style>",
            "<rect class=\"sheet\" x=\"0\" y=\"0\" width=\"10\" height=\"10\" fill=\"#fafbfc\"/>",
            "<g class=\"box\" fill=\"#ff0000\" stroke=\"#0000ff\" stroke-width=\"1.5\" stroke-linejoin=\"round\">",
            "<rect x=\"2\" y=\"2\" width=\"6\" height=\"6\"><title>x&lt;y</title></rect>",
            "</g>",
            "<g class=\"line\" fill=\"none\" stroke=\"#0000ff\" stroke-width=\"1\" stroke-linejoin=\"round\">",
            "<path d=\"M0 0 L10 10\"/>",
            "</g>",
            "<g class=\"name\" fill=\"#0000ff\">",
            "<text class=\"text\" x=\"2\" y=\"8\" font-size=\"9\" font-weight=\"700\" xml:space=\"preserve\">&lt;a&gt;</text>",
            "</g>",
            "</svg>",
        ]
    );
    assert_eq!(svg.matches("@font-face").count(), 1);
}

#[test]
fn a_layer_without_a_drawn_text_writes_no_font() {
    let empty = picture(vec![layer(
        "name",
        paint(Some(RED), None),
        vec![text(0, 0, "")],
    )]);
    let svg = empty.svg().unwrap();
    assert!(!svg.contains("<style>") && !svg.contains("<g "));
}

#[test]
fn a_shape_is_filled_then_outlined_in_its_colours() {
    let sheet = [0xfa, 0xfb, 0xfc];
    let mut images = Vec::new();
    for shape in outlines(square(300, 400)) {
        // A border of 2 px centred on the outline, from 2 to 4 and 6 to 8.
        let one = picture(vec![layer(
            "box",
            paint(Some(RED), Some((BLUE, 200))),
            vec![shape],
        )]);
        let (width, image) = pixels(&one, 1);
        assert_eq!((width, image.len()), (10, 100));
        assert_eq!(image[0], sheet);
        assert_eq!(image[5 * 10 + 5], [255, 0, 0], "the inside");
        for (x, y) in [(2, 5), (3, 5), (6, 5), (7, 5), (5, 2), (5, 7)] {
            assert_eq!(image[y * 10 + x], [0, 0, 255], "({x}, {y})");
        }
        assert_eq!(image[5 * 10 + 1], sheet);
        // The joints are round: a corner is cut, the same on the four.
        assert_ne!(image[2 * 10 + 2], [0, 0, 255]);
        assert_eq!(image[2 * 10 + 7], image[7 * 10 + 7]);
        assert_eq!(image[7 * 10 + 2], image[7 * 10 + 7]);
        images.push(image);
    }
    // A rectangle and a polygon are the same shape, their four joints alike.
    // A route comes back to its start without a joint there, as in the SVG:
    // from a corner, the corner is left open.
    let corner = 2 * 10 + 2;
    assert_eq!(images[0], images[1]);
    assert_eq!(images[0][corner], images[0][7 * 10 + 7]);
    assert_eq!(images[2][corner], sheet);
}

#[test]
fn a_half_covered_pixel_mixes_each_channel() {
    // From 2.5 to 7.5 px: the first column is half covered.
    let one = picture(vec![layer(
        "box",
        paint(Some(Color::hex(0x000000)), None),
        vec![Shape::Rect(square(250, 500))],
    )]);
    let (_, image) = pixels(&one, 1);
    let mixed = image[5 * 10 + 2];
    assert_eq!(mixed, [125, 125, 126]);
}

#[test]
fn a_paint_without_fill_or_with_a_line_of_no_width_draws_nothing_of_it() {
    let sheet = [0xfa, 0xfb, 0xfc];
    let shape = || vec![Shape::Rect(square(300, 400)), text(200, 800, "a")];
    for nothing in [
        paint(None, None),
        paint(None, Some((RED, 0))),
        paint(None, Some((RED, -200))),
    ] {
        let one = picture(vec![layer("box", nothing, shape())]);
        assert!(pixels(&one, 1).1.iter().all(|p| *p == sheet));
        assert!(!one.svg().unwrap().contains(" stroke="));
    }
    // A text never takes the stroke.
    let one = picture(vec![layer(
        "name",
        paint(None, Some((RED, 200))),
        vec![text(200, 800, "a")],
    )]);
    assert!(pixels(&one, 1).1.iter().all(|p| *p == sheet));
}

#[test]
fn the_layers_and_their_shapes_are_drawn_in_order() {
    let full = || Shape::Rect(square(0, 1000));
    let over = |first: Color, second: Color| {
        let one = picture(vec![
            layer("a", paint(Some(first), None), vec![full()]),
            layer("b", paint(Some(second), None), vec![full()]),
        ]);
        pixels(&one, 1).1[55]
    };
    assert_eq!(over(RED, BLUE), [0, 0, 255]);
    assert_eq!(over(BLUE, RED), [255, 0, 0]);
}

#[test]
fn a_shape_with_too_few_points_draws_nothing_and_stops_nothing() {
    let both = paint(Some(RED), Some((BLUE, 200)));
    let start = point(500, 500);
    let one = picture(vec![layer(
        "box",
        both,
        vec![
            Shape::Route(Vec::new()),
            Shape::Route(vec![Segment::Line(start)]),
            Shape::Route(vec![Segment::Line(start), Segment::Line(start)]),
            Shape::Polygon(Vec::new()),
        ],
    )]);
    let sheet = [0xfa, 0xfb, 0xfc];
    assert!(pixels(&one, 1).1.iter().all(|p| *p == sheet));
    assert!(one.svg().is_ok());
}

#[test]
fn a_picture_has_the_bounds_of_a_scene() {
    let mut one = picture(Vec::new());
    for scale in [0, -1, SCALE_MAX + 1] {
        assert_eq!(one.png(scale).unwrap_err().code, "DRW001", "{scale}");
    }
    assert_eq!(pixels(&one, SCALE_MAX).0, 80);
    one.view = view(900_000_000, 900_000_000);
    let fault = one.png(1).unwrap_err();
    assert_eq!(fault.code, "DRW002");
    assert!(fault.text().contains(&PIXELS_MAX.to_string()));

    let one = picture(vec![layer(
        "name",
        paint(Some(RED), None),
        vec![text(0, 500, "ب")],
    )]);
    for fault in [one.svg().unwrap_err(), one.png(1).unwrap_err()] {
        assert_eq!(fault.code, "FNT006");
        assert!(fault.pos.is_none());
    }
}
