//! Discrete-event radio model. Time is integer milliseconds and independent of the GUI.
use graph::Graph;
use rand::{Rng, SeedableRng, rngs::StdRng};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, VecDeque};

pub const MAX_NODES: usize = 60;
pub const MAX_MESSAGES: usize = 200;
pub const METERS_PER_UNIT: f64 = 10.0;
pub const MAX_TERRAIN: usize = 40;
pub const WORLD: [f32; 2] = [1000.0, 700.0];

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Node {
    pub name: String,
    pub pos: [f32; 2],
    pub enabled: bool,
    pub relay: bool,
    #[serde(default = "default_power")]
    pub tx_power_dbm: f64,
    #[serde(default = "default_height")]
    pub height_m: f64,
}
fn default_power() -> f64 {
    22.0
}
fn default_height() -> f64 {
    2.0
}
impl Node {
    pub fn new(name: String, pos: [f32; 2]) -> Self {
        Self {
            name,
            pos,
            enabled: true,
            relay: true,
            tx_power_dbm: default_power(),
            height_m: default_height(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TerrainKind {
    Forest,
    Mountains,
    Suburb,
    City,
    DenseCity,
}
impl TerrainKind {
    pub const ALL: [Self; 5] = [
        Self::Forest,
        Self::Mountains,
        Self::Suburb,
        Self::City,
        Self::DenseCity,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Forest => "Лес",
            Self::Mountains => "Горы",
            Self::Suburb => "Редкая застройка",
            Self::City => "Город",
            Self::DenseCity => "Плотная застройка",
        }
    }
    pub fn attenuation(self) -> f64 {
        match self {
            Self::Forest => 8.,
            Self::Mountains => 32.,
            Self::Suburb => 5.,
            Self::City => 14.,
            Self::DenseCity => 24.,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Terrain {
    pub kind: TerrainKind,
    pub min: [f32; 2],
    pub max: [f32; 2],
    pub attenuation_db_per_km: f64,
}
impl Terrain {
    pub fn new(kind: TerrainKind, a: [f32; 2], b: [f32; 2]) -> Self {
        Self {
            kind,
            min: [a[0].min(b[0]), a[1].min(b[1])],
            max: [a[0].max(b[0]), a[1].max(b[1])],
            attenuation_db_per_km: kind.attenuation(),
        }
    }
    /// Slab intersection: fraction of the finite segment lying inside the rectangle.
    pub fn path_length_m(&self, a: [f32; 2], b: [f32; 2]) -> f64 {
        let mut enter = 0.0_f64;
        let mut exit = 1.0_f64;
        for axis in 0..2 {
            let start = a[axis] as f64;
            let delta = (b[axis] - a[axis]) as f64;
            if delta.abs() < 1e-10 {
                if start < self.min[axis] as f64 || start > self.max[axis] as f64 {
                    return 0.;
                }
            } else {
                let t1 = (self.min[axis] as f64 - start) / delta;
                let t2 = (self.max[axis] as f64 - start) / delta;
                enter = enter.max(t1.min(t2));
                exit = exit.min(t1.max(t2));
                if enter >= exit {
                    return 0.;
                }
            }
        }
        (exit - enter).max(0.) * (b[0] - a[0]).hypot(b[1] - a[1]) as f64 * METERS_PER_UNIT
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Link {
    pub distance_m: f64,
    pub terrain_loss_db: f64,
    pub rssi_dbm: f64,
    pub snr_db: f64,
    pub probability: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Protocol {
    Managed,
    Flood,
    Dijkstra,
}
impl Protocol {
    pub const ALL: [Self; 3] = [Self::Managed, Self::Flood, Self::Dijkstra];
    pub fn label(self) -> &'static str {
        match self {
            Self::Managed => "Managed flooding",
            Self::Flood => "Обычный flooding",
            Self::Dijkstra => "Маршрут Дейкстры",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub loss: f64,
    pub airtime: u64,
    pub hop_limit: u8,
    pub collisions: bool,
    pub protocol: Protocol,
    pub seed: u64,
    pub carrier_sense: bool,
    pub frequency_mhz: f64,
    pub path_loss_exponent: f64,
    pub noise_floor_dbm: f64,
    pub snr_threshold_db: f64,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            loss: 0.,
            airtime: 550,
            hop_limit: 5,
            collisions: true,
            protocol: Protocol::Managed,
            seed: 0,
            carrier_sense: true,
            frequency_mhz: 868.,
            path_loss_exponent: 3.45,
            noise_floor_dbm: -117.,
            snr_threshold_db: -15.,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scenario {
    pub version: u32,
    pub nodes: Vec<Node>,
    pub settings: Settings,
    #[serde(default)]
    pub terrain: Vec<Terrain>,
}
impl Scenario {
    pub fn empty() -> Self {
        Self {
            version: 2,
            nodes: vec![],
            terrain: vec![],
            settings: Settings::default(),
        }
    }
    pub fn from_json(text: &str) -> Result<Self, String> {
        let mut value: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        // Explicit migration of files written by the first version. New files are always v2.
        if value.get("version").and_then(|v| v.as_u64()) == Some(1) {
            value["version"] = 2.into();
            if let Some(settings) = value.get_mut("settings").and_then(|v| v.as_object_mut()) {
                let range = settings
                    .remove("range")
                    .and_then(|v| v.as_f64())
                    .unwrap_or(235.);
                if !range.is_finite() || !(40.0..=600.0).contains(&range) {
                    return Err("Некорректная дальность в старом JSON".into());
                }
                settings.remove("edge_loss");
                let defaults = serde_json::to_value(Settings::default()).unwrap();
                for (key, v) in defaults.as_object().unwrap() {
                    settings.entry(key.clone()).or_insert_with(|| v.clone());
                }
                let exponent = (22. - 31.2 + 126.) / (10. * (range * METERS_PER_UNIT).log10());
                settings.insert("path_loss_exponent".into(), exponent.into());
            }
        }
        let scenario: Self = serde_json::from_value(value).map_err(|e| e.to_string())?;
        scenario.validate()?;
        Ok(scenario)
    }
    pub fn validate(&self) -> Result<(), String> {
        if self.version != 2 {
            return Err("Неизвестная версия сценария".into());
        }
        if self.nodes.len() > MAX_NODES || self.terrain.len() > MAX_TERRAIN {
            return Err("Максимум 60 узлов и 40 зон".into());
        }
        let valid_point = |p: [f32; 2]| {
            p.iter()
                .zip(WORLD)
                .all(|(&x, max)| x.is_finite() && (0.0..=max).contains(&x))
        };
        let mut names = BTreeSet::new();
        for n in &self.nodes {
            if n.name.trim().is_empty()
                || n.name.chars().count() > 24
                || n.name.chars().any(char::is_control)
                || !names.insert(&n.name)
            {
                return Err("Имена узлов: уникальные, 1–24 символа".into());
            }
            if !valid_point(n.pos) {
                return Err("Координаты вне поля 1000 × 700".into());
            }
            if !n.tx_power_dbm.is_finite()
                || !(-10.0..=30.0).contains(&n.tx_power_dbm)
                || !n.height_m.is_finite()
                || !(0.5..=100.0).contains(&n.height_m)
            {
                return Err("Мощность: −10…30 dBm; высота: 0.5…100 м".into());
            }
        }
        for zone in &self.terrain {
            if !valid_point(zone.min)
                || !valid_point(zone.max)
                || (0..2).any(|axis| zone.max[axis] <= zone.min[axis])
                || !zone.attenuation_db_per_km.is_finite()
                || !(0.0..=100.0).contains(&zone.attenuation_db_per_km)
            {
                return Err("Некорректные границы или затухание зоны".into());
            }
        }
        let s = &self.settings;
        if !s.loss.is_finite()
            || !(0.0..=1.0).contains(&s.loss)
            || !(50..=3000).contains(&s.airtime)
            || s.hop_limit > 7
            || !s.frequency_mhz.is_finite()
            || !(100.0..=2500.0).contains(&s.frequency_mhz)
            || !s.path_loss_exponent.is_finite()
            || !(2.0..=5.0).contains(&s.path_loss_exponent)
            || !s.noise_floor_dbm.is_finite()
            || !(-140.0..=-70.0).contains(&s.noise_floor_dbm)
            || !s.snr_threshold_db.is_finite()
            || !(-20.0..=0.0).contains(&s.snr_threshold_db)
        {
            return Err("Некорректные параметры радио".into());
        }
        Ok(())
    }
    pub fn preset(kind: usize) -> Self {
        let positions: Vec<[f32; 2]> = match kind {
            1 => (0..8).map(|i| [80.0 + i as f32 * 120.0, 350.0]).collect(),
            2 => vec![
                [100., 200.],
                [240., 180.],
                [170., 350.],
                [300., 370.],
                [700., 240.],
                [850., 200.],
                [760., 420.],
                [910., 400.],
            ],
            3 => (0..15)
                .map(|i| {
                    [
                        210.0 + (i % 5) as f32 * 140.0,
                        180.0 + (i / 5) as f32 * 160.0,
                    ]
                })
                .collect(),
            _ => vec![
                [80., 350.],
                [240., 220.],
                [240., 480.],
                [410., 150.],
                [410., 350.],
                [410., 550.],
                [590., 220.],
                [590., 480.],
                [760., 350.],
                [920., 350.],
            ],
        };
        let mut settings = Settings::default();
        if kind == 1 {
            settings.path_loss_exponent = 3.70;
            settings.hop_limit = 7;
        }
        Self {
            version: 2,
            nodes: positions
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
                .collect(),
            settings,
            terrain: vec![],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Pending,
    Delivered,
    Failed,
}
#[derive(Clone, Debug)]
pub struct Message {
    pub id: usize,
    pub source: usize,
    pub destination: usize,
    pub text: String,
    pub created: u64,
    pub delivered: Option<u64>,
    pub status: Status,
    pub reached: BTreeSet<usize>,
    pub parents: Vec<Option<usize>>,
    pub route: Vec<usize>,
    pub transmissions: usize,
    pub received_at: Vec<Option<u64>>,
    pub failure_reason: Option<String>,
    pub collision_count: usize,
    pub loss_count: usize,
    processed: BTreeSet<usize>,
}
impl Message {
    pub fn actual_path(&self) -> Vec<usize> {
        if self.status != Status::Delivered {
            return vec![];
        }
        let mut path = vec![self.destination];
        while *path.last().unwrap() != self.source {
            let Some(parent) = self.parents[*path.last().unwrap()] else {
                return vec![];
            };
            path.push(parent);
        }
        path.reverse();
        path
    }
}
#[derive(Clone, Debug)]
struct Pending {
    at: u64,
    message: usize,
    sender: usize,
    remaining: u8,
    route_index: usize,
}
#[derive(Clone, Debug)]
pub struct Reception {
    pub node: usize,
    pub collided: bool,
}
#[derive(Clone, Debug)]
pub struct Transmission {
    pub message: usize,
    pub sender: usize,
    pub start: u64,
    pub end: u64,
    pub receivers: Vec<Reception>,
    remaining: u8,
    route_index: usize,
}
#[derive(Default, Debug)]
pub struct Stats {
    pub transmissions: usize,
    pub received: usize,
    pub duplicates: usize,
    pub suppressed: usize,
    pub collisions: usize,
    pub lost: usize,
    pub airtime: u64,
    pub deferred: usize,
}
#[derive(Clone, Debug)]
pub struct LogEntry {
    pub time: u64,
    pub text: String,
    pub bad: bool,
}

pub struct Simulator {
    pub scenario: Scenario,
    pub graph: Graph,
    pub now: u64,
    pub active: Vec<Transmission>,
    pub messages: Vec<Message>,
    pub stats: Stats,
    pub log: VecDeque<LogEntry>,
    pending: Vec<Pending>,
    rng: StdRng,
}
impl Simulator {
    pub fn new(scenario: Scenario) -> Result<Self, String> {
        scenario.validate()?;
        let rng = StdRng::seed_from_u64(scenario.settings.seed);
        let mut sim = Self {
            scenario,
            graph: Graph::new(true),
            now: 0,
            active: vec![],
            messages: vec![],
            stats: Stats::default(),
            log: VecDeque::new(),
            pending: vec![],
            rng,
        };
        sim.rebuild_graph();
        Ok(sim)
    }
    /// Call after any topology or radio edit. In-flight packets belong to the previous experiment.
    pub fn reset(&mut self) {
        self.now = 0;
        self.active.clear();
        self.pending.clear();
        self.messages.clear();
        self.stats = Stats::default();
        self.log.clear();
        self.rng = StdRng::seed_from_u64(self.scenario.settings.seed);
        self.rebuild_graph();
    }
    pub fn link(&self, a: usize, b: usize) -> Link {
        let x = &self.scenario.nodes[a];
        let y = &self.scenario.nodes[b];
        let s = &self.scenario.settings;
        let distance_m =
            ((x.pos[0] - y.pos[0]).hypot(x.pos[1] - y.pos[1]) as f64 * METERS_PER_UNIT).max(1.);
        let height = (x.height_m * y.height_m).sqrt();
        let height_gain = (10. * (height / 2.).log10()).clamp(-6., 15.);
        let clutter_factor = (2. / height).sqrt().clamp(0.15, 2.0);
        let terrain_loss_db = self
            .scenario
            .terrain
            .iter()
            .map(|t| t.path_length_m(x.pos, y.pos) / 1000. * t.attenuation_db_per_km)
            .sum::<f64>()
            * clutter_factor;
        let reference_loss = 32.44 + 20. * s.frequency_mhz.log10() - 60.; // FSPL at 1 metre
        let path_loss = reference_loss + 10. * s.path_loss_exponent * distance_m.log10()
            - height_gain
            + terrain_loss_db;
        let rssi_dbm = x.tx_power_dbm - path_loss;
        let snr_db = rssi_dbm - s.noise_floor_dbm;
        let margin = snr_db - s.snr_threshold_db;
        let probability = if a == b || !x.enabled || !y.enabled {
            0.
        } else {
            (margin / 6.).clamp(0., 1.) * (1. - s.loss)
        };
        Link {
            distance_m,
            terrain_loss_db,
            rssi_dbm,
            snr_db,
            probability,
        }
    }
    pub fn probability(&self, a: usize, b: usize) -> f64 {
        self.link(a, b).probability
    }
    fn rebuild_graph(&mut self) {
        let mut graph = Graph::new(true);
        for node in &self.scenario.nodes {
            if node.enabled {
                graph.add_vertex(&node.name).unwrap();
            }
        }
        for a in 0..self.scenario.nodes.len() {
            for b in 0..self.scenario.nodes.len() {
                let p = self.probability(a, b);
                if p > 0. {
                    graph
                        .add_edge(
                            &self.scenario.nodes[a].name,
                            &self.scenario.nodes[b].name,
                            Some(self.scenario.settings.airtime as f64 / p),
                            None,
                        )
                        .unwrap();
                }
            }
        }
        self.graph = graph;
    }
    pub fn route(&self, source: usize, destination: usize) -> Vec<usize> {
        if source >= self.scenario.nodes.len() || destination >= self.scenario.nodes.len() {
            return vec![];
        }
        // Endpoints may be client-only. Other client-only nodes cannot be used as relays.
        let mut graph = self.graph.clone();
        for (i, n) in self.scenario.nodes.iter().enumerate() {
            if i != source && i != destination && !n.relay && graph.has_vertex(&n.name) {
                graph.remove_vertex(&n.name).unwrap();
            }
        }
        let source_name = &self.scenario.nodes[source].name;
        let destination_name = &self.scenario.nodes[destination].name;
        match graph.dijkstra(source_name, destination_name) {
            Ok(Some((path, _))) => path
                .iter()
                .map(|name| {
                    self.scenario
                        .nodes
                        .iter()
                        .position(|n| n.name == *name)
                        .unwrap()
                })
                .collect(),
            _ => vec![],
        }
    }
    pub fn send(
        &mut self,
        source: usize,
        destination: usize,
        text: String,
    ) -> Result<usize, String> {
        let nodes = &self.scenario.nodes;
        if source >= nodes.len()
            || destination >= nodes.len()
            || source == destination
            || !nodes[source].enabled
            || !nodes[destination].enabled
        {
            return Err("Выберите два разных включённых узла".into());
        }
        if text.trim().is_empty() || text.len() > 220 {
            return Err("Текст: от 1 до 220 байт UTF-8".into());
        }
        if self.messages.len() >= MAX_MESSAGES {
            return Err("Достигнут лимит 200 сообщений. Сбросьте эксперимент".into());
        }
        let id = self.messages.len();
        let route = self.route(source, destination);
        self.messages.push(Message {
            id,
            source,
            destination,
            text,
            created: self.now,
            delivered: None,
            status: Status::Pending,
            reached: BTreeSet::from([source]),
            parents: vec![None; nodes.len()],
            route,
            transmissions: 0,
            received_at: (0..nodes.len())
                .map(|i| (i == source).then_some(self.now))
                .collect(),
            failure_reason: None,
            collision_count: 0,
            loss_count: 0,
            processed: BTreeSet::from([source]),
        });
        self.record(
            format!(
                "#{id}  {} → {}: сообщение создано",
                self.name(source),
                self.name(destination)
            ),
            false,
        );
        if self.scenario.settings.protocol == Protocol::Dijkstra
            && self.messages[id].route.is_empty()
        {
            self.messages[id].status = Status::Failed;
            self.messages[id].failure_reason =
                Some("Нет направленного маршрута через включённые ретрансляторы".into());
            self.record(format!("#{id}  нет маршрута через ретрансляторы"), true);
        } else {
            self.pending.push(Pending {
                at: self.now,
                message: id,
                sender: source,
                remaining: self.scenario.settings.hop_limit,
                route_index: 0,
            });
        }
        Ok(id)
    }
    pub fn name(&self, i: usize) -> &str {
        &self.scenario.nodes[i].name
    }
    fn record(&mut self, text: String, bad: bool) {
        if self.log.len() >= 300 {
            self.log.pop_front();
        }
        self.log.push_back(LogEntry {
            time: self.now,
            text,
            bad,
        });
    }
    pub fn is_idle(&self) -> bool {
        self.pending.is_empty() && self.active.is_empty()
    }
    pub fn next_event_time(&self) -> Option<u64> {
        self.pending
            .iter()
            .map(|p| p.at)
            .chain(self.active.iter().map(|t| t.end))
            .min()
    }
    pub fn step(&mut self) {
        if let Some(time) = self.next_event_time() {
            self.advance_to(time);
        }
    }
    pub fn advance(&mut self, ms: u64) {
        self.advance_to(self.now.saturating_add(ms));
    }
    fn advance_to(&mut self, target: u64) {
        while let Some(time) = self.next_event_time().filter(|t| *t <= target) {
            self.now = time;
            // End events precede start events: [start,end) intervals do not overlap at endpoints.
            while let Some(index) = self.active.iter().position(|t| t.end == time) {
                let tx = self.active.remove(index);
                self.finish(tx);
            }
            while let Some(index) = self.pending.iter().position(|p| p.at == time) {
                let pending = self.pending.remove(index);
                self.start(pending);
            }
            self.settle();
        }
        self.now = target;
    }
    fn start(&mut self, mut p: Pending) {
        // One radio cannot send two frames at once, even when collision simulation is disabled.
        if let Some(end) = self
            .active
            .iter()
            .filter(|t| t.sender == p.sender)
            .map(|t| t.end)
            .max()
        {
            p.at = end + 1;
            self.pending.push(p);
            return;
        }
        if self.scenario.settings.collisions && self.scenario.settings.carrier_sense {
            let busy_until = self
                .active
                .iter()
                .filter(|t| self.probability(t.sender, p.sender) > 0.)
                .map(|t| t.end)
                .max();
            if let Some(end) = busy_until {
                p.at = end + self.rng.gen_range(100..450);
                self.stats.deferred += 1;
                self.record(
                    format!(
                        "#{}  {}: канал занят, передача отложена",
                        p.message,
                        self.name(p.sender)
                    ),
                    false,
                );
                self.pending.push(p);
                return;
            }
        }
        let receivers = self
            .graph
            .neighbors(self.name(p.sender))
            .unwrap()
            .into_iter()
            .map(|name| {
                self.scenario
                    .nodes
                    .iter()
                    .position(|node| node.name == name)
                    .unwrap()
            })
            .map(|node| Reception {
                node,
                collided: false,
            })
            .collect();
        let airtime = self.scenario.settings.airtime;
        self.active.push(Transmission {
            message: p.message,
            sender: p.sender,
            start: self.now,
            end: self.now + airtime,
            receivers,
            remaining: p.remaining,
            route_index: p.route_index,
        });
        if self.scenario.settings.collisions {
            // Re-evaluate the sum of all currently overlapping interferers at each receiver.
            let mut damaged = vec![];
            for (i, desired) in self.active.iter().enumerate() {
                for (j, receiver) in desired.receivers.iter().enumerate() {
                    let mut interference = 0.0;
                    let mut half_duplex = false;
                    for (k, other) in self.active.iter().enumerate() {
                        if i == k {
                            continue;
                        }
                        if other.sender == receiver.node {
                            half_duplex = true;
                            break;
                        }
                        interference +=
                            10.0_f64.powf(self.link(other.sender, receiver.node).rssi_dbm / 10.);
                    }
                    let desired_dbm = self.link(desired.sender, receiver.node).rssi_dbm;
                    if half_duplex
                        || (interference > 0. && desired_dbm - 10. * interference.log10() < 6.)
                    {
                        damaged.push((i, j));
                    }
                }
            }
            for (i, j) in damaged {
                self.active[i].receivers[j].collided = true;
            }
        }
        self.stats.transmissions += 1;
        self.stats.airtime += airtime;
        self.messages[p.message].transmissions += 1;
        self.record(
            format!(
                "#{}  {}: передача, hop limit {}",
                p.message,
                self.name(p.sender),
                p.remaining
            ),
            false,
        );
    }
    fn finish(&mut self, tx: Transmission) {
        let id = tx.message;
        for receiver in &tx.receivers {
            let node = receiver.node;
            if receiver.collided {
                self.stats.collisions += 1;
                self.messages[id].collision_count += 1;
                self.record(
                    format!(
                        "#{id}  {} → {}: коллизия",
                        self.name(tx.sender),
                        self.name(node)
                    ),
                    true,
                );
                continue;
            }
            if self.rng.r#gen::<f64>() >= self.probability(tx.sender, node) {
                self.stats.lost += 1;
                self.messages[id].loss_count += 1;
                self.record(
                    format!(
                        "#{id}  {} → {}: потеря",
                        self.name(tx.sender),
                        self.name(node)
                    ),
                    true,
                );
                continue;
            }
            self.stats.received += 1;
            // Count every successful physical reception, including overheard routed frames.
            let first = self.messages[id].reached.insert(node);
            if first {
                self.messages[id].parents[node] = Some(tx.sender);
                self.messages[id].received_at[node] = Some(self.now);
                self.record(
                    format!(
                        "#{id}  {} -> {}: принято, RSSI {:.1} dBm, SNR {:.1} dB",
                        self.name(tx.sender),
                        self.name(node),
                        self.link(tx.sender, node).rssi_dbm,
                        self.link(tx.sender, node).snr_db
                    ),
                    false,
                );
            } else {
                self.stats.duplicates += 1;
            }
            if node == self.messages[id].destination {
                if self.messages[id].delivered.is_none() {
                    self.messages[id].delivered = Some(self.now);
                    self.messages[id].status = Status::Delivered;
                    self.messages[id].failure_reason = None;
                    self.record(
                        format!(
                            "#{id}  АДРЕСАТ ПРИНЯЛ за {} мс",
                            self.now - self.messages[id].created
                        ),
                        false,
                    );
                }
                continue;
            }
            // Only the chosen next hop forwards a routed frame. Overhearing never consumes that right.
            if self.scenario.settings.protocol == Protocol::Dijkstra
                && self.messages[id].route.get(tx.route_index + 1) != Some(&node)
            {
                continue;
            }
            if !self.messages[id].processed.insert(node) {
                // Conservative suppression: preserve a relay with any unique or stronger outgoing link.
                // This educational policy assumes knowledge of neighbours' coverage, not delivery state.
                let covers_neighbours = (0..self.scenario.nodes.len()).all(|other| {
                    let ours = self.probability(node, other);
                    other == tx.sender
                        || ours == 0.
                        || self.probability(tx.sender, other) >= ours - 0.01
                });
                if self.scenario.settings.protocol == Protocol::Managed && covers_neighbours {
                    let before = self.pending.len();
                    self.pending
                        .retain(|p| !(p.message == id && p.sender == node));
                    let removed = before - self.pending.len();
                    self.stats.suppressed += removed;
                    if removed > 0 {
                        self.record(
                            format!(
                                "#{id}  {}: повтор отменён, соседняя передача покрывает его связи",
                                self.name(node)
                            ),
                            false,
                        );
                    }
                }
                continue;
            }
            if tx.remaining == 0 || !self.scenario.nodes[node].relay {
                self.record(
                    format!(
                        "#{id}  {}: ретрансляции нет ({})",
                        self.name(node),
                        if tx.remaining == 0 {
                            "hop limit = 0"
                        } else {
                            "узел-клиент"
                        }
                    ),
                    false,
                );
                continue;
            }
            // Weaker successful receptions have priority; contention is still random.
            let margin =
                self.link(tx.sender, node).snr_db - self.scenario.settings.snr_threshold_db;
            let delay = if self.scenario.settings.protocol == Protocol::Managed {
                120 + (margin.clamp(0., 30.) * 50.) as u64 + self.rng.gen_range(0..450)
            } else {
                self.rng.gen_range(150..1800)
            };
            self.pending.push(Pending {
                at: self.now + delay,
                message: id,
                sender: node,
                remaining: tx.remaining - 1,
                route_index: tx.route_index + 1,
            });
        }
    }
    fn settle(&mut self) {
        let mut failed = vec![];
        for message in &mut self.messages {
            if message.status == Status::Pending
                && !self.pending.iter().any(|p| p.message == message.id)
                && !self.active.iter().any(|t| t.message == message.id)
            {
                message.status = Status::Failed;
                let too_many_hops = if self.scenario.settings.protocol == Protocol::Dijkstra {
                    message.route.len() > self.scenario.settings.hop_limit as usize + 2
                } else {
                    self.graph
                        .shortest_path_length(
                            &self.scenario.nodes[message.source].name,
                            &self.scenario.nodes[message.destination].name,
                        )
                        .ok()
                        .flatten()
                        .is_some_and(|h| h > self.scenario.settings.hop_limit as usize + 1)
                };
                message.failure_reason = Some(if message.route.is_empty() {
                    "Нет маршрута: сигнал, отключённые узлы или роли".into()
                } else if too_many_hops {
                    "Недостаточный hop limit".into()
                } else if message.collision_count > 0 {
                    format!(
                        "Адресат не принял пакет; коллизий при приёме: {}",
                        message.collision_count
                    )
                } else if message.loss_count > 0 {
                    "Потеря на радиолинии".into()
                } else {
                    "Ретрансляция остановилась до адресата".into()
                });
                failed.push(message.id);
            }
        }
        for id in failed {
            self.record(
                format!(
                    "#{id}  {}",
                    self.messages[id].failure_reason.as_deref().unwrap()
                ),
                true,
            );
        }
    }
    pub fn delivered(&self) -> usize {
        self.messages
            .iter()
            .filter(|m| m.status == Status::Delivered)
            .count()
    }
    pub fn mean_latency(&self) -> Option<f64> {
        let times: Vec<_> = self
            .messages
            .iter()
            .filter_map(|m| m.delivered.map(|t| (t - m.created) as f64))
            .collect();
        (!times.is_empty()).then(|| times.iter().sum::<f64>() / times.len() as f64)
    }
}
