use crate::model::*;
use eframe::egui::{
    self, Align2, Color32, FontId, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Vec2,
};
use std::time::Duration;

const INK: Color32 = Color32::from_rgb(39, 49, 61);
const MUTED: Color32 = Color32::from_rgb(112, 122, 132);
const BLUE: Color32 = Color32::from_rgb(57, 98, 187);
const GREEN: Color32 = Color32::from_rgb(43, 127, 95);
const RED: Color32 = Color32::from_rgb(184, 70, 65);
const AMBER: Color32 = Color32::from_rgb(177, 123, 38);
const BORDER: Color32 = Color32::from_rgb(222, 227, 231);
const PAPER: Color32 = Color32::from_rgb(250, 251, 249);

#[derive(Clone, Copy, PartialEq, Debug)]
enum Tool {
    Select,
    Node,
    Zone,
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Selection {
    Node(usize),
    Zone(usize),
    Link(usize, usize),
}
#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Send,
    Objects,
    Radio,
}
#[derive(Clone, Copy, PartialEq)]
enum FileAction {
    Open,
    Save,
}

pub struct MeshApp {
    sim: Simulator,
    running: bool,
    speed: f32,
    fractional_ms: f64,
    source: usize,
    destination: usize,
    selected: Option<Selection>,
    selected_message: Option<usize>,
    text: String,
    path: String,
    notice: String,
    file_action: Option<FileAction>,
    show_route: bool,
    show_links: bool,
    show_log: bool,
    tool: Tool,
    terrain_kind: TerrainKind,
    tab: Tab,
    drag_start: Option<[f32; 2]>,
    drag_original: Option<[f32; 2]>,
}
impl MeshApp {
    pub fn new(ctx: &egui::Context) -> Self {
        let mut style = (*ctx.style()).clone();
        style.visuals = egui::Visuals::light();
        style.visuals.panel_fill = Color32::WHITE;
        style.visuals.window_fill = Color32::WHITE;
        style.visuals.override_text_color = Some(INK);
        style.visuals.faint_bg_color = Color32::from_rgb(244, 246, 248);
        style.visuals.extreme_bg_color = Color32::from_rgb(248, 249, 250);
        style.visuals.selection.bg_fill = Color32::from_rgb(226, 234, 251);
        style.visuals.selection.stroke = Stroke::new(1.0_f32, BLUE);
        style.visuals.widgets.inactive.bg_fill = Color32::from_rgb(244, 246, 248);
        style.visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(244, 246, 248);
        style.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER);
        style.spacing.item_spacing = Vec2::new(8., 8.);
        style.spacing.button_padding = Vec2::new(10., 6.);
        style
            .text_styles
            .insert(egui::TextStyle::Body, FontId::proportional(14.));
        style
            .text_styles
            .insert(egui::TextStyle::Button, FontId::proportional(14.));
        style
            .text_styles
            .insert(egui::TextStyle::Small, FontId::proportional(12.));
        style
            .text_styles
            .insert(egui::TextStyle::Heading, FontId::proportional(19.));
        ctx.set_style(style);
        Self {
            sim: Simulator::new(Scenario::preset(0)).unwrap(),
            running: true,
            speed: 1.,
            fractional_ms: 0.,
            source: 0,
            destination: 9,
            selected: None,
            selected_message: None,
            text: "Привет из mesh-сети!".into(),
            path: "topology.json".into(),
            notice: String::new(),
            file_action: None,
            show_route: true,
            show_links: true,
            show_log: false,
            tool: Tool::Select,
            terrain_kind: TerrainKind::Forest,
            tab: Tab::Send,
            drag_start: None,
            drag_original: None,
        }
    }
    pub fn showcase(ctx: &egui::Context) -> Self {
        let mut app = Self::new(ctx);
        app.sim.scenario.terrain = vec![
            Terrain::new(TerrainKind::Forest, [300., 60.], [535., 260.]),
            Terrain::new(TerrainKind::Suburb, [620., 420.], [885., 615.]),
        ];
        app.sim.scenario.nodes[6].height_m = 12.;
        app.sim.reset();
        app.send(0, 9);
        app.sim.advance(2400);
        app.running = false;
        app.notice = "Демонстрационная сцена. Нажмите «Продолжить».".into();
        app
    }
    fn name(&self, i: usize) -> &str {
        self.sim
            .scenario
            .nodes
            .get(i)
            .map(|n| n.name.as_str())
            .unwrap_or("—")
    }
    fn reset(&mut self) {
        self.sim.reset();
        self.selected_message = None;
        self.fractional_ms = 0.;
        self.notice = "История очищена. Можно начать новый эксперимент.".into();
    }
    fn edited(&mut self) {
        self.reset();
        self.notice = "Топология изменена. Начат новый эксперимент.".into();
    }
    fn replace(&mut self, scenario: Scenario) {
        match Simulator::new(scenario) {
            Ok(sim) => {
                self.sim = sim;
                self.source = 0;
                self.destination = self.sim.scenario.nodes.len().saturating_sub(1);
                self.selected = None;
                self.selected_message = None;
                self.drag_start = None;
                self.drag_original = None;
                self.fractional_ms = 0.;
                self.notice = "Топология загружена".into();
            }
            Err(e) => self.notice = e,
        }
    }
    fn new_topology(&mut self) {
        self.replace(Scenario::empty());
        self.running = false;
        self.tool = Tool::Node;
        self.tab = Tab::Objects;
        self.notice = "Пустая карта. Кликните по полю, чтобы добавить узлы.".into();
    }
    fn add_node(&mut self, pos: [f32; 2]) {
        if self.sim.scenario.nodes.len() >= MAX_NODES {
            self.notice = "На карте уже 60 узлов".into();
            return;
        }
        let name = (1..)
            .map(|i| format!("N{i:02}"))
            .find(|name| self.sim.scenario.nodes.iter().all(|n| n.name != *name))
            .unwrap();
        self.sim.scenario.nodes.push(Node::new(name, pos));
        let i = self.sim.scenario.nodes.len() - 1;
        if i == 1 {
            self.destination = 1;
        }
        self.selected = Some(Selection::Node(i));
        self.edited();
    }
    fn add_zone(&mut self, a: [f32; 2], b: [f32; 2]) {
        if self.sim.scenario.terrain.len() >= MAX_TERRAIN {
            self.notice = "На карте уже 40 зон".into();
            return;
        }
        if (a[0] - b[0]).abs() < 4. || (a[1] - b[1]).abs() < 4. {
            return;
        }
        self.sim
            .scenario
            .terrain
            .push(Terrain::new(self.terrain_kind, a, b));
        self.selected = Some(Selection::Zone(self.sim.scenario.terrain.len() - 1));
        self.tab = Tab::Objects;
        self.edited();
    }
    fn send(&mut self, a: usize, b: usize) {
        match self.sim.send(a, b, self.text.clone()) {
            Ok(id) => {
                self.selected_message = Some(id);
                self.notice = format!("Сообщение #{id} создано");
            }
            Err(e) => self.notice = e,
        }
    }
    fn files(&mut self, ctx: &egui::Context) {
        if let Some(action) = self.file_action {
            let mut open = true;
            egui::Window::new(if action == FileAction::Open {
                "Открыть топологию"
            } else {
                "Сохранить топологию"
            })
            .collapsible(false)
            .resizable(false)
            .default_width(430.)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.label("Путь к файлу JSON");
                ui.add(egui::TextEdit::singleline(&mut self.path).desired_width(410.));
                muted(ui, "Относительный путь отсчитывается от каталога запуска.");
                ui.add_space(8.);
                ui.horizontal(|ui| {
                    if ui
                        .button(if action == FileAction::Open {
                            "Открыть"
                        } else {
                            "Сохранить"
                        })
                        .clicked()
                    {
                        let result = if action == FileAction::Open {
                            std::fs::read_to_string(&self.path)
                                .map_err(|e| e.to_string())
                                .and_then(|s| Scenario::from_json(&s))
                                .map(|s| self.replace(s))
                        } else {
                            self.sim
                                .scenario
                                .validate()
                                .and_then(|()| {
                                    serde_json::to_string_pretty(&self.sim.scenario)
                                        .map_err(|e| e.to_string())
                                })
                                .and_then(|s| {
                                    std::fs::write(&self.path, s).map_err(|e| e.to_string())
                                })
                                .map(|()| {
                                    self.notice = format!("Сохранено: {}", self.path);
                                })
                        };
                        match result {
                            Ok(()) => self.file_action = None,
                            Err(e) => self.notice = format!("Ошибка: {e}"),
                        }
                    }
                    if ui.button("Отмена").clicked() {
                        self.file_action = None;
                    }
                });
                if self.notice.starts_with("Ошибка:") {
                    ui.colored_label(RED, &self.notice);
                }
            });
            if !open {
                self.file_action = None;
            }
        }
    }
    fn header(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("header")
            .frame(egui::Frame::new().fill(Color32::WHITE).inner_margin(12))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Mesh").size(23.).strong());
                    ui.label(RichText::new("Симулятор радиосети").color(MUTED));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("{:.2} с", self.sim.now as f64 / 1000.))
                                .monospace()
                                .color(MUTED),
                        );
                        if ui
                            .button("Сброс")
                            .on_hover_text("Сбросить историю, клавиша R")
                            .clicked()
                        {
                            self.reset();
                        }
                        if ui
                            .button("Шаг")
                            .on_hover_text("Следующее событие, стрелка вправо")
                            .clicked()
                        {
                            self.running = false;
                            self.sim.step();
                        }
                        if ui
                            .button(if self.running {
                                "Пауза"
                            } else {
                                "Продолжить"
                            })
                            .on_hover_text("Пробел")
                            .clicked()
                        {
                            self.running = !self.running;
                        }
                        egui::ComboBox::from_id_salt("speed")
                            .width(62.)
                            .selected_text(format!("{}x", self.speed))
                            .show_ui(ui, |ui| {
                                for speed in [0.25, 0.5, 1., 2., 5.] {
                                    ui.selectable_value(
                                        &mut self.speed,
                                        speed,
                                        format!("{speed}x"),
                                    );
                                }
                            });
                    });
                });
                ui.add_space(7.);
                ui.horizontal(|ui| {
                    if ui.button("Новая топология").clicked() {
                        self.new_topology();
                    }
                    if ui.button("Открыть...").clicked() {
                        self.file_action = Some(FileAction::Open);
                    }
                    if ui.button("Сохранить...").clicked() {
                        self.file_action = Some(FileAction::Save);
                    }
                    ui.menu_button("Примеры", |ui| {
                        for (i, label) in [
                            "Разветвлённая сеть",
                            "Цепочка",
                            "Два острова",
                            "Плотная сеть",
                        ]
                        .iter()
                        .enumerate()
                        {
                            if ui.button(*label).clicked() {
                                self.replace(Scenario::preset(i));
                                self.tool = Tool::Select;
                                ui.close();
                            }
                        }
                    });
                    ui.separator();
                    muted(
                        ui,
                        &format!(
                            "{} узлов · {} зон",
                            self.sim.scenario.nodes.len(),
                            self.sim.scenario.terrain.len()
                        ),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.toggle_value(&mut self.show_log, "Журнал событий");
                    });
                });
            });
    }
    fn send_panel(&mut self, ui: &mut egui::Ui) {
        title(ui, "Новое сообщение");
        for (from, label) in [(true, "Отправитель"), (false, "Получатель")] {
            muted(ui, label);
            let current = if from { self.source } else { self.destination };
            let mut index = current;
            egui::ComboBox::from_id_salt(label)
                .width(260.)
                .selected_text(self.name(index))
                .show_ui(ui, |ui| {
                    for (i, n) in self
                        .sim
                        .scenario
                        .nodes
                        .iter()
                        .enumerate()
                        .filter(|(_, n)| n.enabled)
                    {
                        ui.selectable_value(&mut index, i, &n.name);
                    }
                });
            if from {
                self.source = index;
            } else {
                self.destination = index;
            }
        }
        ui.add_space(3.);
        ui.add(
            egui::TextEdit::multiline(&mut self.text)
                .id(egui::Id::new("message-text"))
                .desired_rows(2)
                .desired_width(f32::INFINITY)
                .char_limit(220),
        );
        let can_send = self.sim.scenario.nodes.len() >= 2 && self.source != self.destination;
        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    can_send,
                    egui::Button::new(RichText::new("Отправить").color(Color32::WHITE)).fill(BLUE),
                )
                .clicked()
            {
                self.send(self.source, self.destination);
            }
            if ui
                .add_enabled(can_send, egui::Button::new("Залп из 5 узлов"))
                .clicked()
            {
                let sources: Vec<_> = self
                    .sim
                    .scenario
                    .nodes
                    .iter()
                    .enumerate()
                    .filter(|(i, n)| *i != self.destination && n.enabled)
                    .map(|(i, _)| i)
                    .take(5)
                    .collect();
                for i in sources {
                    self.send(i, self.destination);
                }
            }
        });
        if !can_send {
            muted(ui, "Для отправки нужны два разных узла.");
        }
        if self.text.len() > 220 {
            ui.colored_label(RED, "Превышено 220 байт UTF-8");
        }
        ui.add_space(14.);
        ui.separator();
        title(ui, "Сообщения");
        egui::ScrollArea::vertical()
            .id_salt("messages")
            .max_height(155.)
            .show(ui, |ui| {
                for m in self.sim.messages.iter().rev() {
                    let (status, color) = status(m.status);
                    if ui
                        .selectable_label(
                            self.selected_message == Some(m.id),
                            RichText::new(format!(
                                "#{}   {} -> {}",
                                m.id,
                                self.name(m.source),
                                self.name(m.destination)
                            ))
                            .color(INK),
                        )
                        .clicked()
                    {
                        self.selected_message = Some(m.id);
                    }
                    ui.label(
                        RichText::new(format!("       {status}"))
                            .small()
                            .color(color),
                    );
                }
                if self.sim.messages.is_empty() {
                    muted(ui, "История пока пуста");
                }
            });
        if let Some(m) = self.selected_message.and_then(|i| self.sim.messages.get(i)) {
            ui.add_space(8.);
            ui.separator();
            if let Some(reason) = &m.failure_reason {
                ui.label(RichText::new(reason).color(RED));
            }
            if let Some(t) = m.delivered {
                ui.label(
                    RichText::new(format!(
                        "Адресат принял за {:.2} с",
                        (t - m.created) as f64 / 1000.
                    ))
                    .color(GREEN),
                );
            }
            muted(
                ui,
                &format!(
                    "Получили {} из {} узлов, включая источник",
                    m.reached.len(),
                    self.sim.scenario.nodes.len()
                ),
            );
            let path = m.actual_path();
            if !path.is_empty() {
                ui.label(
                    RichText::new(
                        path.iter()
                            .map(|&i| self.name(i))
                            .collect::<Vec<_>>()
                            .join(" -> "),
                    )
                    .small()
                    .color(BLUE),
                );
            }
            ui.add_space(5.);
            for (i, n) in self.sim.scenario.nodes.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(&n.name);
                    if i == m.source {
                        ui.label(RichText::new("источник").small().color(MUTED));
                    } else if let Some(t) = m.received_at[i] {
                        ui.label(
                            RichText::new(format!("принял в {:.2} с", t as f64 / 1000.))
                                .small()
                                .color(GREEN),
                        );
                    } else {
                        ui.label(RichText::new("не получал").small().color(MUTED));
                    }
                });
            }
        }
    }
    fn object_panel(&mut self, ui: &mut egui::Ui) {
        match self.selected {
            Some(Selection::Node(i)) => {
                title(ui, &format!("Узел {}", self.name(i)));
                let n = &mut self.sim.scenario.nodes[i];
                let mut changed = false;
                changed |= ui.checkbox(&mut n.enabled, "Включён").changed();
                changed |= ui.checkbox(&mut n.relay, "Ретранслирует пакеты").changed();
                ui.add_space(8.);
                muted(ui, "Мощность передатчика");
                changed |= ui
                    .add(egui::Slider::new(&mut n.tx_power_dbm, -10.0..=30.0).suffix(" dBm"))
                    .changed();
                muted(ui, "Высота над землёй");
                changed |= ui
                    .add(
                        egui::Slider::new(&mut n.height_m, 0.5..=100.0)
                            .logarithmic(true)
                            .suffix(" м"),
                    )
                    .changed();
                ui.add_space(8.);
                ui.horizontal(|ui| {
                    ui.label("X, м");
                    changed |= coordinate(ui, &mut n.pos[0], WORLD[0]);
                });
                ui.horizontal(|ui| {
                    ui.label("Y, м");
                    changed |= coordinate(ui, &mut n.pos[1], WORLD[1]);
                });
                if changed {
                    self.edited();
                }
                ui.add_space(8.);
                ui.horizontal(|ui| {
                    if ui.button("Отправитель").clicked() {
                        self.source = i;
                        self.tab = Tab::Send;
                    }
                    if ui.button("Получатель").clicked() {
                        self.destination = i;
                        self.tab = Tab::Send;
                    }
                });
                if ui
                    .button(RichText::new("Удалить узел").color(RED))
                    .clicked()
                {
                    self.sim.scenario.nodes.remove(i);
                    self.selected = None;
                    self.source = 0;
                    self.destination = self.sim.scenario.nodes.len().saturating_sub(1);
                    self.edited();
                    return;
                }
                ui.add_space(12.);
                ui.separator();
                title(ui, "Исходящие связи");
                let destinations: Vec<_> = self
                    .sim
                    .scenario
                    .nodes
                    .iter()
                    .enumerate()
                    .filter(|(j, n)| *j != i && n.enabled)
                    .map(|(j, _)| j)
                    .collect();
                for j in destinations {
                    let link = self.sim.link(i, j);
                    let color = if link.probability > 0. { INK } else { MUTED };
                    if ui
                        .selectable_label(
                            false,
                            RichText::new(format!(
                                "{}   {:.0} dBm   {:.0}%",
                                self.name(j),
                                link.rssi_dbm,
                                link.probability * 100.
                            ))
                            .color(color),
                        )
                        .clicked()
                    {
                        self.selected = Some(Selection::Link(i, j));
                    }
                }
            }
            Some(Selection::Zone(i)) => {
                title(ui, &format!("Зона {}", i + 1));
                let t = &mut self.sim.scenario.terrain[i];
                let mut changed = false;
                egui::ComboBox::from_id_salt("zone-kind")
                    .width(250.)
                    .selected_text(t.kind.label())
                    .show_ui(ui, |ui| {
                        for kind in TerrainKind::ALL {
                            if ui
                                .selectable_value(&mut t.kind, kind, kind.label())
                                .changed()
                            {
                                t.attenuation_db_per_km = kind.attenuation();
                                changed = true;
                            }
                        }
                    });
                ui.add_space(8.);
                muted(ui, "Дополнительное затухание");
                changed |= ui
                    .add(
                        egui::Slider::new(&mut t.attenuation_db_per_km, 0.0..=100.0)
                            .suffix(" dB/км"),
                    )
                    .changed();
                ui.add_space(8.);
                muted(ui, "Границы прямоугольника, м");
                egui::Grid::new("zone-bounds")
                    .num_columns(2)
                    .show(ui, |ui| {
                        for (axis, limit) in WORLD.into_iter().enumerate() {
                            ui.label(if axis == 0 {
                                "X от / до"
                            } else {
                                "Y от / до"
                            });
                            ui.horizontal(|ui| {
                                changed |= coordinate(ui, &mut t.min[axis], limit);
                                changed |= coordinate(ui, &mut t.max[axis], limit);
                            });
                            ui.end_row();
                            t.min[axis] = t.min[axis].min(limit - 1.);
                            t.max[axis] = t.max[axis].max(t.min[axis] + 1.);
                        }
                    });
                if changed {
                    self.edited();
                }
                ui.add_space(8.);
                if ui
                    .button(RichText::new("Удалить зону").color(RED))
                    .clicked()
                {
                    self.sim.scenario.terrain.remove(i);
                    self.selected = None;
                    self.edited();
                }
                ui.add_space(12.);
                muted(
                    ui,
                    "Учитывается только длина отрезка внутри зоны. Наложенные зоны суммируют затухание. Высота антенн уменьшает влияние препятствий.",
                );
            }
            Some(Selection::Link(a, b)) => {
                title(ui, "Радиолиния");
                for (a, b) in [(a, b), (b, a)] {
                    let link = self.sim.link(a, b);
                    ui.label(
                        RichText::new(format!("{} -> {}", self.name(a), self.name(b))).strong(),
                    );
                    egui::Grid::new(("link", a, b))
                        .num_columns(2)
                        .spacing([20., 8.])
                        .show(ui, |ui| {
                            for (label, value) in [
                                ("Расстояние", format!("{:.2} км", link.distance_m / 1000.)),
                                ("RSSI", format!("{:.1} dBm", link.rssi_dbm)),
                                ("SNR", format!("{:.1} dB", link.snr_db)),
                                ("Зоны местности", format!("−{:.1} dB", link.terrain_loss_db)),
                                (
                                    "Приём без помех",
                                    format!("{:.0}%", link.probability * 100.),
                                ),
                            ] {
                                muted(ui, label);
                                ui.label(value);
                                ui.end_row();
                            }
                        });
                    ui.add_space(14.);
                }
                ui.separator();
                muted(ui, "Пересечения с местностью");
                for zone in &self.sim.scenario.terrain {
                    let metres = zone.path_length_m(
                        self.sim.scenario.nodes[a].pos,
                        self.sim.scenario.nodes[b].pos,
                    );
                    if metres > 0. {
                        ui.label(format!("{}: {:.0} м", zone.kind.label(), metres));
                    }
                }
                ui.add_space(10.);
                muted(
                    ui,
                    "RSSI — оценка мощности у приёмника. SNR — превышение над уровнем шума. Это упрощённая модель, а не измерения радио.",
                );
            }
            None => {
                title(ui, "Объекты карты");
                muted(
                    ui,
                    "Выберите узел, зону или связь на карте, чтобы изменить параметры.",
                );
                ui.add_space(12.);
                if ui.button("Добавить узел").clicked() {
                    self.tool = Tool::Node;
                }
                if ui.button("Нарисовать зону").clicked() {
                    self.tool = Tool::Zone;
                }
                ui.add_space(12.);
                muted(
                    ui,
                    "Узлы и зоны можно перемещать инструментом «Выбор». Прямоугольник зоны рисуется перетаскиванием.",
                );
            }
        }
    }
    fn radio_panel(&mut self, ui: &mut egui::Ui) {
        title(ui, "Режим передачи");
        let s = &mut self.sim.scenario.settings;
        let mut changed = false;
        egui::ComboBox::from_id_salt("protocol")
            .width(260.)
            .selected_text(s.protocol.label())
            .show_ui(ui, |ui| {
                for p in Protocol::ALL {
                    changed |= ui.selectable_value(&mut s.protocol, p, p.label()).changed();
                }
            });
        ui.add_space(8.);
        muted(ui, "Лимит ретрансляций");
        changed |= ui.add(egui::Slider::new(&mut s.hop_limit, 0..=7)).changed();
        muted(ui, "Длительность кадра");
        changed |= ui
            .add(egui::Slider::new(&mut s.airtime, 50..=3000).suffix(" мс"))
            .changed();
        ui.add_space(8.);
        changed |= ui
            .checkbox(&mut s.collisions, "Учитывать коллизии")
            .changed();
        changed |= ui
            .checkbox(&mut s.carrier_sense, "Проверять занятость канала")
            .changed();
        ui.add_space(10.);
        ui.separator();
        title(ui, "Распространение сигнала");
        muted(ui, "Частота");
        changed |= ui
            .add(egui::Slider::new(&mut s.frequency_mhz, 100.0..=2500.0).suffix(" МГц"))
            .changed();
        muted(ui, "Показатель потерь среды, n");
        changed |= ui
            .add(egui::Slider::new(&mut s.path_loss_exponent, 2.0..=5.0))
            .changed();
        muted(ui, "Уровень шума");
        changed |= ui
            .add(egui::Slider::new(&mut s.noise_floor_dbm, -140.0..=-70.0).suffix(" dBm"))
            .changed();
        muted(ui, "Минимальный SNR для приёма");
        changed |= ui
            .add(egui::Slider::new(&mut s.snr_threshold_db, -20.0..=0.0).suffix(" dB"))
            .changed();
        ui.collapsing("Дополнительно", |ui| {
            muted(ui, "Независимые случайные потери");
            changed |= ui.add(egui::Slider::new(&mut s.loss, 0.0..=1.0)).changed();
            ui.horizontal(|ui| {
                ui.label("Seed");
                changed |= ui.add(egui::DragValue::new(&mut s.seed)).changed();
            });
        });
        if changed {
            self.edited();
        }
        ui.add_space(12.);
        muted(
            ui,
            "Изменение радио, узлов или местности сбрасывает историю. Пауза и скорость её сохраняют.",
        );
    }
    fn canvas(&mut self, ui: &mut egui::Ui) -> Rect {
        ui.horizontal_wrapped(|ui| {
            ui.set_min_height(32.);
            ui.selectable_value(&mut self.tool, Tool::Select, "Выбор");
            ui.selectable_value(&mut self.tool, Tool::Node, "+ Узел");
            ui.selectable_value(&mut self.tool, Tool::Zone, "+ Зона");
            if self.tool == Tool::Zone {
                egui::ComboBox::from_id_salt("new-zone-kind")
                    .width(150.)
                    .selected_text(self.terrain_kind.label())
                    .show_ui(ui, |ui| {
                        for kind in TerrainKind::ALL {
                            ui.selectable_value(&mut self.terrain_kind, kind, kind.label());
                        }
                    });
            }
            ui.separator();
            ui.checkbox(&mut self.show_links, "Связи");
            let route_label = match self
                .selected_message
                .and_then(|id| self.sim.messages.get(id))
            {
                Some(m) if m.status == Status::Delivered => "Путь доставки",
                Some(_) => "Плановый путь",
                None => "Путь Дейкстры",
            };
            ui.checkbox(&mut self.show_route, route_label);
        });
        ui.add_space(5.);
        let (response, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        let scale = ((response.rect.width() - 48.) / WORLD[0])
            .min((response.rect.height() - 48.) / WORLD[1])
            .max(0.01);
        let origin = response.rect.center() - Vec2::new(WORLD[0], WORLD[1]) * scale / 2.;
        let screen = |p: [f32; 2]| origin + Vec2::new(p[0], p[1]) * scale;
        let map = Rect::from_min_size(origin, Vec2::new(WORLD[0], WORLD[1]) * scale);
        let world = |p: Pos2| {
            [
                ((p.x - origin.x) / scale).clamp(0., WORLD[0]),
                ((p.y - origin.y) / scale).clamp(0., WORLD[1]),
            ]
        };
        painter.rect_filled(map, 4., PAPER);
        for x in (0..=1000).step_by(50) {
            painter.line_segment(
                [screen([x as f32, 0.]), screen([x as f32, 700.])],
                Stroke::new(0.6_f32, Color32::from_rgb(232, 236, 231)),
            );
        }
        for y in (0..=700).step_by(50) {
            painter.line_segment(
                [screen([0., y as f32]), screen([1000., y as f32])],
                Stroke::new(0.6_f32, Color32::from_rgb(232, 236, 231)),
            );
        }
        for (i, zone) in self.sim.scenario.terrain.iter().enumerate() {
            let r = Rect::from_min_max(screen(zone.min), screen(zone.max));
            let color = terrain_color(zone.kind);
            painter.rect_filled(r, 2., color.gamma_multiply(0.55));
            painter.rect_stroke(
                r,
                2.,
                Stroke::new(
                    1.0_f32,
                    if self.selected == Some(Selection::Zone(i)) {
                        BLUE
                    } else {
                        color.gamma_multiply(0.85)
                    },
                ),
                StrokeKind::Inside,
            );
            if r.width() > 65. {
                painter.text(
                    r.left_top() + Vec2::splat(7.),
                    Align2::LEFT_TOP,
                    zone.kind.label(),
                    FontId::proportional(11.),
                    INK,
                );
            }
        }
        let nodes = &self.sim.scenario.nodes;
        let mut hovered_link = None;
        let pointer = response.hover_pos();
        for a in 0..nodes.len() {
            for b in a + 1..nodes.len() {
                let ab = self.sim.probability(a, b);
                let ba = self.sim.probability(b, a);
                if ab.max(ba) == 0. {
                    continue;
                }
                let from = screen(nodes[a].pos);
                let to = screen(nodes[b].pos);
                if self.show_links {
                    let selected = self.selected == Some(Selection::Link(a, b))
                        || self.selected == Some(Selection::Link(b, a));
                    let color = if selected {
                        BLUE
                    } else {
                        Color32::from_rgb(185, 196, 202)
                    };
                    painter.line_segment(
                        [from, to],
                        Stroke::new(if selected { 2.0_f32 } else { 1.0_f32 }, color),
                    );
                    if (ab - ba).abs() > 0.15 {
                        let (start, end) = if ab > ba { (from, to) } else { (to, from) };
                        arrow(&painter, start.lerp(end, 0.55), end - start, color);
                    }
                    if pointer.is_some_and(|p| point_segment_distance(p, from, to) < 5.) {
                        hovered_link = Some((a, b));
                    }
                }
            }
        }
        if self.show_route {
            let route = self
                .selected_message
                .and_then(|i| self.sim.messages.get(i))
                .map(|m| {
                    if m.status == Status::Delivered {
                        m.actual_path()
                    } else {
                        m.route.clone()
                    }
                })
                .unwrap_or_else(|| self.sim.route(self.source, self.destination));
            for edge in route.windows(2) {
                let a = screen(nodes[edge[0]].pos);
                let b = screen(nodes[edge[1]].pos);
                painter.line_segment([a, b], Stroke::new(2.0_f32, BLUE.gamma_multiply(0.65)));
                arrow(&painter, a.lerp(b, 0.65), b - a, BLUE);
            }
        }
        for tx in &self.sim.active {
            let t = (self.sim.now - tx.start) as f32 / (tx.end - tx.start) as f32;
            let from = screen(nodes[tx.sender].pos);
            painter.circle_stroke(
                from,
                17. + 9. * t,
                Stroke::new(1.5_f32, AMBER.gamma_multiply(1. - 0.5 * t)),
            );
            painter.text(
                from + Vec2::new(17., -15.),
                Align2::LEFT_BOTTOM,
                format!("#{}", tx.message),
                FontId::monospace(11.),
                AMBER,
            );
            for r in &tx.receivers {
                let to = screen(nodes[r.node].pos);
                let color = if r.collided { RED } else { AMBER };
                painter.line_segment([from, to], Stroke::new(1.0_f32, color.gamma_multiply(0.35)));
                painter.circle_filled(from.lerp(to, t), 3.7, color);
            }
        }
        let mut hovered_node = None;
        for (i, n) in nodes.iter().enumerate() {
            let pos = screen(n.pos);
            if pointer.is_some_and(|p| p.distance(pos) < 20.) {
                hovered_node = Some(i);
            }
            let reached = self
                .selected_message
                .and_then(|id| self.sim.messages.get(id))
                .is_some_and(|m| m.reached.contains(&i));
            let color = if !n.enabled {
                MUTED
            } else if i == self.source {
                GREEN
            } else if i == self.destination {
                AMBER
            } else if reached {
                GREEN
            } else {
                BLUE
            };
            if self.selected == Some(Selection::Node(i)) {
                painter.circle_stroke(pos, 19., Stroke::new(1.0_f32, BLUE));
            }
            painter.circle_filled(pos, 12., Color32::WHITE);
            painter.circle_stroke(pos, 12., Stroke::new(2.0_f32, color));
            painter.circle_filled(pos, if n.relay { 4. } else { 2. }, color);
            if !n.enabled {
                painter.line_segment(
                    [pos - Vec2::splat(7.), pos + Vec2::splat(7.)],
                    Stroke::new(1.0_f32, MUTED),
                );
            }
            let label_pos = pos + Vec2::new(0., 18.);
            let galley = painter.layout_no_wrap(n.name.clone(), FontId::proportional(12.), INK);
            let label_rect = Rect::from_center_size(
                label_pos + Vec2::new(0., galley.size().y / 2.),
                galley.size() + Vec2::new(6., 0.),
            );
            painter.rect_filled(label_rect, 2., Color32::WHITE.gamma_multiply(0.88));
            painter.text(
                label_pos,
                Align2::CENTER_TOP,
                &n.name,
                FontId::proportional(12.),
                INK,
            );
        }
        if self.sim.scenario.nodes.is_empty() && self.sim.scenario.terrain.is_empty() {
            painter.text(
                map.center() - Vec2::new(0., 13.),
                Align2::CENTER_CENTER,
                "Создайте свою сеть",
                FontId::proportional(22.),
                MUTED,
            );
            painter.text(
                map.center() + Vec2::new(0., 20.),
                Align2::CENTER_CENTER,
                "Выберите «+ Узел» и добавьте узлы кликом по карте",
                FontId::proportional(13.),
                MUTED,
            );
        }
        let scale_start = map.left_bottom() + Vec2::new(14., -16.);
        painter.line_segment(
            [scale_start, scale_start + Vec2::new(100. * scale, 0.)],
            Stroke::new(2.0_f32, MUTED),
        );
        painter.text(
            scale_start - Vec2::new(0., 7.),
            Align2::LEFT_BOTTOM,
            "1 км",
            FontId::proportional(11.),
            MUTED,
        );
        painter.text(
            map.right_bottom() + Vec2::new(-8., -10.),
            Align2::RIGHT_BOTTOM,
            "10 × 7 км",
            FontId::proportional(11.),
            MUTED,
        );
        if response.drag_started()
            && let Some(p) = ui
                .input(|i| i.pointer.press_origin())
                .filter(|p| map.contains(*p))
        {
            let point = world(p);
            self.drag_start = Some(point);
            if self.tool == Tool::Select {
                self.selected = self
                    .sim
                    .scenario
                    .nodes
                    .iter()
                    .position(|node| screen(node.pos).distance(p) < 20.)
                    .map(Selection::Node)
                    .or_else(|| self.zone_at(point).map(Selection::Zone));
                self.drag_original = match self.selected {
                    Some(Selection::Node(i)) => Some(self.sim.scenario.nodes[i].pos),
                    Some(Selection::Zone(i)) => Some(self.sim.scenario.terrain[i].min),
                    _ => None,
                };
            }
        }
        if response.dragged()
            && let (Some(start), Some(p)) = (self.drag_start, response.interact_pointer_pos())
        {
            let point = world(p);
            if self.tool == Tool::Zone {
                let r = Rect::from_two_pos(screen(start), screen(point));
                painter.rect_filled(r, 2., terrain_color(self.terrain_kind).gamma_multiply(0.4));
                painter.rect_stroke(r, 2., Stroke::new(1.5_f32, BLUE), StrokeKind::Inside);
            } else if self.tool == Tool::Select
                && let Some(original) = self.drag_original
            {
                let delta = [point[0] - start[0], point[1] - start[1]];
                match self.selected {
                    Some(Selection::Node(i)) => {
                        self.sim.scenario.nodes[i].pos = [
                            (original[0] + delta[0]).clamp(0., WORLD[0]),
                            (original[1] + delta[1]).clamp(0., WORLD[1]),
                        ];
                        self.edited();
                    }
                    Some(Selection::Zone(i)) => {
                        let zone = &mut self.sim.scenario.terrain[i];
                        for axis in 0..2 {
                            let size = zone.max[axis] - zone.min[axis];
                            zone.min[axis] =
                                (original[axis] + delta[axis]).clamp(0., WORLD[axis] - size);
                            zone.max[axis] = zone.min[axis] + size;
                        }
                        self.edited();
                    }
                    _ => {}
                }
            }
        }
        if response.drag_stopped() {
            if self.tool == Tool::Zone
                && let (Some(a), Some(p)) = (self.drag_start, response.interact_pointer_pos())
            {
                self.add_zone(a, world(p));
            }
            self.drag_start = None;
            self.drag_original = None;
        }
        if response.clicked()
            && let Some(p) = response.interact_pointer_pos().filter(|p| map.contains(*p))
        {
            let point = world(p);
            if self.tool == Tool::Node {
                self.add_node(point);
                self.tab = Tab::Objects;
            } else if self.tool == Tool::Select {
                self.selected = hovered_node
                    .map(Selection::Node)
                    .or_else(|| hovered_link.map(|(a, b)| Selection::Link(a, b)))
                    .or_else(|| self.zone_at(point).map(Selection::Zone));
                if self.selected.is_some() {
                    self.tab = Tab::Objects;
                }
            }
        }
        if self.tool == Tool::Select {
            if let Some(i) = hovered_node {
                response.on_hover_text(format!(
                    "{}\n{:.0} dBm · высота {:.1} м",
                    self.name(i),
                    self.sim.scenario.nodes[i].tx_power_dbm,
                    self.sim.scenario.nodes[i].height_m
                ));
            } else if let Some((a, b)) = hovered_link {
                let l = self.sim.link(a, b);
                response.on_hover_text(format!("{} -> {}\nRSSI {:.1} dBm · SNR {:.1} dB\nПриём без помех {:.0}%\nНажмите для подробностей",self.name(a),self.name(b),l.rssi_dbm,l.snr_db,l.probability*100.));
            }
        }
        map
    }
    fn zone_at(&self, p: [f32; 2]) -> Option<usize> {
        self.sim
            .scenario
            .terrain
            .iter()
            .rposition(|z| (0..2).all(|a| p[a] >= z.min[a] && p[a] <= z.max[a]))
    }
    fn show(&mut self, ctx: &egui::Context) {
        let keyboard_free = !ctx.wants_keyboard_input() && self.file_action.is_none();
        let (space, step, reset) = ctx.input(|i| {
            (
                keyboard_free && i.key_pressed(egui::Key::Space),
                keyboard_free && i.key_pressed(egui::Key::ArrowRight),
                keyboard_free && i.key_pressed(egui::Key::R),
            )
        });
        if space {
            self.running = !self.running;
        }
        if step {
            self.running = false;
            self.sim.step();
        }
        if reset {
            self.reset();
        }
        if self.running && !self.sim.is_idle() {
            self.fractional_ms +=
                ctx.input(|i| i.stable_dt.min(0.1)) as f64 * self.speed as f64 * 1000.;
            let ms = self.fractional_ms as u64;
            self.fractional_ms -= ms as f64;
            self.sim.advance(ms);
        }
        self.header(ctx);
        egui::TopBottomPanel::bottom("status")
            .frame(egui::Frame::new().fill(Color32::WHITE).inner_margin(10))
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(
                        GREEN,
                        format!(
                            "Доставлено {} / {}",
                            self.sim.delivered(),
                            self.sim.messages.len()
                        ),
                    );
                    ui.separator();
                    muted(ui, &format!("Передач {}", self.sim.stats.transmissions));
                    muted(ui, &format!("Коллизий {}", self.sim.stats.collisions));
                    muted(ui, &format!("Потерь {}", self.sim.stats.lost));
                    if self.sim.stats.deferred > 0 {
                        muted(ui, &format!("Отложено {}", self.sim.stats.deferred));
                    }
                });
                if !self.notice.is_empty() {
                    ui.label(RichText::new(&self.notice).small().color(MUTED));
                }
            });
        egui::SidePanel::left("sidebar")
            .exact_width(290.)
            .resizable(false)
            .frame(egui::Frame::new().fill(Color32::WHITE).inner_margin(14))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut self.tab, Tab::Send, "Отправка");
                    ui.selectable_value(&mut self.tab, Tab::Objects, "Объекты");
                    ui.selectable_value(&mut self.tab, Tab::Radio, "Радио");
                });
                ui.add_space(12.);
                egui::ScrollArea::vertical()
                    .id_salt("sidebar-scroll")
                    .show(ui, |ui| match self.tab {
                        Tab::Send => self.send_panel(ui),
                        Tab::Objects => self.object_panel(ui),
                        Tab::Radio => self.radio_panel(ui),
                    });
            });
        if self.show_log {
            egui::TopBottomPanel::bottom("log")
                .resizable(true)
                .default_height(170.)
                .height_range(90.0..=350.0)
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical()
                        .stick_to_bottom(true)
                        .show(ui, |ui| {
                            for e in &self.sim.log {
                                ui.label(
                                    RichText::new(format!(
                                        "{:7.3}   {}",
                                        e.time as f64 / 1000.,
                                        e.text
                                    ))
                                    .monospace()
                                    .size(12.)
                                    .color(if e.bad {
                                        RED
                                    } else {
                                        MUTED
                                    }),
                                );
                            }
                        });
                });
        }
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgb(244, 246, 247))
                    .inner_margin(14),
            )
            .show(ctx, |ui| self.canvas(ui));
        self.files(ctx);
        ctx.request_repaint_after(Duration::from_millis(
            if self.running && !self.sim.is_idle() {
                16
            } else {
                100
            },
        ));
    }
}
fn muted(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).color(MUTED));
}
fn title(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).size(17.).strong());
    ui.add_space(5.);
}
fn status(s: Status) -> (&'static str, Color32) {
    match s {
        Status::Pending => ("В пути", AMBER),
        Status::Delivered => ("Адресат принял", GREEN),
        Status::Failed => ("Адресат не получил", RED),
    }
}
fn coordinate(ui: &mut egui::Ui, value: &mut f32, max: f32) -> bool {
    let mut metres = *value * METERS_PER_UNIT as f32;
    let changed = ui
        .add(
            egui::DragValue::new(&mut metres)
                .range(0.0..=max * METERS_PER_UNIT as f32)
                .speed(10.),
        )
        .changed();
    *value = metres / METERS_PER_UNIT as f32;
    changed
}
fn terrain_color(kind: TerrainKind) -> Color32 {
    match kind {
        TerrainKind::Forest => Color32::from_rgb(177, 204, 165),
        TerrainKind::Mountains => Color32::from_rgb(196, 183, 165),
        TerrainKind::Suburb => Color32::from_rgb(222, 207, 181),
        TerrainKind::City => Color32::from_rgb(188, 202, 214),
        TerrainKind::DenseCity => Color32::from_rgb(165, 175, 193),
    }
}
fn point_segment_distance(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_sq().max(0.01)).clamp(0., 1.);
    p.distance(a + ab * t)
}
fn arrow(painter: &egui::Painter, p: Pos2, direction: Vec2, color: Color32) {
    let d = direction.normalized() * 5.;
    let normal = Vec2::new(-d.y, d.x) * 0.5;
    painter.line_segment([p - d + normal, p], Stroke::new(1.0_f32, color));
    painter.line_segment([p - d - normal, p], Stroke::new(1.0_f32, color));
}
impl eframe::App for MeshApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.show(ctx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn frame(ctx: &egui::Context, app: &mut MeshApp, size: Vec2, events: Vec<egui::Event>) {
        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                events,
                ..Default::default()
            },
            |ctx| app.show(ctx),
        );
        assert!(!output.shapes.is_empty());
    }
    fn key(key: egui::Key) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }
    }
    #[test]
    fn all_panels_render_with_empty_and_populated_maps() {
        for size in [Vec2::new(1080., 760.), Vec2::new(1440., 960.)] {
            let ctx = egui::Context::default();
            let mut app = MeshApp::showcase(&ctx);
            for selected in [
                None,
                Some(Selection::Node(0)),
                Some(Selection::Zone(0)),
                Some(Selection::Link(0, 1)),
            ] {
                app.selected = selected;
                for tab in [Tab::Send, Tab::Objects, Tab::Radio] {
                    app.tab = tab;
                    frame(&ctx, &mut app, size, vec![]);
                }
            }
            app.new_topology();
            for tab in [Tab::Send, Tab::Objects, Tab::Radio] {
                app.tab = tab;
                frame(&ctx, &mut app, size, vec![]);
            }
        }
    }
    #[test]
    fn blank_topology_can_be_built_and_round_tripped() {
        let ctx = egui::Context::default();
        let mut app = MeshApp::new(&ctx);
        app.new_topology();
        assert!(app.sim.scenario.nodes.is_empty());
        app.add_node([100., 200.]);
        app.add_node([200., 200.]);
        app.add_zone([130., 180.], [170., 220.]);
        let json = serde_json::to_string(&app.sim.scenario).unwrap();
        let restored = Scenario::from_json(&json).unwrap();
        assert_eq!(restored.nodes.len(), 2);
        assert_eq!(restored.terrain.len(), 1);
        assert_eq!(app.destination, 1);
        app.replace(restored);
        app.send(0, 1);
        assert_eq!(app.sim.messages.len(), 1);
    }
    #[test]
    fn space_pauses_arrow_steps_and_text_input_does_not_pause() {
        let ctx = egui::Context::default();
        let mut app = MeshApp::new(&ctx);
        app.send(0, 9);
        let size = Vec2::new(1440., 960.);
        frame(&ctx, &mut app, size, vec![key(egui::Key::Space)]);
        assert!(!app.running);
        assert_eq!(app.sim.now, 0);
        frame(&ctx, &mut app, size, vec![key(egui::Key::ArrowRight)]);
        assert_eq!(app.sim.active.len(), 1);
        frame(&ctx, &mut app, size, vec![]);
        app.running = true;
        ctx.memory_mut(|m| m.request_focus(egui::Id::new("message-text")));
        frame(
            &ctx,
            &mut app,
            size,
            vec![key(egui::Key::Space), egui::Event::Text(" ".into())],
        );
        assert!(app.running);
    }
    #[test]
    fn pointer_tools_add_move_and_draw_on_the_map() {
        let ctx = egui::Context::default();
        let mut app = MeshApp::new(&ctx);
        app.new_topology();
        fn canvas_frame(ctx: &egui::Context, app: &mut MeshApp, events: Vec<egui::Event>) -> Rect {
            let mut map = Rect::NOTHING;
            let _output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1000., 800.))),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        map = app.canvas(ui);
                    });
                },
            );
            map
        }
        fn button(p: Pos2, pressed: bool) -> egui::Event {
            egui::Event::PointerButton {
                pos: p,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            }
        }
        let map = canvas_frame(&ctx, &mut app, vec![]);
        let at = |map: Rect, point: [f32; 2]| {
            map.min
                + Vec2::new(
                    point[0] / WORLD[0] * map.width(),
                    point[1] / WORLD[1] * map.height(),
                )
        };
        let first = at(map, [100., 200.]);
        canvas_frame(
            &ctx,
            &mut app,
            vec![egui::Event::PointerMoved(first), button(first, true)],
        );
        canvas_frame(&ctx, &mut app, vec![button(first, false)]);
        assert_eq!(app.sim.scenario.nodes.len(), 1);
        app.tool = Tool::Select;
        let next = at(map, [220., 310.]);
        canvas_frame(&ctx, &mut app, vec![button(first, true)]);
        canvas_frame(&ctx, &mut app, vec![egui::Event::PointerMoved(next)]);
        canvas_frame(&ctx, &mut app, vec![button(next, false)]);
        assert!((app.sim.scenario.nodes[0].pos[0] - 220.).abs() < 0.1);
        assert!((app.sim.scenario.nodes[0].pos[1] - 310.).abs() < 0.1);
        app.tool = Tool::Zone;
        let map = canvas_frame(&ctx, &mut app, vec![]);
        let a = at(map, [400., 100.]);
        let b = at(map, [600., 280.]);
        canvas_frame(
            &ctx,
            &mut app,
            vec![egui::Event::PointerMoved(a), button(a, true)],
        );
        canvas_frame(&ctx, &mut app, vec![egui::Event::PointerMoved(b)]);
        canvas_frame(&ctx, &mut app, vec![button(b, false)]);
        assert_eq!(app.sim.scenario.terrain.len(), 1);
        assert!((app.sim.scenario.terrain[0].min[0] - 400.).abs() < 0.1);
        assert!((app.sim.scenario.terrain[0].max[1] - 280.).abs() < 0.1);
        app.tool = Tool::Select;
        let map = canvas_frame(&ctx, &mut app, vec![]);
        let a = at(map, [500., 190.]);
        let b = at(map, [650., 330.]);
        canvas_frame(
            &ctx,
            &mut app,
            vec![egui::Event::PointerMoved(a), button(a, true)],
        );
        canvas_frame(&ctx, &mut app, vec![egui::Event::PointerMoved(b)]);
        canvas_frame(&ctx, &mut app, vec![button(b, false)]);
        assert!((app.sim.scenario.terrain[0].min[0] - 550.).abs() < 0.1);
        assert!((app.sim.scenario.terrain[0].min[1] - 240.).abs() < 0.1);
        app.sim.scenario.validate().unwrap();
    }
}
