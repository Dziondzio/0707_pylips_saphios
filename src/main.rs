mod api;

use api::{PairPending, Settings, Tv};
use eframe::egui::{
    self, Align2, Color32, CursorIcon, FontId, Pos2, Rect, Response, RichText, Sense, Shape, Stroke,
    StrokeKind, Ui, Vec2, pos2, vec2,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::f32::consts::PI;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

// ------------------------------------------------------------------ palette
const BG: Color32 = Color32::from_rgb(15, 17, 23);
const PANEL: Color32 = Color32::from_rgb(24, 27, 36);
const TILE: Color32 = Color32::from_rgb(36, 40, 53);
const TILE_HOVER: Color32 = Color32::from_rgb(52, 58, 76);
const BORDER: Color32 = Color32::from_rgb(44, 49, 64);
const ACCENT: Color32 = Color32::from_rgb(86, 156, 255);
const RED: Color32 = Color32::from_rgb(235, 80, 80);
const GREEN: Color32 = Color32::from_rgb(76, 200, 120);
const YELLOW: Color32 = Color32::from_rgb(236, 205, 70);
const TEXT: Color32 = Color32::from_rgb(232, 235, 242);
const MUTED: Color32 = Color32::from_rgb(138, 146, 165);

// ------------------------------------------------------------------ messages
enum Msg {
    Response { label: String, result: Result<String, String>, silent: bool },
    Detected(Result<Settings, String>),
    PairStarted(Result<PairPending, String>),
    Paired(Result<Settings, String>),
}

#[derive(PartialEq, Clone, Copy)]
enum Tab {
    Remote,
    Decoder,
    Ambilight,
    Channels,
    Status,
    Advanced,
}

#[derive(Clone)]
struct Channel {
    ccid: i64,
    preset: String,
    name: String,
}

struct App {
    settings: Settings,
    tv: Tv,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    log: Vec<String>,
    show_log: bool,
    tab: Tab,
    online: Option<bool>,
    last_poll: Instant,
    need_refresh: bool,
    need_vol: bool,

    // pairing (Android TV only)
    pending: Option<PairPending>,
    pin: String,

    // ambilight
    rgb: [u8; 3],

    // external decoder
    dec: DecoderCfg,
    dec_edit: bool,

    // status
    st_power: String,
    st_volume: Option<(f32, f32, bool)>, // current, max, muted
    st_channel: String,

    // channels
    channels: Vec<Channel>,
    channel_list_id: String,
    chan_filter: String,

    // raw
    raw_post: bool,
    raw_path: String,
    raw_body: String,
    named_cmd: String,
}

// ------------------------------------------------------------------ icons
#[derive(Clone, Copy)]
enum Glyph {
    Power,
    Home,
    Back,
    Up,
    Down,
    Left,
    Right,
    Ok,
    Play,
    Pause,
    Stop,
    Rew,
    Ff,
    Prev,
    Next,
    Rec,
    VolUp,
    VolDown,
    Mute,
    ChUp,
    ChDown,
    Info,
    Source,
    Options,
    Search,
    Tv,
    Dot,
    Text(&'static str),
}

fn arc_points(c: Pos2, rad: f32, a0: f32, a1: f32) -> Vec<Pos2> {
    let n = 20;
    (0..=n)
        .map(|i| {
            let a = a0 + (a1 - a0) * i as f32 / n as f32;
            pos2(c.x + rad * a.cos(), c.y + rad * a.sin())
        })
        .collect()
}

fn tri_points(c: Pos2, r: f32, dir: f32) -> Vec<Pos2> {
    [0.0, 2.3, -2.3]
        .iter()
        .map(|d| pos2(c.x + r * (dir + d).cos(), c.y + r * (dir + d).sin()))
        .collect()
}

fn draw_glyph(p: &egui::Painter, c: Pos2, r: f32, g: Glyph, col: Color32) {
    let sw = (r * 0.2).max(1.8);
    let st = Stroke::new(sw, col);
    let o = |x: f32, y: f32| pos2(c.x + x * r, c.y + y * r);
    let line = |pts: Vec<Pos2>| {
        p.add(Shape::line(pts, st));
    };
    let fill = |pts: Vec<Pos2>| {
        p.add(Shape::convex_polygon(pts, col, Stroke::NONE));
    };
    let speaker = |dx: f32| {
        p.rect_filled(
            Rect::from_min_max(o(-1.0 + dx, -0.35), o(-0.4 + dx, 0.35)),
            1.0,
            col,
        );
        p.add(Shape::convex_polygon(
            vec![o(-0.4 + dx, -0.35), o(0.1 + dx, -0.85), o(0.1 + dx, 0.85), o(-0.4 + dx, 0.35)],
            col,
            Stroke::NONE,
        ));
    };
    match g {
        Glyph::Power => {
            line(arc_points(c, r * 0.8, (-50.0f32).to_radians(), 230.0f32.to_radians()));
            line(vec![o(0.0, -1.0), o(0.0, -0.05)]);
        }
        Glyph::Home => {
            line(vec![o(-1.0, -0.05), o(0.0, -0.95), o(1.0, -0.05)]);
            line(vec![o(-0.7, 0.05), o(-0.7, 0.9), o(0.7, 0.9), o(0.7, 0.05)]);
        }
        Glyph::Back => {
            line(vec![o(0.95, 0.0), o(-0.9, 0.0)]);
            line(vec![o(-0.25, -0.7), o(-0.95, 0.0), o(-0.25, 0.7)]);
        }
        Glyph::Up => fill(tri_points(c, r * 0.95, -PI / 2.0)),
        Glyph::Down => fill(tri_points(c, r * 0.95, PI / 2.0)),
        Glyph::Left => fill(tri_points(c, r * 0.95, PI)),
        Glyph::Right => fill(tri_points(c, r * 0.95, 0.0)),
        Glyph::Ok => {
            p.circle_stroke(c, r, st);
            p.text(c, Align2::CENTER_CENTER, "OK", FontId::proportional(r * 0.95), col);
        }
        Glyph::Play => fill(tri_points(c + vec2(r * 0.1, 0.0), r, 0.0)),
        Glyph::Pause => {
            p.rect_filled(Rect::from_center_size(o(-0.45, 0.0), vec2(r * 0.5, r * 1.7)), 2.0, col);
            p.rect_filled(Rect::from_center_size(o(0.45, 0.0), vec2(r * 0.5, r * 1.7)), 2.0, col);
        }
        Glyph::Stop => {
            p.rect_filled(Rect::from_center_size(c, vec2(r * 1.5, r * 1.5)), 3.0, col);
        }
        Glyph::Ff => {
            fill(tri_points(o(-0.5, 0.0), r * 0.75, 0.0));
            fill(tri_points(o(0.5, 0.0), r * 0.75, 0.0));
        }
        Glyph::Rew => {
            fill(tri_points(o(-0.5, 0.0), r * 0.75, PI));
            fill(tri_points(o(0.5, 0.0), r * 0.75, PI));
        }
        Glyph::Next => {
            fill(tri_points(o(-0.25, 0.0), r * 0.8, 0.0));
            p.rect_filled(Rect::from_center_size(o(0.75, 0.0), vec2(r * 0.28, r * 1.5)), 1.0, col);
        }
        Glyph::Prev => {
            fill(tri_points(o(0.25, 0.0), r * 0.8, PI));
            p.rect_filled(Rect::from_center_size(o(-0.75, 0.0), vec2(r * 0.28, r * 1.5)), 1.0, col);
        }
        Glyph::Rec => {
            p.circle_filled(c, r * 0.8, RED);
        }
        Glyph::VolUp => {
            speaker(-0.3);
            line(arc_points(o(-0.1, 0.0), r * 0.6, (-45.0f32).to_radians(), 45.0f32.to_radians()));
            line(arc_points(o(-0.1, 0.0), r * 1.0, (-45.0f32).to_radians(), 45.0f32.to_radians()));
        }
        Glyph::VolDown => {
            speaker(-0.3);
            line(arc_points(o(-0.1, 0.0), r * 0.6, (-45.0f32).to_radians(), 45.0f32.to_radians()));
        }
        Glyph::Mute => {
            speaker(-0.3);
            line(vec![o(0.35, -0.4), o(1.0, 0.4)]);
            line(vec![o(0.35, 0.4), o(1.0, -0.4)]);
        }
        Glyph::ChUp => {
            line(vec![o(-0.8, 0.0), o(0.0, -0.75), o(0.8, 0.0)]);
            line(vec![o(-0.8, 0.8), o(0.0, 0.05), o(0.8, 0.8)]);
        }
        Glyph::ChDown => {
            line(vec![o(-0.8, 0.0), o(0.0, 0.75), o(0.8, 0.0)]);
            line(vec![o(-0.8, -0.8), o(0.0, -0.05), o(0.8, -0.8)]);
        }
        Glyph::Info => {
            p.circle_stroke(c, r, st);
            p.text(c, Align2::CENTER_CENTER, "i", FontId::proportional(r * 1.3), col);
        }
        Glyph::Source => {
            p.rect_stroke(Rect::from_min_max(o(-0.2, -0.8), o(1.0, 0.8)), 3.0, st, StrokeKind::Inside);
            line(vec![o(-1.0, 0.0), o(0.4, 0.0)]);
            line(vec![o(-0.2, -0.45), o(0.4, 0.0), o(-0.2, 0.45)]);
        }
        Glyph::Options => {
            for x in [-0.7, 0.0, 0.7] {
                p.circle_filled(o(x, 0.0), r * 0.2, col);
            }
        }
        Glyph::Search => {
            p.circle_stroke(o(-0.2, -0.2), r * 0.65, st);
            line(vec![o(0.28, 0.28), o(0.95, 0.95)]);
        }
        Glyph::Tv => {
            p.rect_stroke(Rect::from_min_max(o(-1.0, -0.75), o(1.0, 0.5)), 3.0, st, StrokeKind::Inside);
            line(vec![o(-0.45, 0.95), o(0.45, 0.95)]);
        }
        Glyph::Dot => {
            p.circle_filled(c, r * 0.85, col);
        }
        Glyph::Text(s) => {
            p.text(c, Align2::CENTER_CENTER, s, FontId::proportional(r * 1.15), col);
        }
    }
}

/// A clickable rounded tile with an icon and an optional label.
fn tile(ui: &mut Ui, g: Glyph, label: &str, size: Vec2, accent: Option<Color32>) -> Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    if ui.is_rect_visible(rect) {
        let down = resp.is_pointer_button_down_on();
        let hovered = resp.hovered();
        let fill = if down {
            accent.unwrap_or(ACCENT).gamma_multiply(0.7)
        } else if hovered {
            accent.map(|a| a.gamma_multiply(0.5)).unwrap_or(TILE_HOVER)
        } else {
            accent.map(|a| a.gamma_multiply(0.3)).unwrap_or(TILE)
        };
        let p = ui.painter();
        p.rect_filled(rect, 14.0, fill);
        p.rect_stroke(
            rect,
            14.0,
            Stroke::new(1.0, if hovered { accent.unwrap_or(ACCENT) } else { BORDER }),
            StrokeKind::Inside,
        );
        let icon_col = if hovered || down { Color32::WHITE } else { accent.unwrap_or(TEXT) };
        let r = (size.y * 0.2).clamp(8.0, 14.0);
        let has_label = !label.is_empty();
        let center = if has_label {
            pos2(rect.center().x, rect.top() + size.y * 0.40)
        } else {
            rect.center()
        };
        draw_glyph(p, center, r, g, icon_col);
        if has_label {
            p.text(
                pos2(rect.center().x, rect.bottom() - size.y * 0.17),
                Align2::CENTER_CENTER,
                label,
                FontId::proportional(11.0),
                MUTED,
            );
        }
    }
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

fn gap(ui: &mut Ui, size: Vec2) {
    ui.allocate_exact_size(size, Sense::hover());
}

/// Horizontal row of `n` equal-width items, centered in the available width.
fn row(ui: &mut Ui, n: usize, item_w: f32, f: impl FnOnce(&mut Ui)) {
    let sp = ui.spacing().item_spacing.x;
    let w = n as f32 * item_w + (n.max(1) - 1) as f32 * sp;
    let pad = ((ui.available_width() - w) / 2.0).max(0.0);
    ui.horizontal(|ui| {
        ui.add_space(pad);
        f(ui);
    });
}

fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::new()
        .fill(PANEL)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(14.0)
        .inner_margin(14.0)
        .show(ui, add)
        .inner
}

fn pill(ui: &mut Ui, text: &str) -> bool {
    ui.add(
        egui::Button::new(RichText::new(text).size(13.5))
            .corner_radius(16.0)
            .min_size(vec2(0.0, 30.0)),
    )
    .on_hover_cursor(CursorIcon::PointingHand)
    .clicked()
}

fn section(ui: &mut Ui, text: &str) {
    ui.add_space(4.0);
    ui.label(RichText::new(text).size(13.0).color(MUTED).strong());
}

fn rgb_to_hsv(rgb: [u8; 3]) -> (f32, f32, f32) {
    let (r, g, b) = (rgb[0] as f32 / 255.0, rgb[1] as f32 / 255.0, rgb[2] as f32 / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let h = if d == 0.0 {
        0.0
    } else if max == r {
        60.0 * (((g - b) / d) % 6.0)
    } else if max == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    let h = if h < 0.0 { h + 360.0 } else { h };
    let s = if max == 0.0 { 0.0 } else { d / max };
    (h, s * 100.0, max * 255.0)
}

fn setup_style(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);
    let mut v = egui::Visuals::dark();
    v.panel_fill = BG;
    v.window_fill = PANEL;
    v.extreme_bg_color = Color32::from_rgb(11, 13, 18);
    v.faint_bg_color = PANEL;
    v.override_text_color = Some(TEXT);
    let cr = egui::CornerRadius::same(10);
    for w in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.corner_radius = cr;
    }
    v.widgets.inactive.bg_fill = TILE;
    v.widgets.inactive.weak_bg_fill = TILE;
    v.widgets.hovered.bg_fill = TILE_HOVER;
    v.widgets.hovered.weak_bg_fill = TILE_HOVER;
    v.widgets.active.bg_fill = ACCENT.gamma_multiply(0.6);
    v.widgets.active.weak_bg_fill = ACCENT.gamma_multiply(0.6);
    v.selection.bg_fill = ACCENT.gamma_multiply(0.55);
    ctx.set_visuals(v);
    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = vec2(8.0, 8.0);
        s.spacing.button_padding = vec2(12.0, 6.0);
        s.text_styles.insert(egui::TextStyle::Body, FontId::proportional(14.5));
        s.text_styles.insert(egui::TextStyle::Button, FontId::proportional(14.5));
        s.text_styles.insert(egui::TextStyle::Heading, FontId::proportional(21.0));
        s.text_styles.insert(egui::TextStyle::Monospace, FontId::monospace(12.5));
    });
}

