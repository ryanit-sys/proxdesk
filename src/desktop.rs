#[path = "icons.rs"]
mod icons;
use super::*;
use eframe::egui::{self as eg, *};
use icons::*;
use std::collections::HashSet;
type Pos = (u16, u16);
struct Tab {
    id: u64,
    request: Value,
    screen: vt100::Parser,
    done: bool,
    review: Option<Value>,
    sel: Option<(Pos, Pos)>,
    menu: Option<bool>,
    pending: bool,
    unread: bool,
}
impl Tab {
    fn new(id: u64, request: Value) -> Self {
        Self {
            id,
            request,
            screen: vt100::Parser::new(30, 100, 5000),
            done: false,
            review: None,
            sel: None,
            menu: None,
            pending: false,
            unread: false,
        }
    }
    fn selected_text(&self) -> Option<String> {
        let (a, b) = self.sel?;
        let (a, b) = (a.min(b), a.max(b));
        let text = self
            .screen
            .screen()
            .contents_between(a.0, a.1, b.0, b.1 + 1);
        (!text.is_empty()).then_some(text)
    }
    fn send(&mut self, api: &App, text: String) {
        if !self.done && !text.is_empty() {
            self.sel = None;
            self.screen.set_scrollback(0);
            if let Some(s) = api.sessions.lock().unwrap().get(&self.id) {
                let _ = s.input.send(text);
            }
        }
    }
    fn paste(&mut self, api: &App, text: String) {
        let clean = text.replace('\x1b', "").replace("\r\n", "\n");
        self.send(
            api,
            if self.screen.screen().bracketed_paste() {
                format!("\x1b[200~{clean}\x1b[201~")
            } else {
                clean.replace('\n', "\r")
            },
        )
    }
    fn draw(&mut self, ui: &mut Ui, api: &App, font: f32, theme: Theme) {
        let light = theme == Theme::Light;
        let f = FontId::monospace(font);
        let w = ui.fonts(|fonts| fonts.glyph_width(&f, 'M'));
        let h = ui.fonts(|fonts| fonts.row_height(&f)).ceil() + 1.;
        let (area, res) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        let rect = area.shrink(8.);
        let cols = ((rect.width() / w) as u16).clamp(10, 500);
        let rows = ((rect.height() / h) as u16).clamp(3, 300);
        if self.screen.screen().size() != (rows, cols) {
            self.sel = None;
            self.screen.set_size(rows, cols);
            if !self.done {
                let _ = api.dispatch(json!({"op":"resize","id":self.id,"rows":rows,"cols":cols}));
            }
        }
        if res.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::Text);
            let delta = ui.input(|i| i.raw_scroll_delta.y);
            if delta != 0. {
                let n = self.screen.screen().scrollback() as i32;
                self.screen
                    .set_scrollback((n + (delta / 12.).round() as i32).max(0) as usize);
                self.sel = None;
            }
        }
        let pos = |p: Pos2| {
            (
                ((p.y - rect.top()) / h) as u16,
                ((p.x - rect.left()) / w) as u16,
            )
        };
        res.context_menu(|ui| {
            if ui
                .add_enabled(
                    self.sel.is_some(),
                    Button::new("Copy selection     Ctrl+Shift+C"),
                )
                .clicked()
            {
                self.menu = Some(true);
                ui.close_menu();
            }
            if ui
                .add_enabled(
                    !self.done,
                    Button::new("Paste                     Ctrl+Shift+V"),
                )
                .clicked()
            {
                self.menu = Some(false);
                ui.close_menu();
            }
        });
        if res.clicked_by(PointerButton::Primary) {
            release_focus(ui.ctx());
            self.sel = None
        }
        if res.dragged_by(PointerButton::Primary) || res.drag_stopped_by(PointerButton::Primary) {
            if let Some((start, end)) =
                ui.input(|i| i.pointer.press_origin().zip(i.pointer.interact_pos()))
            {
                let clamp = |p: Pos2| {
                    let (r, c) = pos(p);
                    (r.min(rows - 1), c.min(cols - 1))
                };
                self.sel = Some((clamp(start), clamp(end)));
            }
        }
        let scr = self.screen.screen();
        let painter = ui.painter_at(area);
        let (fg, bg) = theme.terminal();
        painter.rect_filled(area, 0., bg);
        for r in 0..rows {
            for c in 0..cols {
                let Some(cell) = scr.cell(r, c) else { continue };
                let sel = self
                    .sel
                    .is_some_and(|(a, b)| a.min(b) <= (r, c) && (r, c) <= a.max(b));
                let cursor = scr.scrollback() == 0
                    && !scr.hide_cursor()
                    && scr.cursor_position() == (r, c)
                    && !self.done;
                if !cell.has_contents()
                    && cell.bgcolor() == vt100::Color::Default
                    && !cell.inverse()
                    && !sel
                    && !cursor
                    && !cell.underline()
                {
                    continue;
                }
                let pt = rect.min + vec2(c as f32 * w, r as f32 * h);
                let region =
                    Rect::from_min_size(pt, vec2(if cell.is_wide() { w * 2. } else { w }, h));
                let mut ink = color(cell.fgcolor(), fg, light, cell.bold());
                let mut fill = color(cell.bgcolor(), bg, false, false);
                if cell.inverse() {
                    std::mem::swap(&mut ink, &mut fill)
                }
                if sel {
                    fill = rgb(match theme {
                        Theme::Dark => 0x47474b,
                        Theme::Navy => 0x385576,
                        Theme::Light => 0xbad8fb,
                    })
                }
                if cursor {
                    fill = accent(light);
                    ink = bg
                }
                if fill != bg {
                    painter.rect_filled(region, 0., fill);
                }
                if cell.has_contents() {
                    let text = cell.contents();
                    painter.text(pt, Align2::LEFT_TOP, &text, f.clone(), ink);
                    if cell.bold() {
                        painter.text(pt + vec2(0.55, 0.), Align2::LEFT_TOP, text, f.clone(), ink);
                    }
                }
                if cell.underline() {
                    painter.line_segment([region.left_bottom(), region.right_bottom()], (1., ink));
                }
            }
        }
        if scr.scrollback() > 0 {
            painter.text(
                rect.right_top(),
                Align2::RIGHT_TOP,
                format!("↑ {} lines", scr.scrollback()),
                FontId::proportional(13.),
                accent(light),
            );
        }
    }
}
fn rgb(x: u32) -> Color32 {
    Color32::from_rgb((x >> 16) as u8, (x >> 8) as u8, x as u8)
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Theme {
    Dark,
    Navy,
    Light,
}
impl Theme {
    pub(super) fn read(value: &Value) -> Self {
        match value.as_str() {
            Some("light") => Self::Light,
            Some("navy") => Self::Navy,
            _ => Self::Dark,
        }
    }
    pub(super) fn key(self) -> &'static str {
        match self {
            Self::Dark => "dark",
            Self::Navy => "navy",
            Self::Light => "light",
        }
    }
    fn name(self) -> &'static str {
        match self {
            Self::Dark => "Dark",
            Self::Navy => "Navy",
            Self::Light => "Light",
        }
    }
    fn next(self) -> Self {
        match self {
            Self::Dark => Self::Navy,
            Self::Navy => Self::Light,
            Self::Light => Self::Dark,
        }
    }
    fn light(self) -> bool {
        self == Self::Light
    }
    fn terminal(self) -> (Color32, Color32) {
        match self {
            Self::Dark => (rgb(0xe6e6e6), rgb(0x101010)),
            Self::Navy => (rgb(0xd5e3f5), rgb(0x0b111b)),
            Self::Light => (rgb(0x193046), Color32::WHITE),
        }
    }
    // Panel, dialog, selection, control, hover, text.
    fn palette(self) -> [u32; 6] {
        match self {
            Self::Dark => [0x1b1b1b, 0x242424, 0x343434, 0x303030, 0x3c3c3c, 0xe7e7e7],
            Self::Navy => [0x111b29, 0x152232, 0x1d484d, 0x213145, 0x2b4259, 0xd6e2f2],
            Self::Light => [0xf3f7fb, 0xffffff, 0xbde9df, 0xe1eaf2, 0xc8e6eb, 0x213349],
        }
    }
}
#[test]
fn theme_palette_and_storage() {
    assert_eq!(Theme::read(&Value::Null), Theme::Dark);
    for t in [Theme::Dark, Theme::Navy, Theme::Light] {
        assert_eq!(Theme::read(&json!(t.key())), t);
        assert_eq!(t.next().next().next(), t);
    }
    for color in Theme::Dark
        .palette()
        .map(rgb)
        .into_iter()
        .chain([Theme::Dark.terminal().1])
    {
        assert_eq!((color.r(), color.g()), (color.g(), color.b()));
    }
}
fn accent(light: bool) -> Color32 {
    rgb(if light { 0x00745f } else { 0x60e4c0 })
}
fn color(c: vt100::Color, default: Color32, light: bool, bold: bool) -> Color32 {
    match c {
        vt100::Color::Default => default,
        vt100::Color::Rgb(r, g, b) => Color32::from_rgb(r, g, b),
        vt100::Color::Idx(i) => match i {
            0..=15 => {
                let p = if light {
                    [
                        0x172235, 0xb72728, 0x06734c, 0x8d5900, 0x175bb6, 0x983c96, 0x147382,
                        0x465366, 0x536580, 0xbd3120, 0x098050, 0x946700, 0x2859bd, 0xa13699,
                        0x127e86, 0x27344b,
                    ]
                } else {
                    [
                        0x121c28, 0xf97579, 0x66dd99, 0xe4bf67, 0x70aaff, 0xd494fa, 0x54dce7,
                        0xd3deef, 0x72859f, 0xff928e, 0x9cedb1, 0xffde86, 0x9ac7ff, 0xefb7ff,
                        0x89f1f7, 0xffffff,
                    ]
                };
                rgb(p[if bold && i < 8 { i + 8 } else { i } as usize])
            }
            16..=231 => {
                let n = i - 16;
                let v = |x: u8| if x == 0 { 0 } else { x * 40 + 55 };
                Color32::from_rgb(v(n / 36), v(n / 6 % 6), v(n % 6))
            }
            _ => Color32::from_gray(8 + (i - 232) * 10),
        },
    }
}
fn encode(k: Key, m: Modifiers, application: bool) -> String {
    let name = k.name();
    if m.ctrl && !m.alt && name.len() == 1 && name.as_bytes()[0].is_ascii_alphabetic() {
        return ((name.as_bytes()[0] & 31) as char).to_string();
    }
    if m.ctrl && k == Key::Space {
        return "\0".into();
    }
    if m.alt && !m.ctrl && name.len() == 1 {
        return format!(
            "\x1b{}",
            if m.shift {
                name.to_uppercase()
            } else {
                name.to_lowercase()
            }
        );
    }
    let arrow = match k {
        Key::ArrowUp => "A",
        Key::ArrowDown => "B",
        Key::ArrowRight => "C",
        Key::ArrowLeft => "D",
        Key::Home => "H",
        Key::End => "F",
        _ => "",
    };
    if !arrow.is_empty() {
        let mode = 1 + m.shift as u8 + 2 * m.alt as u8 + 4 * m.ctrl as u8;
        return if mode > 1 {
            format!("\x1b[1;{mode}{arrow}")
        } else {
            format!("\x1b{}{arrow}", if application { "O" } else { "[" })
        };
    }
    match k {
        Key::Enter => "\r",
        Key::Tab if m.shift => "\x1b[Z",
        Key::Tab => "\t",
        Key::Escape => "\x1b",
        Key::Backspace => "\x7f",
        Key::Insert => "\x1b[2~",
        Key::Delete => "\x1b[3~",
        Key::PageUp => "\x1b[5~",
        Key::PageDown => "\x1b[6~",
        Key::F1 => "\x1bOP",
        Key::F2 => "\x1bOQ",
        Key::F3 => "\x1bOR",
        Key::F4 => "\x1bOS",
        Key::F5 => "\x1b[15~",
        Key::F6 => "\x1b[17~",
        Key::F7 => "\x1b[18~",
        Key::F8 => "\x1b[19~",
        Key::F9 => "\x1b[20~",
        Key::F10 => "\x1b[21~",
        Key::F11 => "\x1b[23~",
        Key::F12 => "\x1b[24~",
        _ => "",
    }
    .into()
}
type Reply = (Value, Result<Value, String>);
struct Desk {
    api: Arc<App>,
    tx: mpsc::Sender<Reply>,
    rx: mpsc::Receiver<Reply>,
    logo: TextureHandle,
    trees: Vec<Value>,
    profiles: Vec<Value>,
    connections: connections::Book,
    folded: HashSet<String>,
    tabs: Vec<Tab>,
    active: usize,
    filter: String,
    focus: bool,
    searching: bool,
    updates: updates::Updates,
    theme: Theme,
    width: f32,
    font: f32,
    collapsed: bool,
    status: String,
    form: Value,
    err: String,
    busy: bool,
    save_at: Option<Instant>,
    exit: bool,
    scroll_tab: bool,
    dragging: Option<u64>,
    epoch: u64,
    sequence: u64,
    powering: HashSet<(String, u64)>,
}
fn st(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}
fn list(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or(&[])
}
fn label(v: &Value) -> String {
    format!(
        "{}   /   {}   /   {}@{}:{}",
        st(&v["name"]),
        st(&v["node"]),
        st(&v["target"]["user"]),
        st(&v["target"]["ip"]),
        v["target"]["port"]
    )
}
pub fn launch(api: Arc<App>) -> R<()> {
    let icon = image::load_from_memory_with_format(
        include_bytes!("../ProxDesk.ico"),
        image::ImageFormat::Ico,
    )?
    .into_rgba8();
    let (w, h) = icon.dimensions();
    let logo = ColorImage::from_rgba_unmultiplied([w as _, h as _], icon.as_raw());
    let opts = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_inner_size([1240., 790.])
            .with_min_inner_size([820., 530.])
            .with_icon(IconData {
                rgba: icon.into_raw(),
                width: w,
                height: h,
            }),
        ..Default::default()
    };
    eframe::run_native(
        "ProxDesk",
        opts,
        Box::new(move |cc| {
            let ctx = &cc.egui_ctx;
            let mut fonts = FontDefinitions::default();
            for (name, family) in [
                ("consola", FontFamily::Monospace),
                ("segoeui", FontFamily::Proportional),
            ] {
                if let Ok(bytes) = fs::read(format!("C:/Windows/Fonts/{name}.ttf")) {
                    fonts
                        .font_data
                        .insert(name.into(), FontData::from_owned(bytes).into());
                    fonts
                        .families
                        .get_mut(&family)
                        .unwrap()
                        .insert(0, name.into());
                }
            }
            ctx.set_fonts(fonts);
            let v = api.dispatch(json!({"op":"layout"})).unwrap_or_default();
            let mut d =
                Desk::with_layout(api, ctx.load_texture("logo", logo, Default::default()), v);
            if d.updates.automatic {
                d.updates.start();
            }
            d.style(ctx);
            d.refresh();
            Ok(Box::new(d))
        }),
    )
    .map_err(|e| e.to_string().into())
}
impl Desk {
    fn with_layout(api: Arc<App>, logo: TextureHandle, v: Value) -> Self {
        let (tx, rx) = mpsc::channel();

        Desk {
            api,
            tx,
            rx,
            logo: logo,
            trees: vec![],
            profiles: vec![],
            connections: Default::default(),
            folded: HashSet::new(),
            tabs: vec![],
            active: 0,
            filter: String::new(),
            focus: false,
            searching: false,
            updates: updates::Updates {
                automatic: v["automatic"] != false,
                ..Default::default()
            },
            theme: Theme::read(&v["theme"]),
            width: v["width"].as_u64().unwrap_or(310) as f32,
            font: v["font"].as_u64().unwrap_or(16) as f32,
            collapsed: v["collapsed"] == true,
            status: "Ready".into(),
            form: Value::Null,
            err: String::new(),
            busy: false,
            save_at: None,
            exit: false,
            scroll_tab: false,
            dragging: None,
            epoch: 0,
            sequence: 0,
            powering: HashSet::new(),
        }
    }
    fn style(&self, ctx: &Context) {
        let mut v = if self.theme.light() {
            Visuals::light()
        } else {
            Visuals::dark()
        };
        let [panel, window, selection, control, hover, text] = self.theme.palette();
        v.panel_fill = rgb(panel);
        v.window_fill = rgb(window);
        v.extreme_bg_color = self.theme.terminal().1;
        v.selection.bg_fill = rgb(selection);
        v.selection.stroke.color = accent(self.theme.light());
        v.widgets.inactive.bg_fill = rgb(control);
        v.widgets.inactive.weak_bg_fill = rgb(control);
        v.widgets.hovered.weak_bg_fill = rgb(hover);
        v.override_text_color = Some(rgb(text));
        if self.theme == Theme::Dark {
            v.widgets.hovered.bg_fill = rgb(hover);
            v.widgets.active.bg_fill = rgb(0x48484b);
            v.widgets.active.weak_bg_fill = rgb(0x414144);
            v.widgets.open.bg_fill = rgb(0x38383b);
            v.widgets.open.weak_bg_fill = rgb(0x38383b);
            v.faint_bg_color = rgb(0x232325);
        }
        v.window_corner_radius = CornerRadius::same(14);
        v.menu_corner_radius = CornerRadius::same(10);
        for w in [
            &mut v.widgets.inactive,
            &mut v.widgets.active,
            &mut v.widgets.hovered,
            &mut v.widgets.open,
            &mut v.widgets.noninteractive,
        ] {
            w.corner_radius = CornerRadius::same(7);
            w.bg_stroke = Stroke::NONE;
        }
        ctx.set_visuals(v);
        ctx.style_mut(|s| {
            s.animation_time = 0.17;
            s.spacing.button_padding = vec2(10., 6.);
            s.spacing.item_spacing = vec2(7., 6.);
            s.spacing.interact_size.y = 28.;
            s.text_styles
                .insert(TextStyle::Body, FontId::proportional(15.));
            s.text_styles
                .insert(TextStyle::Button, FontId::proportional(15.));
        });
    }
    fn save_layout(&self) {
        let _=self.api.dispatch(json!({"op":"save_layout","automatic":self.updates.automatic,"width":self.width as u32,"font":self.font as u32,"collapsed":self.collapsed,"theme":self.theme.key()}));
    }
    fn change(&mut self) {
        self.save_at = Some(Instant::now() + Duration::from_millis(350))
    }
    fn work(&self, v: Value) {
        let api = self.api.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let result = api.dispatch(v.clone()).map_err(|e| e.to_string());
            let _ = tx.send((v, result));
        });
    }
    fn refresh(&mut self) {
        match connections::read() {
            Ok(b) => self.connections = b,
            Err(e) => self.status = format!("Cannot load SSH connections: {e}"),
        }
        self.epoch += 1;
        self.trees = self
            .api
            .dispatch(json!({"op":"list"}))
            .unwrap_or_default()
            .as_array()
            .cloned()
            .unwrap_or_default();
        for c in &self.trees {
            self.work(json!({"op":"tree","name":c["name"],"epoch":self.epoch}));
        }
        self.profiles = list(
            &self
                .api
                .dispatch(json!({"op":"profiles"}))
                .unwrap_or_default(),
        )
        .to_vec();
    }
    fn dialog(&mut self, v: Value) {
        self.err.clear();
        self.form = v;
    }
    fn lookup(&mut self, mut v: Value, quick: bool) {
        self.sequence += 1;
        v["seq"] = json!(self.sequence);
        v["op"] = json!("saved_target");
        let saved = self.api.dispatch(v.clone()).unwrap_or_default();
        if quick {
            if let Some(p) = self.profiles.iter().find(|p| p["name"] == saved["profile"]) {
                v["op"] = json!(if v["kind"] == "qemu" {
                    "check_target"
                } else {
                    "open"
                });
                v["target"] = json!({"ip":saved["ip"],"user":p["user"],"port":p["port"],"key":p["key"],"profile":p["name"]});
                v["autoLogin"] = p["hasPassword"].clone();
                self.status = format!("Connecting to {}…", st(&v["label"]));
                self.work(v);
                return;
            }
        }
        v["op"] = json!("ips");
        self.work(v.clone());
        v["op"] = json!("open");
        v["loading"] = json!(true);
        v["target"] = if saved.is_object() {
            saved.clone()
        } else {
            json!({"user":if v["kind"]=="node"{"root"}else{st(&v["user"])},"ip":"","key":"","profile":""})
        };
        v["portText"] = json!(saved["port"].as_u64().unwrap_or(22).to_string());
        v["autoLogin"] = json!(true);
        v["save"] = json!(saved.is_object());
        let profile = st(&saved["profile"]).to_owned();
        if !profile.is_empty() {
            apply_profile(&mut v, &self.profiles, &profile)
        }
        self.dialog(v)
    }
    fn review(&mut self, i: usize) {
        let t = &mut self.tabs[i];
        if t.pending {
            return;
        }
        t.pending = true;
        let v = json!({"op":"review_key","tab":t.id,"target":t.request["target"]});
        self.work(v)
    }
    fn close(&mut self, i: usize) {
        let t = self.tabs.remove(i);
        self.work(json!({"op":"close","id":t.id}));
        if i < self.active || self.active >= self.tabs.len() {
            self.active = self.active.saturating_sub(1)
        }
    }
    fn receive(&mut self) {
        while let Ok((mut req, res)) = self.rx.try_recv() {
            let op = st(&req["op"]).to_string();
            if op == "power" {
                let name = st(&req["name"]);
                let id = req["id"].as_u64().unwrap_or_default();
                self.powering.remove(&(name.to_owned(), id));
                self.status = match res {
                    Ok(state) => format!("{name} / VM {id} is {}", st(&state)),
                    Err(e) => format!("{name} / VM {id} • {e}"),
                };
                self.refresh();
                continue;
            }
            if op == "tree" {
                if req["epoch"] == self.epoch {
                    if let Some(c) = self.trees.iter_mut().find(|c| c["name"] == req["name"]) {
                        match res {
                            Ok(data) => c["tree"] = data,
                            Err(e) => c["err"] = json!(e),
                        }
                    }
                }
                continue;
            }
            if op == "check_target" {
                match res {
                    Ok(data) if data["changed"] == false => {
                        req["op"] = json!("open");
                        self.work(req)
                    }
                    Ok(data) => {
                        let old = st(&req["target"]["ip"]).to_owned();
                        self.lookup(req, false);
                        self.err=format!("Saved IP {old} differs from Cloud-Init ({}). Verify the new address before connecting.",st(&data["ip"]));
                        self.status = "Check SSH address".into();
                    }
                    Err(e) => {
                        self.lookup(req, false);
                        self.err = format!(
                            "Could not verify the saved IP: {e}. Check it before connecting."
                        )
                    }
                }
                continue;
            }
            if op == "ips" {
                if self.form["seq"] != req["seq"] {
                    continue;
                }
                let v = &mut self.form;
                v["loading"] = json!(false);
                match res {
                    Ok(data) => {
                        let ips = list(&data["ips"]);
                        if st(&v["target"]["ip"]).is_empty()
                            || data["source"] == "Cloud-Init"
                                && !ips.contains(&v["target"]["ip"])
                                && v["typed"] != true
                        {
                            if let Some(ip) = ips.first() {
                                v["target"]["ip"] = ip.clone()
                            }
                        }
                        if data["saved"].is_null()
                            && !st(&data["ciuser"]).is_empty()
                            && v["typed"] != true
                        {
                            v["target"]["user"] = data["ciuser"].clone()
                        }
                        v["network"] = data
                    }
                    Err(e) => self.err = e,
                }
                continue;
            }
            if op == "close" {
                continue;
            }
            if req["modal"] == true {
                self.busy = false;
            }
            let idx = self.tabs.iter().position(|t| req["tab"] == t.id);
            if let Some(i) = idx {
                self.tabs[i].pending = false;
            }
            let data = match res {
                Ok(d) => d,
                Err(e) => {
                    if req["modal"] == true {
                        self.err = e
                    } else if let Some(i) = idx {
                        self.tabs[i].review = Some(json!({"error":e}))
                    } else {
                        self.status = e
                    }
                    continue;
                }
            };
            if req["modal"] == true {
                self.form = Value::Null;
                req["modal"] = json!(false)
            }
            match op.as_str() {
                "open" => {
                    let id = data.as_u64().unwrap();
                    req["save"] = json!(false);
                    if let Some(i) = idx {
                        self.work(json!({"op":"close","id":self.tabs[i].id}));
                        self.tabs[i] = Tab::new(id, req);
                        self.active = i
                    } else if req["tab"].is_number() {
                        self.work(json!({"op":"close","id":id}));
                    } else {
                        self.tabs.push(Tab::new(id, req));
                        self.scroll_tab = true;
                        self.active = self.tabs.len() - 1
                    }
                    self.status = "Ready".into();
                }
                "review_key" => {
                    if let Some(i) = idx {
                        self.tabs[i].review = Some(data)
                    }
                }
                "replace_key" => {
                    if let Some(i) = idx {
                        self.status = data
                            .as_str()
                            .map(|p| format!("Backup: {p}"))
                            .unwrap_or_else(|| "Host key saved".into());
                        self.reconnect(i)
                    }
                }
                "profile_save" | "profile_delete" => {
                    self.profiles = list(&data).to_vec();
                    self.status = "Profiles updated".into()
                }
                _ => {
                    self.refresh();
                    self.status = "Cluster settings updated".into()
                }
            }
        }
        let mut review = vec![];
        {
            let mut sessions = self.api.sessions.lock().unwrap();
            for (i, t) in self.tabs.iter_mut().enumerate() {
                let Some(s) = sessions.get_mut(&t.id) else {
                    continue;
                };
                let b = std::mem::take(&mut *s.output.lock().unwrap());
                if !b.is_empty() {
                    t.screen.process(&b);
                    if i != self.active {
                        t.unread = true
                    }
                }
                if !t.done && s.child.try_wait().ok().flatten().is_some() {
                    t.done = true;
                    s.done = true
                }
                if t.done && !t.pending && t.review.is_none() && {
                    let output = t.screen.screen().contents().replace(['\r', '\n'], "");
                    output.contains("REMOTE HOST IDENTIFICATION HAS CHANGED")
                        || output.contains("Host key verification failed")
                } {
                    review.push(i)
                }
            }
        }
        for i in review {
            self.review(i)
        }
    }
    fn reconnect(&mut self, i: usize) {
        let t = &mut self.tabs[i];
        let mut v = t.request.clone();
        v["tab"] = json!(t.id);
        t.pending = true;
        self.work(v)
    }
    fn direct(&mut self, name: &str, quick: bool) {
        let mut v = json!({"op":"direct","kind":"ssh","name":"SSH","node":"Direct","label":name,"original":name,"target":{"ip":"","port":22,"user":"","key":"","profile":""},"portText":"22","save":true,"autoLogin":false});
        if let Some(c) = self.connections.get(name).filter(|_| !name.is_empty()) {
            v["target"] = json!(c.target);
            v["portText"] = json!(c.target.port.to_string());
            v["autoLogin"] = json!(c.auto);
            if !c.target.profile.is_empty() {
                if let Some(p) = self.profiles.iter().find(|p| p["name"] == c.target.profile) {
                    v["target"]["user"] = p["user"].clone();
                    v["target"]["key"] = p["key"].clone();
                } else {
                    v["target"]["profile"] = json!("");
                    v["autoLogin"] = json!(false);
                    self.dialog(v);
                    self.err =
                        "Login profile removed. Review the connection before signing in.".into();
                    return;
                }
            }
            if quick {
                v["op"] = json!("open");
                v["save"] = json!(false);
                self.status = format!("Connecting to {name}…");
                self.work(v);
                return;
            }
        }
        self.dialog(v);
    }
    fn save_direct(&mut self, v: &mut Value, save_only: bool) -> R<()> {
        let target = &mut v["target"];
        target["ip"] = json!(st(&target["ip"]).trim().to_ascii_lowercase());
        target["user"] = json!(st(&target["user"]).trim());
        let key = st(&target["key"]).trim().trim_matches('"');
        if !key.is_empty() {
            target["key"] = json!(std::path::absolute(key)?);
        }
        let target: Target = serde_json::from_value(target.clone())?;
        connections::validate(&target)?;
        if !target.profile.is_empty()
            && !self
                .profiles
                .iter()
                .any(|p| p["name"] == target.profile && p["user"] == target.user)
        {
            return Err("Select Manual settings to change the profile username.".into());
        }
        let mut name = st(&v["label"]).trim().to_owned();
        if name.is_empty() {
            name = target.ip.clone()
        }
        if save_only || v["save"] == true {
            let c = connections::Connection {
                target,
                auto: v["autoLogin"] == true,
            };
            self.connections = connections::update(st(&v["original"]), Some((&name, c)))?;
            v["original"] = json!(name);
        }
        v["label"] = json!(name);
        Ok(())
    }
    fn add_control(&mut self, ui: &mut Ui, compact: bool) {
        match add_menu(ui,self.theme.light(),compact){
            Some(AddItem::Ssh)=>self.direct("",false),
            Some(AddItem::Cluster)=>self.dialog(json!({"op":"add","user":"ubuntu","portText":"8006","tls":{"skip":false,"ca":"","relaxed":false}})),
            Some(AddItem::Profile)=>self.dialog(profile_form()),
            None=>{}
        }
    }
    fn tree(&mut self, ui: &mut Ui) {
        ui.add_space(6.);
        ui.horizontal(|ui| {
            ui.image((self.logo.id(), vec2(34., 34.)));
            ui.heading("ProxDesk");
            ui.label(
                RichText::new(concat!("v", env!("CARGO_PKG_VERSION")))
                    .small()
                    .color(accent(self.theme.light())),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if tool(ui, "refresh", "Refresh all clusters").clicked() {
                    self.refresh()
                }
            });
        });
        ui.add_space(8.);
        let s = ui
            .horizontal(|ui| {
                let width = ui.available_width() - 78. - ui.spacing().item_spacing.x;
                let r = ui
                    .add_sized(
                        [width.max(50.), 32.],
                        TextEdit::singleline(&mut self.filter)
                            .desired_width(width.max(50.) - 12.)
                            .id(Id::new("guest-search"))
                            .hint_text("Search…"),
                    )
                    .on_hover_text("Find a host, guest or VMID    Ctrl+Shift+F");
                self.add_control(ui, false);
                r
            })
            .inner;
        if self.focus {
            s.request_focus();
            self.focus = false
        }
        if s.has_focus() && ui.input(|i| i.key_pressed(Key::Escape)) {
            s.surrender_focus()
        }
        ui.add_space(5.);

        let q = self.filter.to_lowercase();
        let mut action = None;
        let mut direct = None;
        ScrollArea::vertical().auto_shrink([false,false]).show(ui,|ui|{
 if self.connections.is_empty() && self.trees.is_empty(){
 ui.weak("Use Add to connect to an SSH host or a Proxmox cluster.");
 }
 if !self.connections.is_empty(){
 section(ui,"SSH CONNECTIONS",self.connections.len());
 for (name,c) in &self.connections{
 if !format!("{} {} {}",name,c.target.ip,c.target.user).to_lowercase().contains(&q){continue}
 let chosen=self.tabs.get(self.active).is_some_and(|t|t.request["kind"]=="ssh" && t.request["label"]==*name);
 let (_,quick,edit)=entry(ui,"ssh",name,"",false,chosen,true,self.theme.light());
 if quick||edit{direct=Some((name.clone(),quick))}
 }
 if !self.trees.is_empty(){ui.add_space(7.);}
 }
 if !self.trees.is_empty(){section(ui,"PROXMOX",self.trees.len());}
 for c in &self.trees{
 let name=st(&c["name"]);let key=format!("cluster/{name}");
 let show=!self.folded.contains(&key)||!q.is_empty();
 let (fold,_,settings)=entry(ui,"cluster",name,if c["tls"]["skip"]==true{"TLS !"}else{""},show,false,true,self.theme.light());
 if fold{toggle(&mut self.folded,key)}
 if settings{let mut v=c.clone();v["op"]=json!("tls");action=Some((v,false))}
 if !show{continue}
 if let Some(e)=c["err"].as_str(){ui.colored_label(Color32::LIGHT_RED,e);continue}
 let tree=&c["tree"];if tree.is_null(){ui.spinner();continue}
 if !st(&tree["warning"]).is_empty(){ui.small(st(&tree["warning"]));}
 for node in list(&tree["nodes"]){
 let n=st(node);let nk=format!("{name}/{n}");
 let vms:Vec<_>=list(&tree["vms"]).iter().filter(|v|v["node"]==*node&&format!("{name} {n} {} {} {}",v["vmid"],st(&v["name"]),st(&v["status"])).to_lowercase().contains(&q)).collect();
 if vms.is_empty()&&!format!("{name} {n}").to_lowercase().contains(&q){continue}
 let open=!self.folded.contains(&nk)||!q.is_empty();
 let host=json!({"name":name,"node":n,"label":n,"kind":"node","id":0,"user":"root"});
 let chosen=self.tabs.get(self.active).is_some_and(|t|t.request["name"]==name&&t.request["kind"]=="node"&&t.request["node"]==n);
 let (fold,quick,settings)=entry(ui,"node",n,&vms.len().to_string(),open,chosen,true,self.theme.light());
 if fold{toggle(&mut self.folded,nk)}
 if quick||settings{action=Some((host,quick))}
 if open{for v in vms{
 let running=v["status"]=="running";let title=st(&v["name"]);let id=&v["vmid"];let chosen=self.tabs.get(self.active).is_some_and(|t|t.request["name"]==name&&t.request["id"]==*id);
 let item=json!({"name":name,"node":n,"id":id,"label":if title.is_empty(){id.to_string()}else{title.into()},"kind":v["kind"],"user":c["user"]});
 let pending=self.powering.contains(&(name.to_owned(),id.as_u64().unwrap_or_default()));
 let power=v["kind"]=="qemu" && (running||v["status"]=="stopped");
 let (quick,settings,clicked)=vm_row(ui,st(&item["label"]),&id.to_string(),chosen,running,power,pending,self.theme.light());
 if clicked {
 let mut req=item;
 req["op"]=json!("power");
 req["vmName"]=json!(title);
 req["power"]=json!(if running{"shutdown"}else{"start"});
 action=Some((req,false));
 }else if quick||settings{action=Some((item,quick))}
 }}
 }
 ui.separator();
 }
 });
        if let Some((name, quick)) = direct {
            release_focus(ui.ctx());
            self.direct(&name, quick)
        }
        if let Some((v, quick)) = action {
            release_focus(ui.ctx());
            if v["op"] == "tls" || v["op"] == "power" {
                self.dialog(v)
            } else {
                self.lookup(v, quick)
            }
        }
    }
    fn preferences(&mut self, help: bool) {
        self.dragging = None;
        self.dialog(json!({"op":"preferences","automatic":self.updates.automatic,"help":help,"theme":self.theme.key(),"font":self.font,"width":self.width,"hidden":self.collapsed}));
    }
    fn preference_window(&mut self, ctx: &Context, mut v: Value) {
        let mut page = if v["help"] == true {
            1
        } else if v["updates"] == true {
            2
        } else {
            0
        };
        let mut automatic = v["automatic"] == true;
        let mut theme = Theme::read(&v["theme"]);
        let mut show = v["hidden"] != true;
        let mut font = v["font"].as_f64().unwrap_or(16.) as f32;
        let mut width = v["width"].as_f64().unwrap_or(310.) as f32;
        let mut save = false;
        let mut close = false;
        let mut profiles = false;
        let color = accent(self.theme.light());
        let modal = eg::Modal::new(Id::new("preferences")).show(ctx, |ui| {
            ui.set_width(540_f32.min(ctx.screen_rect().width() - 60.));
            ui.horizontal(|ui| {
                ui.heading("Settings");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    close = tool(ui, "close", "Close    Esc").clicked();
                    let clean=theme==self.theme && width==self.width && font==self.font && show!=self.collapsed && automatic==self.updates.automatic;
                    profiles=ui.add_enabled(clean,Button::new("Login profiles")).on_disabled_hover_text("Save or cancel your changes first.").clicked();
                });
            });
            ui.horizontal(|ui| {
                ui.selectable_value(&mut page, 0, "Appearance");
                ui.selectable_value(&mut page, 1, "Keyboard shortcuts");ui.selectable_value(&mut page,2,"Updates");
            });
            ui.separator();
            ScrollArea::vertical()
                .id_salt(page)
                .max_height((ctx.screen_rect().height() - 205.).max(110.))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    if page==2 {
 let up=&mut self.updates;
 ui.colored_label(color,concat!("ProxDesk v",env!("CARGO_PKG_VERSION"),"  ·  Windows x64"));
 ui.checkbox(&mut automatic,"Automatically update on exit");
 ui.label("Check GitHub at startup. Download and verify the latest stable release after you close ProxDesk. Your previous executable is kept as a .bak file.");
 ui.add_space(6.);
 if ui.button("Check for updates").clicked(){up.start()}
 if !up.status.is_empty(){ui.label(&up.status);}
 if up.ready.is_some(){
 if up.install || automatic {ui.weak("Update scheduled for the next exit.");}
 if !automatic && ui.button(if up.install{"Cancel scheduled update"}else{"Install once on exit"}).clicked(){up.install=!up.install;}
 }
 ui.hyperlink_to("View release notes","https://github.com/ryanit-sys/proxdesk/releases");
 return;
 }
 if page==1 {
                        shortcut_guide(ui, color);
                        return;
                    }
                    ui.add_space(6.);
                    ui.colored_label(color, "Workspace");
                    ui.horizontal(|ui| {
                        ui.label("Theme");
                        for option in [Theme::Dark,Theme::Navy,Theme::Light]{
                            ui.selectable_value(&mut theme,option,option.name());
                        }
                    });
                    ui.checkbox(&mut show, "Show infrastructure sidebar");
                    ui.add_enabled_ui(show, |ui| {
                        ui.add(
                            Slider::new(
                                &mut width,
                                240.0..=(ctx.screen_rect().width() * 0.52).clamp(240., 1100.),
                            )
                            .integer()
                            .suffix(" px")
                            .text("Sidebar width"),
                        );
                    });
                    ui.separator();
                    ui.colored_label(color, "SSH terminal");
                    ui.add(
                        Slider::new(&mut font, 10.0..=28.)
                            .integer()
                            .suffix(" px")
                            .text("Font size"),
                    );
                    let (fg,bg)=theme.terminal();
                    eg::Frame::new()
                        .fill(bg)
                        .inner_margin(12.)
                        .corner_radius(8.)
                        .show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            ui.label(
                                RichText::new("user@vm:~$ ls -la")
                                    .font(FontId::monospace(font))
                                    .color(fg),
                            );
                        });
                    ui.add_space(6.);
                });
            ui.separator();
            ui.horizontal(|ui| {
                if page==0 && ui.button("Restore defaults").clicked() {
                    theme=Theme::Dark;
                    show = true;
                    font = 16.;
                    width = 310.;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if page==1 {
                        close |= ui.button("Close").clicked();
                    } else {
                        save = ui
                            .button(RichText::new("Save changes").color(color).strong())
                            .clicked();
                        close |= ui.button("Cancel").clicked();
                    }
                });
            });
        });
        if profiles {
            self.dialog(profile_form());
            return;
        }
        if save {
            if automatic && !self.updates.automatic {
                self.updates.start();
            }
            self.updates.automatic = automatic;
            if (width - self.width).abs() > 0.5 {
                ctx.data_mut(|d| d.remove::<eg::containers::panel::PanelState>(Id::new("tree")));
            }
            self.theme = theme;
            self.font = font;
            self.width = width;
            self.collapsed = !show;
            self.style(ctx);
            self.change();
        } else if !close && !modal.should_close() {
            v["help"] = json!(page == 1);
            v["updates"] = json!(page == 2);
            v["automatic"] = json!(automatic);
            v["theme"] = json!(theme.key());
            v["font"] = json!(font);
            v["width"] = json!(width);
            v["hidden"] = json!(!show);
            self.form = v;
            return;
        }
        release_focus(ctx);
    }
    fn modal(&mut self, ctx: &Context) {
        let mut v = self.form.take();
        let op = st(&v["op"]).to_owned();
        if op.is_empty() {
            return;
        }
        if op == "preferences" {
            self.preference_window(ctx, v);
            return;
        }
        let title = match op.as_str() {
            "power" if v["power"] == "start" => "Start VM?",
            "power" => "Stop VM?",
            "add" => "Add Proxmox cluster",
            "tls" => "Cluster settings",
            "direct" if st(&v["original"]).is_empty() => "Add SSH connection",
            "direct" => "Edit SSH connection",
            "delete_direct" => "Remove SSH connection?",
            "open" => "SSH connection",
            "profile_save" => "Login profiles",
            "quit" => "Close ProxDesk?",
            "paste" => "Paste multiple lines?",
            "close" => "Close SSH session?",
            _ => "Confirm action",
        };
        let mut submit = false;
        let mut save_only = false;
        let mut cancel = false;
        let mut next = None;
        eg::Modal::new(Id::new("settings")).show(ctx,|ui|{
 ui.set_width(425.);ui.heading(title);ui.separator();
 ScrollArea::vertical().max_height((ctx.screen_rect().height()-175.).max(200.)).show(ui,|ui|{
 match op.as_str(){
 "power"=>{
 ui.label(RichText::new(format!("{}   /   {}   /   VM {}",st(&v["name"]),st(&v["node"]),v["id"])).strong());
 ui.heading(st(&v["label"]));
 ui.add_space(5.);
 if v["power"]=="start"{
 ui.label("Start this virtual machine on its Proxmox node.");
 }else{
 ui.label("Shut down the guest OS and disconnect its SSH sessions.");
 check(ui,&mut v,"force","Force stop instead");
 if v["force"]==true{
 ui.colored_label(rgb(0xef875d),"Power will be cut immediately. Unsaved work may be lost and files may be damaged.");
 }
 }
 }
 "add"|"tls"=>{
 if op=="add"{
 edit(ui,&mut v,"name","Cluster name",false);edit(ui,&mut v,"host","HTTPS host · DNS or IPv4",false);
 edit(ui,&mut v,"portText","API port",false);edit(ui,&mut v,"token","Token ID · user@realm!token",false);edit(ui,&mut v,"secret","Token secret",true);edit(ui,&mut v,"user","Default SSH user",false);
 }else{ui.label(format!("{}   /   {}:{}",st(&v["name"]),st(&v["host"]),v["port"]));}
 let tls=&mut v["tls"];check(ui,tls,"skip","Skip SSL verification");
 if tls["skip"]==true{ui.colored_label(rgb(0xe29653),"An impersonator could steal your API token. Only use on a trusted network.");check(ui,tls,"confirm","I trust this endpoint")}
 else{edit(ui,tls,"ca","Custom CA file (optional)",false);check(ui,tls,"relaxed","Allow unavailable revocation checks")}
 if op=="tls"&&ui.button("Remove cluster from this device…").clicked(){next=Some(json!({"op":"remove","name":v["name"]}))}
 }
 "profile_save"=>{
 let mut choice=st(&v["selected"]).to_owned();
 if combo(ui,"Profiles",&mut choice,&self.profiles,"New profile"){
 v=profile_form();if let Some(p)=self.profiles.iter().find(|p|p["name"]==choice){v["selected"]=json!(choice);v["name"]=p["name"].clone();v["user"]=p["user"].clone();v["key"]=p["key"].clone();v["portText"]=json!(p["port"].to_string());v["hasPassword"]=p["hasPassword"].clone();}
 }
 if choice.is_empty(){edit(ui,&mut v,"name","Profile name",false);}
 edit(ui,&mut v,"user","Username",false);edit(ui,&mut v,"portText","Port",false);edit(ui,&mut v,"key","Private key path (optional)",false);
 let has=v["hasPassword"]==true;edit(ui,&mut v,"password",if has{"Password · leave blank to keep"}else{"Password (optional)"},true);
 if has{check(ui,&mut v,"clear","Remove saved password")}
 ui.small("Saved passwords are encrypted with Windows DPAPI.");
 if !choice.is_empty()&&ui.button("Delete profile…").clicked(){next=Some(json!({"op":"profile_delete","name":choice}))}
 }
 "direct"=>{
 edit(ui,&mut v,"label","Connection name (optional)",false);
 edit(ui,&mut v["target"],"ip","Hostname or IP address",false);
 let mut choice=st(&v["target"]["profile"]).to_owned();
 if combo(ui,"Profile",&mut choice,&self.profiles,"Manual settings"){
 apply_profile(&mut v,&self.profiles,&choice);
 v["autoLogin"]=json!(!choice.is_empty());
 }
 ui.add_enabled_ui(choice.is_empty(),|ui|{edit(ui,&mut v["target"],"user","Username",false);});
 edit(ui,&mut v,"portText","SSH port",false);
 ui.add_enabled_ui(choice.is_empty(),|ui|{edit(ui,&mut v["target"],"key","Private key path (optional)",false);});
 if self.profiles.iter().any(|p|p["name"]==choice && p["hasPassword"]==true){
 check(ui,&mut v,"autoLogin","Sign in automatically");
 }else{ui.weak("Enter your password in the terminal if prompted.");}
 check(ui,&mut v,"save","Save connection in the sidebar");
 if !st(&v["original"]).is_empty() && ui.button("Remove connection…").clicked(){
 next=Some(json!({"op":"delete_direct","name":v["original"]}));
 }
 }
 "open"=>{
 ui.label(format!("{}   /   {}   /   {}",st(&v["name"]),st(&v["node"]),st(&v["label"])));
 let mut choice=st(&v["target"]["profile"]).to_owned();
 if combo(ui,"Profile",&mut choice,&self.profiles,"Manual settings"){apply_profile(&mut v,&self.profiles,&choice);v["typed"]=json!(true);v["save"]=json!(!choice.is_empty())}
 if edit(ui,&mut v["target"],"ip","Management IP",false){v["typed"]=json!(true)}
 if v["loading"]==true{ui.spinner();}else{
 ui.small(st(&v["network"]["source"]));
 let ips=list(&v["network"]["ips"]).to_vec();
 ui.horizontal_wrapped(|ui|{for ip in ips{if ui.small_button(st(&ip)).clicked(){v["target"]["ip"]=ip}}});
 if !st(&v["network"]["warning"]).is_empty(){ui.small(format!("Enter IP manually. {}",st(&v["network"]["warning"])));}
 }
 if edit(ui,&mut v["target"],"user","Username",false){v["typed"]=json!(true)}
 edit(ui,&mut v,"portText","Port",false);edit(ui,&mut v["target"],"key","Private key path (optional)",false);
 if self.profiles.iter().any(|p|p["name"]==choice&&p["hasPassword"]==true){check(ui,&mut v,"autoLogin","Sign in automatically")}
 check(ui,&mut v,"save","Remember settings for this target");
 }
 "paste"=>{ui.label("The following text may execute commands.");ui.monospace(st(&v["text"]).chars().take(500).collect::<String>());}
 "quit"=>{ui.label("Active SSH sessions will disconnect.");}
 _=>{ui.label(st(&v["name"]));}
 }
 });
 if !self.err.is_empty(){ui.colored_label(rgb(0xef875d),&self.err);}
 ui.separator();
 ui.horizontal(|ui|{
 if self.busy{ui.spinner();ui.label("Connecting…");return}
 cancel=ui.button("Cancel").clicked()||ui.input(|i|i.key_pressed(Key::Escape));
 if op=="direct" && v["save"]==true{save_only=ui.button("Save only").clicked();}
 let text=match op.as_str(){"power" if v["power"]=="start"=>"Start VM","power" if v["force"]==true=>"Force stop","power"=>"Shut down","direct"=>"Connect","delete_direct"=>"Remove","open"=>"Open SSH tab","profile_save"=>"Save profile","tls"|"add"=>"Test and save","paste"=>"Paste","remove"|"profile_delete"=>"Remove",_=>"Close"};
 submit=ui.add(Button::new(RichText::new(text).color(if v["force"]==true{rgb(0xef875d)}else{accent(self.theme.light())}).strong())).clicked()
 });
 });
        if let Some(n) = next {
            self.dialog(n);
            return;
        }
        if cancel {
            self.err.clear();
            return;
        }
        if submit || save_only {
            match op.as_str() {
                "power" => {
                    let key = (
                        st(&v["name"]).to_owned(),
                        v["id"].as_u64().unwrap_or_default(),
                    );
                    if self.powering.insert(key) {
                        if v["force"] == true && v["power"] == "shutdown" {
                            v["power"] = json!("stop");
                        }
                        self.status = format!(
                            "{} / VM {} • {} requested…",
                            st(&v["name"]),
                            v["id"],
                            st(&v["power"])
                        );
                        self.work(v);
                    }
                    return;
                }
                "delete_direct" => {
                    match connections::update(st(&v["name"]), None) {
                        Ok(b) => {
                            self.connections = b;
                            self.status = "SSH connection removed".into()
                        }
                        Err(e) => {
                            self.err = e.to_string();
                            self.form = v
                        }
                    }
                    return;
                }
                "quit" => {
                    self.exit = true;
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                    return;
                }
                "close" => {
                    if let Some(i) = self.tabs.iter().position(|t| v["id"] == t.id) {
                        self.close(i)
                    }
                    return;
                }
                "paste" => {
                    if let Some(t) = self.tabs.iter_mut().find(|t| v["id"] == t.id) {
                        t.paste(&self.api, st(&v["text"]).into())
                    }
                    return;
                }
                _ => (),
            }
            if v["tls"]["skip"] == true && v["tls"]["confirm"] != true {
                self.err = "Confirm that you trust this endpoint.".into();
                self.form = v;
                return;
            }
            if op == "open" && v["loading"] == true && v["typed"] != true {
                self.err = "Waiting for address lookup…".into();
                self.form = v;
                return;
            }
            if matches!(op.as_str(), "direct" | "open" | "add" | "profile_save") {
                let Ok(port) = st(&v["portText"]).parse::<std::num::NonZeroU16>() else {
                    self.err = "Enter a valid port.".into();
                    self.form = v;
                    return;
                };
                if op == "open" || op == "direct" {
                    v["target"]["port"] = json!(port.get())
                } else {
                    v["port"] = json!(port.get())
                }
            }
            if op == "direct" {
                if let Err(e) = self.save_direct(&mut v, save_only) {
                    self.err = e.to_string();
                    self.form = v;
                    return;
                }
                if save_only {
                    self.status = "SSH connection saved".into();
                    return;
                }
                self.busy = true;
                self.err.clear();
                let mut req = v.clone();
                req["op"] = json!("open");
                req["modal"] = json!(true);
                req["save"] = json!(false);
                self.work(req);
                self.form = v;
                return;
            }
            v["modal"] = json!(true);
            self.busy = true;
            self.err.clear();
            self.work(v.clone());
        }
        self.form = v
    }
    fn copy_selection(&mut self) {
        let Some(t) = self.tabs.get_mut(self.active) else {
            return;
        };
        let Some(text) = t.selected_text() else {
            self.status = "Select text in the terminal first".into();
            return;
        };
        let len = text.chars().count();
        match arboard::Clipboard::new().and_then(|mut c| c.set_text(text)) {
            Ok(()) => {
                self.status = format!("Copied {len} characters");
                t.sel = None
            }
            Err(e) => self.status = format!("Clipboard error: {e}"),
        }
    }
    fn clipboard_paste(&mut self) {
        match arboard::Clipboard::new().and_then(|mut c| c.get_text()) {
            Ok(text) => self.paste(text),
            Err(e) => self.status = format!("Clipboard error: {e}"),
        }
    }
    fn paste(&mut self, text: String) {
        self.status = "Ready".into();
        if let Some(t) = self.tabs.get_mut(self.active) {
            if text.contains(['\n', '\r']) {
                let id = t.id;
                self.dialog(json!({"op":"paste","id":id,"text":text}))
            } else {
                t.paste(&self.api, text)
            }
        }
    }
    fn keys(&mut self, ctx: &Context) {
        if !self.form.is_null() || ctx.memory(|m| m.is_popup_open(add_id())) {
            return;
        }
        if self.dragging.is_some() && ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.dragging = None;
            return;
        }
        let focused = ctx.memory(|m| m.has_focus(Id::new("guest-search")));
        let events = ctx.input(|i| i.events.clone());
        let mods = ctx.input(|i| i.modifiers);
        for e in events {
            if let Event::Key {
                key,
                pressed: true,
                modifiers: m,
                ..
            } = &e
            {
                if m.ctrl && m.shift {
                    if !m.alt && matches!(key, Key::S | Key::H) {
                        self.preferences(*key == Key::H);
                        return;
                    }
                    if *key == Key::F {
                        self.focus = true;
                        self.collapsed = false;
                        continue;
                    }
                    if let Ok(n) = key.name().parse::<usize>() {
                        if n > 0 && n <= self.tabs.len() {
                            release_focus(ctx);
                            self.scroll_tab = true;
                            self.active = n - 1
                        }
                        continue;
                    }
                }
            }
            if (self.searching || focused || self.focus)
                && matches!(
                    e,
                    Event::Key {
                        key: Key::Escape,
                        ..
                    }
                )
            {
                release_focus(ctx);
                self.focus = false;
                continue;
            }
            if focused || self.focus || !self.form.is_null() {
                continue;
            }
            let Some(t) = self.tabs.get_mut(self.active) else {
                continue;
            };
            let input = match e {
                Event::Key {
                    key: Key::C,
                    pressed: true,
                    modifiers: m,
                    ..
                } if m.ctrl && (m.shift || t.sel.is_some()) => {
                    self.copy_selection();
                    continue;
                }
                Event::Key {
                    key: Key::V,
                    pressed: true,
                    modifiers: m,
                    ..
                } if m.ctrl && (m.shift || !t.screen.screen().alternate_screen()) => {
                    self.clipboard_paste();
                    continue;
                }
                Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } => encode(key, modifiers, t.screen.screen().application_cursor()),
                Event::Text(s) if !mods.ctrl && !mods.alt || mods.alt && mods.ctrl => s,
                Event::Copy if mods.shift || t.sel.is_some() => {
                    self.copy_selection();
                    continue;
                }
                Event::Copy => "\x03".into(),
                Event::Cut => "\x18".into(),
                Event::Paste(s) if mods.shift || !t.screen.screen().alternate_screen() => {
                    self.paste(s);
                    continue;
                }
                Event::Paste(_) => "\x16".into(),
                _ => continue,
            };
            if !input.is_empty() {
                self.status = "Ready".into();
            }
            t.send(&self.api, input);
        }
    }
    fn bar(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let mut close = None;
        ui.horizontal(|ui| {
            if tool(ui, "sidebar", "Toggle sidebar").clicked() {
                self.collapsed = !self.collapsed;
                self.change()
            }
            let width = (ui.available_width() - if self.collapsed { 194. } else { 158. }).max(80.);
            ui.allocate_ui(vec2(width, 38.), |ui| {
                let result = tab_strip(
                    ui,
                    &mut self.tabs,
                    &mut self.active,
                    &mut self.dragging,
                    &mut self.scroll_tab,
                    self.theme.light(),
                );
                if result.is_some() {
                    close = result
                }
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if tool(ui, "settings", "Settings & shortcuts    Ctrl+Shift+S").clicked() {
                    self.preferences(false);
                }
                if tool(
                    ui,
                    if self.theme.next() == Theme::Light {
                        "sun"
                    } else {
                        "moon"
                    },
                    &format!("Switch to {}", self.theme.next().name()),
                )
                .clicked()
                {
                    self.theme = self.theme.next();
                    self.style(&ctx);
                    self.change()
                }
                if self.collapsed {
                    self.add_control(ui, true);
                }
                if tool(ui, "paste", "Paste    Ctrl+Shift+V").clicked() {
                    self.clipboard_paste();
                }
                if tool(ui, "copy", "Copy selection    Ctrl+Shift+C").clicked() {
                    self.copy_selection();
                }
            });
        });
        if let Some(i) = close {
            let t = &self.tabs[i];
            if t.done {
                self.close(i)
            } else {
                self.dialog(json!({"op":"close","id":t.id,"name":label(&t.request)}))
            }
        }
    }
    fn center(&mut self, ui: &mut Ui) {
        let color = accent(self.theme.light());
        let i = self.active;
        if self.tabs.is_empty() {
            ui.add_space((ui.available_height() * 0.16).max(10.));
            ui.vertical_centered(|ui| {
                ui.image((self.logo.id(), vec2(76., 76.)));
                ui.add_space(12.);
                ui.label(RichText::new("ProxDesk").size(32.).strong());
                ui.weak("Your SSH & Proxmox workspace");

                ui.add_space(13.);
                if self.trees.is_empty() && self.connections.is_empty() {
                    ui.label("Choose Add to set up your first connection.");
                } else {
                    if ui
                        .button(RichText::new("Find a connection    Ctrl + Shift + F").color(color))
                        .clicked()
                    {
                        self.focus = true;
                        self.collapsed = false
                    }
                    ui.add_space(19.);
                    ui.label("Double-click a connection, node or guest to sign in.");
                    ui.weak("Use the terminal icon or the three dots to edit SSH settings.");
                }
                ui.add_space(18.);
                ui.allocate_ui_with_layout(
                    vec2(ui.available_width().min(400.), 120.),
                    Layout::top_down(Align::Min),
                    |ui| {
                        for (key, desc) in [
                            ("Ctrl + Shift + 1–9", "Switch sessions"),
                            ("Ctrl + Shift + C / V", "Copy or paste"),
                            ("Ctrl + K", "Send to terminal"),
                        ] {
                            ui.separator();
                            ui.horizontal(|ui| {
                                ui.label(desc);
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.monospace(RichText::new(key).color(color));
                                });
                            });
                        }
                    },
                );
            });
            return;
        }
        let t = &mut self.tabs[i];
        t.unread = false;
        let mut retry = false;
        let mut review = false;
        let mut trust = None;
        if t.done {
            ui.horizontal(|ui| {
                ui.label("Session ended");
                if t.pending {
                    ui.spinner();
                } else {
                    retry = ui.button("Reconnect").clicked();
                    review = ui.button("Review host key").clicked()
                }
            });
            if let Some(r) = &t.review {
                if let Some(e) = r["error"].as_str() {
                    ui.colored_label(rgb(0xe99c62), e);
                } else if let Some(fp) = r["new"][0][1].as_str() {
                    ui.colored_label(
                        rgb(0xe99c62),
                        if list(&r["old"]).is_empty(){"New SSH host. Verify this fingerprint with the server administrator."}else{"Host key changed. Verify this fingerprint before replacing the saved key."},
                    );
                    ui.monospace(format!(
                        "{}  ·  port {}  ·  {}",
                        st(&t.request["target"]["ip"]),
                        t.request["target"]["port"],
                        st(&r["new"][0][0])
                    ));
                    ui.monospace(fp);
                    if ui
                        .add_enabled(!t.pending, Button::new("Trust & Reconnect"))
                        .clicked()
                    {
                        trust = Some(
                            json!({"op":"replace_key","tab":t.id,"target":t.request["target"],"expected":fp,"old":r["old"]}),
                        );
                        t.pending = true
                    }
                }
            }
        }
        t.draw(ui, &self.api, self.font, self.theme);
        if let Some(copy) = t.menu.take() {
            if copy {
                self.copy_selection()
            } else {
                self.clipboard_paste()
            }
        }
        if retry {
            self.reconnect(i)
        }
        if review {
            self.review(i)
        }
        if let Some(v) = trust {
            self.work(v)
        }
    }
}
fn release_focus(ctx: &Context) {
    ctx.memory_mut(|m| {
        if let Some(id) = m.focused() {
            m.surrender_focus(id)
        }
    })
}
fn toggle(set: &mut HashSet<String>, k: String) {
    if !set.remove(&k) {
        set.insert(k);
    }
}
fn profile_form() -> Value {
    json!({"op":"profile_save","portText":"22","key":"","password":"","clear":false})
}
fn apply_profile(v: &mut Value, profiles: &[Value], name: &str) {
    let p = profiles.iter().find(|p| p["name"] == name);
    v["target"]["profile"] = json!(if p.is_some() { name } else { "" });
    if let Some(p) = p {
        v["target"]["user"] = p["user"].clone();
        v["target"]["key"] = p["key"].clone();
        v["portText"] = json!(p["port"].to_string())
    }
}
fn combo(ui: &mut Ui, title: &str, choice: &mut String, profiles: &[Value], default: &str) -> bool {
    let prev = choice.clone();
    ComboBox::from_label(title)
        .width(290.)
        .selected_text(if choice.is_empty() {
            default
        } else {
            choice.as_str()
        })
        .show_ui(ui, |ui| {
            ui.selectable_value(choice, String::new(), default);
            for p in profiles {
                ui.selectable_value(choice, st(&p["name"]).into(), st(&p["name"]));
            }
        });
    *choice != prev
}
fn edit(ui: &mut Ui, v: &mut Value, k: &str, title: &str, pw: bool) -> bool {
    ui.label(title);
    let mut s = st(&v[k]).to_string();
    let r = ui.add(
        TextEdit::singleline(&mut s)
            .id_salt(title)
            .password(pw)
            .desired_width(f32::INFINITY),
    );
    v[k] = json!(s);
    r.changed()
}
fn check(ui: &mut Ui, v: &mut Value, k: &str, title: &str) {
    let mut b = v[k] == true;
    ui.checkbox(&mut b, title);
    v[k] = json!(b)
}
impl eframe::App for Desk {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.updates.poll();
        self.receive();
        if ctx.input(|i| i.viewport().close_requested())
            && !self.exit
            && self.tabs.iter().any(|t| !t.done)
        {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            if !self.busy {
                self.dialog(json!({"op":"quit"}))
            }
        }
        if self.form.is_null()
            && !ctx.memory(|m| m.is_popup_open(add_id()))
            && !self.tabs.is_empty()
            && !ctx.memory(|m| m.has_focus(Id::new("guest-search")))
        {
            release_focus(ctx);
        }
        self.keys(ctx);
        TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.small(format!(
                    "{} clusters   ·   {} guests   ·   {} live",
                    self.trees.len(),
                    self.trees
                        .iter()
                        .map(|c| list(&c["tree"]["vms"]).len())
                        .sum::<usize>(),
                    self.tabs.iter().filter(|t| !t.done).count()
                ));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if self.updates.ready.is_some() && ui.small_button("Update available").clicked()
                    {
                        self.preferences(false);
                        self.form["updates"] = json!(true);
                    }
                    if ui.small_button("Reset layout").clicked() {
                        ctx.data_mut(|d| {
                            d.remove::<eg::containers::panel::PanelState>(Id::new("tree"))
                        });
                        self.width = 310.;
                        self.font = 16.;
                        self.collapsed = false;
                        self.change()
                    }
                    if ui.small_button("A+").clicked() {
                        self.font = (self.font + 1.).min(28.);
                        self.change()
                    }
                    ui.small(format!("{:.0}px", self.font));
                    if ui.small_button("A−").clicked() {
                        self.font = (self.font - 1.).max(10.);
                        self.change()
                    }
                    let status = if self.status == "Ready" {
                        self.tabs
                            .get(self.active)
                            .map(|t| label(&t.request))
                            .unwrap_or_default()
                    } else {
                        self.status.clone()
                    };
                    ui.add(Label::new(RichText::new(&status).small()).truncate())
                        .on_hover_text(status);
                });
            });
        });
        if let Some(side) = SidePanel::left("tree")
            .default_width(self.width)
            .width_range(240.0..=ctx.screen_rect().width() * 0.52)
            .resizable(true)
            .show_animated(ctx, !self.collapsed, |ui| self.tree(ui))
        {
            let width = side.response.rect.width();
            if (self.width - width).abs() > 0.5 {
                self.width = width;
                self.change()
            }
        }
        TopBottomPanel::top("tabs").show(ctx, |ui| self.bar(ui));
        CentralPanel::default()
            .frame(
                eg::Frame::new()
                    .fill(self.theme.terminal().1)
                    .inner_margin(7),
            )
            .show(ctx, |ui| self.center(ui));
        self.modal(ctx);
        self.searching = ctx.memory(|m| m.has_focus(Id::new("guest-search")));
        if self.save_at.is_some_and(|d| d < Instant::now()) {
            self.save_layout();
            self.save_at = None
        }
        ctx.request_repaint_after(Duration::from_millis(if self.tabs.is_empty() {
            120
        } else {
            32
        }));
    }
    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        self.save_layout();
        self.api.sessions.lock().unwrap().clear();
        let _ = self.updates.finish();
    }
}
#[test]
fn terminal_keys() {
    assert_eq!(encode(Key::K, Modifiers::CTRL, false), "\x0b");
    assert_eq!(encode(Key::ArrowUp, Modifiers::NONE, true), "\x1bOA");
    assert_eq!(encode(Key::Num1, Modifiers::ALT, false), "\x1b1");
}
#[test]
fn terminal_modes_and_colors() {
    let mut t = vt100::Parser::new(24, 80, 100);
    t.process(b"\x1b[31mred\x1b[0m\r\nnormal");
    assert_eq!(
        t.screen().cell(0, 0).unwrap().fgcolor(),
        vt100::Color::Idx(1)
    );
    t.process(b"\x1b[?1049h\x1b[?1h\x1b[?2004h");
    assert!(
        t.screen().alternate_screen()
            && t.screen().application_cursor()
            && t.screen().bracketed_paste()
    );
    t.process(b"\x1b[?1049l");
    assert!(t.screen().contents().contains("normal"));
    t.set_size(42, 120);
    assert_eq!(t.screen().size(), (42, 120));
}
#[test]
fn editing_keys() {
    for (k, byte) in [
        (Key::K, 11),
        (Key::O, 15),
        (Key::U, 21),
        (Key::W, 23),
        (Key::Z, 26),
        (Key::R, 18),
        (Key::D, 4),
    ] {
        assert_eq!(encode(k, Modifiers::CTRL, false).as_bytes(), [byte]);
    }
    assert_eq!(encode(Key::Tab, Modifiers::SHIFT, false), "\x1b[Z");
}
#[test]
fn profile_selection() {
    let mut v = json!({"target":{"ip":"192.0.2.2"}});
    let p = json!({"name":"ops","user":"user","port":2222,"key":"some_key"});
    apply_profile(&mut v, &[p], "ops");
    assert_eq!(v["portText"], "2222");
    assert_eq!(v["target"]["user"], "user");
    assert_eq!(v["target"]["ip"], "192.0.2.2");
    apply_profile(&mut v, &[], "missing");
    assert_eq!(v["target"]["profile"], "");
}

