use cloud_core::{Camera, Frame, PointStyle, Renderer};
use gpui::{
    canvas, div, point, prelude::*, px, rgb, size, App, Bounds, Context, Corners, FontWeight,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, Render, RenderImage,
    ScrollEvent, TitlebarOptions, Window, WindowBounds, WindowOptions,
};
use std::sync::Arc;
const HEADER: f32 = 120.;
struct Press {
    button: MouseButton,
    origin: Point<Pixels>,
    last: Point<Pixels>,
    dragged: bool,
}
struct Menu {
    id: Option<u32>,
    position: Point<Pixels>,
}
struct Viewer {
    renderer: Renderer,
    camera: Camera,
    frame: Option<Frame>,
    image: Option<Arc<RenderImage>>,
    last: Option<(Camera, u32, u32, PointStyle, u64)>,
    mouse: Point<Pixels>,
    tip: String,
    press: Option<Press>,
    menu: Option<Menu>,
}
impl Viewer {
    fn hit(&self, p: Point<Pixels>, w: f32, h: f32) -> Option<u32> {
        let f = self.frame.as_ref()?;
        f.pick(
            f32::from(p.x) / w * f.width as f32,
            (f32::from(p.y) - HEADER) / h * f.height as f32,
            &self.renderer.points,
        )
        .map(|(id, _)| id)
    }
    fn down(&mut self, event: &MouseDownEvent) {
        self.menu = None;
        self.tip.clear();
        self.press = Some(Press {
            button: event.button,
            origin: event.position,
            last: event.position,
            dragged: false,
        });
    }
    fn up(&mut self, event: &MouseUpEvent, w: f32, h: f32) {
        let Some(press) = self.press.take() else {
            return;
        };
        if press.button != event.button
            || press.dragged
            || (event.position - press.origin).magnitude() > 4.
        {
            return;
        }
        let id = self.hit(event.position, w, h);
        if event.button == MouseButton::Left {
            self.renderer.select(id, event.modifiers.control);
        } else {
            self.menu = Some(Menu {
                id,
                position: event.position,
            });
            self.tip.clear();
        }
    }
}
impl Render for Viewer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let size = window.viewport_size();
        let w = f32::from(size.width).max(1.);
        let h = (f32::from(size.height) - HEADER).max(1.);
        let key = (
            self.camera,
            (w as u32).clamp(1, 2560),
            (h as u32).clamp(1, 1600),
            self.renderer.style(),
            self.renderer.selection_revision(),
        );
        if self.last != Some(key) {
            let f = self.renderer.render(self.camera, key.1, key.2);
            if self.last.is_none() {
                eprintln!("GPUI viewport ready: {} points", self.renderer.points.len());
            }
            let mut bgra = f.rgba.clone();
            for p in bgra.chunks_exact_mut(4) {
                p.swap(0, 2);
            }
            let image = Arc::new(RenderImage::new(vec![image::Frame::new(
                image::RgbaImage::from_raw(f.width, f.height, bgra).unwrap(),
            )]));
            if let Some(old) = self.image.replace(image) {
                let _ = window.drop_image(old);
            }
            self.frame = Some(f);
            self.last = Some(key);
            self.tip.clear();
        }
        let f = self.frame.as_ref().unwrap();
        let image = self.image.as_ref().unwrap().clone();
        let style = self.renderer.style();
        let stats = format!(
            "{} points · render/readback {:.2} ms · selection CPU {:.3} ms · {}",
            self.renderer.points.len(),
            f.milliseconds,
            self.renderer.interaction_ms(),
            self.renderer.adapter_name
        );
        let viewport = div()
            .id("viewport")
            .relative()
            .w_full()
            .flex_1()
            .min_h_0()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event, _, cx| {
                    this.down(event);
                    cx.notify();
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, event, _, cx| {
                    this.down(event);
                    cx.notify();
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(move |this, event, _, cx| {
                    this.up(event, w, h);
                    cx.notify();
                }),
            )
            .on_mouse_up(
                MouseButton::Right,
                cx.listener(move |this, event, _, cx| {
                    this.up(event, w, h);
                    cx.notify();
                }),
            )
            .on_mouse_move(cx.listener(move |this, event: &MouseMoveEvent, _, cx| {
                this.mouse = event.position;
                if let Some(press) = this.press.as_mut() {
                    if event.pressed_button != Some(press.button) {
                        this.press = None;
                        return;
                    }
                    let dx = f32::from(event.position.x - press.last.x);
                    let dy = f32::from(event.position.y - press.last.y);
                    if (event.position - press.origin).magnitude() > 4. {
                        press.dragged = true;
                    }
                    if press.dragged {
                        if press.button == MouseButton::Left {
                            this.camera.orbit(dx, dy);
                        } else {
                            this.camera.pan(dx, dy, h);
                        }
                        this.tip.clear();
                    }
                    press.last = event.position;
                } else if this.menu.is_none() {
                    if let Some(f) = &this.frame {
                        this.tip = f.tooltip(
                            f32::from(event.position.x) / w * f.width as f32,
                            (f32::from(event.position.y) - HEADER) / h * f.height as f32,
                            &this.renderer.points,
                        );
                    }
                }
                cx.notify();
            }))
            .on_hover(cx.listener(|this, hovered, _, cx| {
                if !hovered {
                    this.tip.clear();
                    this.press = None;
                    cx.notify();
                }
            }))
            .on_scroll(cx.listener(|this, event: &ScrollEvent, _, cx| {
                this.camera
                    .zoom(f32::from(event.delta.pixel_delta(px(20.)).y));
                this.menu = None;
                cx.notify();
            }))
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, window, _| {
                        window
                            .paint_image(bounds, bounds, Corners::default(), image, 0, false)
                            .unwrap();
                    },
                )
                .size_full(),
            );
        div().relative().size_full().flex().flex_col().bg(rgb(0x090c11)).text_color(rgb(0xd0d8e4)).text_sm()
   .child(div().h(px(HEADER)).flex_shrink_0().px_3().py_2().flex().flex_col().gap_1()
    .child(div().flex().gap_4().items_center().child(div().font_weight(FontWeight::BOLD).child("GPUI / POINT CLOUD"))
     .child(div().id("reset").cursor_pointer().px_2().bg(rgb(0x293548)).on_click(cx.listener(|this,_,_,cx|{this.camera=Camera::default();cx.notify();})).child("Reset view"))
     .child(div().id("clear").cursor_pointer().px_2().bg(rgb(0x293548)).on_click(cx.listener(|this,_,_,cx|{this.renderer.select(None,false);cx.notify();})).child("Clear selection"))
     .child(div().text_color(rgb(0xffd452)).child(format!("{} selected",self.renderer.selected_count()))))
    .child(div().flex().gap_4()
     .child(div().id("pixel-size").cursor_pointer().px_2().bg(rgb(0x293548)).on_click(cx.listener(|this,_,_,cx|{let mut s=this.renderer.style();s.min_pixels=match s.min_pixels as u32{1=>3.,3=>5.,5=>9.,9=>15.,_=>1.};this.renderer.set_style(s);cx.notify();})).child(format!("Min diameter: {} px  (click to cycle)",style.min_pixels)))
     .child(div().id("mm-size").cursor_pointer().px_2().bg(rgb(0x293548)).on_click(cx.listener(|this,_,_,cx|{let mut s=this.renderer.style();s.diameter_mm=match s.diameter_mm as u32{1=>2.,2=>5.,5=>10.,_=>1.};this.renderer.set_style(s);cx.notify();})).child(format!("Diameter: {} mm  (click to cycle)",style.diameter_mm))))
    .child("Click: select · Ctrl-click: toggle · Right-click: actions · Left drag: orbit · Right drag: pan · Wheel: zoom").child(stats))
   .child(viewport)
   .when(self.menu.is_none()&&!self.tip.is_empty(),|e|e.child(div().absolute().left(px(f32::from(self.mouse.x).min((w-390.).max(0.)))).top(px((f32::from(self.mouse.y)+18.).min(h+HEADER-35.))).px_2().py_1().bg(rgb(0x27344a)).child(self.tip.clone())))
   .when_some(self.menu.as_ref(),|e,menu|{
    let id=menu.id;let label=id.map(|id|{let p=self.renderer.points[id as usize];format!("#{} X {:.1} Y {:.1} Z {:.1} mm",id,p.xyz[0],p.xyz[1],p.xyz[2])}).unwrap_or("No point under cursor".into());
    e.child(div().id("context-menu").absolute().left(px(f32::from(menu.position.x).min((w-390.).max(0.)))).top(px(f32::from(menu.position.y).min((h+HEADER-150.).max(HEADER)))).w(px(390.)).p_3().flex().flex_col().gap_2().bg(rgb(0x27344a)).border_1().border_color(rgb(0x637188))
     .child(label)
     .when_some(id,|e,id|e
      .child(div().id("select-only").cursor_pointer().on_click(cx.listener(move |this,_,_,cx|{this.renderer.select(Some(id),false);this.menu=None;cx.notify();})).child("Select only this point"))
      .child(div().id("toggle-point").cursor_pointer().on_click(cx.listener(move |this,_,_,cx|{this.renderer.select(Some(id),true);this.menu=None;cx.notify();})).child("Toggle in selection")))
     .child(div().id("clear-menu").cursor_pointer().on_click(cx.listener(|this,_,_,cx|{this.renderer.select(None,false);this.menu=None;cx.notify();})).child("Clear selection"))
     .child(div().id("dismiss-menu").cursor_pointer().on_click(cx.listener(|this,_,_,cx|{this.menu=None;cx.notify();})).child("Close")))
   })
    }
}
fn main() {
    if cloud_core::cli() {
        return;
    }
    let renderer = Renderer::new();
    gpui::Application::with_platform(gpui_linux::current_platform(false)).run(
        move |cx: &mut App| {
            let bounds = Bounds::centered(None, size(px(1200.), px(930.)), cx);
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    titlebar: Some(TitlebarOptions {
                        title: Some("Point cloud · GPUI".into()),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                move |_, cx| {
                    cx.new(|_| Viewer {
                        renderer,
                        camera: Camera::default(),
                        frame: None,
                        image: None,
                        last: None,
                        mouse: point(px(0.), px(0.)),
                        tip: String::new(),
                        press: None,
                        menu: None,
                    })
                },
            )
            .unwrap();
            cx.activate(true);
        },
    );
}
