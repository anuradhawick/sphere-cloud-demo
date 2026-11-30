use cloud_core::{Camera, Frame, PointStyle, Renderer};
use eframe::egui;
struct Viewer {
    renderer: Renderer,
    camera: Camera,
    frame: Option<Frame>,
    texture: Option<egui::TextureHandle>,
    last: Option<(Camera, u32, u32, PointStyle, u64)>,
    context: Option<u32>,
}
impl Viewer {
    fn refresh(&mut self, ctx: &egui::Context, w: u32, h: u32) {
        let key = (
            self.camera,
            w.clamp(1, 2560),
            h.clamp(1, 1600),
            self.renderer.style(),
            self.renderer.selection_revision(),
        );
        if self.last == Some(key) {
            return;
        }
        let f = self.renderer.render(self.camera, key.1, key.2);
        if self.last.is_none() {
            eprintln!("EGUI viewport ready: {} points", self.renderer.points.len());
        }
        let image = egui::ColorImage::from_rgba_unmultiplied(
            [f.width as usize, f.height as usize],
            &f.rgba,
        );
        if let Some(t) = self.texture.as_mut() {
            t.set(image, egui::TextureOptions::NEAREST);
        } else {
            self.texture = Some(ctx.load_texture("cloud", image, egui::TextureOptions::NEAREST));
        }
        self.frame = Some(f);
        self.last = Some(key);
    }
    fn hit(&self, pos: egui::Pos2, rect: egui::Rect) -> Option<u32> {
        let f = self.frame.as_ref()?;
        f.pick(
            (pos.x - rect.min.x) / rect.width() * f.width as f32,
            (pos.y - rect.min.y) / rect.height() * f.height as f32,
            &self.renderer.points,
        )
        .map(|(id, _)| id)
    }
}
impl Viewer {
    fn show(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        egui::Panel::top("tools").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.strong("EGUI / POINT CLOUD");
                if ui.button("Reset view").clicked() {
                    self.camera = Camera::default();
                }
                if ui.button("Clear selection").clicked() {
                    self.renderer.select(None, false);
                }
                ui.label(format!("{} selected", self.renderer.selected_count()));
            });
            ui.horizontal(|ui| {
                let mut style = self.renderer.style();
                ui.add(egui::Slider::new(&mut style.min_pixels, 1. ..=15.).text("Min diameter px"));
                ui.add(egui::Slider::new(&mut style.diameter_mm, 0.1..=20.).text("Diameter mm"));
                self.renderer.set_style(style);
            });
            ui.label("Click: select · Ctrl-click: toggle · Right-click: actions · Left drag: orbit · Right drag: pan · Wheel: zoom");
            if let Some(frame) = &self.frame {
                ui.label(format!(
                    "{} points · render/readback {:.2} ms · selection CPU {:.3} ms · {}",
                    self.renderer.points.len(),
                    frame.milliseconds,
                    self.renderer.interaction_ms(),
                    self.renderer.adapter_name,
                ));
            }
        });
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                let size = ui.available_size();
                let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click_and_drag());
                if response.dragged_by(egui::PointerButton::Primary) {
                    let d = ctx.input(|i| i.pointer.delta());
                    self.camera.orbit(d.x, d.y);
                }
                if response.dragged_by(egui::PointerButton::Secondary) {
                    let d = ctx.input(|i| i.pointer.delta());
                    self.camera.pan(d.x, d.y, size.y);
                }
                if response.hovered() {
                    self.camera.zoom(ctx.input(|i| i.smooth_scroll_delta.y));
                }
                self.refresh(&ctx, size.x as u32, size.y as u32);
                if response.clicked_by(egui::PointerButton::Primary) {
                    if let Some(pos) = response.interact_pointer_pos() {
                        self.renderer
                            .select(self.hit(pos, rect), ctx.input(|i| i.modifiers.ctrl));
                        ctx.request_repaint();
                    }
                }
                if response.clicked_by(egui::PointerButton::Secondary) {
                    self.context = response
                        .interact_pointer_pos()
                        .and_then(|p| self.hit(p, rect));
                }
                response.context_menu(|ui| {
                    if let Some(id) = self.context {
                        let p = self.renderer.points[id as usize];
                        ui.label(format!(
                            "#{}  X {:.1} Y {:.1} Z {:.1} mm",
                            id, p.xyz[0], p.xyz[1], p.xyz[2]
                        ));
                        if ui.button("Select only this point").clicked() {
                            self.renderer.select(Some(id), false);
                            ui.close();
                            ctx.request_repaint();
                        }
                        if ui.button("Toggle in selection").clicked() {
                            self.renderer.select(Some(id), true);
                            ui.close();
                            ctx.request_repaint();
                        }
                    } else {
                        ui.label("No point under cursor");
                    }
                    if ui.button("Clear selection").clicked() {
                        self.renderer.select(None, false);
                        ui.close();
                        ctx.request_repaint();
                    }
                });
                self.refresh(&ctx, size.x as u32, size.y as u32);
                if let Some(t) = &self.texture {
                    ui.painter().image(
                        t.id(),
                        rect,
                        egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
                        egui::Color32::WHITE,
                    );
                }
                if let (Some(pos), Some(f)) = (response.hover_pos(), &self.frame) {
                    let tip = f.tooltip(
                        (pos.x - rect.min.x) / rect.width() * f.width as f32,
                        (pos.y - rect.min.y) / rect.height() * f.height as f32,
                        &self.renderer.points,
                    );
                    if !tip.is_empty() {
                        egui::Tooltip::for_widget(&response)
                            .at_pointer()
                            .show(|ui| {
                                ui.monospace(tip);
                            });
                    }
                }
            });
    }
}
impl eframe::App for Viewer {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        self.show(ui);
    }
}
fn main() -> eframe::Result {
    let renderer = Renderer::new();
    eframe::run_native(
        "Point cloud · egui",
        eframe::NativeOptions {
            renderer: eframe::Renderer::Glow,
            viewport: egui::ViewportBuilder::default().with_inner_size([1200., 930.]),
            ..Default::default()
        },
        Box::new(move |_| {
            Ok(Box::new(Viewer {
                renderer,
                camera: Camera::default(),
                frame: None,
                texture: None,
                last: None,
                context: None,
            }))
        }),
    )
}
