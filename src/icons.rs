//! Vector glass app icons (DESIGN.md › Icons): gradient squircle tile, frosted
//! top layer + rim light, white glyph with a soft shadow, all lit from the
//! top-left. Rendered once per pixel size and cached.
use crate::apps::AppId;
use crate::gfx::{self, box_blur, sprite, squircle_path, Canvas, Image, Rect};
use crate::global::Global;
use alloc::collections::BTreeMap;
use tiny_skia::{BlendMode, Color, FillRule, GradientStop, LineCap, LineJoin, LinearGradient, Paint, PathBuilder, PixmapMut, Point, SpreadMode, Stroke, Transform};

static CACHE: Global<BTreeMap<(u8, usize), Image>> = Global::new(BTreeMap::new());

pub fn get(id: AppId, px: usize) -> &'static Image {
    CACHE.get().entry((id as u8, px)).or_insert_with(|| render(id, px))
}

fn col(c: u32, a: f32) -> Color {
    Color::from_rgba8((c >> 16) as u8, (c >> 8) as u8, c as u8, (a * 255.0) as u8)
}

fn white() -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color_rgba8(255, 255, 255, 255);
    p.anti_alias = true;
    p
}

fn render(id: AppId, s: usize) -> Image {
    let sf = s as f32;
    let (c0, c1) = id.colors();
    let tile_r = Rect::new(0.0, 0.0, sf, sf);
    let radius = 0.22 * sf;
    // 1. gradient tile + 2. frosted top layer + rim light
    let mut tile = sprite(s, s, |pm| {
        let path = squircle_path(tile_r, radius);
        let mut p = Paint::default();
        p.anti_alias = true;
        p.shader = LinearGradient::new(Point::from_xy(0.0, 0.0), Point::from_xy(sf, sf), alloc::vec![GradientStop::new(0.0, col(c0, 1.0)), GradientStop::new(1.0, col(c1, 1.0))], SpreadMode::Pad, Transform::identity()).unwrap();
        pm.fill_path(&path, &p, FillRule::Winding, Transform::identity(), None);
        p.shader = LinearGradient::new(Point::from_xy(0.0, 0.0), Point::from_xy(0.0, sf * 0.55), alloc::vec![GradientStop::new(0.0, col(0xffffff, 0.24)), GradientStop::new(1.0, col(0xffffff, 0.0))], SpreadMode::Pad, Transform::identity()).unwrap();
        pm.fill_path(&path, &p, FillRule::Winding, Transform::identity(), None);
        let rim = squircle_path(tile_r.inset(0.75), radius - 0.75);
        p.shader = LinearGradient::new(Point::from_xy(0.0, 0.0), Point::from_xy(sf * 0.25, sf * 0.45), alloc::vec![GradientStop::new(0.0, col(0xffffff, 0.55)), GradientStop::new(1.0, col(0xffffff, 0.0))], SpreadMode::Pad, Transform::identity()).unwrap();
        let st = Stroke { width: (sf / 90.0).max(1.0), ..Stroke::default() };
        pm.stroke_path(&rim, &p, &st, Transform::identity(), None);
    });
    // 3. glyph in a 100×100 design box centred on the tile
    let k = sf / 100.0;
    let glyph = sprite(s, s, |pm| draw_glyph(id, pm, Transform::from_scale(k, k)));
    let mut shadow = Image::new(s, s);
    for (d, g) in shadow.px.iter_mut().zip(glyph.px.iter()) {
        *d = ((g >> 24) * 46 / 255) << 24; // black 18 %
    }
    box_blur(&mut shadow, (s / 70).max(1), 2);
    let mut c = Canvas::new(tile.px.as_mut_ptr(), s, s);
    let off = (sf / 64.0).max(1.0) as i32;
    c.blit(&shadow, off, off * 3 / 2, 255);
    c.blit(&glyph, 0, 0, 255);
    if id == AppId::Calendar {
        let d = crate::time::now();
        let day = alloc::format!("{}", d.day);
        let sty = crate::text::st(crate::text::F::Semibold, sf * 0.40 / gfx::SCALE, -0.02);
        crate::text::draw_in(&mut c, Rect::new(0.0, sf * 0.36 / gfx::SCALE, sf / gfx::SCALE, sf * 0.5 / gfx::SCALE), &day, sty, 0xffff_ffff, crate::text::Align::Center);
    }
    // keep alpha outside the squircle exactly zero (no glyph shadow spill)
    let mask = gfx::Shape::new(Rect::new(0.0, 0.0, sf / gfx::SCALE, sf / gfx::SCALE), radius / gfx::SCALE);
    let mut row = alloc::vec![0u8; s];
    for y in 0..s {
        mask.row(y as i32, 0, s as i32, &mut row);
        for x in 0..s {
            let p = &mut tile.px[y * s + x];
            *p = gfx::scale(*p, row[x] as u32);
        }
    }
    tile
}

