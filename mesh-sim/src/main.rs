use mesh_sim::model::{Protocol, Scenario, Simulator};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|s| s == "--demo") {
        if args.len() > 2 {
            return Err("Использование: mesh-sim --demo [scenario.json]".into());
        }
        let scenario = if let Some(path) = args.get(1) {
            Scenario::from_json(&std::fs::read_to_string(path)?)?
        } else {
            Scenario::preset(0)
        };
        scenario.validate()?;
        if scenario.nodes.len() < 2 {
            return Err("Для сравнения нужны хотя бы два узла".into());
        }
        println!(
            "Один пакет от первого узла к последнему; одинаковый seed, без ACK/повторов доставки."
        );
        for protocol in Protocol::ALL {
            let mut scenario = scenario.clone();
            scenario.settings.protocol = protocol;
            let destination = scenario.nodes.len() - 1;
            let mut sim = Simulator::new(scenario)?;
            sim.send(0, destination, "Учебный пакет".into())?;
            while !sim.is_idle() {
                sim.step();
            }
            println!(
                "{}: {:?}; передач {}; коллизий {}; потерь {}; отмен {}; задержка {} мс",
                protocol.label(),
                sim.messages[0].status,
                sim.stats.transmissions,
                sim.stats.collisions,
                sim.stats.lost,
                sim.stats.suppressed,
                sim.mean_latency()
                    .map(|x| x.to_string())
                    .unwrap_or_else(|| "—".into())
            );
        }
        return Ok(());
    }
    let showcase = args.as_slice() == ["--showcase"];
    if !args.is_empty() && !showcase {
        println!(
            "mesh-sim             — оконное приложение\nmesh-sim --showcase   — демонстрационная сцена\nmesh-sim --demo [JSON] — сравнение алгоритмов без окна"
        );
        return Ok(());
    }
    #[cfg(feature = "gui")]
    {
        let options = eframe::NativeOptions {
            viewport: eframe::egui::ViewportBuilder::default()
                .with_inner_size([1440., 960.])
                .with_min_inner_size([1120., 760.])
                .with_title("Mesh — симулятор радиосети"),
            ..Default::default()
        };
        eframe::run_native(
            "Mesh",
            options,
            Box::new(move |cc| {
                Ok(Box::new(if showcase {
                    mesh_sim::app::MeshApp::showcase(&cc.egui_ctx)
                } else {
                    mesh_sim::app::MeshApp::new(&cc.egui_ctx)
                }))
            }),
        )?;
    }
    #[cfg(not(feature = "gui"))]
    return Err("Для окна включите feature gui; для CLI используйте --demo".into());
    #[cfg(feature = "gui")]
    Ok(())
}
