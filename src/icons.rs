use super::*;
pub(super) fn glyph(p: &Painter, c: Pos2, name: &str, color: Color32) {
    let stroke = Stroke::new(1.45_f32, color);
    let pt = |x: f32, y: f32| c + vec2(x, y);
    let line = |points: &[(f32, f32)]| {
        p.add(Shape::line(
            points.iter().map(|(x, y)| pt(*x, *y)).collect(),
            stroke,
        ));
    };
    let rect = |x, y, w: f32, h: f32| {
        p.rect_stroke(
            Rect::from_min_size(pt(x, y), vec2(w, h)),
            1.5,
            stroke,
            StrokeKind::Middle,
        );
    };
    match name {
        "settings" => {
            p.circle_stroke(c, 5.8, stroke);
            p.circle_stroke(c, 2.2, stroke);
            for i in 0..8 {
                let v = Vec2::angled(i as f32 * std::f32::consts::FRAC_PI_4);
                p.line_segment([c + v * 6., c + v * 8.], Stroke::new(2.5_f32, color));
            }
        }
        "cluster" => {
            rect(-3., -8., 6., 5.);
            rect(-8., 3., 6., 5.);
            rect(2., 3., 6., 5.);
            line(&[(-5., 3.), (-5., 0.), (5., 0.), (5., 3.)]);
            line(&[(0., -3.), (0., 0.)])
        }
        "node" => {
            for y in [-7., 1.] {
                rect(-8., y, 16., 6.);
                p.circle_filled(pt(-5., y + 3.), 1., color);
                line(&[(1., y + 3.), (5., y + 3.)])
            }
        }
        "vm" => {
            rect(-8., -6., 16., 11.);
            line(&[(-4., 8.), (4., 8.)]);
            line(&[(0., 5.), (0., 8.)])
        }
        "ssh" => {
            line(&[(-6., -5.), (-1., 0.), (-6., 5.)]);
            line(&[(1., 5.), (7., 5.)])
        }
        "down" => line(&[(-4., -2.), (0., 2.), (4., -2.)]),
        "right" => line(&[(-2., -4.), (2., 0.), (-2., 4.)]),
        "more" => {
            for x in [-6., 0., 6.] {
                p.circle_filled(pt(x, 0.), 1.45_f32, color);
            }
        }
        "sidebar" => {
            rect(-8., -7., 16., 14.);
            line(&[(-2., -7.), (-2., 7.)])
        }
        "key" => {
            p.circle_stroke(pt(-4., -3.), 4., stroke);
            line(&[(-1., 0.), (6., 7.), (8., 5.)]);
            line(&[(3., 4.), (5., 2.)])
        }
        "sun" => {
            p.circle_stroke(c, 3.6, stroke);
            for i in 0..8 {
                let d = Vec2::angled(i as f32 * std::f32::consts::FRAC_PI_4);
                p.line_segment([c + d * 6., c + d * 8.5], stroke);
            }
        }
        "moon" => {
            line(&[
                (2., -8.),
                (-3., -7.),
                (-7., -3.),
                (-7., 2.),
                (-4., 6.),
                (1., 8.),
                (6., 5.),
                (8., 1.),
                (4., 2.),
                (0., 0.),
                (-1., -4.),
                (2., -8.),
            ]);
        }
        "copy" => {
            rect(-3., -3., 11., 11.);
            line(&[(-6., 3.), (-8., 3.), (-8., -8.), (3., -8.), (3., -6.)]);
        }
        "paste" => {
            rect(-7., -6., 14., 14.);
            rect(-3., -8., 6., 4.);
            line(&[(-3., 0.), (3., 0.)]);
            line(&[(-3., 4.), (2., 4.)]);
        }
        "refresh" => {
            let points = (0..25)
                .map(|i| c + Vec2::angled(-0.6 - i as f32 * 0.220) * 7.)
                .collect();
            p.add(Shape::line(points, stroke));
            line(&[(6., -8.), (6., -3.), (1., -3.)]);
        }
        "add" => {
            line(&[(-6., 0.), (6., 0.)]);
            line(&[(0., -6.), (0., 6.)])
        }
        "close" => {
            line(&[(-4., -4.), (4., 4.)]);
            line(&[(-4., 4.), (4., -4.)])
        }
        _ => {}
    }
}
pub(super) fn tool(ui: &mut Ui, name: &str, hint: &str) -> Response {
    let (r, response) = ui.allocate_exact_size(vec2(29., 29.), Sense::click());
    let blend = ui
        .ctx()
        .animate_bool_with_time(response.id.with("hot"), response.hovered(), 0.11);
    let col = ui.visuals().text_color();
    ui.painter()
        .rect_filled(r, 7., col.gamma_multiply(0.115 * blend));
    glyph(ui.painter(), r.center(), name, col);
    response
        .on_hover_text(hint)
        .on_hover_cursor(CursorIcon::PointingHand)
}
pub(super) const ACTION_HEIGHT: f32 = 36.;
pub(super) fn action(ui: &mut Ui, name: &str, text: &str, primary: bool, light: bool) -> bool {
    let (rect, r) =
        ui.allocate_exact_size(vec2(ui.available_width(), ACTION_HEIGHT), Sense::click());
    let hover = ui
        .ctx()
        .animate_bool_with_time(r.id.with("hover"), r.hovered(), 0.13);
    let fg = if primary {
        if light {
            Color32::WHITE
        } else {
            rgb(0x062c27)
        }
    } else {
        ui.visuals().text_color()
    };
    let bg = if primary {
        accent(light)
    } else {
        ui.visuals().widgets.inactive.bg_fill
    };
    ui.painter().rect_filled(rect, 9., bg);
    ui.painter()
        .rect_filled(rect, 9., fg.gamma_multiply(hover * 0.09));
    glyph(ui.painter(), rect.center() - vec2(59., 0.), name, fg);
    ui.painter().text(
        rect.center() - vec2(37., 0.),
        Align2::LEFT_CENTER,
        text,
        FontId::proportional(15.),
        fg,
    );
    r.on_hover_cursor(CursorIcon::PointingHand).clicked()
}
pub(super) fn entry(
    ui: &mut Ui,
    kind: &str,
    text: &str,
    detail: &str,
    expanded: bool,
    chosen: bool,
    enabled: bool,
    light: bool,
) -> (bool, bool, bool) {
    let (r, resp) = ui.allocate_exact_size(
        vec2(
            ui.available_width(),
            if kind == "cluster" { 36. } else { 32. },
        ),
        Sense::click(),
    );
    let indent = match kind {
        "cluster" => 0.,
        "node" => 15.,
        _ => 35.,
    };
    let left = r.left() + indent;
    let y = r.center().y;
    let p = ui.painter();
    let faded = ui.visuals().text_color().gamma_multiply(0.58);
    let fg = if !enabled {
        faded
    } else if chosen || kind == "cluster" {
        accent(light)
    } else {
        ui.visuals().text_color()
    };
    let hover =
        ui.ctx()
            .animate_bool_with_time(resp.id.with("hover"), resp.hovered() && enabled, 0.10);
    let bg = if chosen {
        ui.visuals().selection.bg_fill
    } else {
        ui.visuals().text_color().gamma_multiply(hover * 0.075)
    };
    p.rect_filled(r, 8., bg);
    if chosen {
        p.rect_filled(
            Rect::from_min_size(r.left_center() - vec2(0., 9.), vec2(3., 18.)),
            2.,
            accent(light),
        );
    }
    if kind != "vm" {
        glyph(
            p,
            pos2(left + 10., y),
            if expanded { "down" } else { "right" },
            faded,
        )
    } else {
        p.circle_filled(
            pos2(left + 10., y),
            3.2,
            if enabled { accent(light) } else { faded },
        );
    }
    glyph(
        p,
        pos2(left + 32., y),
        kind,
        if kind == "node" {
            rgb(if light { 0x376db1 } else { 0x92b4e5 })
        } else {
            fg
        },
    );
    let xr = r.right() - 16.;
    let mut x = left + 49.;
    let mut end = xr - 14.;
    if kind == "vm" {
        p.text(
            pos2(x, y),
            Align2::LEFT_CENTER,
            detail,
            FontId::monospace(13.),
            faded,
        );
        x += 42.;
    } else if !detail.is_empty() {
        p.text(
            pos2(end, y),
            Align2::RIGHT_CENTER,
            detail,
            FontId::proportional(12.),
            if kind == "cluster" {
                rgb(0xe39243)
            } else {
                faded
            },
        );
        end -= if kind == "cluster" { 40. } else { 23. }
    }
    if end > x {
        p.with_clip_rect(
            Rect::from_min_max(pos2(x, r.top()), pos2(end, r.bottom())).intersect(ui.clip_rect()),
        )
        .text(
            pos2(x, y),
            Align2::LEFT_CENTER,
            text,
            FontId::proportional(if kind == "cluster" { 16. } else { 14.5 }),
            fg,
        );
    }
    if enabled {
        glyph(
            p,
            pos2(xr, y),
            if kind == "node" { "ssh" } else { "more" },
            if kind == "node" { accent(light) } else { faded },
        )
    }
    let pointer = resp
        .interact_pointer_pos()
        .or_else(|| resp.hover_pos())
        .unwrap_or_default()
        .x;
    let more = pointer > r.right() - 32.;
    let info = if !enabled {
        "Stopped"
    } else if more {
        if kind == "cluster" {
            "Cluster settings"
        } else {
            "SSH settings"
        }
    } else if kind == "cluster" {
        "Expand or collapse"
    } else {
        "Double-click to connect"
    };
    let click = resp.clicked() && enabled;
    let double = resp.double_clicked() && enabled && !more;
    resp.on_hover_text(format!("{text}   ·   {info}"))
        .on_hover_cursor(if enabled {
            CursorIcon::PointingHand
        } else {
            CursorIcon::Default
        });
    (
        click && !more && (kind == "cluster" || pointer < left + 21.),
        double,
        click && more,
    )
}