fn rrect(x: f32, y: f32, w: f32, h: f32, r: f32) -> tiny_skia::Path {
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.quad_to(x + w, y, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.quad_to(x + w, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.quad_to(x, y + h, x, y + h - r);
    pb.line_to(x, y + r);
    pb.quad_to(x, y, x + r, y);
    pb.close();
    pb.finish().unwrap()
}

fn circle(cx: f32, cy: f32, r: f32) -> tiny_skia::Path {
    PathBuilder::from_circle(cx, cy, r).unwrap()
}

fn poly(pts: &[(f32, f32)], close: bool) -> tiny_skia::Path {
    let mut pb = PathBuilder::new();
    pb.move_to(pts[0].0, pts[0].1);
    for p in &pts[1..] {
        pb.line_to(p.0, p.1);
    }
    if close {
        pb.close();
    }
    pb.finish().unwrap()
}

fn draw_glyph(id: AppId, pm: &mut PixmapMut, t: Transform) {
    let w = white();
    let mut clear = white();
    clear.blend_mode = BlendMode::Clear;
    let fill = |pm: &mut PixmapMut, p: &tiny_skia::Path, paint: &Paint| pm.fill_path(p, paint, FillRule::Winding, t, None);
    let stroke = |pm: &mut PixmapMut, p: &tiny_skia::Path, width: f32| {
        let st = Stroke { width, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Stroke::default() };
        pm.stroke_path(p, &w, &st, t, None);
    };
    match id {
        AppId::Settings => {
            for i in 0..8 {
                let a = i as f32 * core::f32::consts::PI / 4.0;
                let tt = t.pre_concat(Transform::from_rotate_at(a.to_degrees(), 50.0, 50.0));
                pm.fill_path(&rrect(43.0, 17.0, 14.0, 16.0, 3.5), &w, FillRule::Winding, tt, None);
            }
            fill(pm, &circle(50.0, 50.0, 25.0), &w);
            fill(pm, &circle(50.0, 50.0, 10.5), &clear);
        }
        AppId::Notes => {
            fill(pm, &rrect(25.0, 20.0, 50.0, 60.0, 9.0), &w);
            for (i, len) in [34.0, 34.0, 24.0].iter().enumerate() {
                fill(pm, &rrect(33.0, 36.0 + i as f32 * 12.0, *len, 5.0, 2.5), &clear);
            }
            fill(pm, &rrect(25.0, 20.0, 50.0, 9.0, 4.0), &clear);
            fill(pm, &rrect(29.0, 22.0, 42.0, 5.0, 2.5), &w);
        }
        AppId::Sketch => {
            let tt = t.pre_concat(Transform::from_rotate_at(45.0, 50.0, 50.0));
            pm.fill_path(&rrect(43.0, 14.0, 14.0, 50.0, 5.0), &w, FillRule::Winding, tt, None);
            pm.fill_path(&poly(&[(43.0, 68.0), (57.0, 68.0), (50.0, 84.0)], true), &w, FillRule::Winding, tt, None);
            pm.fill_path(&rrect(43.0, 61.0, 14.0, 4.0, 1.0), &clear, FillRule::Winding, tt, None);
        }
        AppId::Photos => {
            let st = Stroke { width: 6.0, line_join: LineJoin::Round, ..Stroke::default() };
            pm.stroke_path(&rrect(20.0, 24.0, 60.0, 52.0, 9.0), &w, &st, t, None);
            fill(pm, &poly(&[(24.0, 72.0), (42.0, 48.0), (54.0, 62.0), (62.0, 54.0), (76.0, 72.0)], true), &w);
            fill(pm, &circle(63.0, 39.0, 6.0), &w);
        }
        AppId::Files => {
            fill(pm, &poly(&[(18.0, 30.0), (18.0, 26.0), (22.0, 22.0), (40.0, 22.0), (46.0, 29.0), (78.0, 29.0), (82.0, 33.0), (82.0, 36.0), (18.0, 36.0)], true), &w);
            fill(pm, &rrect(18.0, 33.0, 64.0, 45.0, 7.0), &w);
            fill(pm, &rrect(18.0, 33.0, 64.0, 4.0, 1.0), &clear);
        }
        AppId::Calculator => {
            for (i, (x, y)) in [(22.0, 22.0), (53.0, 22.0), (22.0, 53.0), (53.0, 53.0)].iter().enumerate() {
                fill(pm, &rrect(*x, *y, 25.0, 25.0, 7.0), &w);
                let (cx, cy) = (x + 12.5, y + 12.5);
                match i {
                    0 => {
                        fill(pm, &rrect(cx - 7.0, cy - 2.0, 14.0, 4.0, 2.0), &clear);
                        fill(pm, &rrect(cx - 2.0, cy - 7.0, 4.0, 14.0, 2.0), &clear);
                    }
                    1 => fill(pm, &rrect(cx - 7.0, cy - 2.0, 14.0, 4.0, 2.0), &clear),
                    2 => {
                        let tt = t.pre_concat(Transform::from_rotate_at(45.0, cx, cy));
                        pm.fill_path(&rrect(cx - 7.0, cy - 2.0, 14.0, 4.0, 2.0), &clear, FillRule::Winding, tt, None);
                        pm.fill_path(&rrect(cx - 2.0, cy - 7.0, 4.0, 14.0, 2.0), &clear, FillRule::Winding, tt, None);
                    }
                    _ => {
                        fill(pm, &rrect(cx - 7.0, cy - 5.0, 14.0, 4.0, 2.0), &clear);
                        fill(pm, &rrect(cx - 7.0, cy + 1.0, 14.0, 4.0, 2.0), &clear);
                    }
                }
            }
        }
        AppId::Clock => {
            let st = Stroke { width: 6.0, ..Stroke::default() };
            pm.stroke_path(&circle(50.0, 50.0, 29.0), &w, &st, t, None);
            stroke(pm, &poly(&[(50.0, 50.0), (50.0, 31.0)], false), 6.0);
            stroke(pm, &poly(&[(50.0, 50.0), (63.0, 58.0)], false), 6.0);
            fill(pm, &circle(50.0, 50.0, 4.5), &w);
        }
        AppId::Monitor => {
            stroke(pm, &poly(&[(20.0, 58.0), (33.0, 58.0), (40.0, 40.0), (50.0, 70.0), (59.0, 28.0), (67.0, 58.0), (80.0, 58.0)], false), 6.5);
        }
        AppId::Terminal => {
            stroke(pm, &poly(&[(26.0, 33.0), (43.0, 50.0), (26.0, 67.0)], false), 7.5);
            stroke(pm, &poly(&[(51.0, 67.0), (74.0, 67.0)], false), 7.5);
        }
        AppId::Calendar => {
            fill(pm, &rrect(22.0, 14.0, 56.0, 14.0, 4.0), &w);
        }
        AppId::Reminders => {
            for i in 0..3 {
                let y = 30.0 + i as f32 * 20.0;
                if i == 0 {
                    fill(pm, &circle(30.0, y, 7.0), &w);
                    let st = Stroke { width: 3.2, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Stroke::default() };
                    pm.stroke_path(&poly(&[(26.5, y), (29.0, y + 3.0), (33.5, y - 3.0)], false), &clear, &st, t, None);
                } else {
                    let st = Stroke { width: 3.5, ..Stroke::default() };
                    pm.stroke_path(&circle(30.0, y, 6.0), &w, &st, t, None);
                }
                fill(pm, &rrect(44.0, y - 3.0, 34.0, 6.0, 3.0), &w);
            }
        }
        AppId::Converter => {
            stroke(pm, &poly(&[(24.0, 38.0), (74.0, 38.0)], false), 6.5);
            stroke(pm, &poly(&[(62.0, 26.0), (74.0, 38.0), (62.0, 50.0)], false), 6.5);
            stroke(pm, &poly(&[(76.0, 62.0), (26.0, 62.0)], false), 6.5);
            stroke(pm, &poly(&[(38.0, 50.0), (26.0, 62.0), (38.0, 74.0)], false), 6.5);
        }
        AppId::Tips => {
            fill(pm, &circle(50.0, 42.0, 21.0), &w);
            fill(pm, &rrect(40.0, 56.0, 20.0, 14.0, 3.0), &w);
            fill(pm, &rrect(42.0, 73.0, 16.0, 6.0, 3.0), &w);
            fill(pm, &rrect(38.0, 63.0, 24.0, 3.0, 1.5), &clear);
        }
    }
}
