//! Protótipo de interface nativa (egui/eframe + glow) do Sensor Panel.
//! Item 8 da 1.1.0: medir memória e comparar o visual com a versão
//! Tauri/WebView2, SEM tocar na instalação oficial.
//! Dados de exemplo realistas (animados de leve); relógio é o real.
//! Janela 1280x400 sem moldura, 4 cartões iguais aos do visual aprovado.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui::{
    self, Align2, Color32, FontData, FontDefinitions, FontFamily, FontId, Pos2, Rect, Rounding,
    Stroke, Vec2,
};
use std::time::{Duration, Instant};

// ---- Paleta exata do ui-dist/index.html (tema escuro) ----
const BG: Color32 = Color32::from_rgb(0x0d, 0x10, 0x17);
const CARD: Color32 = Color32::from_rgb(0x14, 0x1a, 0x26); // meio do gradiente card1->card2
const BORDER: Color32 = Color32::from_rgb(0x23, 0x2b, 0x3a);
const TEXT: Color32 = Color32::from_rgb(0xe8, 0xed, 0xf5);
const MUTED: Color32 = Color32::from_rgb(0x8b, 0x96, 0xab);
const BAR_BG: Color32 = Color32::from_rgb(0x1e, 0x26, 0x35);
const NOTE_B: Color32 = Color32::from_rgb(0xc3, 0xcc, 0xdd);
const OK: Color32 = Color32::from_rgb(0x4a, 0xde, 0x80);
const WARN: Color32 = Color32::from_rgb(0xfb, 0xbf, 0x24);
const CRIT: Color32 = Color32::from_rgb(0xf8, 0x71, 0x71);
const GPU_ACC: Color32 = Color32::from_rgb(0x4a, 0xde, 0x80);
const CPU_ACC: Color32 = Color32::from_rgb(0x22, 0xd3, 0xee);
const MEM_ACC: Color32 = Color32::from_rgb(0xfb, 0xbf, 0x24);
const PERF_ACC: Color32 = Color32::from_rgb(0xfb, 0x71, 0x85);
const DISK_ACC: Color32 = Color32::from_rgb(0x64, 0x74, 0x8b);

fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}
fn semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semibold".into()))
}
fn regular(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

/// Rótulos em caixa alta com respiro entre letras (letter-spacing do CSS).
fn spaced(s: &str) -> String {
    s.chars()
        .map(|c| c.to_string())
        .collect::<Vec<_>>()
        .join("\u{2009}")
}

fn text(p: &egui::Painter, pos: Pos2, align: Align2, s: &str, font: FontId, color: Color32) -> Rect {
    p.text(pos, align, s, font, color)
}

fn label(p: &egui::Painter, x: f32, y: f32, s: &str) {
    text(p, Pos2::new(x, y), Align2::LEFT_TOP, &spaced(&s.to_uppercase()), regular(10.0), MUTED);
}

fn bar(p: &egui::Painter, rect: Rect, pct: f32, accent: Color32, caption: &str) {
    p.rect_filled(rect, Rounding::same(3.0), BAR_BG);
    let frac = (pct / 100.0).clamp(0.0, 1.0);
    if frac > 0.0 {
        let fill = Rect::from_min_size(rect.min, Vec2::new(rect.width() * frac, rect.height()));
        let color = if pct >= 92.0 { Color32::from_rgb(0xef, 0x44, 0x44) } else { accent };
        p.rect_filled(fill, Rounding::same(3.0), color);
    }
    if !caption.is_empty() {
        // sombra leve igual ao text-shadow do CSS
        text(p, rect.center() + Vec2::new(0.0, 1.0), Align2::CENTER_CENTER, caption, bold(11.0),
             Color32::from_rgba_unmultiplied(0, 0, 0, 200));
        text(p, rect.center(), Align2::CENTER_CENTER, caption, bold(11.0), Color32::WHITE);
    }
}

fn spark(p: &egui::Painter, rect: Rect, data: &[f32], accent: Color32) {
    for f in [0.25f32, 0.5, 0.75] {
        let y = rect.top() + rect.height() * f;
        p.line_segment(
            [Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)],
            Stroke::new(1.0, Color32::from_rgba_unmultiplied(0x8b, 0x96, 0xab, 46)),
        );
    }
    if data.len() < 2 {
        return;
    }
    let pts: Vec<Pos2> = data
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let x = rect.left() + i as f32 / (data.len() - 1) as f32 * rect.width();
            let y = rect.bottom() - 2.0 - (v.clamp(0.0, 100.0) / 100.0) * (rect.height() - 6.0);
            Pos2::new(x, y)
        })
        .collect();
    // preenchimento sob a linha: faixa de triangulos (convex_polygon
    // nao serve para forma nao-convexa)
    let fill = Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 34);
    let mut mesh = egui::Mesh::default();
    for pt in &pts {
        mesh.colored_vertex(*pt, fill);
        mesh.colored_vertex(Pos2::new(pt.x, rect.bottom()), fill);
    }
    for i in 0..pts.len() - 1 {
        let a = (i * 2) as u32;
        mesh.add_triangle(a, a + 1, a + 2);
        mesh.add_triangle(a + 1, a + 3, a + 2);
    }
    p.add(egui::Shape::mesh(mesh));
    p.add(egui::Shape::line(pts, Stroke::new(2.0, accent)));
}

