// MIT License - Copyright (c) 2026 eripum9
use resvg::{
    tiny_skia::{FillRule, Paint, Path, PathBuilder, PixmapMut, Transform},
    usvg::{Node, Options, Resolvers, Tree},
};
use slint::{Image, SharedPixelBuffer};
use std::sync::LazyLock;

static SVG: LazyLock<Tree> = LazyLock::new(|| {
    Tree::from_data(
        include_bytes!("../../../../assets/echo.svg"),
        &Options::default(),
        &Resolvers::default(),
    )
    .unwrap()
});

fn path(id: &str) -> &'static Path {
    let Some(Node::Path(p)) = SVG.node_by_id(id) else {
        panic!("Missing Echo path: {id}")
    };
    p.data()
}

fn peak(t: f32, center: f32, width: f32) -> f32 {
    let x = (1. - (t - center).abs() / width).max(0.);
    x * x * (3. - 2. * x)
}

// Slint's software renderer does not rotate images. Transform just the mark
// at its physical pixel size, keeping the window and tray icons immutable.
pub fn paint(
    size: i32,
    phase: f32,
    strength: f32,
    light: f32,
    flat: f32,
    tilt: f32,
    hop: f32,
) -> Image {
    let size = size.clamp(1, 512) as u32;
    let mut pixels = SharedPixelBuffer::new(size, size);
    let mut canvas = PixmapMut::from_bytes(pixels.make_mut_bytes(), size, size).unwrap();
    let scale = size as f32 / SVG.size().width();
    let view = Transform::from_scale(scale, scale);
    let mut ink = Paint::default();
    ink.set_color_rgba8(32, 32, 36, 255);
    canvas.fill_path(path("tile"), &ink, FillRule::Winding, view, None);
    let mix = |a: f32, b: f32| a + (b - a) * flat;
    ink.set_color_rgba8(
        mix(28., 137.) as u8,
        mix(211., 152.) as u8,
        mix(218., 158.) as u8,
        255,
    );
    let jump = peak(hop, 0.52, 0.33);
    let bounce = strength * (1. - jump) * peak(phase, 0.20, 0.19);
    let angle = -9. * tilt + 7. * jump + 1.7 * bounce;
    let offset = 12. * peak(hop, 0.82, 0.16) - 28. * jump - 15. * bounce - 7. * tilt;
    let transform = Transform::from_rotate_at(angle, 240., 335.).post_translate(0., offset);
    canvas.fill_path(
        path("note"),
        &ink,
        FillRule::EvenOdd,
        view.pre_concat(transform),
        None,
    );

    let pulse = strength * peak(phase, 0.32, 0.25);
    if pulse > 0. {
        ink.set_color_rgba8(
            (28. + 83. * pulse) as u8,
            (211. + 39. * pulse) as u8,
            (218. + 32. * pulse) as u8,
            255,
        );
    }
    let smile = view
        .pre_translate(240., 385. + 3. * pulse)
        .pre_scale(1. + 0.045 * pulse, 1. + 0.07 * pulse)
        .pre_translate(-240., -385.);
    if flat == 0. {
        canvas.fill_path(path("curve"), &ink, FillRule::Winding, smile, None);
    } else {
        let mut curve = PathBuilder::new();
        curve.move_to(77., mix(339., 382.));
        curve.cubic_to(
            140.,
            mix(394., 382.),
            272.,
            mix(415., 382.),
            386.,
            mix(345., 382.),
        );
        curve.line_to(393., mix(363., 405.));
        curve.cubic_to(
            309.,
            mix(448., 405.),
            151.,
            mix(465., 405.),
            77.,
            mix(342., 395.),
        );
        curve.close();
        canvas.fill_path(
            &curve.finish().unwrap(),
            &ink,
            FillRule::Winding,
            smile,
            None,
        );
    }
    canvas.fill_path(
        path("tip"),
        &ink,
        FillRule::Winding,
        smile.pre_translate(0., 46. * flat),
        None,
    );
    if light >= 0. {
        let t = light * light * (3. - 2. * light);
        let u = 1. - t;
        let bezier = |a: f32, b: f32, c: f32, d: f32| {
            u * u * u * a + 3. * u * u * t * b + 3. * u * t * t * c + t * t * t * d
        };
        let dot = PathBuilder::from_circle(
            bezier(83., 148., 271., 388.),
            bezier(345., 404., 430., 347.),
            13.,
        )
        .unwrap();
        ink.set_color_rgba8(
            224,
            255,
            255,
            (255. * (light * 6.).min((1. - light) * 6.).min(1.)) as u8,
        );
        canvas.fill_path(&dot, &ink, FillRule::Winding, view, None);
    }
    Image::from_rgba8_premultiplied(pixels)
}

#[test]
fn echo_frames_have_distinct_motion_and_rest() {
    let frame = |phase, strength, light, flat, tilt, hop| {
        paint(48, phase, strength, light, flat, tilt, hop)
            .to_rgba8()
            .unwrap()
            .as_bytes()
            .to_vec()
    };
    let idle = frame(0., 0., -1., 0., 0., 0.);
    assert_eq!(idle, frame(0.3, 0., -1., 0., 0., 0.));
    for moving in [
        frame(0.2, 1., -1., 0., 0., 0.),
        frame(0., 0., 0.5, 0., 0., 0.),
        frame(0., 0., -1., 1., 0., 0.),
        frame(0., 0., -1., 0., 1., 0.),
        frame(0., 0., -1., 0., 0., 0.52),
    ] {
        assert!(moving != idle);
    }
}
