//! Stroke icons drawn with the egui painter (no icon font, no image files). Geometry follows
//! the 24-unit symbols in `docs/design/mirrorpilot-concept.html`.

use eframe::egui::{
    self, epaint::PathShape, pos2, Color32, Painter, Pos2, Rect, Stroke, StrokeKind,
};
use std::f32::consts::PI;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    Phone,
    Group,
    Flow,
    Agent,
    Gear,
    Play,
    Stop,
    More,
    Camera,
    Wifi,
    Usb,
    Battery,
    Bolt,
    Lock,
    Plus,
    Hand,
    Search,
    Check,
    Tile,
    Package,
    Close,
    Refresh,
    Folder,
}

struct Pen<'a> {
    p: &'a Painter,
    o: Pos2,
    s: f32,
    stroke: Stroke,
    color: Color32,
}

impl Pen<'_> {
    fn pt(&self, x: f32, y: f32) -> Pos2 {
        pos2(self.o.x + x * self.s, self.o.y + y * self.s)
    }
    fn line(&self, pts: &[(f32, f32)]) {
        let pts: Vec<Pos2> = pts.iter().map(|&(x, y)| self.pt(x, y)).collect();
        self.p.add(PathShape::line(pts, self.stroke));
    }
    fn closed(&self, pts: &[(f32, f32)]) {
        let pts: Vec<Pos2> = pts.iter().map(|&(x, y)| self.pt(x, y)).collect();
        self.p.add(PathShape::closed_line(pts, self.stroke));
    }
    fn fill(&self, pts: &[(f32, f32)]) {
        let pts: Vec<Pos2> = pts.iter().map(|&(x, y)| self.pt(x, y)).collect();
        self.p
            .add(PathShape::convex_polygon(pts, self.color, Stroke::NONE));
    }
    fn rrect(&self, x: f32, y: f32, w: f32, h: f32, r: f32) {
        let rect = Rect::from_min_max(self.pt(x, y), self.pt(x + w, y + h));
        self.p
            .rect_stroke(rect, r * self.s, self.stroke, StrokeKind::Middle);
    }
    fn rrect_fill(&self, x: f32, y: f32, w: f32, h: f32, r: f32) {
        let rect = Rect::from_min_max(self.pt(x, y), self.pt(x + w, y + h));
        self.p.rect_filled(rect, r * self.s, self.color);
    }
    fn circle(&self, x: f32, y: f32, r: f32) {
        self.p.circle_stroke(self.pt(x, y), r * self.s, self.stroke);
    }
    fn dot(&self, x: f32, y: f32, r: f32) {
        self.p.circle_filled(self.pt(x, y), r * self.s, self.color);
    }
    /// Arc around (cx, cy), angles in degrees, 0° = +x, clockwise in screen space.
    fn arc(&self, cx: f32, cy: f32, r: f32, a0: f32, a1: f32) {
        let n = 14;
        let pts: Vec<(f32, f32)> = (0..=n)
            .map(|i| {
                let a = (a0 + (a1 - a0) * i as f32 / n as f32) * PI / 180.0;
                (cx + r * a.cos(), cy + r * a.sin())
            })
            .collect();
        self.line(&pts);
    }
}