#[test]
fn clipboard_selection() {
    let mut t = Tab::new(1, json!({}));
    t.screen.process(b"shell> hello world\r\nnext");
    t.sel = Some(((0, 11), (0, 7)));
    assert_eq!(t.selected_text().unwrap(), "hello");
    t.sel = Some(((0, 13), (1, 3)));
    assert_eq!(t.selected_text().unwrap(), "world\nnext");
}

fn move_tab(tabs: &mut Vec<Tab>, active: &mut usize, id: u64, slot: usize) {
    let Some(from) = tabs.iter().position(|t| t.id == id) else {
        return;
    };
    let Some(current) = tabs.get(*active).map(|t| t.id) else {
        return;
    };
    let slot = slot.min(tabs.len());
    let dest = slot - usize::from(slot > from);
    if dest != from {
        let tab = tabs.remove(from);
        tabs.insert(dest, tab);
        *active = tabs.iter().position(|t| t.id == current).unwrap();
    }
}

fn shortcut_guide(ui: &mut Ui, color: Color32) {
    for (title, rows) in [
        (
            "Workspace",
            &[
                ("Ctrl+Shift+S", "Open settings"),
                ("Ctrl+Shift+H", "Show keyboard shortcuts"),
                ("Ctrl+Shift+F", "Search clusters, nodes and guests"),
                ("Ctrl+Shift+1–9", "Select a tab by its current position"),
                ("Esc", "Leave search, dismiss settings or cancel a tab drag"),
            ][..],
        ),
        (
            "Clipboard",
            &[
                ("Ctrl+Shift+C", "Copy selected terminal text"),
                ("Ctrl+Shift+V", "Paste, including in nano and Vim"),
                (
                    "Ctrl+C",
                    "Copy a selection or interrupt when nothing is selected",
                ),
                (
                    "Ctrl+V",
                    "Paste in the shell. In alternate screen mode, send Ctrl+V to the editor.",
                ),
            ][..],
        ),
        (
            "Sent to SSH · nano defaults",
            &[
                (
                    "Ctrl+K / Ctrl+U",
                    "Cut a line / paste from the nano cut buffer",
                ),
                ("Ctrl+O, Enter", "Write the file and confirm its name"),
                ("Ctrl+W / Ctrl+X", "Search / exit nano"),
            ][..],
        ),
        (
            "Mouse",
            &[
                ("Double-click", "Open a saved SSH connection, node or VM"),
                (
                    "Drag tab title",
                    "Reorder tabs. Drop outside the bar to cancel.",
                ),
                ("Middle-click tab", "Close a session tab"),
                (
                    "Drag / Right-click",
                    "Select text / open the clipboard menu",
                ),
                ("Mouse wheel", "Scroll through terminal history"),
            ][..],
        ),
    ] {
        ui.add_space(4.);
        ui.colored_label(color, RichText::new(title).strong());
        for &(key, desc) in rows {
            let width = ui.available_width();
            let col = (width * 0.36).clamp(145., 180.);
            let ink = ui.visuals().text_color();
            let keys = ui
                .painter()
                .layout_no_wrap(key.into(), FontId::monospace(13.), ink);
            let text = ui.painter().layout(
                desc.into(),
                FontId::proportional(15.),
                ink,
                (width - col).max(1.),
            );
            let h = (text.size().y + 10.).max(30.);
            let (row, _) = ui.allocate_exact_size(vec2(width, h), Sense::hover());
            let center = row.top() + 5. + text.rows[0].rect.height() * 0.5;
            let badge = Rect::from_center_size(
                pos2(row.left() + 8. + keys.size().x / 2., center),
                keys.size() + vec2(16., 6.),
            );
            ui.painter()
                .rect_filled(badge, 5., ui.visuals().widgets.inactive.bg_fill);
            ui.painter().galley(badge.min + vec2(8., 3.), keys, ink);
            ui.painter().galley(row.min + vec2(col, 5.), text, ink);
        }
    }
}
fn tab_strip(
    ui: &mut Ui,
    tabs: &mut Vec<Tab>,
    active: &mut usize,
    drag: &mut Option<u64>,
    reveal: &mut bool,
    light: bool,
) -> Option<usize> {
    let mut close = None;
    let mut spans = Vec::new();
    let mut drop_at = None;
    let pointer = ui.input(|i| i.pointer.interact_pos());
    let released = ui.input(|i| i.pointer.button_released(PointerButton::Primary));
    let held = ui.input(|i| i.pointer.primary_down());
    ScrollArea::horizontal()
        .id_salt("sessions")
        .drag_to_scroll(false)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            let clip = ui.clip_rect();
            ui.horizontal(|ui| {
                if tabs.is_empty() {
                    ui.label("SSH workspace");
                }
                for (i, t) in tabs.iter().enumerate() {
                    let name = format!(
                        "{} {}  ·  {}",
                        if t.done {
                            "–"
                        } else if t.unread {
                            "•"
                        } else {
                            "●"
                        },
                        st(&t.request["label"]),
                        st(&t.request["name"])
                    );
                    let ink = if *active == i {
                        accent(light)
                    } else {
                        ui.visuals().text_color()
                    };
                    let r = ui
                        .add(
                            Button::new(RichText::new(name).color(ink))
                                .selected(*active == i)
                                .frame(*active == i)
                                .sense(Sense::click_and_drag()),
                        )
                        .on_hover_cursor(CursorIcon::Grab);
                    if r.drag_started_by(PointerButton::Primary) {
                        *drag = Some(t.id)
                    }
                    if *active == i && *reveal {
                        r.scroll_to_me(Some(Align::Center));
                        *reveal = false
                    }
                    if r.clicked() {
                        *active = i;
                        release_focus(ui.ctx())
                    }
                    let x = tool(ui, "close", "Close tab");
                    if drag.is_none() && (x.clicked() || r.middle_clicked()) {
                        close = Some(i)
                    }
                    let area = r.rect.union(x.rect);
                    spans.push(area);
                    if *drag == Some(t.id) {
                        ui.painter()
                            .rect_filled(area, 6., accent(light).gamma_multiply(0.16));
                    }
                    if drag.is_none() {
                        r.on_hover_text(format!("{}\nDrag to reorder", label(&t.request)));
                    }
                    ui.separator();
                }
            });
            if let (Some(id), Some(p)) = (*drag, pointer) {
                let Some(tab) = tabs.iter().find(|t| t.id == id) else {
                    *drag = None;
                    return;
                };
                let in_bar = spans
                    .first()
                    .is_some_and(|r| (p.y - r.center().y).abs() <= r.height() / 2. + 10.)
                    && p.x >= clip.left() - 8.
                    && p.x <= clip.right() + 8.;
                ui.ctx().set_cursor_icon(if in_bar {
                    CursorIcon::Grabbing
                } else {
                    CursorIcon::NotAllowed
                });
                if in_bar && !spans.is_empty() {
                    let slot = spans.partition_point(|r| r.center().x < p.x);
                    let x = if slot == 0 {
                        spans[0].left() - 3.
                    } else {
                        spans[slot - 1].right() + 4.
                    };
                    let y = spans[0].center().y;
                    ui.painter().rect_filled(
                        Rect::from_center_size(
                            pos2(x.clamp(clip.left() + 2., clip.right() - 2.), y),
                            vec2(3., 29.),
                        ),
                        2.,
                        accent(light),
                    );
                    if released {
                        drop_at = Some((id, slot))
                    }
                    if held {
                        let delta = if p.x < clip.left() + 26. {
                            1.
                        } else if p.x > clip.right() - 26. {
                            -1.
                        } else {
                            0.
                        };
                        if delta != 0. {
                            ui.scroll_with_delta(vec2(delta * 9., 0.));
                            ui.ctx().request_repaint();
                        }
                    }
                }
                if held {
                    let paint = ui
                        .ctx()
                        .layer_painter(LayerId::new(Order::Tooltip, Id::new("drag-tab")));
                    let text = paint.layout_no_wrap(
                        st(&tab.request["label"]).to_owned(),
                        FontId::proportional(14.),
                        ui.visuals().text_color(),
                    );
                    let rect = Rect::from_min_size(p + vec2(8., 13.), text.size() + vec2(22., 14.));
                    paint.rect_filled(rect, 8., ui.visuals().window_fill);
                    paint.rect_stroke(
                        rect,
                        8.,
                        Stroke::new(1_f32, accent(light)),
                        StrokeKind::Inside,
                    );
                    paint.galley(rect.min + vec2(11., 7.), text, ui.visuals().text_color());
                }
            }
        });
    if let Some((id, slot)) = drop_at {
        move_tab(tabs, active, id, slot)
    }
    if !held || !ui.input(|i| i.focused) {
        *drag = None
    }
    close
}

