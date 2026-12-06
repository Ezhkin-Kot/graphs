use mesh_sim::model::*;

fn network(positions: &[[f32; 2]], protocol: Protocol) -> Scenario {
    Scenario {
        version: 2,
        terrain: vec![],
        nodes: positions
            .iter()
            .enumerate()
            .map(|(i, &pos)| Node {
                name: format!("N{i}"),
                pos,
                enabled: true,
                relay: true,
                tx_power_dbm: 22.,
                height_m: 2.,
            })
            .collect(),
        settings: Settings {
            path_loss_exponent: 3.85,
            loss: 0.,
            carrier_sense: false,
            airtime: 500,
            hop_limit: 5,
            collisions: false,
            protocol,
            seed: 42,
            ..Settings::default()
        },
    }
}
fn run(mut sim: Simulator) -> Simulator {
    let mut steps = 0;
    while !sim.is_idle() {
        sim.step();
        steps += 1;
        assert!(steps < 10000, "event queue did not terminate");
    }
    sim
}
fn chain(mode: Protocol, limit: u8, destination: usize) -> Simulator {
    let mut s = network(
        &[[100., 350.], [200., 350.], [300., 350.], [400., 350.]],
        mode,
    );
    s.settings.hop_limit = limit;
    let mut sim = Simulator::new(s).unwrap();
    sim.send(0, destination, "TTL".into()).unwrap();
    run(sim)
}
#[test]
fn hop_limit_counts_relays_not_source_transmission() {
    for mode in Protocol::ALL {
        assert_eq!(chain(mode, 0, 1).messages[0].status, Status::Delivered);
        assert_eq!(chain(mode, 0, 2).messages[0].status, Status::Failed);
        assert_eq!(chain(mode, 1, 2).messages[0].status, Status::Delivered);
        assert_eq!(chain(mode, 1, 3).messages[0].status, Status::Failed);
        let sim = chain(mode, 2, 3);
        assert_eq!(sim.messages[0].status, Status::Delivered);
        assert_eq!(sim.messages[0].actual_path(), vec![0, 1, 2, 3]);
        assert_eq!(sim.stats.transmissions, 3);
    }
}
#[test]
fn duplicate_cancels_pending_managed_relay() {
    let mut s = network(
        &[[100., 350.], [120., 350.], [300., 350.], [500., 350.]],
        Protocol::Managed,
    );
    s.settings.path_loss_exponent = 3.50;
    let mut sim = Simulator::new(s.clone()).unwrap();
    sim.send(0, 3, "test".into()).unwrap();
    let managed = run(sim);
    s.settings.protocol = Protocol::Flood;
    let mut sim = Simulator::new(s).unwrap();
    sim.send(0, 3, "test".into()).unwrap();
    let flood = run(sim);
    assert_eq!(managed.delivered(), 1);
    assert_eq!(flood.delivered(), 1);
    assert!(managed.stats.suppressed > 0);
    assert!(managed.stats.transmissions < flood.stats.transmissions);
    assert!(flood.stats.transmissions <= flood.scenario.nodes.len());
}
#[test]
fn hidden_terminal_collision_loses_both_frames() {
    let mut s = network(&[[100., 350.], [300., 350.], [200., 350.]], Protocol::Flood);
    s.settings.collisions = true;
    s.settings.carrier_sense = true;
    let mut sim = Simulator::new(s).unwrap();
    assert!(!sim.graph.has_edge("N0", "N1"));
    sim.send(0, 2, "A".into()).unwrap();
    sim.send(1, 2, "B".into()).unwrap();
    let sim = run(sim);
    assert_eq!(sim.delivered(), 0);
    assert_eq!(sim.stats.collisions, 2);
    assert!(sim.messages.iter().all(|m| m.status == Status::Failed));
}
#[test]
fn half_duplex_and_partial_overlap_are_collisions() {
    let mut s = network(&[[100., 350.], [200., 350.]], Protocol::Flood);
    s.settings.collisions = true;
    let mut sim = Simulator::new(s).unwrap();
    sim.send(0, 1, "A".into()).unwrap();
    sim.advance(100);
    sim.send(1, 0, "B".into()).unwrap();
    let sim = run(sim);
    assert_eq!(sim.delivered(), 0);
    assert_eq!(sim.stats.collisions, 2);
}
#[test]
fn adjacent_time_intervals_do_not_collide() {
    let mut s = network(&[[100., 350.], [200., 350.]], Protocol::Flood);
    s.settings.collisions = true;
    let mut sim = Simulator::new(s).unwrap();
    sim.send(0, 1, "A".into()).unwrap();
    sim.advance(500);
    sim.send(1, 0, "B".into()).unwrap();
    let sim = run(sim);
    assert_eq!(sim.delivered(), 2);
    assert_eq!(sim.stats.collisions, 0);
}
#[test]
fn isolated_destination_and_disabled_relay_terminate() {
    for mode in Protocol::ALL {
        let mut s = network(&[[100., 350.], [200., 350.], [300., 350.]], mode);
        s.nodes[1].relay = false;
        let mut sim = Simulator::new(s.clone()).unwrap();
        assert!(sim.route(0, 2).is_empty());
        sim.send(0, 2, "No relay".into()).unwrap();
        assert_eq!(run(sim).messages[0].status, Status::Failed);
        s.nodes[1].enabled = false;
        let mut sim = Simulator::new(s).unwrap();
        assert_eq!(sim.graph.strongly_connected_components().len(), 2);
        assert!(sim.send(0, 1, "Offline".into()).is_err());
        sim.send(0, 2, "Island".into()).unwrap();
        assert_eq!(run(sim).messages[0].status, Status::Failed);
    }
}
#[test]
fn dijkstra_uses_link_reliability_instead_of_hop_count() {
    let mut s = network(
        &[[100., 350.], [200., 350.], [300., 350.]],
        Protocol::Dijkstra,
    );
    s.settings.path_loss_exponent = 3.66;
    let sim = Simulator::new(s).unwrap();
    assert_eq!(sim.graph.shortest_path_length("N0", "N2").unwrap(), Some(1));
    assert_eq!(sim.route(0, 2), vec![0, 1, 2]);
}
#[test]
fn event_results_do_not_depend_on_animation_frame_size_and_reset_replays_seed() {
    let s = Scenario::preset(0);
    let mut a = Simulator::new(s.clone()).unwrap();
    let mut b = Simulator::new(s).unwrap();
    for sim in [&mut a, &mut b] {
        sim.send(0, 9, "Replay".into()).unwrap();
    }
    a = run(a);
    while !b.is_idle() {
        b.advance(17);
    }
    let trace = |s: &Simulator| {
        s.log
            .iter()
            .map(|l| (l.time, l.text.clone(), l.bad))
            .collect::<Vec<_>>()
    };
    assert_eq!(trace(&a), trace(&b));
    b.reset();
    b.send(0, 9, "Replay".into()).unwrap();
    b = run(b);
    assert_eq!(trace(&a), trace(&b));
}
#[test]
fn all_loss_and_duplicate_suppression_bound_cycles() {
    let mut s = network(&[[100., 300.], [150., 300.], [125., 350.]], Protocol::Flood);
    s.settings.hop_limit = 7;
    let mut sim = Simulator::new(s.clone()).unwrap();
    sim.send(0, 2, "Cycle".into()).unwrap();
    let sim = run(sim);
    assert_eq!(sim.stats.transmissions, 2);
    assert!(sim.stats.duplicates > 0);
    s.settings.loss = 1.;
    let mut sim = Simulator::new(s).unwrap();
    sim.send(0, 2, "Lost".into()).unwrap();
    let sim = run(sim);
    assert_eq!(sim.messages[0].status, Status::Failed);
    assert_eq!(sim.stats.transmissions, 1);
}
#[test]
fn scenario_round_trip_and_validation() {
    let mut s = Scenario::preset(0);
    let json = serde_json::to_string(&s).unwrap();
    let restored: Scenario = serde_json::from_str(&json).unwrap();
    restored.validate().unwrap();
    assert_eq!(restored.nodes.len(), 10);
    s.nodes[1].name = s.nodes[0].name.clone();
    assert!(s.validate().is_err());
    s = Scenario::preset(0);
    s.settings.path_loss_exponent = f64::NAN;
    assert!(s.validate().is_err());
    s = Scenario::preset(0);
    s.nodes[0].pos[0] = -1.;
    assert!(s.validate().is_err());
    s = Scenario::preset(0);
    s.settings.hop_limit = 8;
    assert!(s.validate().is_err());
    s = Scenario::preset(0);
    s.version = 3;
    assert!(s.validate().is_err());
    assert!(serde_json::from_str::<Scenario>("{}").is_err());
}
#[test]
fn same_radio_serializes_multiple_origin_packets() {
    let mut s = network(&[[100., 350.], [200., 350.]], Protocol::Flood);
    s.settings.collisions = true;
    let mut sim = Simulator::new(s).unwrap();
    for _ in 0..5 {
        sim.send(0, 1, "Queue".into()).unwrap();
    }
    let sim = run(sim);
    assert_eq!(sim.delivered(), 5);
    assert_eq!(sim.stats.collisions, 0);
}