/// Paints `icon` centered in `rect` (square area is used).
pub fn paint(painter: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let side = rect.width().min(rect.height());
    let s = side / 24.0;
    let o = rect.center() - egui::vec2(side / 2.0, side / 2.0);
    let pen = Pen {
        p: painter,
        o,
        s,
        stroke: Stroke::new((1.8 * s).max(1.15), color),
        color,
    };
    match icon {
        Icon::Phone => {
            pen.rrect(6.0, 2.5, 12.0, 19.0, 2.5);
            pen.line(&[(11.0, 18.5), (13.0, 18.5)]);
        }
        Icon::Group => {
            pen.rrect(2.5, 5.0, 7.0, 12.0, 1.6);
            pen.rrect(14.5, 5.0, 7.0, 12.0, 1.6);
            pen.line(&[(9.5, 11.0), (14.5, 11.0)]);
            pen.line(&[(12.5, 9.0), (14.5, 11.0), (12.5, 13.0)]);
        }
        Icon::Flow => {
            pen.rrect(3.0, 3.5, 7.0, 5.0, 1.2);
            pen.rrect(14.0, 15.5, 7.0, 5.0, 1.2);
            pen.line(&[
                (6.5, 8.5),
                (6.5, 12.5),
                (7.1, 14.0),
                (8.5, 14.5),
                (17.5, 14.5),
                (17.5, 15.5),
            ]);
        }
        Icon::Agent => {
            for seg in [
                [(12.0, 3.0), (12.0, 6.0)],
                [(12.0, 18.0), (12.0, 21.0)],
                [(3.0, 12.0), (6.0, 12.0)],
                [(18.0, 12.0), (21.0, 12.0)],
            ] {
                pen.line(&seg);
            }
            pen.rrect(7.0, 7.0, 10.0, 10.0, 2.5);
            pen.rrect(10.5, 10.5, 3.0, 3.0, 0.4);
        }
        Icon::Gear => {
            let teeth = 8;
            let mut pts = Vec::new();
            for i in 0..teeth * 4 {
                let a = (i as f32 / (teeth * 4) as f32) * 2.0 * PI - PI / 2.0;
                let r = if (i % 4) < 2 { 9.2 } else { 7.2 };
                pts.push((12.0 + r * a.cos(), 12.0 + r * a.sin()));
            }
            pen.closed(&pts);
            pen.circle(12.0, 12.0, 3.0);
        }
        Icon::Play => pen.fill(&[(8.0, 5.5), (18.5, 12.0), (8.0, 18.5)]),
        Icon::Stop => pen.rrect_fill(6.5, 6.5, 11.0, 11.0, 2.0),
        Icon::More => {
            for x in [5.0, 12.0, 19.0] {
                pen.dot(x, 12.0, 1.7);
            }
        }
        Icon::Camera => {
            pen.closed(&[
                (4.0, 8.0),
                (7.0, 8.0),
                (8.5, 5.5),
                (15.5, 5.5),
                (17.0, 8.0),
                (20.0, 8.0),
                (20.0, 19.0),
                (4.0, 19.0),
            ]);
            pen.circle(12.0, 13.0, 3.2);
        }
        Icon::Wifi => {
            pen.arc(12.0, 18.4, 12.8, 225.0, 315.0);
            pen.arc(12.0, 18.6, 8.4, 225.0, 315.0);
            pen.arc(12.0, 19.0, 4.2, 225.0, 315.0);
            pen.dot(12.0, 19.0, 1.2);
        }
        Icon::Usb => {
            pen.line(&[(12.0, 20.0), (12.0, 5.0)]);
            pen.line(&[(9.0, 7.5), (12.0, 4.0), (15.0, 7.5)]);
            pen.line(&[(12.0, 15.0), (8.0, 12.0), (8.0, 9.5)]);
            pen.line(&[(12.0, 13.0), (16.0, 10.5), (16.0, 9.0)]);
            pen.dot(12.0, 20.5, 1.6);
        }
        Icon::Battery => {
            pen.rrect(2.5, 7.0, 17.0, 10.0, 2.0);
            pen.line(&[(21.5, 10.5), (21.5, 13.5)]);
            pen.rrect_fill(5.0, 9.5, 9.0, 5.0, 0.8);
        }
        Icon::Bolt => pen.fill(&[
            (13.5, 2.5),
            (6.0, 13.5),
            (11.5, 13.5),
            (10.5, 21.5),
            (18.0, 10.5),
            (12.5, 10.5),
        ]),
        Icon::Lock => {
            pen.rrect(5.0, 11.0, 14.0, 10.0, 2.0);
            pen.line(&[(8.0, 11.0), (8.0, 8.0)]);
            pen.arc(12.0, 8.0, 4.0, 180.0, 360.0);
            pen.line(&[(16.0, 8.0), (16.0, 11.0)]);
        }
        Icon::Plus => {
            let st = Stroke::new((2.0 * s).max(1.3), color);
            painter.line_segment([pen.pt(12.0, 5.0), pen.pt(12.0, 19.0)], st);
            painter.line_segment([pen.pt(5.0, 12.0), pen.pt(19.0, 12.0)], st);
        }
        Icon::Hand => {
            pen.line(&[(8.0, 13.0), (8.0, 5.5)]);
            pen.arc(9.5, 5.5, 1.5, 180.0, 360.0);
            pen.line(&[(11.0, 5.5), (11.0, 12.0)]);
            pen.line(&[(11.0, 11.0), (11.0, 4.0)]);
            pen.arc(12.5, 4.0, 1.5, 180.0, 360.0);
            pen.line(&[(14.0, 4.0), (14.0, 11.0)]);
            pen.line(&[(14.0, 11.0), (14.0, 5.5)]);
            pen.arc(15.5, 5.5, 1.5, 180.0, 360.0);
            pen.line(&[(17.0, 5.5), (17.0, 14.0)]);
            pen.line(&[
                (17.0, 14.0),
                (16.4, 17.0),
                (14.8, 19.4),
                (12.6, 20.7),
                (10.5, 21.0),
                (7.6, 20.4),
                (5.6, 18.6),
                (4.0, 16.0),
                (3.0, 13.0),
            ]);
            pen.line(&[
                (3.0, 13.0),
                (3.5, 11.9),
                (4.6, 11.4),
                (5.7, 11.7),
                (8.0, 14.0),
            ]);
        }
        Icon::Search => {
            pen.circle(11.0, 11.0, 6.5);
            pen.line(&[(16.0, 16.0), (20.5, 20.5)]);
        }
        Icon::Check => {
            let st = Stroke::new((2.4 * s).max(1.4), color);
            painter.add(PathShape::line(
                vec![pen.pt(5.0, 12.5), pen.pt(9.5, 17.0), pen.pt(19.0, 7.5)],
                st,
            ));
        }
        Icon::Tile => {
            for (x, y) in [(3.5, 3.5), (13.5, 3.5), (3.5, 13.5), (13.5, 13.5)] {
                pen.rrect(x, y, 7.0, 7.0, 1.4);
            }
        }
        Icon::Package => {
            pen.closed(&[
                (12.0, 2.8),
                (20.5, 7.5),
                (20.5, 16.5),
                (12.0, 21.2),
                (3.5, 16.5),
                (3.5, 7.5),
            ]);
            pen.line(&[(3.5, 7.5), (12.0, 12.0), (20.5, 7.5)]);
            pen.line(&[(12.0, 12.0), (12.0, 21.2)]);
        }
        Icon::Close => {
            pen.line(&[(6.0, 6.0), (18.0, 18.0)]);
            pen.line(&[(18.0, 6.0), (6.0, 18.0)]);
        }
        Icon::Refresh => {
            pen.arc(12.0, 12.0, 7.5, -60.0, 230.0);
            pen.line(&[(15.8, 2.6), (15.75, 5.5), (18.9, 6.2)]);
        }
        Icon::Folder => {
            pen.closed(&[
                (3.0, 6.0),
                (9.0, 6.0),
                (11.0, 8.0),
                (21.0, 8.0),
                (21.0, 19.0),
                (3.0, 19.0),
            ]);
        }
    }
}

