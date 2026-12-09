//! Capture the project's actual UI and simulation using an explicitly loaded scenario.
use eframe::{App, egui};
use std::path::PathBuf;
pub use mesh_sim::model;

#[allow(dead_code)]
mod project_ui {
    include!(concat!(env!("GRAPH_REPORT_ROOT"), "/mesh-sim/src/app.rs"));

    pub fn prepare(ctx: &egui::Context, scenario: Scenario, at: Option<u64>) -> MeshApp {
        let mut app = MeshApp::new(ctx);
        app.replace(scenario);
        app.path = "scenarios/test1.json".into();
        app.source = 0;
        app.destination = 9;
        app.running = false;
        if let Some(ms) = at {
            app.tab = Tab::Send;
            app.send(0, 9);
            app.sim.advance(ms);
            assert!(!app.sim.active.is_empty(), "Capture must contain an active transmission");
        } else {
            app.tab = Tab::Radio;
        }
        app
    }
}

struct Capture {
    app: project_ui::MeshApp,
    output: PathBuf,
    frames: u32,
}
impl App for Capture {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.app.update(ctx, frame);
        self.frames += 1;
        if self.frames == 4 {
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
        }
        let captured = ctx.input(|i| i.events.iter().find_map(|e| {
            if let egui::Event::Screenshot { image, .. } = e { Some(image.clone()) } else { None }
        }));
        if let Some(image) = captured {
            let pixels: Vec<u8> = image.pixels.iter().flat_map(|p| p.to_array()).collect();
            image::save_buffer(&self.output, &pixels, image.width() as u32,
                image.height() as u32, image::ColorType::Rgba8).expect("save actual application frame");
            println!("Saved {}", self.output.display());
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        ctx.request_repaint();
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use model::*;
    let args: Vec<String> = std::env::args().collect();
    let scenario_path = PathBuf::from(&args[1]);
    let scenario = Scenario::from_json(&std::fs::read_to_string(&scenario_path)?)?;
    assert_eq!(scenario.nodes.len(), 17);
    assert_eq!(scenario.terrain.len(), 4);
    if args.get(2).map(String::as_str) == Some("--inspect") {
        let mut sim = Simulator::new(scenario)?;
        sim.send(0, 9, "Пакет".into())?;
        let mut candidates = Vec::new();
        for t in (100..=30000).step_by(100) {
            sim.advance(100);
            let moving: usize = sim.active.iter().filter(|tx| {
                let progress = (sim.now-tx.start) as f64 / (tx.end-tx.start) as f64;
                (0.2..=0.8).contains(&progress)
            }).map(|tx| tx.receivers.len()).sum();
            if moving > 0 && sim.messages[0].status == Status::Pending {
                candidates.push((moving, t, sim.active.len(), sim.messages[0].reached.len()));
            }
            if sim.is_idle() { break; }
        }
        candidates.sort_by(|a,b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        println!("Best animation frames: {:?}", &candidates[..candidates.len().min(10)]);
        println!("Final message: {:?}, route {:?}, transmissions {}, received {}, latency {:?}",
            sim.messages[0].status, sim.messages[0].actual_path().iter().map(|&i|sim.name(i)).collect::<Vec<_>>(),
            sim.stats.transmissions, sim.messages[0].reached.len(), sim.mean_latency());
        return Ok(());
    }
    let output = PathBuf::from(&args[2]);
    let at: Option<u64> = args.get(3).map(|s|s.parse()).transpose()?;
    let mut sim = Simulator::new(scenario.clone())?;
    if let Some(t) = at {
        sim.send(0, 9, "Пакет".into())?;
        sim.advance(t);
    }
    let meta = serde_json::json!({
        "scenario": scenario_path,
        "nodes": scenario.nodes.len(), "zones": scenario.terrain.len(),
        "protocol": format!("{:?}", scenario.settings.protocol),
        "time_ms": sim.now,
        "active_transmissions": sim.active.len(),
        "receivers_in_flight": sim.active.iter().map(|tx|tx.receivers.len()).sum::<usize>(),
        "transmissions": sim.stats.transmissions,
        "source": "N01", "destination": "N10",
        "source_ui": "mesh-sim/src/app.rs",
    });
    std::fs::write(output.with_extension("json"), serde_json::to_string_pretty(&meta)?)?;
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1280., 900.])
            .with_title("mesh-sim"),
        ..Default::default()
    };
    eframe::run_native("mesh-sim", options, Box::new(move |cc| {
        Ok(Box::new(Capture { app: project_ui::prepare(&cc.egui_ctx, scenario, at), output, frames: 0 }))
    }))?;
    Ok(())
}
