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
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum AddItem {
    Ssh,
    Cluster,
    Profile,
}

pub(super) fn add_id() -> Id {
    Id::new("workspace-add")
}

pub(super) fn add_menu(ui: &mut Ui, light: bool, compact: bool) -> Option<AddItem> {
    let id = add_id();
    let mut anchor = if compact {
        tool(ui, "add", "Add a connection or cluster")
    } else {
        let (rect, r) = ui.allocate_exact_size(vec2(78., 32.), Sense::click());
        let open = ui.memory(|m| m.is_popup_open(id));
        let t = ui
            .ctx()
            .animate_bool_with_time(id.with("hover"), r.hovered() || open, 0.12);
        let ink = if light { Color32::WHITE } else { rgb(0x062c27) };
        ui.painter()
            .rect_filled(rect, 8., accent(light).gamma_multiply(0.87 + 0.13 * t));
        glyph(ui.painter(), rect.left_center() + vec2(14., 0.), "add", ink);
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            "Add",
            FontId::proportional(15.),
            ink,
        );
        glyph(
            ui.painter(),
            rect.right_center() - vec2(13., 0.),
            "down",
            ink,
        );
        r.on_hover_cursor(CursorIcon::PointingHand)
    };
    if anchor.clicked() {
        release_focus(ui.ctx());
        ui.memory_mut(|m| m.toggle_popup(id));
    }
    // Align the menu's right edge with the trigger, including on narrow sidebars.
    let width = 232_f32.min(anchor.rect.right() - ui.ctx().screen_rect().left() - 6.);
    anchor.rect.min.x = anchor.rect.right() - width;
    anchor.rect.max.y += 5.;
    let mut selected = None;
    eg::popup_below_widget(
        ui,
        id,
        &anchor,
        eg::PopupCloseBehavior::CloseOnClick,
        |ui| {
            ui.spacing_mut().item_spacing.y = 3.;
            for (item, icon, title, detail) in [
                (
                    AddItem::Ssh,
                    "ssh",
                    "SSH connection",
                    "Connect by hostname or IP",
                ),
                (
                    AddItem::Cluster,
                    "cluster",
                    "Proxmox cluster",
                    "Browse nodes and guests",
                ),
                (
                    AddItem::Profile,
                    "key",
                    "Login profile",
                    "Manage saved credentials",
                ),
            ] {
                if item == AddItem::Profile {
                    ui.separator();
                }
                let (rect, r) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 49.), Sense::click());
                let r = r.on_hover_cursor(CursorIcon::PointingHand);
                let painter = ui.painter();
                let hot = ui.ctx().animate_bool_with_time(
                    r.id.with("hover"),
                    r.hovered() || r.has_focus(),
                    0.09,
                );
                painter.rect_filled(rect, 7., accent(light).gamma_multiply(hot * 0.12));
                let c = rect.left_center() + vec2(20., 0.);
                painter.rect_filled(
                    Rect::from_center_size(c, vec2(30., 30.)),
                    8.,
                    accent(light).gamma_multiply(0.10),
                );
                glyph(painter, c, icon, accent(light));
                painter.text(
                    c + vec2(24., -9.),
                    Align2::LEFT_CENTER,
                    title,
                    FontId::proportional(15.),
                    ui.visuals().text_color(),
                );
                painter.text(
                    c + vec2(24., 10.),
                    Align2::LEFT_CENTER,
                    detail,
                    FontId::proportional(12.),
                    ui.visuals().weak_text_color(),
                );
                if r.clicked() {
                    selected = Some(item);
                }
            }
        },
    );
    selected
}
pub(super) fn section(ui: &mut Ui, title: &str, count: usize) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).small().weak().strong());
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new(count.to_string()).small().weak());
        });
    });
}
pub(super) fn vm_row(
    ui: &mut Ui,
    title: &str,
    id: &str,
    chosen: bool,
    running: bool,
    power: bool,
    pending: bool,
    light: bool,
) -> (bool, bool, bool) {
    let extra = if power || pending { 28. } else { 0. };
    ui.horizontal(|ui| {
        let width = (ui.available_width() - extra).max(1.);
        ui.spacing_mut().item_spacing.x = 0.;
        let (_, quick, settings) = ui
            .allocate_ui_with_layout(vec2(width, 32.), Layout::top_down(Align::Min), |ui| {
                entry(
                    ui,
                    "vm",
                    title,
                    id,
                    false,
                    chosen,
                    running && !pending,
                    light,
                )
            })
            .inner;
        let mut pressed = false;
        if pending {
            ui.add(Spinner::new().size(17.))
                .on_hover_text("Waiting for Proxmox");
        } else if power {
            let (r, response) = ui.allocate_exact_size(vec2(28., 28.), Sense::click());
            let ink = if running {
                if light {
                    rgb(0xb44c28)
                } else {
                    rgb(0xffad81)
                }
            } else {
                accent(light)
            };
            let hover = ui.ctx().animate_bool_with_time(
                response.id.with("power"),
                response.hovered(),
                0.12,
            );
            ui.painter()
                .rect_filled(r, 7., ink.gamma_multiply(hover * 0.15));
            let c = r.center();
            if running {
                let stroke = Stroke::new(1.6_f32, ink);
                let points = (0..=24)
                    .map(|i| c + Vec2::angled(-0.95 + i as f32 * 5.04 / 24.) * 6.5)
                    .collect();
                ui.painter().add(Shape::line(points, stroke));
                ui.painter()
                    .line_segment([c - vec2(0., 8.), c - vec2(0., 0.5)], stroke);
            } else {
                ui.painter().add(Shape::convex_polygon(
                    vec![c + vec2(-4., -7.), c + vec2(7., 0.), c + vec2(-4., 7.)],
                    ink,
                    Stroke::NONE,
                ));
            }
            pressed = response
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text(if running { "Stop VM…" } else { "Start VM…" })
                .clicked();
        }
        (quick, settings, pressed)
    })
    .inner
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
        "cluster" | "ssh" => 0.,
        "node" => 15.,
        _ => 22.,
    };
    let left = r.left() + indent - if kind == "ssh" { 19. } else { 0. };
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
    if kind != "ssh" && kind != "vm" {
        glyph(
            p,
            pos2(left + 10., y),
            if expanded { "down" } else { "right" },
            faded,
        )
    } else if kind == "vm" {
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

#[test]
fn add_menu_pointer_and_escape() {
    for compact in [false, true] {
        let ctx = Context::default();
        let frame = |events: Vec<Event>| {
            let mut result = None;
            let _ = ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(820., 530.))),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    CentralPanel::default().show(ctx, |ui| {
                        ui.horizontal(|ui| {
                            ui.add_space(155.);
                            result = add_menu(ui, false, compact);
                        });
                    });
                },
            );
            result
        };
        let click = |pos: Pos2| {
            frame(vec![Event::PointerMoved(pos)]);
            let press = |pressed| Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            frame(vec![press(true)]);
            frame(vec![press(false)])
        };
        let trigger = pos2(179., 21.);
        for (y, item) in [
            (74., AddItem::Ssh),
            (126., AddItem::Cluster),
            (190., AddItem::Profile),
        ] {
            click(trigger);
            assert!(ctx.memory(|m| m.is_popup_open(add_id())));
            frame(vec![]);
            assert_eq!(click(pos2(100., y)), Some(item));
            assert!(!ctx.memory(|m| m.is_popup_open(add_id())));
            frame(vec![]);
        }
        click(trigger);
        frame(vec![Event::Key {
            key: Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }]);
        assert!(!ctx.memory(|m| m.is_popup_open(add_id())));
    }
}