// ------------------------------------------------------------------ external decoder
const DECODER_FILE: &str = "decoder.json";

#[derive(Clone, Serialize, Deserialize)]
struct DecChannel {
    name: String,
    number: String,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct DecoderCfg {
    /// Which HDMI input (1-4) the external decoder is connected to.
    decoder_hdmi: u8,
    /// Entries on the TV's source list before "HDMI 1" (how many times to press Down).
    list_offset: u32,
    /// How many times to press Up after opening the source list (go to the top).
    ups: u32,
    hdmi_names: Vec<String>,
    switch_source: bool,
    press_ok: bool,
    delay_ms: u64,
    ch_nextprev: bool,
    channels: Vec<DecChannel>,
}

impl Default for DecoderCfg {
    fn default() -> Self {
        let ch = |n: &str, num: &str| DecChannel { name: n.into(), number: num.into() };
        Self {
            decoder_hdmi: 3,
            list_offset: 1,
            ups: 8,
            hdmi_names: vec!["".into(), "".into(), "Dekoder".into(), "".into()],
            switch_source: true,
            press_ok: false,
            delay_ms: 500,
            ch_nextprev: false,
            channels: vec![ch("TVP 1", "1"), ch("TVP 2", "2"), ch("Polsat", "3"), ch("TVN", "4")],
        }
    }
}

/// Switches the TV to HDMI `n` by pressing keys: Source, Up x `ups`, Down x (offset + n - 1), OK.
/// (The Saphi OS API refuses to change the source directly, so we drive the on-screen menu.)
fn switch_hdmi(tv: &Tv, n: u8, offset: u32, ups: u32) -> Result<(), String> {
    let d = |ms: u64| std::thread::sleep(Duration::from_millis(ms));
    tv.run_command("source", None)?;
    d(1500);
    for _ in 0..ups {
        tv.run_command("cursor_up", None)?;
        d(150);
    }
    for _ in 0..(offset + n.saturating_sub(1) as u32) {
        tv.run_command("cursor_down", None)?;
        d(180);
    }
    d(250);
    tv.run_command("confirm", None)?;
    Ok(())
}

impl DecoderCfg {
    fn load() -> Self {
        let mut c: Self = std::fs::read_to_string(DECODER_FILE)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        c.hdmi_names.resize(4, String::new());
        c.decoder_hdmi = c.decoder_hdmi.clamp(1, 4);
        c
    }