fn row(p: &egui::Painter, card: Rect, y: f32, key: &str, value: &str) {
    label(p, card.left() + 12.0, y + 3.0, key);
    text(p, Pos2::new(card.right() - 12.0, y), Align2::RIGHT_TOP, value, semibold(14.5), TEXT);
}

fn card_frame(p: &egui::Painter, rect: Rect, accent: Color32, title: &str) {
    p.rect_filled(rect, Rounding::same(5.0), CARD);
    p.rect_stroke(rect, Rounding::same(5.0), Stroke::new(1.0, BORDER));
    // faixa de destaque à esquerda (border-left do CSS)
    let stripe = Rect::from_min_size(rect.min, Vec2::new(4.0, rect.height()));
    p.rect_filled(stripe, Rounding { nw: 5.0, sw: 5.0, ne: 0.0, se: 0.0 }, accent);
    text(p, Pos2::new(rect.left() + 12.0, rect.top() + 10.0), Align2::LEFT_TOP,
         &spaced(&title.to_uppercase()), bold(15.0), TEXT);
}

fn temp_color(t: f32) -> Color32 {
    if t >= 85.0 { CRIT } else if t >= 70.0 { WARN } else { OK }
}

/// Relógio local real via Win32 (sem crate nova).
#[cfg(windows)]
fn local_now() -> (u16, u16, u16, u16, u16, u16, u16) {
    #[repr(C)]
    struct SystemTime {
        year: u16, month: u16, dow: u16, day: u16,
        hour: u16, min: u16, sec: u16, ms: u16,
    }
    extern "system" {
        fn GetLocalTime(st: *mut SystemTime);
    }
    let mut st = SystemTime { year: 0, month: 0, dow: 0, day: 0, hour: 0, min: 0, sec: 0, ms: 0 };
    unsafe { GetLocalTime(&mut st) };
    (st.year, st.month, st.day, st.dow, st.hour, st.min, st.sec)
}
#[cfg(not(windows))]
fn local_now() -> (u16, u16, u16, u16, u16, u16, u16) {
    (2026, 12, 25, 5, 18, 52, 9)
}

