//! Run from mesh-sim/: cargo run --example export_scenarios --no-default-features
use mesh_sim::model::*;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    std::fs::create_dir_all("scenarios")?;
    for (i, name) in ["branches", "chain", "islands", "dense"].iter().enumerate() {
        let mut s = Scenario::preset(i);
        if i == 1 {
            s.settings.loss = 0.;
        }
        save(name, &s)?;
    }
    let mut suppression = Scenario::preset(0);
    suppression.nodes = [[100., 350.], [120., 350.], [300., 350.], [500., 350.]]
        .into_iter()
        .enumerate()
        .map(|(i, pos)| Node {
            name: format!("N{:02}", i + 1),
            pos,
            enabled: true,
            relay: true,
            tx_power_dbm: 22.,
            height_m: 2.,
        })
        .collect();
    suppression.settings = Settings {
        path_loss_exponent: 3.50,
        loss: 0.,
        carrier_sense: false,
        collisions: false,
        seed: 42,
        ..Settings::default()
    };
    save("suppression", &suppression)?;
    let mut hidden = suppression;
    hidden.nodes.remove(3);
    hidden.nodes[0].pos = [100., 350.];
    hidden.nodes[1].pos = [300., 350.];
    hidden.nodes[2].pos = [200., 350.];
    hidden.settings.path_loss_exponent = 3.85;
    hidden.settings.collisions = true;
    hidden.settings.carrier_sense = true;
    save("hidden-terminals", &hidden)?;
    let mut terrain = Scenario::preset(0);
    terrain.terrain = vec![
        Terrain::new(TerrainKind::Forest, [300., 60.], [535., 260.]),
        Terrain::new(TerrainKind::City, [620., 420.], [885., 615.]),
    ];
    terrain.nodes[6].height_m = 12.;
    save("terrain", &terrain)?;
    save("empty", &Scenario::empty())?;
    Ok(())
}
fn save(name: &str, s: &Scenario) -> Result<(), Box<dyn std::error::Error>> {
    s.validate()?;
    std::fs::write(
        format!("scenarios/{name}.json"),
        serde_json::to_string_pretty(s)?,
    )?;
    Ok(())
}