#[test]
fn rectangle_intersections_measure_only_the_part_inside() {
    let t = Terrain::new(TerrainKind::Forest, [100., 100.], [200., 200.]);
    let length = |a, b| t.path_length_m(a, b);
    assert!((length([0., 150.], [300., 150.]) - 1000.).abs() < 1e-6);
    assert!((length([300., 150.], [0., 150.]) - 1000.).abs() < 1e-6);
    assert!((length([150., 150.], [300., 150.]) - 500.).abs() < 1e-6);
    assert!((length([120., 150.], [180., 150.]) - 600.).abs() < 1e-6);
    assert!((length([0., 0.], [300., 300.]) - 1000. * 2.0_f64.sqrt()).abs() < 1e-3);
    assert_eq!(length([0., 250.], [300., 250.]), 0.);
    assert_eq!(length([0., 200.], [100., 100.]), 0.); // touches only one corner
    assert_eq!(length([150., 150.], [150., 150.]), 0.);
}

#[test]
fn terrain_attenuation_scales_with_intersection_length_and_stacks() {
    let mut s = network(&[[100., 350.], [300., 350.]], Protocol::Flood);
    s.settings.path_loss_exponent = 3.5;
    let open = Simulator::new(s.clone()).unwrap().link(0, 1);
    assert!(open.probability > 0.99);
    let mut zone = Terrain::new(TerrainKind::Forest, [150., 300.], [250., 400.]);
    zone.attenuation_db_per_km = 20.;
    s.terrain.push(zone.clone());
    let wooded = Simulator::new(s.clone()).unwrap().link(0, 1);
    assert!((wooded.terrain_loss_db - 20.).abs() < 1e-6);
    assert!((open.rssi_dbm - wooded.rssi_dbm - 20.).abs() < 1e-6);
    assert_eq!(wooded.probability, 0.);
    s.terrain[0].max[0] = 200.;
    assert!(
        (Simulator::new(s.clone())
            .unwrap()
            .link(0, 1)
            .terrain_loss_db
            - 10.)
            .abs()
            < 1e-6
    );
    s.terrain.push(zone);
    assert!((Simulator::new(s).unwrap().link(0, 1).terrain_loss_db - 30.).abs() < 1e-6);
}