    fn hdmi_name(&self, n: u8) -> String {
        let name = self.hdmi_names.get(n as usize - 1).map(|s| s.trim()).unwrap_or("");
        if name.is_empty() {
            format!("HDMI {n}")
        } else {
            format!("{n} · {name}")
        }
    }

    fn save(&self) {
        if let Ok(t) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(DECODER_FILE, t);
        }
    }
}

// ------------------------------------------------------------------ app
impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        setup_style(&cc.egui_ctx);
        let settings = Settings::load();
        let (tx, rx) = channel();
        Self {
            tv: Tv::new(settings.clone()),
            settings,
            tx,
            rx,
            log: vec!["Gotowe. Wpisz adres IP telewizora i kliknij „Wykryj”.".into()],
            show_log: false,
            tab: Tab::Remote,
            online: None,
            last_poll: Instant::now() - Duration::from_secs(60),
            need_refresh: false,
            need_vol: false,
            pending: None,
            pin: String::new(),
            rgb: [255, 120, 40],
            dec: DecoderCfg::load(),
            dec_edit: false,
            st_power: "?".into(),
            st_volume: None,
            st_channel: "?".into(),
            channels: Vec::new(),
            channel_list_id: "allter".into(),
            chan_filter: String::new(),
            raw_post: false,
            raw_path: "powerstate".into(),
            raw_body: "{}".into(),
            named_cmd: "powerstate".into(),
        }
    }

    fn apply_settings(&mut self) {
        self.tv = Tv::new(self.settings.clone());
        if let Err(e) = self.settings.save() {
            self.log.push(format!("! nie można zapisać {}: {e}", api::SETTINGS_FILE));
        }
    }

    fn run_ex(
        &self,
        ctx: &egui::Context,
        label: &str,
        silent: bool,
        f: impl FnOnce(Tv) -> Result<String, String> + Send + 'static,
    ) {
        let tv = self.tv.clone();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        let label = label.to_string();
        std::thread::spawn(move || {
            let result = f(tv);
            let _ = tx.send(Msg::Response { label, result, silent });
            ctx.request_repaint();
        });
    }

    fn run(
        &self,
        ctx: &egui::Context,
        label: &str,
        f: impl FnOnce(Tv) -> Result<String, String> + Send + 'static,
    ) {
        self.run_ex(ctx, label, false, f);
    }

    fn cmd(&self, ctx: &egui::Context, name: &str, body: Option<Value>) {
        let n = name.to_string();
        self.run(ctx, name, move |tv| tv.run_command(&n, body));
    }

    fn cmd_silent(&self, ctx: &egui::Context, name: &str) {
        let n = name.to_string();
        self.run_ex(ctx, name, true, move |tv| tv.run_command(&n, None));
    }

    fn refresh_all(&self, ctx: &egui::Context) {
        for c in ["powerstate", "volume", "current_channel"] {
            self.cmd_silent(ctx, c);
        }
    }

    fn handle_messages(&mut self) {
        while let Ok(m) = self.rx.try_recv() {
            match m {
                Msg::Response { label, result, silent } => match result {
                    Ok(text) => {
                        self.online = Some(true);
                        self.parse_status(&label, &text);
                        if matches!(label.as_str(), "volume_up" | "volume_down" | "mute" | "volume_set") {
                            self.need_vol = true;
                        }
                        if silent {
                            continue;
                        }
                        if label == "list_channels" && !self.channels.is_empty() {
                            self.log.push(format!("Wczytano kanałów: {}", self.channels.len()));
                            continue;
                        }
                        let pretty = serde_json::from_str::<Value>(&text)
                            .ok()
                            .and_then(|v| serde_json::to_string_pretty(&v).ok())
                            .unwrap_or(text);
                        self.log.push(format!("[{label}] {}", pretty.trim()));
                    }
                    Err(e) => {
                        self.online = Some(false);
                        if !silent {
                            self.log.push(format!("[{label}] BŁĄD: {e}"));
                        }
                    }
                },
                Msg::Detected(Ok(found)) => {
                    self.settings.host = found.host;
                    self.settings.protocol = found.protocol;
                    self.settings.port = found.port;
                    self.settings.apiv = found.apiv;
                    self.log.push(format!(
                        "Znaleziono API v{} pod {}{}:{}",
                        self.settings.apiv, self.settings.protocol, self.settings.host, self.settings.port
                    ));
                    if self.settings.protocol == "http://" {
                        self.log.push("Ten telewizor nie wymaga parowania.".into());
                    } else if self.settings.user.is_empty() || self.settings.pass.is_empty() {
                        self.log.push("Telewizor wymaga parowania (Zaawansowane → Parowanie).".into());
                    }
                    self.apply_settings();
                    self.need_refresh = true;
                }
                Msg::Detected(Err(e)) => {
                    self.online = Some(false);
                    self.log.push(format!("Wykrywanie nie powiodło się: {e}"));
                }
                Msg::PairStarted(Ok(p)) => {
                    self.log.push("Parowanie rozpoczęte - wpisz PIN z ekranu telewizora i kliknij Potwierdź.".into());
                    self.pending = Some(p);
                }
                Msg::PairStarted(Err(e)) => self.log.push(format!("Parowanie nie powiodło się: {e}")),
                Msg::Paired(Ok(s)) => {
                    self.settings = s;
                    self.pending = None;
                    self.pin.clear();
                    self.log.push(format!("Sparowano. Dane zapisane w {}.", api::SETTINGS_FILE));
                    self.apply_settings();
                    self.need_refresh = true;
                }
                Msg::Paired(Err(e)) => self.log.push(format!("Potwierdzenie parowania nie powiodło się: {e}")),
            }
        }
        if self.log.len() > 500 {
            let cut = self.log.len() - 500;
            self.log.drain(..cut);
        }
    }

    fn parse_status(&mut self, label: &str, text: &str) {
        let Ok(v) = serde_json::from_str::<Value>(text) else { return };
        match label {
            "powerstate" => {
                if let Some(p) = v["powerstate"].as_str() {
                    self.st_power = p.to_string();
                }
            }
            "volume" => {
                if let (Some(cur), Some(max)) = (v["current"].as_f64(), v["max"].as_f64()) {
                    self.st_volume = Some((cur as f32, max as f32, v["muted"].as_bool().unwrap_or(false)));
                }
            }
            "current_channel" => {
                let name = v.pointer("/channel/name").and_then(|x| x.as_str()).unwrap_or("");
                let preset = v.pointer("/channel/preset").map(|x| x.to_string().trim_matches('"').to_string());
                if !name.is_empty() {
                    self.st_channel = match preset {
                        Some(p) if !p.is_empty() && p != "null" => format!("{p}  {name}"),
                        _ => name.to_string(),
                    };
                }
            }
            "list_channels" => {
                if let Some(id) = v["id"].as_str() {
                    self.channel_list_id = id.to_string();
                }
                if let Some(arr) = v["Channel"].as_array() {
                    self.channels = arr
                        .iter()
                        .filter_map(|c| {
                            Some(Channel {
                                ccid: c["ccid"].as_i64()?,
                                preset: c["preset"].to_string().trim_matches('"').to_string(),
                                name: c["name"].as_str().unwrap_or("").to_string(),
                            })
                        })
                        .collect();
                }
            }
            _ => {}
        }
    }

    // ------------------------------------------------------------------ UI parts

    fn key_tile(&self, ui: &mut Ui, g: Glyph, label: &str, cmd: &str, accent: Option<Color32>, size: Vec2) {
        if tile(ui, g, label, size, accent).clicked() {
            self.cmd(&ui.ctx().clone(), cmd, None);
        }
    }

    fn header_ui(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("0707TV").heading().strong());
            let (col, txt) = match self.online {
                Some(true) => (GREEN, "połączono"),
                Some(false) => (RED, "brak połączenia"),
                None => (MUTED, "—"),
            };
            let (rect, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
            ui.painter().circle_filled(rect.center(), 5.0, col);
            ui.label(RichText::new(txt).color(MUTED).size(13.0));
            ui.add_space(8.0);
            ui.label("IP:");
            ui.add(egui::TextEdit::singleline(&mut self.settings.host).desired_width(120.0));
            if ui.button("Wykryj").clicked() {
                let host = self.settings.host.trim().to_string();
                self.settings.host = host.clone();
                let tx = self.tx.clone();
                let c = ctx.clone();
                self.log.push(format!("Wykrywanie API na {host} ..."));
                std::thread::spawn(move || {
                    let _ = tx.send(Msg::Detected(Tv::detect(&host)));
                    c.request_repaint();
                });
            }
            if ui.button("Zapisz").clicked() {
                self.apply_settings();
                self.log.push(format!("Zapisano {}", api::SETTINGS_FILE));
            }
        });
    }

    fn volume_ui(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let tsz = vec2(64.0, 44.0);
        ui.vertical_centered(|ui| {
            ui.label(RichText::new("GŁOŚNOŚĆ").size(11.0).color(MUTED).strong());
            let (cur, max, muted) = self.st_volume.unwrap_or((0.0, 60.0, false));
            let num = if self.st_volume.is_some() { format!("{cur:.0}") } else { "—".into() };
            ui.label(
                RichText::new(num)
                    .size(26.0)
                    .strong()
                    .color(if muted { RED } else { TEXT }),
            );
            self.key_tile(ui, Glyph::VolUp, "", "volume_up", None, tsz);

            let h = (ui.available_height() - 140.0).clamp(80.0, 420.0);
            let (rect, resp) = ui.allocate_exact_size(vec2(36.0, h), Sense::click_and_drag());
            let frac = (cur / max.max(1.0)).clamp(0.0, 1.0);
            let p = ui.painter();
            p.rect_filled(rect, 18.0, TILE);
            let fill = Rect::from_min_max(pos2(rect.left(), rect.bottom() - rect.height() * frac), rect.right_bottom());
            p.rect_filled(fill, 18.0, if muted { MUTED } else { ACCENT });
            p.rect_stroke(rect, 18.0, Stroke::new(1.0, BORDER), StrokeKind::Inside);
            if resp.clicked() || resp.dragged() {
                if let Some(pos) = resp.interact_pointer_pos() {
                    let f = (1.0 - (pos.y - rect.top()) / rect.height()).clamp(0.0, 1.0);
                    let v = (f * max).round();
                    self.st_volume = Some((v, max, false));
                    self.last_poll = Instant::now();
                    if resp.drag_stopped() || resp.clicked() {
                        let vi = v as i64;
                        self.run_ex(&ctx, "volume_set", true, move |tv| {
                            tv.post("audio/volume", &json!({"current": vi, "muted": false}))
                        });
                    }
                }
            } else if resp.drag_stopped() {
                let vi = self.st_volume.map(|v| v.0 as i64).unwrap_or(0);
                self.run_ex(&ctx, "volume_set", true, move |tv| {
                    tv.post("audio/volume", &json!({"current": vi, "muted": false}))
                });
            }
            let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
            drop(resp);

            self.key_tile(ui, Glyph::VolDown, "", "volume_down", None, tsz);
            self.key_tile(ui, Glyph::Mute, "", "mute", if muted { Some(RED) } else { None }, tsz);
            ui.label(RichText::new("TV / dekoder").size(10.5).color(MUTED));
            ui.label(RichText::new("(dźwięk z HDMI\nidzie przez TV)").size(10.0).color(MUTED));
        });
    }

    fn tabs_ui(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            for (t, name) in [
                (Tab::Remote, "Pilot"),
                (Tab::Decoder, "Dekoder"),
                (Tab::Ambilight, "Ambilight"),
                (Tab::Channels, "Kanały i źródła"),
                (Tab::Status, "Status"),
                (Tab::Advanced, "Zaawansowane"),
            ] {
                let b = egui::Button::new(RichText::new(name).size(15.0).strong())
                    .selected(self.tab == t)
                    .corner_radius(12.0)
                    .min_size(vec2(0.0, 34.0));
                if ui.add(b).on_hover_cursor(CursorIcon::PointingHand).clicked() {
                    self.tab = t;
                }
            }
        });
    }

    fn remote_ui(&mut self, ui: &mut Ui) {
        let sz = vec2(78.0, 64.0);
        let k = |s: &Self, ui: &mut Ui, g: Glyph, l: &str, c: &str, a: Option<Color32>| {
            s.key_tile(ui, g, l, c, a, sz)
        };
        row(ui, 5, sz.x, |ui| {
            k(self, ui, Glyph::Power, "Zasilanie", "standby", Some(RED));
            k(self, ui, Glyph::Source, "Źródło", "source", None);
            k(self, ui, Glyph::Home, "Home", "home", None);
            k(self, ui, Glyph::Options, "Opcje", "options", None);
            k(self, ui, Glyph::Info, "Info", "info", None);
        });
        ui.add_space(6.0);
        row(ui, 5, sz.x, |ui| {
            k(self, ui, Glyph::VolUp, "Głośność +", "volume_up", None);
            gap(ui, sz);
            k(self, ui, Glyph::Up, "", "cursor_up", None);
            gap(ui, sz);
            k(self, ui, Glyph::ChUp, "Kanał +", "channel_up", None);
        });
        row(ui, 5, sz.x, |ui| {
            k(self, ui, Glyph::Mute, "Wycisz", "mute", None);
            k(self, ui, Glyph::Left, "", "cursor_left", None);
            k(self, ui, Glyph::Ok, "", "confirm", Some(ACCENT));
            k(self, ui, Glyph::Right, "", "cursor_right", None);
            k(self, ui, Glyph::Tv, "TV", "watch_tv", None);
        });
        row(ui, 5, sz.x, |ui| {
            k(self, ui, Glyph::VolDown, "Głośność −", "volume_down", None);
            gap(ui, sz);
            k(self, ui, Glyph::Down, "", "cursor_down", None);
            gap(ui, sz);
            k(self, ui, Glyph::ChDown, "Kanał −", "channel_down", None);
        });
        ui.add_space(6.0);
        row(ui, 5, sz.x, |ui| {
            k(self, ui, Glyph::Back, "Wstecz", "back", None);
            k(self, ui, Glyph::Search, "Szukaj", "find", None);
            k(self, ui, Glyph::Text("SUB"), "Napisy", "subtitle", None);
            k(self, ui, Glyph::Text("TXT"), "Teletekst", "teletext", None);
            k(self, ui, Glyph::Text("16:9"), "Obraz", "viewmode", None);
        });
        ui.add_space(6.0);
        row(ui, 5, sz.x, |ui| {
            k(self, ui, Glyph::Rew, "Do tyłu", "rewind", None);
            k(self, ui, Glyph::Play, "Odtwórz", "play", None);
            k(self, ui, Glyph::Pause, "Pauza", "pause", None);
            k(self, ui, Glyph::Stop, "Stop", "stop", None);
            k(self, ui, Glyph::Ff, "Do przodu", "fast_forward", None);
        });
        row(ui, 3, sz.x, |ui| {
            k(self, ui, Glyph::Prev, "Poprzedni", "previous", None);
            k(self, ui, Glyph::Next, "Następny", "next", None);
            k(self, ui, Glyph::Rec, "Nagraj", "record", None);
        });
        ui.add_space(6.0);
        let csz = vec2(78.0, 38.0);
        row(ui, 4, csz.x, |ui| {
            self.key_tile(ui, Glyph::Dot, "", "red", Some(RED), csz);
            self.key_tile(ui, Glyph::Dot, "", "green", Some(GREEN), csz);
            self.key_tile(ui, Glyph::Dot, "", "yellow", Some(YELLOW), csz);
            self.key_tile(ui, Glyph::Dot, "", "blue", Some(ACCENT), csz);
        });
        ui.add_space(6.0);
        egui::CollapsingHeader::new(RichText::new("Cyfry").color(MUTED).strong())
            .default_open(false)
            .show(ui, |ui| {
                let dsz = vec2(78.0, 46.0);
                for r in [[1, 2, 3], [4, 5, 6], [7, 8, 9]] {
                    row(ui, 3, dsz.x, |ui| {
                        for d in r {
                            let s: &'static str = ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"][d];
                            self.key_tile(ui, Glyph::Text(s), "", &format!("digit_{d}"), None, dsz);
                        }
                    });
                }
                row(ui, 3, dsz.x, |ui| {
                    self.key_tile(ui, Glyph::Text("."), "", "dot", None, dsz);
                    self.key_tile(ui, Glyph::Text("0"), "", "digit_0", None, dsz);
                    gap(ui, dsz);
                });
            });
    }

    fn ambilight_ui(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let sz = vec2(92.0, 64.0);
        section(ui, "ZASILANIE");
        ui.horizontal_wrapped(|ui| {
            self.key_tile(ui, Glyph::Dot, "Włącz", "ambilight_on", Some(GREEN), sz);
            self.key_tile(ui, Glyph::Dot, "Wyłącz", "ambilight_off", Some(RED), sz);
            self.key_tile(ui, Glyph::Power, "Przełącz (klawisz)", "ambilight_onoff", None, sz);
            self.key_tile(ui, Glyph::Dot, "AmbiHue wł.", "ambihue_on", Some(YELLOW), sz);
            self.key_tile(ui, Glyph::Dot, "AmbiHue wył.", "ambihue_off", None, sz);
        });

        section(ui, "KOLORY");
        ui.horizontal_wrapped(|ui| {
            for (l, c, col) in [
                ("Gorąca lawa", "ambilight_color_hot_lava", Color32::from_rgb(255, 90, 30)),
                ("Ciepła biel", "ambilight_color_warm_white", Color32::from_rgb(255, 200, 140)),
                ("Zimna biel", "ambilight_color_cool_white", Color32::from_rgb(190, 220, 255)),
                ("Świeża natura", "ambilight_color_fresh_nature", GREEN),
                ("Głęboka woda", "ambilight_color_deep_water", Color32::from_rgb(40, 110, 235)),
            ] {
                self.key_tile(ui, Glyph::Dot, l, c, Some(col), sz);
            }
        });

        section(ui, "WŁASNY KOLOR");
        card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.color_edit_button_srgb(&mut self.rgb);
                if pill(ui, "Ustaw kolor") {
                    let (h, s, v) = rgb_to_hsv(self.rgb);
                    self.cmd(
                        &ctx,
                        "ambilight_color",
                        Some(json!({"hue": h, "saturation": s, "brightness": v})),
                    );
                }
            });
        });

        section(ui, "ZA OBRAZEM");
        ui.horizontal_wrapped(|ui| {
            for (l, c) in [
                ("Standardowy", "ambilight_video_standard"),
                ("Naturalny", "ambilight_video_natural"),
                ("Żywy", "ambilight_video_vivid"),
                ("Gra", "ambilight_video_game"),
                ("Komfort", "ambilight_video_comfort"),
                ("Relaks", "ambilight_video_relax"),
            ] {
                if pill(ui, l) {
                    self.cmd(&ctx, c, None);
                }
            }
        });

        section(ui, "ZA DŹWIĘKIEM");
        ui.horizontal_wrapped(|ui| {
            for (l, c) in [
                ("Jasność adapt.", "ambilight_audio_adapt_brightness"),
                ("Kolory adapt.", "ambilight_audio_adapt_colors"),
                ("VU meter", "ambilight_audio_vu_meter"),
                ("Spektrum", "ambilight_audio_spectrum"),
                ("Knight Rider 1", "ambilight_audio_knight_rider_1"),
                ("Knight Rider 2", "ambilight_audio_knight_rider_2"),
                ("Błysk", "ambilight_audio_flash"),
                ("Strobo", "ambilight_audio_strobo"),
                ("Impreza", "ambilight_audio_party"),
                ("Losowy", "ambilight_audio_random"),
            ] {
                if pill(ui, l) {
                    self.cmd(&ctx, c, None);
                }
            }
        });

        section(ui, "DIAGNOSTYKA I TRYB API");
        ui.horizontal_wrapped(|ui| {
            if pill(ui, "Sprawdź API Ambilight") {
                self.show_log = true;
                self.run(&ctx, "diagnostyka ambilight", |tv| {
                    let mut out = String::new();
                    for p in [
                        "ambilight/power",
                        "ambilight/mode",
                        "ambilight/topology",
                        "ambilight/currentconfiguration",
                    ] {
                        let r = match tv.get(p) {
                            Ok(t) => t.trim().to_string(),
                            Err(e) => format!("BŁĄD {e}"),
                        };
                        out.push_str(&format!("\n{p}: {r}"));
                    }
                    Ok(out)
                });
            }
            for (l, mode) in [("Tryb: internal", "internal"), ("Tryb: manual", "manual"), ("Tryb: expert", "expert")] {
                if pill(ui, l) {
                    self.show_log = true;
                    let m = mode.to_string();
                    self.run(&ctx, &format!("ambilight/mode {mode}"), move |tv| {
                        tv.post("ambilight/mode", &json!({"current": m}))
                    });
                }
            }
        });
        ui.label(
            RichText::new(
                "Jeśli kafelki nie działają, użyj „Przełącz (klawisz)” u góry. „Sprawdź API” wypisze w logu, \
                 co telewizor odpowiada na zapytania o Ambilight.",
            )
            .color(MUTED)
            .size(12.5),
        );
    }

    fn send_decoder_channel(&self, ctx: &egui::Context, name: &str, number: &str) {
        let cfg = self.dec.clone();
        let number = number.to_string();
        let label = format!("dekoder: {name}");
        self.run(ctx, &label, move |tv| {
            let mut note = String::new();
            if cfg.switch_source {
                if let Err(e) = switch_hdmi(&tv, cfg.decoder_hdmi, cfg.list_offset, cfg.ups) {
                    note = format!(" (zmiana źródła nie powiodła się: {e})");
                }
                std::thread::sleep(Duration::from_millis(2000));
            }
            for c in number.chars().filter(|c| c.is_ascii_digit()) {
                tv.run_command(&format!("digit_{c}"), None)?;
                std::thread::sleep(Duration::from_millis(cfg.delay_ms));
            }
            if cfg.press_ok {
                tv.run_command("confirm", None)?;
            }
            Ok(format!("wysłano numer {number}{note}"))
        });
    }

    fn decoder_ui(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let sz = vec2(78.0, 64.0);

        section(ui, "ŹRÓDŁO");
        ui.horizontal_wrapped(|ui| {
            if tile(ui, Glyph::Tv, "Na dekoder", sz, Some(ACCENT)).clicked() {
                let (n, o, u) = (self.dec.decoder_hdmi, self.dec.list_offset, self.dec.ups);
                self.run(&ctx, "źródło: dekoder", move |tv| {
                    switch_hdmi(&tv, n, o, u).map(|_| format!("przełączono na HDMI {n}"))
                });
            }
            self.key_tile(ui, Glyph::Source, "Menu źródeł", "source", None, sz);
        });

        egui::CollapsingHeader::new(RichText::new("Ustawienia dekodera").color(MUTED).strong())
            .default_open(false)
            .show(ui, |ui| {
                card(ui, |ui| {
                    let mut changed = false;
                    ui.label(format!(
                        "Dekoder jest na HDMI {} (zmiana: Zaawansowane → Wejścia HDMI)",
                        self.dec.decoder_hdmi
                    ));
                    changed |= ui
                        .checkbox(&mut self.dec.switch_source, "Przełączaj na dekoder przed wysłaniem numeru")
                        .changed();
                    changed |= ui
                        .checkbox(&mut self.dec.press_ok, "Naciśnij OK po numerze")
                        .changed();
                    changed |= ui
                        .checkbox(
                            &mut self.dec.ch_nextprev,
                            "Kanał +/−: użyj klawiszy Następny/Poprzedni (zamiast Kanał góra/dół)",
                        )
                        .changed();
                    ui.horizontal(|ui| {
                        ui.label("Przerwa między cyframi (ms):");
                        changed |= ui
                            .add(egui::DragValue::new(&mut self.dec.delay_ms).range(100..=2000).speed(10))
                            .changed();
                    });
                    if changed {
                        self.dec.save();
                    }
                });
            });

        section(ui, "KANAŁ GÓRA / DÓŁ");
        row(ui, 2, sz.x, |ui| {
            let (up, dn) = if self.dec.ch_nextprev { ("next", "previous") } else { ("channel_up", "channel_down") };
            self.key_tile(ui, Glyph::ChUp, "Kanał +", up, Some(ACCENT), sz);
            self.key_tile(ui, Glyph::ChDown, "Kanał −", dn, Some(ACCENT), sz);
        });

        section(ui, "KANAŁY - własna lista (numery jak w dekoderze)");
        ui.horizontal(|ui| {
            let txt = if self.dec_edit { "Gotowe" } else { "Edytuj listę" };
            if pill(ui, txt) {
                if self.dec_edit {
                    self.dec.save();
                }
                self.dec_edit = !self.dec_edit;
            }
        });
        if self.dec_edit {
            let mut del: Option<usize> = None;
            card(ui, |ui| {
                for (i, ch) in self.dec.channels.iter_mut().enumerate() {
                    ui.horizontal(|ui| {
                        ui.add(egui::TextEdit::singleline(&mut ch.name).desired_width(170.0).hint_text("nazwa"));
                        ui.add(egui::TextEdit::singleline(&mut ch.number).desired_width(60.0).hint_text("numer"));
                        if ui.small_button("Usuń").clicked() {
                            del = Some(i);
                        }
                    });
                }
                if pill(ui, "Dodaj kanał") {
                    self.dec.channels.push(DecChannel { name: String::new(), number: String::new() });
                }
            });
            if let Some(i) = del {
                self.dec.channels.remove(i);
                self.dec.save();
            }
        } else {
            let mut go: Option<(String, String)> = None;
            ui.horizontal_wrapped(|ui| {
                for ch in &self.dec.channels {
                    let b = egui::Button::new(
                        RichText::new(format!("{}   {}", ch.number, ch.name)).size(14.0),
                    )
                    .corner_radius(12.0)
                    .min_size(vec2(150.0, 42.0));
                    if ui.add(b).on_hover_cursor(CursorIcon::PointingHand).clicked() {
                        go = Some((ch.name.clone(), ch.number.clone()));
                    }
                }
            });
            if self.dec.channels.is_empty() {
                ui.label(RichText::new("Lista jest pusta - kliknij „Edytuj listę”.").color(MUTED));
            }
            if let Some((name, num)) = go {
                self.send_decoder_channel(&ctx, &name, &num);
            }
        }

        section(ui, "PILOT DEKODERA (klawisze przekazywane przez EasyLink/CEC)");
        row(ui, 3, sz.x, |ui| {
            self.key_tile(ui, Glyph::Back, "Wstecz", "back", None, sz);
            self.key_tile(ui, Glyph::Up, "", "cursor_up", None, sz);
            self.key_tile(ui, Glyph::Info, "Info", "info", None, sz);
        });
        row(ui, 3, sz.x, |ui| {
            self.key_tile(ui, Glyph::Left, "", "cursor_left", None, sz);
            self.key_tile(ui, Glyph::Ok, "", "confirm", Some(ACCENT), sz);
            self.key_tile(ui, Glyph::Right, "", "cursor_right", None, sz);
        });
        row(ui, 3, sz.x, |ui| {
            self.key_tile(ui, Glyph::Options, "Opcje", "options", None, sz);
            self.key_tile(ui, Glyph::Down, "", "cursor_down", None, sz);
            gap(ui, sz);
        });
        ui.add_space(4.0);
        row(ui, 5, sz.x, |ui| {
            self.key_tile(ui, Glyph::Rew, "Do tyłu", "rewind", None, sz);
            self.key_tile(ui, Glyph::Play, "Odtwórz", "play", None, sz);
            self.key_tile(ui, Glyph::Pause, "Pauza", "pause", None, sz);
            self.key_tile(ui, Glyph::Stop, "Stop", "stop", None, sz);
            self.key_tile(ui, Glyph::Ff, "Do przodu", "fast_forward", None, sz);
        });
        ui.add_space(4.0);
        let csz = vec2(78.0, 38.0);
        row(ui, 4, csz.x, |ui| {
            self.key_tile(ui, Glyph::Dot, "", "red", Some(RED), csz);
            self.key_tile(ui, Glyph::Dot, "", "green", Some(GREEN), csz);
            self.key_tile(ui, Glyph::Dot, "", "yellow", Some(YELLOW), csz);
            self.key_tile(ui, Glyph::Dot, "", "blue", Some(ACCENT), csz);
        });
        ui.add_space(6.0);
        ui.label(
            RichText::new("Jeśli dekoder nie reaguje: włącz EasyLink / HDMI-CEC w telewizorze i w dekoderze.")
                .color(MUTED)
                .size(12.5),
        );
    }

    fn channels_ui(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        section(ui, "ŹRÓDŁA (makro klawiszy; ustawienia w Zaawansowane → Wejścia HDMI)");
        let sz = vec2(92.0, 56.0);
        ui.horizontal_wrapped(|ui| {
            for n in 1..=4u8 {
                let l = self.dec.hdmi_name(n);
                if tile(ui, Glyph::Source, &l, sz, None).clicked() {
                    let (o, u) = (self.dec.list_offset, self.dec.ups);
                    self.run(&ctx, &format!("źródło HDMI {n}"), move |tv| {
                        switch_hdmi(&tv, n, o, u).map(|_| format!("przełączono na HDMI {n}"))
                    });
                }
            }
            self.key_tile(ui, Glyph::Source, "Menu źródeł", "source", None, sz);
        });

        section(ui, "KANAŁY");
        ui.horizontal(|ui| {
            if pill(ui, "Wczytaj listę kanałów") {
                self.cmd(&ctx, "list_channels", None);
            }
            ui.add(
                egui::TextEdit::singleline(&mut self.chan_filter)
                    .hint_text("Szukaj kanału...")
                    .desired_width(180.0),
            );
        });
        if self.channels.is_empty() {
            ui.label(RichText::new("Lista jest pusta - kliknij „Wczytaj listę kanałów”.").color(MUTED));
            return;
        }
        let filter = self.chan_filter.to_lowercase();
        let mut to_set: Option<i64> = None;
        card(ui, |ui| {
            egui::ScrollArea::vertical().max_height(360.0).auto_shrink([false, true]).show(ui, |ui| {
                for ch in &self.channels {
                    if !filter.is_empty()
                        && !ch.name.to_lowercase().contains(&filter)
                        && !ch.preset.contains(&filter)
                    {
                        continue;
                    }
                    let text = format!("{:>4}   {}", ch.preset, ch.name);
                    let b = egui::Button::new(RichText::new(text).monospace())
                        .min_size(vec2(ui.available_width(), 28.0))
                        .corner_radius(8.0);
                    if ui.add(b).on_hover_cursor(CursorIcon::PointingHand).clicked() {
                        to_set = Some(ch.ccid);
                    }
                }
            });
        });
        if let Some(ccid) = to_set {
            let list = self.channel_list_id.clone();
            self.cmd(
                &ctx,
                "set_channel",
                Some(json!({"channel": {"ccid": ccid}, "channelList": {"id": list}})),
            );
        }
    }

    fn status_ui(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        card(ui, |ui| {
            egui::Grid::new("status").num_columns(2).spacing([24.0, 12.0]).show(ui, |ui| {
                ui.label(RichText::new("Zasilanie").color(MUTED));
                let (col, txt) = match self.st_power.to_lowercase().as_str() {
                    "on" => (GREEN, "włączony"),
                    "standby" => (YELLOW, "czuwanie"),
                    "?" => (MUTED, "—"),
                    _ => (MUTED, self.st_power.as_str()),
                };
                ui.label(RichText::new(txt).color(col).strong());
                ui.end_row();

                ui.label(RichText::new("Głośność").color(MUTED));
                match self.st_volume {
                    Some((cur, max, muted)) => {
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::ProgressBar::new((cur / max.max(1.0)).clamp(0.0, 1.0))
                                    .desired_width(200.0)
                                    .text(format!("{cur:.0} / {max:.0}")),
                            );
                            if muted {
                                ui.label(RichText::new("wyciszony").color(RED));
                            }
                        });
                    }
                    None => {
                        ui.label("—");
                    }
                }
                ui.end_row();

                ui.label(RichText::new("Kanał").color(MUTED));
                ui.label(RichText::new(&self.st_channel).strong());
                ui.end_row();
            });
        });
        ui.add_space(4.0);
        if pill(ui, "Odśwież") {
            self.refresh_all(&ctx);
        }
        ui.label(RichText::new("Status odświeża się automatycznie co kilka sekund.").color(MUTED).size(12.5));
    }

    fn advanced_ui(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        section(ui, "WEJŚCIA HDMI");
        card(ui, |ui| {
            let mut changed = false;
            egui::Grid::new("hdmi").num_columns(3).spacing([14.0, 8.0]).show(ui, |ui| {
                for i in 0..4usize {
                    ui.label(format!("HDMI {}", i + 1));
                    changed |= ui
                        .add(
                            egui::TextEdit::singleline(&mut self.dec.hdmi_names[i])
                                .desired_width(170.0)
                                .hint_text("nazwa urządzenia"),
                        )
                        .changed();
                    if ui.radio(self.dec.decoder_hdmi == i as u8 + 1, "dekoder").clicked() {
                        self.dec.decoder_hdmi = i as u8 + 1;
                        changed = true;
                    }
                    ui.end_row();
                }
            });
            ui.horizontal(|ui| {
                ui.label("Pozycji na liście źródeł przed HDMI 1:");
                changed |= ui.add(egui::DragValue::new(&mut self.dec.list_offset).range(0..=10)).changed();
            });
            ui.horizontal(|ui| {
                ui.label("Strzałek w górę po otwarciu listy:");
                changed |= ui.add(egui::DragValue::new(&mut self.dec.ups).range(0..=15)).changed();
            });
            ui.label(
                RichText::new(
                    "Telewizor nie pozwala zmienić źródła przez API, więc program naciska: Źródło → strzałki w górę \
                     (na początek listy) → strzałki w dół (pozycje przed HDMI 1 + numer HDMI − 1) → OK. \
                     Jeśli ląduje na złym wejściu, popraw te dwie liczby. Gdy lista zawija się, ustaw strzałki w górę na 0.",
                )
                .color(MUTED)
                .size(12.5),
            );
            if changed {
                self.dec.save();
            }
        });

        section(ui, "POŁĄCZENIE");
        card(ui, |ui| {
            egui::Grid::new("adv").num_columns(2).spacing([16.0, 8.0]).show(ui, |ui| {
                ui.label("Protokół");
                egui::ComboBox::from_id_salt("proto")
                    .selected_text(self.settings.protocol.clone())
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.settings.protocol, "http://".into(), "http://");
                        ui.selectable_value(&mut self.settings.protocol, "https://".into(), "https://");
                    });
                ui.end_row();
                ui.label("Port");
                ui.add(egui::TextEdit::singleline(&mut self.settings.port).desired_width(70.0));
                ui.end_row();
                ui.label("Wersja API");
                ui.add(egui::TextEdit::singleline(&mut self.settings.apiv).desired_width(70.0));
                ui.end_row();
                ui.label("Ponowienia");
                ui.add(egui::DragValue::new(&mut self.settings.retries).range(1..=10));
                ui.end_row();
            });
            if pill(ui, "Zastosuj i zapisz") {
                self.apply_settings();
            }
        });

        section(ui, "PAROWANIE (tylko Android TV, https)");
        card(ui, |ui| {
            if self.settings.protocol == "http://" {
                ui.label(
                    RichText::new("Ten telewizor (Saphi OS, http) nie wymaga parowania.").color(MUTED),
                );
                return;
            }
            ui.horizontal_wrapped(|ui| {
                if pill(ui, "Rozpocznij parowanie") {
                    self.apply_settings();
                    let tv = self.tv.clone();
                    let tx = self.tx.clone();
                    let c = ctx.clone();
                    self.log.push("Wysyłanie prośby o parowanie ...".into());
                    std::thread::spawn(move || {
                        let _ = tx.send(Msg::PairStarted(tv.pair_request()));
                        c.request_repaint();
                    });
                }
                if let Some(p) = self.pending.clone() {
                    ui.label("PIN:");
                    ui.add(egui::TextEdit::singleline(&mut self.pin).desired_width(70.0));
                    if pill(ui, "Potwierdź") {
                        let tv = self.tv.clone();
                        let tx = self.tx.clone();
                        let c = ctx.clone();
                        let pin = self.pin.trim().to_string();
                        std::thread::spawn(move || {
                            let _ = tx.send(Msg::Paired(tv.pair_confirm(&p, &pin)));
                            c.request_repaint();
                        });
                    }
                }
            });
        });

        section(ui, "KOMENDA PO NAZWIE");
        card(ui, |ui| {
            ui.horizontal(|ui| {
                let mut names = self.tv.command_names("get");
                names.extend(self.tv.command_names("post"));
                egui::ComboBox::from_id_salt("named")
                    .selected_text(self.named_cmd.clone())
                    .height(320.0)
                    .show_ui(ui, |ui| {
                        for n in names {
                            ui.selectable_value(&mut self.named_cmd, n.clone(), n);
                        }
                    });
                if pill(ui, "Wykonaj") {
                    let name = self.named_cmd.clone();
                    self.cmd(&ctx, &name, None);
                }
            });
        });

        section(ui, "WŁASNE ZAPYTANIE");
        card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.radio_value(&mut self.raw_post, false, "GET");
                ui.radio_value(&mut self.raw_post, true, "POST");
                ui.add(
                    egui::TextEdit::singleline(&mut self.raw_path)
                        .desired_width(260.0)
                        .hint_text("ścieżka API, np. audio/volume"),
                );
            });
            ui.label("Body (JSON):");
            ui.add(
                egui::TextEdit::multiline(&mut self.raw_body)
                    .desired_width(f32::INFINITY)
                    .desired_rows(5)
                    .code_editor(),
            );
            if pill(ui, "Wyślij") {
                let path = self.raw_path.clone();
                if self.raw_post {
                    match serde_json::from_str::<Value>(&self.raw_body) {
                        Ok(b) => {
                            let label = format!("POST {path}");
                            self.run(&ctx, &label, move |tv| tv.post(&path, &b));
                        }
                        Err(e) => self.log.push(format!("Niepoprawny JSON: {e}")),
                    }
                } else {
                    let label = format!("GET {path}");
                    self.run(&ctx, &label, move |tv| tv.get(&path));
                }
            }
        });
    }
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.handle_messages();
        let has_host = !self.settings.host.trim().is_empty();
        if has_host && (self.need_refresh || self.last_poll.elapsed() > Duration::from_secs(8)) {
            self.need_refresh = false;
            self.last_poll = Instant::now();
            self.refresh_all(ctx);
        }
        if self.need_vol {
            self.need_vol = false;
            self.cmd_silent(ctx, "volume");
        }
        ctx.request_repaint_after(Duration::from_secs(1));
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        egui::Panel::top("header")
            .frame(
                egui::Frame::new()
                    .fill(PANEL)
                    .inner_margin(egui::Margin::symmetric(16, 10)),
            )
            .show(ui, |ui| {
                self.header_ui(ui);
            });

        egui::Panel::bottom("statusbar")
            .frame(
                egui::Frame::new()
                    .fill(PANEL)
                    .inner_margin(egui::Margin::symmetric(16, 6)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let last = self.log.last().cloned().unwrap_or_default();
                    let first_line = last.lines().next().unwrap_or("").to_string();
                    ui.label(RichText::new(first_line).color(MUTED).size(12.5));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("0707TV v{}", env!("CARGO_PKG_VERSION")))
                                .color(MUTED)
                                .size(12.0),
                        );
                        let txt = if self.show_log { "Ukryj log" } else { "Log" };
                        if ui.small_button(txt).clicked() {
                            self.show_log = !self.show_log;
                        }
                    });
                });
            });

        if self.show_log {
            egui::Panel::bottom("log")
                .resizable(true)
                .default_size(180.0)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.strong("Log");
                        if ui.small_button("Wyczyść").clicked() {
                            self.log.clear();
                        }
                    });
                    egui::ScrollArea::vertical()
                        .stick_to_bottom(true)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            for line in &self.log {
                                ui.add(egui::Label::new(RichText::new(line).monospace()).wrap());
                            }
                        });
                });
        }

        egui::Panel::right("volume")
            .resizable(false)
            .default_size(92.0)
            .frame(
                egui::Frame::new()
                    .fill(PANEL)
                    .inner_margin(egui::Margin::symmetric(10, 12)),
            )
            .show(ui, |ui| {
                self.volume_ui(ui);
            });

        egui::CentralPanel::default().show(ui, |ui| {
            self.tabs_ui(ui);
            ui.add_space(6.0);
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| match self.tab {
                Tab::Remote => self.remote_ui(ui),
                Tab::Decoder => self.decoder_ui(ui),
                Tab::Ambilight => self.ambilight_ui(ui),
                Tab::Channels => self.channels_ui(ui),
                Tab::Status => self.status_ui(ui),
                Tab::Advanced => self.advanced_ui(ui),
            });
        });
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([660.0, 860.0])
            .with_min_inner_size([560.0, 560.0]),
        ..Default::default()
    };
    eframe::run_native(
        "0707TV",
        options,
        Box::new(|cc| Ok(Box::new(App::new(cc)))),
    )
}