/// Allocates a `size`×`size` area in `ui` and paints `icon` there.
pub fn show(ui: &mut egui::Ui, icon: Icon, size: f32, color: Color32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
    paint(ui.painter(), rect, icon, color);
    resp
}

/// Paints the MirrorPilot mark (ink tile, phone outline, teal pilot arrow) into `rect`.
pub fn paint_mark(painter: &Painter, rect: Rect) {
    let side = rect.width().min(rect.height());
    let s = side / 256.0;
    let o = rect.center() - egui::vec2(side / 2.0, side / 2.0);
    let pt = |x: f32, y: f32| pos2(o.x + x * s, o.y + y * s);
    let ink = Color32::from_rgb(0x0E, 0x15, 0x25);
    painter.rect_filled(
        Rect::from_min_max(pt(8.0, 8.0), pt(248.0, 248.0)),
        56.0 * s,
        ink,
    );
    painter.rect_stroke(
        Rect::from_min_max(pt(50.0, 38.0), pt(154.0, 218.0)),
        24.0 * s,
        Stroke::new(20.0 * s, Color32::from_rgb(0xE6, 0xED, 0xF5)),
        StrokeKind::Middle,
    );
    let arrow = vec![
        pt(112.0, 104.0),
        pt(226.0, 154.0),
        pt(176.0, 172.0),
        pt(158.0, 224.0),
    ];
    // Keyline first (ink), then the teal fill on top: the arrow stays readable where it
    // crosses the phone outline. The arrow is concave, so fill it as two triangles.
    painter.add(PathShape::closed_line(
        arrow.clone(),
        Stroke::new(14.0 * s, ink),
    ));
    let teal = Color32::from_rgb(0x19, 0xD3, 0xB4);
    painter.add(PathShape::convex_polygon(
        vec![arrow[0], arrow[1], arrow[2]],
        teal,
        Stroke::NONE,
    ));
    painter.add(PathShape::convex_polygon(
        vec![arrow[0], arrow[2], arrow[3]],
        teal,
        Stroke::NONE,
    ));
}