#[test]
fn power_height_and_noise_change_link_budget_and_direction() {
    let mut s = network(&[[100., 350.], [200., 350.]], Protocol::Flood);
    s.settings.path_loss_exponent = 3.45;
    s.nodes[1].tx_power_dbm = 0.;
    let initial = Simulator::new(s.clone()).unwrap();
    assert!(initial.graph.is_directed());
    assert!(initial.graph.has_edge("N0", "N1"));
    assert!(!initial.graph.has_edge("N1", "N0"));
    let baseline = initial.link(0, 1);
    s.nodes[0].tx_power_dbm += 3.;
    let powered = Simulator::new(s.clone()).unwrap().link(0, 1);
    assert!((powered.rssi_dbm - baseline.rssi_dbm - 3.).abs() < 1e-6);
    s.nodes[0].height_m = 20.;
    let high = Simulator::new(s.clone()).unwrap().link(0, 1);
    assert!(high.rssi_dbm > powered.rssi_dbm);
    s.settings.noise_floor_dbm += 5.;
    let noisy = Simulator::new(s).unwrap().link(0, 1);
    assert!((noisy.rssi_dbm - high.rssi_dbm).abs() < 1e-6);
    assert!((high.snr_db - noisy.snr_db - 5.).abs() < 1e-6);
}

#[test]
fn carrier_sense_defers_audible_senders_and_preserves_delivery() {
    let mut s = network(&[[100., 350.], [200., 350.], [150., 350.]], Protocol::Flood);
    s.settings.collisions = true;
    s.settings.carrier_sense = true;
    let mut sim = Simulator::new(s).unwrap();
    sim.send(0, 2, "A".into()).unwrap();
    sim.send(1, 2, "B".into()).unwrap();
    let sim = run(sim);
    assert_eq!(sim.delivered(), 2);
    assert_eq!(sim.stats.collisions, 0);
    assert!(sim.stats.deferred > 0);
}