struct App {
    start: Instant,
    last_push: Instant,
    hist_gpu: Vec<f32>,
    hist_cpu: Vec<f32>,
    hist_ram: Vec<f32>,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        // Mesma fonte do visual aprovado: Segoe UI do próprio Windows.
        let mut fonts = FontDefinitions::default();
        let load = |path: &str| std::fs::read(path).ok().map(FontData::from_owned);
        if let Some(d) = load(r"C:\Windows\Fonts\segoeui.ttf") {
            fonts.font_data.insert("segoe".into(), d);
            fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "segoe".into());
        }
        if let Some(d) = load(r"C:\Windows\Fonts\segoeuib.ttf") {
            fonts.font_data.insert("segoe-bold".into(), d);
            fonts.families.insert(FontFamily::Name("bold".into()), vec!["segoe-bold".into(), "segoe".into()]);
        }
        if let Some(d) = load(r"C:\Windows\Fonts\seguisb.ttf") {
            fonts.font_data.insert("segoe-semi".into(), d);
            fonts.families.insert(FontFamily::Name("semibold".into()), vec!["segoe-semi".into(), "segoe".into()]);
        }
        cc.egui_ctx.set_fonts(fonts);
        let mut style = (*cc.egui_ctx.style()).clone();
        style.visuals.panel_fill = BG;
        style.visuals.window_fill = BG;
        cc.egui_ctx.set_style(style);

        // Histórico de exemplo: passeio pseudo-aleatório determinístico.
        let gen = |base: f32, amp: f32, seed: u32| -> Vec<f32> {
            let mut v = Vec::with_capacity(300);
            let mut x = seed;
            let mut cur = base;
            for _ in 0..300 {
                x = x.wrapping_mul(1664525).wrapping_add(1013904223);
                let r = ((x >> 16) & 0xff) as f32 / 255.0 - 0.5;
                cur = (cur + r * amp).clamp(base - amp * 2.2, base + amp * 2.2).clamp(2.0, 98.0);
                v.push(cur);
            }
            v
        };
        Self {
            start: Instant::now(),
            last_push: Instant::now(),
            hist_gpu: gen(26.0, 7.0, 12345),
            hist_cpu: gen(40.0, 9.0, 67890),
            hist_ram: gen(66.0, 1.6, 24680),
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.request_repaint_after(Duration::from_millis(250));
        let t = self.start.elapsed().as_secs_f32();
        // Valores de exemplo com respiro leve (iguais aos do print 1.0.1).
        let gpu_load = 26.0 + (t * 0.35).sin() * 5.0;
        let cpu_load = 40.0 + (t * 0.27 + 1.3).sin() * 7.0;
        let ram_pct = 66.0 + (t * 0.05).sin() * 0.8;
        if self.last_push.elapsed() >= Duration::from_secs(1) {
            self.last_push = Instant::now();
            for (hist, v) in [(&mut self.hist_gpu, gpu_load), (&mut self.hist_cpu, cpu_load),
                              (&mut self.hist_ram, ram_pct)] {
                hist.push(v);
                if hist.len() > 300 { hist.remove(0); }
            }
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }

        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(BG))
            .show(ctx, |ui| {
                let full = ui.max_rect();
                let p = ui.painter().clone();
                // Arrastar a janela sem moldura pelo fundo.
                let drag = ui.interact(full, ui.id().with("drag"), egui::Sense::drag());
                if drag.drag_started() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }

                let margin = 6.0;
                let gap = 6.0;
                let footer_h = 22.0;
                let card_w = (full.width() - margin * 2.0 - gap * 3.0) / 4.0;
                let card_h = full.height() - margin - footer_h;
                let cards: Vec<Rect> = (0..4)
                    .map(|i| Rect::from_min_size(
                        Pos2::new(full.left() + margin + i as f32 * (card_w + gap), full.top() + margin),
                        Vec2::new(card_w, card_h)))
                    .collect();
                let inner = |c: Rect| (c.left() + 12.0, c.right() - 12.0);

                // ---------- GPU ----------
                let c = cards[0];
                card_frame(&p, c, GPU_ACC, "AMD RX 7800 XT");
                let (x0, x1) = inner(c);
                let y = c.top();
                let r = text(&p, Pos2::new(x0, y + 34.0), Align2::LEFT_TOP, "46°C", bold(37.0), temp_color(46.0));
                text(&p, Pos2::new(r.right() + 20.0, y + 34.0), Align2::LEFT_TOP,
                     &format!("{gpu_load:.0}%"), bold(37.0), TEXT);
                label(&p, x0, y + 78.0, "Temperatura");
                label(&p, r.right() + 20.0, y + 78.0, "Carga");
                bar(&p, Rect::from_min_max(Pos2::new(x0, y + 94.0), Pos2::new(x1, y + 105.0)),
                    gpu_load, GPU_ACC, &format!("{gpu_load:.0}%"));
                label(&p, x0, y + 113.0, "VRAM");
                bar(&p, Rect::from_min_max(Pos2::new(x0, y + 127.0), Pos2::new(x1, y + 138.0)),
                    41.0, GPU_ACC, "6,59 / 16,0 GB · 41%");
                label(&p, x0, y + 146.0, "Carga · últimos 5 min");
                spark(&p, Rect::from_min_max(Pos2::new(x0, y + 160.0), Pos2::new(x1, y + 184.0)),
                      &self.hist_gpu, GPU_ACC);
                row(&p, c, y + 222.0, "Hotspot / Memória", "54°C / 62°C");
                row(&p, c, y + 244.0, "Ventoinha", "1.375 RPM (33%)");
                row(&p, c, y + 266.0, "Potência", "78 W");
                row(&p, c, y + 288.0, "Clocks", "1,51 GHz · mem 2.425 MHz");
                let g = p.layout("Carga da GPU: 26% pelo driver AMD (ADL) · 11% pelo Afterburner. Medem de formas diferentes; temperatura, potência e ventoinha batem.".into(),
                                 regular(11.0), MUTED, x1 - x0);
                p.galley(Pos2::new(x0, y + 312.0), g, MUTED);

                // ---------- CPU ----------
                let c = cards[1];
                card_frame(&p, c, CPU_ACC, "AMD Ryzen 5 5600X");
                let (x0, x1) = inner(c);
                let y = c.top();
                let r = text(&p, Pos2::new(x0, y + 34.0), Align2::LEFT_TOP, "54°C", bold(37.0), temp_color(54.0));
                text(&p, Pos2::new(r.right() + 20.0, y + 34.0), Align2::LEFT_TOP,
                     &format!("{cpu_load:.0}%"), bold(37.0), TEXT);
                label(&p, x0, y + 78.0, "Temperatura");
                label(&p, r.right() + 20.0, y + 78.0, "Carga");
                bar(&p, Rect::from_min_max(Pos2::new(x0, y + 94.0), Pos2::new(x1, y + 105.0)),
                    cpu_load, CPU_ACC, &format!("{cpu_load:.0}%"));
                label(&p, x0, y + 113.0, "Carga · últimos 5 min");
                spark(&p, Rect::from_min_max(Pos2::new(x0, y + 127.0), Pos2::new(x1, y + 151.0)),
                      &self.hist_cpu, CPU_ACC);
                row(&p, c, y + 266.0, "Potência", "46 W");
                row(&p, c, y + 288.0, "Núcleos", "12 threads");
                row(&p, c, y + 310.0, "Temp. mín / máx", "43° / 60°");
                row(&p, c, y + 332.0, "Fonte do sensor", "MSI Afterburner");

                // ---------- Memória ----------
                let c = cards[2];
                card_frame(&p, c, MEM_ACC, "Memória");
                let (x0, x1) = inner(c);
                let y = c.top();
                text(&p, Pos2::new(x0, y + 34.0), Align2::LEFT_TOP,
                     &format!("{ram_pct:.0}%"), bold(37.0), WARN);
                label(&p, x0, y + 78.0, "Em uso");
                bar(&p, Rect::from_min_max(Pos2::new(x0, y + 94.0), Pos2::new(x1, y + 105.0)),
                    ram_pct, MEM_ACC, &format!("{ram_pct:.0}%"));
                label(&p, x0, y + 113.0, "Uso · últimos 5 min");
                spark(&p, Rect::from_min_max(Pos2::new(x0, y + 127.0), Pos2::new(x1, y + 151.0)),
                      &self.hist_ram, MEM_ACC);
                row(&p, c, y + 210.0, "Usada", "21,1 GB");
                row(&p, c, y + 232.0, "Livre", "10,8 GB");
                row(&p, c, y + 254.0, "Total", "31,9 GB");
                row(&p, c, y + 276.0, "Consumo CPU+GPU", "124 W");
                row(&p, c, y + 298.0, "Custo (soma parcial)", "R$ 0,15/h · tarifa 1,2298");
                let g = p.layout("Consumo é a soma CPU+GPU, não é a tomada. Tarifa nas configurações.".into(),
                                 regular(11.0), MUTED, x1 - x0);
                p.galley(Pos2::new(x0, y + 324.0), g, MUTED);

                // ---------- Desempenho ----------
                let c = cards[3];
                card_frame(&p, c, PERF_ACC, "Desempenho");
                let (x0, x1) = inner(c);
                let y = c.top();
                let (ano, mes, dia, dow, hh, mm, ss) = local_now();
                let _ = ano;
                text(&p, Pos2::new(x0, y + 32.0), Align2::LEFT_TOP,
                     &format!("{hh:02}:{mm:02}:{ss:02}"), bold(31.0), TEXT);
                let dias = ["Domingo", "Segunda-feira", "Terça-feira", "Quarta-feira",
                            "Quinta-feira", "Sexta-feira", "Sábado"];
                let meses = ["janeiro", "fevereiro", "março", "abril", "maio", "junho", "julho",
                             "agosto", "setembro", "outubro", "novembro", "dezembro"];
                text(&p, Pos2::new(x0, y + 68.0), Align2::LEFT_TOP,
                     &format!("{}, {} de {}", dias[dow as usize % 7], dia,
                              meses[(mes.max(1).min(12) - 1) as usize]),
                     regular(12.5), MUTED);
                let fps_box = Rect::from_min_max(Pos2::new(x0, y + 90.0), Pos2::new(x1, y + 140.0));
                p.rect_filled(fps_box, Rounding::same(5.0), BAR_BG);
                p.rect_stroke(fps_box, Rounding::same(5.0), Stroke::new(1.0, BORDER));
                let r = text(&p, Pos2::new(x0 + 10.0, y + 96.0), Align2::LEFT_TOP, "60", bold(23.0), TEXT);
                text(&p, Pos2::new(r.right() + 6.0, y + 104.0), Align2::LEFT_TOP, "FPS", bold(11.0), MUTED);
                text(&p, Pos2::new(x0 + 10.0, y + 122.0), Align2::LEFT_TOP,
                     "MÉDIA 57 · 1% LOW 0 · vodka", semibold(12.5), TEXT);
                // rede / ping / uptime
                label(&p, x0, y + 152.0, "Download / Upload");
                let r = text(&p, Pos2::new(x1, y + 149.0), Align2::RIGHT_TOP, "0,03 Mb/s", semibold(14.5), OK);
                text(&p, Pos2::new(r.left() - 6.0, y + 149.0), Align2::RIGHT_TOP, "/", semibold(14.5), MUTED);
                text(&p, Pos2::new(r.left() - 16.0, y + 149.0), Align2::RIGHT_TOP, "0,05 Mb/s", semibold(14.5), CPU_ACC);
                row(&p, c, y + 171.0, "Ping / Rede", "3 ms · Ethernet");
                let up_min = 182 + (t / 60.0) as u32;
                row(&p, c, y + 193.0, "Ligado há", &format!("{}h {:02}min", up_min / 60, up_min % 60));
                let disks = [
                    ("Disco C: · 40°C", "127 GB livres / 490 GB", 74.0),
                    ("Disco D: · 40°C", "576 GB livres / 1.417 GB", 59.0),
                    ("Disco E: · --°C", "456 GB livres / 466 GB", 2.0),
                    ("Disco F: · 37°C", "613 GB livres / 932 GB", 34.0),
                    ("Disco H: · 33°C", "840 GB livres / 932 GB", 10.0),
                ];
                for (i, (k, v, pct)) in disks.iter().enumerate() {
                    let dy = y + 218.0 + i as f32 * 24.0;
                    label(&p, x0, dy + 2.0, k);
                    text(&p, Pos2::new(x1, dy), Align2::RIGHT_TOP, v, semibold(12.5), TEXT);
                    bar(&p, Rect::from_min_max(Pos2::new(x0, dy + 16.0), Pos2::new(x1, dy + 20.0)),
                        *pct, DISK_ACC, "");
                }
                text(&p, Pos2::new(x0, y + 342.0), Align2::LEFT_TOP,
                     "Recordes: GPU 64°C · CPU 61°C · FPS 160", regular(11.0), MUTED);

                // ---------- Rodapé ----------
                let fy = full.bottom() - footer_h + 4.0;
                text(&p, Pos2::new(full.left() + 10.0, fy), Align2::LEFT_TOP,
                     &format!("Protótipo nativo (egui) · dados de exemplo · {hh:02}:{mm:02}:{ss:02}"),
                     regular(11.0), MUTED);
                text(&p, Pos2::new(full.center().x, fy), Align2::CENTER_TOP,
                     "Temperatura do disco E: sem leitura sem admin (igual ao painel atual)",
                     regular(11.0), WARN);
                text(&p, Pos2::new(full.right() - 10.0, fy), Align2::RIGHT_TOP,
                     "atualiza a cada 1s", regular(11.0), MUTED);

                // Botão fechar aparece com o mouse por cima (igual ao original).
                if ui.rect_contains_pointer(full) {
                    let btn = Rect::from_min_size(
                        Pos2::new(full.right() - 34.0, full.top() + 6.0), Vec2::splat(26.0));
                    let resp = ui.interact(btn, ui.id().with("close"), egui::Sense::click());
                    let bg = if resp.hovered() {
                        Color32::from_rgb(0xb9, 0x1c, 0x1c)
                    } else {
                        Color32::from_rgba_unmultiplied(0x1e, 0x26, 0x35, 235)
                    };
                    p.rect_filled(btn, Rounding::same(4.0), bg);
                    text(&p, btn.center(), Align2::CENTER_CENTER, "✕", regular(13.0), NOTE_B);
                    if resp.clicked() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
            });
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        renderer: eframe::Renderer::Wgpu,
        viewport: egui::ViewportBuilder::default()
            .with_title("Sensor Panel Nativo (protótipo)")
            .with_inner_size([1280.0, 400.0])
            .with_decorations(false)
            .with_resizable(false),
        ..Default::default()
    };
    eframe::run_native(
        "Sensor Panel Nativo (protótipo)",
        options,
        Box::new(|cc| Ok(Box::new(App::new(cc)))),
    )
}
