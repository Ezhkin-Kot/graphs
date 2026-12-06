//! Capture the painted back buffer before swap (eframe's __screenshot reads after swap).
use eframe::{App, egui};
use mesh_sim::app::MeshApp;
use std::path::PathBuf;

struct Capture {
    app: MeshApp,
    path: PathBuf,
    frames: u32,
}
impl App for Capture {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.app.update(ctx, frame);
        self.frames += 1;
        if self.frames == 4 {
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
        }
        let captured = ctx.input(|i| {
            i.events.iter().find_map(|e| {
                if let egui::Event::Screenshot { image, .. } = e {
                    Some(image.clone())
                } else {
                    None
                }
            })
        });
        if let Some(image) = captured {
            let pixels: Vec<u8> = image.pixels.iter().flat_map(|p| p.to_array()).collect();
            image::save_buffer(
                &self.path,
                &pixels,
                image.width() as u32,
                image.height() as u32,
                image::ColorType::Rgba8,
            )
            .expect("save screenshot");
            println!("Saved {}", self.path.display());
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        ctx.request_repaint();
    }
}
fn main() -> eframe::Result {
    let path = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("docs/overview.png"));
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1440., 960.]),
        ..Default::default()
    };
    eframe::run_native(
        "Mesh · capture",
        options,
        Box::new(move |cc| {
            Ok(Box::new(Capture {
                app: MeshApp::showcase(&cc.egui_ctx),
                path,
                frames: 0,
            }))
        }),
    )
}
