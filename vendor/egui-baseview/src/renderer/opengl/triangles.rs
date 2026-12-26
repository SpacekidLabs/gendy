//! Local patch (SpaceKidLabs, 2026-12-26): `Context::tessellate`, but shapes that haven't changed
//! since the last picture keep their triangles. In a window that plays, that is most of them.
use egui::epaint::{
    ClippedPrimitive, ClippedShape, Mesh, Primitive, Shape, TessellationOptions, Tessellator,
};
use egui::Context;
use std::ops::Range;
use std::sync::Arc;

/// Where the triangles of one shape are.
#[derive(Clone)]
struct Place {
    primitive: usize,
    vertices: Range<usize>,
    indices: Range<usize>,
}

#[derive(Default)]
pub(super) struct Triangles {
    /// What else the triangles depend on.
    by: Option<(f32, TessellationOptions, [usize; 2])>,
    shapes: Vec<ClippedShape>,
    /// For each of `shapes`; without one it is worked out every time.
    places: Vec<Option<Place>>,
    primitives: Vec<ClippedPrimitive>,
}

impl Triangles {
    pub fn forget(&mut self) {
        self.by = None;
    }

    pub fn of(&mut self, ctx: &Context, shapes: Vec<ClippedShape>, scale: f32) -> &[ClippedPrimitive] {
        let options = ctx.tessellation_options(|options| *options);
        let special = options.debug_paint_clip_rects || options.debug_ignore_clip_rects;
        if special || ctx.pixels_per_point() != scale {
            self.forget();
            self.primitives = ctx.tessellate(shapes, scale);
            return &self.primitives;
        }
        let atlas = ctx.fonts(|fonts| fonts.texture_atlas());
        let (font_size, discs) = {
            let atlas = atlas.lock();
            (atlas.size(), atlas.prepared_discs())
        };
        let by = Some((scale, options, font_size));
        if self.by != by {
            self.by = by;
            self.shapes.clear();
        }
        let mut tessellator = Tessellator::new(scale, options, font_size, discs);
        let (old, old_places) = (&self.shapes, &self.places);
        let mut places = Vec::with_capacity(shapes.len());
        let mut out: Vec<ClippedPrimitive> = Vec::with_capacity(self.primitives.len());
        for (n, shape) in shapes.iter().enumerate() {
            // At the same place from the front, or from the back if there are more or fewer now.
            let from_back = (n + old.len()).checked_sub(shapes.len());
            let was = [Some(n), from_back]
                .into_iter()
                .flatten()
                .find(|&was| old.get(was).is_some_and(|old| same(old, shape)))
                .and_then(|was| old_places[was].as_ref());
            places.push(if let Some(was) = was {
                Some(copy(&self.primitives[was.primitive], was, &mut out))
            } else {
                add(&mut tessellator, shape, &mut out)
            });
        }
        // Nothing to draw, nothing to keep.
        let mut kept = 0;
        let moved: Vec<Option<usize>> = out
            .iter()
            .map(|p| {
                let keep = !matches!(&p.primitive, Primitive::Mesh(mesh) if mesh.is_empty());
                kept += keep as usize;
                keep.then(|| kept - 1)
            })
            .collect();
        let mut keep = moved.iter();
        out.retain(|_| keep.next().unwrap().is_some());
        for place in &mut places {
            *place = place.take().and_then(|place| {
                let primitive = moved[place.primitive]?;
                Some(Place { primitive, ..place })
            });
        }
        (self.shapes, self.places, self.primitives) = (shapes, places, out);
        &self.primitives
    }
}

/// `==`, but the same laid out text isn't read letter by letter.
fn same(a: &ClippedShape, b: &ClippedShape) -> bool {
    if a.clip_rect != b.clip_rect {
        return false;
    }
    match (&a.shape, &b.shape) {
        (Shape::Text(a), Shape::Text(b)) => {
            Arc::ptr_eq(&a.galley, &b.galley)
                && a.pos == b.pos
                && a.underline == b.underline
                && a.fallback_color == b.fallback_color
                && a.override_text_color == b.override_text_color
                && a.opacity_factor == b.opacity_factor
                && a.angle == b.angle
        }
        (a, b) => a == b,
    }
}

fn add(tessellator: &mut Tessellator, shape: &ClippedShape, out: &mut Vec<ClippedPrimitive>) -> Option<Place> {
    let count = |p: &ClippedPrimitive| match &p.primitive {
        Primitive::Mesh(mesh) => (mesh.vertices.len(), mesh.indices.len()),
        Primitive::Callback(_) => (0, 0),
    };
    let (before, last) = (out.len(), out.last().map_or((0, 0), count));
    tessellator.tessellate_clipped_shape(shape.clone(), out);
    if matches!(shape.shape, Shape::Vec(_) | Shape::Callback(_) | Shape::Mesh(_)) || out.is_empty() {
        return None;
    }
    let from = if out.len() == before { last } else { (0, 0) };
    let to = count(out.last()?);
    Some(Place {
        primitive: out.len() - 1,
        vertices: from.0..to.0,
        indices: from.1..to.1,
    })
}