#[test]
fn reorder_keeps_session() {
    let mut tabs: Vec<_> = (1..=4).map(|id| Tab::new(id, json!({}))).collect();
    let mut active = 1;
    tabs[1].screen.process(b"unsaved nano text");
    for (id, slot, order) in [
        (2, 4, [1, 3, 4, 2]),
        (4, 0, [4, 1, 3, 2]),
        (2, 1, [4, 2, 1, 3]),
        (2, 2, [4, 2, 1, 3]),
        (99, 0, [4, 2, 1, 3]),
    ] {
        move_tab(&mut tabs, &mut active, id, slot);
        assert_eq!(tabs.iter().map(|t| t.id).collect::<Vec<_>>(), order);
        assert_eq!(tabs[active].id, 2);
        assert_eq!(tabs[active].screen.screen().contents(), "unsaved nano text");
    }
}
#[test]
fn tab_pointer_drag() {
    let ctx = Context::default();
    let mut tabs: Vec<_> = (1..=3)
        .map(|id| Tab::new(id, json!({"label":"web","name":"lab"})))
        .collect();
    let mut active = 0;
    let mut drag = None;
    let mut reveal = false;
    let mut frame = |x: f32, y: f32, pressed: Option<bool>| {
        let pos = pos2(x, y);
        let mut events = vec![Event::PointerMoved(pos)];
        if let Some(pressed) = pressed {
            events.push(Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            })
        }
        let _ = ctx.run(
            RawInput {
                events,
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800., 300.))),
                focused: true,
                ..Default::default()
            },
            |ctx| {
                CentralPanel::default().show(ctx, |ui| {
                    ui.allocate_ui(vec2(720., 38.), |ui| {
                        assert_eq!(
                            tab_strip(ui, &mut tabs, &mut active, &mut drag, &mut reveal, false),
                            None
                        );
                    });
                });
            },
        );
        (
            tabs.iter().map(|t| t.id).collect::<Vec<_>>(),
            tabs[active].id,
            drag,
        )
    };
    frame(35., 20., None);
    frame(35., 20., Some(true));
    assert_eq!(frame(200., 20., None).2, Some(1));
    assert_eq!(frame(490., 20., Some(false)), (vec![2, 3, 1], 1, None));
    frame(35., 20., Some(true));
    frame(230., 20., None);
    assert_eq!(frame(490., 150., Some(false)), (vec![2, 3, 1], 1, None));
}

