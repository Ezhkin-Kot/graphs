#import "@preview/fletcher:0.5.8" as fletcher: diagram, node, edge

// Входные файлы используются одновременно для листингов и схем.
#let graph-data(name) = {
  let lines = read("resources/data/" + name).split("\n")
    .map(x => x.trim()).filter(x => x != "" and not x.starts-with("#"))
  (
    directed: lines.first() == "DIRECTED",
    vertices: lines.at(1).split(","),
    edges: lines.slice(2).map(x => x.split(",")),
  )
}

// Пояснения для файлов без комментариев и комментарии с математической разметкой.
#let input-descriptions = (
  "odd_degree_removal_example.txt": [Неориентированный невзвешенный граф:
    10 вершин. Степени: $A = 1$, $B = 2$, $C = 2$, $D = 2$, $E = 1$,
    $F = 3$, $G = 2$, $H = 2$, $I = 1$, $J = 0$.
    Нечётные вершины A, E, F, I.],
  "shortest_path_example.txt": [Ориентированный невзвешенный граф.
    Из A в D два маршрута: $A --> B --> C --> D$ и $A --> E --> D$;
    кратчайший содержит 2 дуги.],
  "scc_example.txt": [Ориентированный невзвешенный граф.
    3 компоненты сильной связности: ${A, B, C}$, ${D, E, F}$, ${G, H}$.],
  "n_periphery_negative_cycle.txt": [Отрицательный цикл $B --> C --> B$
    влияет только на предшествующие ему вершины.],
  "max_flow_rerouting.txt": [Для второго увеличения потока требуется
    остаточная дуга $c --> a$.],
  "mst_exapmle.txt": [Связный неориентированный взвешенный граф из 8 вершин
    и 16 рёбер для построения минимального каркаса алгоритмом Прима.],
  "dijkstra.txt": [Ориентированный граф из 9 вершин с неотрицательными
    весами дуг. Вершина I изолирована; кратчайший путь ищется из A в H.],
  "bellman_ford.txt": [Ориентированный ациклический взвешенный граф из
    7 вершин. Дуга $D --> E$ имеет вес $-4$; ищутся пути из A и B к G.],
  "n_periphery.txt": [Ориентированный взвешенный граф из 8 вершин.
    Есть отрицательные дуги, но нет отрицательных циклов. Определяется
    периферия вершины H при порогах 4 и 3.],
  "max_flow.txt": [Ориентированная сеть из 6 вершин с источником A
    и стоком F. Веса задают пропускные способности; между B и C
    имеются встречные дуги.],
)

#let input-file(name) = {
  let lines = read("resources/data/" + name).split("\n").map(x => x.trim())
  let comments = lines.filter(x => x.starts-with("#"))
    .map(x => x.slice(1).trim())
  let description = if name in input-descriptions {
    input-descriptions.at(name)
  } else {
    assert(comments.len() > 0, message: "Нет описания входного файла: " + name)
    text(comments.join(" "))
  }
  [*Входной файл:* #text(font: "DejaVu Sans Mono", size: 9pt, "graph/data/" + name).]
  par(description)
  raw(lines.filter(x => x != "" and not x.starts-with("#")).join("\n"),
    block: true)
}

// Фрагменты читаются из локальной копии реализации.
// Обновление копий: python3 report/examples/capture.py из корня репозитория.
// Границы --- включительные номера строк в graph/src/graph.rs.
#let code(first, last) = {
  let source = read("resources/graph.rs").split("\n")
  assert(first >= 1 and last >= first and last <= source.len(),
    message: "Диапазон code выходит за границы resources/graph.rs")
  let lines = source.slice(first - 1, last)
  // Убирается только общий отступ; относительные отступы исходника сохраняются.
  let indents = lines.filter(x => x.trim() != "")
    .map(x => x.match(regex("^ *")).text.len())
  assert(indents.len() > 0, message: "Пустой фрагмент code")
  let indent = calc.min(..indents)
  raw(lines.map(x => if x.trim() == "" { "" } else { x.slice(indent) }).join("\n"),
    lang: "rust", block: true)
}


// После добавления PNG вписать, например: ("01-class", "02-common").
#let screenshots-ready = (
  "01-class",
  "02-common",
  "03-leaves",
  "04-odd",
  "05-bfs",
  "06-scc",
  "07-mst",
  "08-dijkstra",
  "09-bellman",
  "10-periphery",
  "10-negative",
  "11-flow",
  "11-rerouting",
  "11-fractional",
  "12-mesh-overview",
  "12-mesh-animation",
)

// Если PNG ещё не добавлен, документ компилируется с подписанной заготовкой.
#let screenshot(id, description) = {
  let path = "screenshots/" + id + ".png"
  // Список существующих файлов хранится явно: достаточно включить id в screenshots-ready выше.
  if id in screenshots-ready {
    figure(image(path, width: 100%), kind: image, caption: description)
  } else {
    block(width: 100%, stroke: 0.6pt + gray,
      inset: 5pt, fill: luma(97%))[
      #set par(first-line-indent: 0pt, justify: false, leading: 2pt)
      #set text(size: 9pt)
      *Место для скриншота:* #description \
      Файл: #raw(path)
    ]
  }
}
// bends: изгиб дуги по ключу "A-B"; label-positions: положение подписи вдоль дуги.
#let graph-view(name, caption, positions: none, bends: (:),
  selected: (), marked: (), only: none, colors: (:),
  loop-angles: (:), label-positions: (:), cell-size: 19mm) = {
  let data = graph-data(name)
  let vertices = if only == none { data.vertices } else { only }
  let coords = (:)
  for (i, v) in data.vertices.enumerate() {
    let theta = 360deg * i / data.vertices.len() - 90deg
    coords.insert(v, if positions == none {
      (2.3 + 2.3 * calc.cos(theta), 2 + 2 * calc.sin(theta))
    } else { positions.at(v) })
  }
  let elements = ()
  for v in vertices {
    elements.push(node(coords.at(v), text(size: 11pt, weight: "bold", v),
      radius: 3.8mm, fill: colors.at(v, default: if v in marked { rgb("dceadb") } else { white })))
  }
  for e in data.edges {
    let (a, b, weight, label-text) = e
    if not (a in vertices and b in vertices) { continue }
    let key = a + "-" + b
    let highlighted = key in selected or (not data.directed and b + "-" + a in selected)
    let reverse = data.edges.any(x => x.at(0) == b and x.at(1) == a)
    let bend = bends.at(key, default: if a == b { 130deg }
      else if data.directed and reverse { 18deg } else { 0deg })
    // none отключает подпись целиком: пустой content оставляет белый разрыв.
    let label-content = if weight != "-" { text(size: 9pt, weight) } else { none }
    let vertices = (coords.at(a), coords.at(b))
    elements.push(edge(
      vertices: vertices, label: label-content,
      marks: if data.directed { "-|>" } else { "-" },
      bend: bend,
      loop-angle: if a == b { loop-angles.at(a, default: 90deg) } else { none },
      label-pos: label-positions.at(key, default: 50%),
      label-side: center, label-fill: if weight != "-" { white } else { none },
      stroke: if highlighted { 1.5pt + rgb("28723d") } else { 0.65pt + luma(30%) },
    ))
  }
  figure(diagram(..elements, cell-size: cell-size, spacing: 2mm,
    node-stroke: 0.8pt, label-size: 9pt), caption: caption)
}