/// The triangles from the last picture, into the last mesh of `out` or a new one, as
/// `Tessellator::tessellate_clipped_shape` decides it.
fn copy(from: &ClippedPrimitive, place: &Place, out: &mut Vec<ClippedPrimitive>) -> Place {
    let Primitive::Mesh(old) = &from.primitive else {
        unreachable!("only triangles have a place");
    };
    let fits = |p: &ClippedPrimitive| {
        p.clip_rect == from.clip_rect
            && matches!(&p.primitive, Primitive::Mesh(mesh) if mesh.texture_id == old.texture_id)
    };
    if !out.last().is_some_and(fits) {
        out.push(ClippedPrimitive {
            clip_rect: from.clip_rect,
            primitive: Primitive::Mesh(Mesh::with_texture(old.texture_id)),
        });
    }
    let primitive = out.len() - 1;
    let Primitive::Mesh(mesh) = &mut out[primitive].primitive else {
        unreachable!("it fits, or is new");
    };
    let (vertices, indices) = (mesh.vertices.len(), mesh.indices.len());
    mesh.vertices.extend_from_slice(&old.vertices[place.vertices.clone()]);
    let start = place.vertices.start as u32;
    let moved = old.indices[place.indices.clone()].iter();
    mesh.indices.extend(moved.map(|index| index - start + vertices as u32));
    Place {
        primitive,
        vertices: vertices..mesh.vertices.len(),
        indices: indices..mesh.indices.len(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{pos2, vec2, Align2, Color32, FontId, RawInput, Rect, Stroke};

    /// Moving, coming and going shapes between ones that stand still, in several clip rects.
    fn picture(ctx: &Context, t: usize) {
        for part in 0..4 {
            let area = Rect::from_min_size(pos2(200. * part as f32, 0.), vec2(190., 300.));
            let p = ctx.layer_painter(egui::LayerId::background()).with_clip_rect(area);
            p.rect_filled(area, 6., Color32::DARK_GRAY);
            for k in 0..10 {
                let at = area.min + vec2(20., 20. + 25. * k as f32);
                p.text(at, Align2::LEFT_CENTER, format!("Knob {k}"), FontId::proportional(12.), Color32::WHITE);
                p.circle_stroke(at + vec2(120., 0.), 9., Stroke::new(1.5, Color32::RED));
            }
            if part == 1 {
                for k in 0..(t * 7) % 5 {
                    p.circle_filled(area.min + vec2(10. * k as f32, t as f32), 4., Color32::GREEN);
                }
                p.text(area.center(), Align2::LEFT_CENTER, format!("{t}"), FontId::proportional(12.), Color32::WHITE);
            }
            if part == 2 {
                let line = |x| area.min + vec2(x as f32 * 4., 100. + 50. * ((x + t) as f32 * 0.3).sin());
                p.add(Shape::line((0..45).map(line).collect(), Stroke::new(2., Color32::YELLOW)));
                p.add(Shape::Vec(vec![Shape::Noop, Shape::circle_filled(area.min, t as f32, Color32::BLUE)]));
            }
        }
    }

    #[test]
    fn the_picture_is_the_one_egui_makes() {
        let ctx = Context::default();
        let mut triangles = Triangles::default();
        let mut reused = 0;
        for t in 0..40 {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(800., 300.))),
                ..Default::default()
            };
            let scale = if t < 20 { 1. } else { 1.5 };
            ctx.set_pixels_per_point(scale);
            let output = ctx.run(input, |ctx| picture(ctx, t));
            let ppp = output.pixels_per_point;
            let before = triangles.shapes.clone();
            let expected = ctx.tessellate(output.shapes.clone(), ppp);
            let got = triangles.of(&ctx, output.shapes, ppp);
            assert!(!got.is_empty() && got.len() == expected.len(), "{} {}", got.len(), expected.len());
            for (got, expected) in got.iter().zip(&expected) {
                assert_eq!(got.clip_rect, expected.clip_rect);
                match (&got.primitive, &expected.primitive) {
                    (Primitive::Mesh(got), Primitive::Mesh(expected)) => assert_eq!(got, expected),
                    _ => panic!("only triangles here"),
                }
            }
            reused += triangles.shapes.iter().filter(|s| before.iter().any(|b| same(b, s))).count();
        }
        assert!(reused > 1000, "{reused}");
    }
}