#[test]
fn settings_keyboard_and_cancel() {
    let ctx = Context::default();
    let api = Arc::new(App {
        profile_lock: Mutex::new(()),
        clusters: Mutex::new(vec![]),
        sessions: Mutex::new(BTreeMap::new()),
        next: AtomicU64::new(1),
    });
    let mut d = Desk::with_layout(
        api,
        ctx.load_texture(
            "test",
            ColorImage::new([1, 1], Color32::WHITE),
            Default::default(),
        ),
        json!({"font":18,"theme":"light","width":320}),
    );
    d.tabs.push(Tab::new(7, json!({})));
    let frame = |d: &mut Desk, key: Key, modifiers: Modifiers| {
        let _ = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(940., 560.))),
                events: vec![Event::Key {
                    key,
                    physical_key: Some(key),
                    pressed: true,
                    repeat: false,
                    modifiers,
                }],
                ..Default::default()
            },
            |ctx| {
                d.keys(ctx);
                d.modal(ctx);
            },
        );
    };
    for (key, help) in [(Key::S, false), (Key::H, true)] {
        frame(&mut d, key, Modifiers::CTRL | Modifiers::SHIFT);
        assert_eq!(d.form["help"], help);
        d.form["font"] = json!(26);
        d.form["theme"] = json!("navy");
        frame(&mut d, Key::Escape, Modifiers::NONE);
        assert!(d.form.is_null());
        assert!(d.theme == Theme::Light && d.font == 18. && d.save_at.is_none());
    }
}