#[test]
fn strong_signal_can_survive_a_weaker_overlapping_frame() {
    let mut s = network(&[[100., 350.], [300., 350.], [200., 350.]], Protocol::Flood);
    s.settings.path_loss_exponent = 3.5;
    s.settings.collisions = true;
    s.settings.hop_limit = 0;
    s.nodes[1].tx_power_dbm = 10.;
    let mut sim = Simulator::new(s).unwrap();
    sim.send(0, 2, "Strong".into()).unwrap();
    sim.send(1, 2, "Weak".into()).unwrap();
    let sim = run(sim);
    assert_eq!(sim.messages[0].status, Status::Delivered);
    assert_eq!(sim.messages[1].status, Status::Failed);
}

#[test]
fn summed_interference_can_destroy_a_frame_that_beats_each_interferer() {
    let mut s = network(
        &[[100., 350.], [300., 350.], [200., 250.], [200., 350.]],
        Protocol::Flood,
    );
    s.settings.path_loss_exponent = 3.5;
    s.settings.collisions = true;
    s.settings.hop_limit = 0;
    s.nodes[1].tx_power_dbm = 15.;
    s.nodes[2].tx_power_dbm = 15.;
    let mut sim = Simulator::new(s).unwrap();
    for i in 0..3 {
        sim.send(i, 3, "Collision".into()).unwrap();
    }
    let sim = run(sim);
    assert_eq!(sim.delivered(), 0);
}

#[test]
fn overheard_routed_frame_counts_as_reception_and_delivers_to_its_addressee() {
    let s = network(
        &[[100., 350.], [130., 350.], [160., 350.]],
        Protocol::Dijkstra,
    );
    let mut sim = Simulator::new(s).unwrap();
    sim.send(0, 2, "Direct overhearing".into()).unwrap();
    // Force a longer planned route to isolate the physical/app delivery invariant.
    sim.messages[0].route = vec![0, 1, 2];
    sim.advance(500);
    assert_eq!(sim.messages[0].received_at[2], Some(500));
    assert_eq!(sim.messages[0].status, Status::Delivered);
    let sim = run(sim);
    assert_eq!(sim.messages[0].delivered, Some(500));
}

#[test]
fn actual_receptions_and_final_status_agree_on_branch_network() {
    for protocol in Protocol::ALL {
        let mut s = Scenario::preset(0);
        s.settings.protocol = protocol;
        let mut sim = Simulator::new(s).unwrap();
        sim.send(0, 9, "Branch regression".into()).unwrap();
        let sim = run(sim);
        let message = &sim.messages[0];
        assert_eq!(
            message.status,
            Status::Delivered,
            "{protocol:?}: {:?}",
            message.failure_reason
        );
        assert!(message.received_at[9].is_some());
        assert!(message.failure_reason.is_none());
        assert_eq!(
            message.reached.len(),
            message.received_at.iter().filter(|t| t.is_some()).count()
        );
    }
}

#[test]
fn empty_topology_and_terrain_survive_json_and_old_scenarios_migrate() {
    let empty = Scenario::empty();
    empty.validate().unwrap();
    let text = serde_json::to_string(&empty).unwrap();
    let restored = Scenario::from_json(&text).unwrap();
    assert!(restored.nodes.is_empty());
    assert!(Simulator::new(restored).unwrap().is_idle());
    let old = r#"{"version":1,"nodes":[{"name":"A","pos":[100,200],"enabled":true,"relay":true},{"name":"B","pos":[200,200],"enabled":true,"relay":true}],"settings":{"range":235,"loss":0.02,"edge_loss":0.12,"airtime":550,"hop_limit":5,"collisions":true,"protocol":"Managed","seed":0}}"#;
    let migrated = Scenario::from_json(old).unwrap();
    assert_eq!(migrated.version, 2);
    assert_eq!(migrated.nodes[0].tx_power_dbm, 22.);
    assert_eq!(migrated.nodes[0].height_m, 2.);
    let mut s = migrated;
    s.terrain
        .push(Terrain::new(TerrainKind::City, [120., 100.], [170., 300.]));
    let json = serde_json::to_string(&s).unwrap();
    let restored = Scenario::from_json(&json).unwrap();
    assert_eq!(
        restored.terrain[0].attenuation_db_per_km,
        TerrainKind::City.attenuation()
    );
    let mut invalid = s.clone();
    invalid.terrain[0].max = invalid.terrain[0].min;
    assert!(invalid.validate().is_err());
    invalid = s.clone();
    invalid.nodes[0].height_m = 0.;
    assert!(invalid.validate().is_err());
    invalid = s;
    invalid.nodes[0].tx_power_dbm = f64::NAN;
    assert!(invalid.validate().is_err());
}
