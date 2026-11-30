use std::cmp::Ordering;
use std::collections::BinaryHeap;
use std::collections::HashMap;
use std::collections::HashSet;
use std::collections::VecDeque;
use std::error::Error;
use std::fmt;
use std::fs;
use std::io;
#[cfg(test)]
use std::io::Write;
use std::path::Path;

/// A weighted path, an unreachable destination, or a path-specific error.
pub type ShortestPathResult<'a> = Result<Option<(Vec<&'a str>, f64)>, GraphError>;

#[derive(Debug, Clone, PartialEq)]
pub struct EdgeData {
    pub weight: Option<f64>,
    pub label: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Edge {
    pub from: String,
    pub to: String,
    pub weight: Option<f64>,
    pub label: Option<String>,
}

#[derive(Debug)]
pub enum GraphError {
    VertexNotFound(String),
    VertexAlreadyExists(String),
    EdgeNotFound(String, String),
    EdgeAlreadyExists(String, String),
    Io(io::Error),
    Parse(String),
    InvalidOperation(String),
}

impl fmt::Display for GraphError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GraphError::VertexNotFound(v) => write!(f, "vertex '{v}' not found"),
            GraphError::VertexAlreadyExists(v) => write!(f, "vertex '{v}' already exists"),
            GraphError::EdgeNotFound(a, b) => write!(f, "edge '{a}' -> '{b}' not found"),
            GraphError::EdgeAlreadyExists(a, b) => {
                write!(f, "edge '{a}' -> '{b}' already exists")
            }
            GraphError::Io(e) => write!(f, "input/output error: {e}"),
            GraphError::Parse(msg) => write!(f, "file parse error: {msg}"),
            GraphError::InvalidOperation(msg) => write!(f, "invalid operation: {msg}"),
        }
    }
}

impl Error for GraphError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            GraphError::Io(e) => Some(e),
            _ => None,
        }
    }
}

impl From<io::Error> for GraphError {
    fn from(e: io::Error) -> Self {
        GraphError::Io(e)
    }
}

#[derive(Debug, Clone)]
pub struct Graph {
    directed: bool,
    adjacency: HashMap<String, HashMap<String, EdgeData>>,
}

struct ResidualEdge {
    to: usize,
    reverse: usize,
    capacity: f64,
}

impl Graph {
    pub fn new(directed: bool) -> Self {
        Graph {
            directed,
            adjacency: HashMap::new(),
        }
    }

    /// Creates a graph with the given vertices and no edges.
    pub fn with_vertices(directed: bool, vertices: &[&str]) -> Self {
        let mut g = Graph::new(directed);
        for &v in vertices {
            g.add_vertex(v)
                .expect("Graph::with_vertices: names of vertices must be unique");
        }
        g
    }

    /// Creates a graph from a list of edges `(from, to, weight, label)`
    /// and adds vertices automatically.
    pub fn from_edges(
        directed: bool,
        edges: &[(&str, &str, Option<f64>, Option<&str>)],
    ) -> Result<Self, GraphError> {
        let mut g = Graph::new(directed);
        for &(from, to, weight, label) in edges {
            if !g.has_vertex(from) {
                g.add_vertex(from)?;
            }
            if !g.has_vertex(to) {
                g.add_vertex(to)?;
            }
            g.add_edge(from, to, weight, label.map(str::to_string))?;
        }
        Ok(g)
    }

    /// Creates a graph from a file in the format described in `save_to_file`.
    /// First line: `DIRECTED`/`UNDIRECTED`, second line: list of vertices separated by commas,
    /// subsequent lines: edges in the format `from,to,weight,label` (`-` means "absent").
    /// Empty lines and lines beginning with `#` are ignored.
    pub fn from_file(path: impl AsRef<Path>) -> Result<Self, GraphError> {
        let text = fs::read_to_string(path)?;
        Self::parse(&text)
    }

    fn parse(text: &str) -> Result<Self, GraphError> {
        let mut lines = text
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'));

        let directed = match lines.next() {
            Some("DIRECTED") => true,
            Some("UNDIRECTED") => false,
            Some(other) => {
                return Err(GraphError::Parse(format!(
                    "expected 'DIRECTED' or 'UNDIRECTED', got: '{other}'"
                )));
            }
            None => return Err(GraphError::Parse("empty file".to_string())),
        };

        let mut graph = Graph::new(directed);

        let vertices_line = lines
            .next()
            .ok_or_else(|| GraphError::Parse("vertices line is empty".to_string()))?;
        for name in vertices_line
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            graph
                .add_vertex(name)
                .map_err(|e| GraphError::Parse(format!("duplicate vertex: {e}")))?;
        }

        for (idx, line) in lines.enumerate() {
            let parts: Vec<&str> = line.split(',').map(str::trim).collect();
            let [from, to, weight_s, label_s] = parts.as_slice() else {
                return Err(GraphError::Parse(format!(
                    "line for edge {}: expected 'from,to,weight,label', got '{line}'",
                    idx + 1
                )));
            };

            let weight = if *weight_s == "-" {
                None
            } else {
                Some(weight_s.parse::<f64>().map_err(|_| {
                    GraphError::Parse(format!(
                        "incorrect weight '{weight_s}' for edge {from}-{to}"
                    ))
                })?)
            };
            let label = if *label_s == "-" {
                None
            } else {
                Some(label_s.to_string())
            };

            graph
                .add_edge(from, to, weight, label)
                .map_err(|e| GraphError::Parse(e.to_string()))?;
        }

        Ok(graph)
    }
}

impl Default for Graph {
    fn default() -> Self {
        Graph::new(false)
    }
}

struct MstEdge<'a> {
    weight: f64,
    from: &'a str,
    to: &'a str,
    label: Option<String>,
}

impl PartialEq for MstEdge<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.weight == other.weight
    }
}

impl Eq for MstEdge<'_> {}

impl PartialOrd for MstEdge<'_> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for MstEdge<'_> {
    fn cmp(&self, other: &Self) -> Ordering {
        other.weight.total_cmp(&self.weight)
    }
}

struct DijkstraState<'a> {
    distance: f64,
    vertex: &'a str,
}

impl PartialEq for DijkstraState<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.distance == other.distance
    }
}

impl Eq for DijkstraState<'_> {}

impl PartialOrd for DijkstraState<'_> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for DijkstraState<'_> {
    fn cmp(&self, other: &Self) -> Ordering {
        other.distance.total_cmp(&self.distance)
    }
}

impl Graph {
    pub fn is_directed(&self) -> bool {
        self.directed
    }

    pub fn vertex_count(&self) -> usize {
        self.adjacency.len()
    }

    pub fn edge_count(&self) -> usize {
        self.edge_list().len()
    }

    pub fn has_vertex(&self, name: &str) -> bool {
        self.adjacency.contains_key(name)
    }

    pub fn has_edge(&self, from: &str, to: &str) -> bool {
        self.adjacency
            .get(from)
            .is_some_and(|neighbors| neighbors.contains_key(to))
    }

    pub fn edge_data(&self, from: &str, to: &str) -> Option<&EdgeData> {
        self.adjacency.get(from)?.get(to)
    }

    pub fn vertices(&self) -> Vec<&str> {
        let mut v: Vec<&str> = self.adjacency.keys().map(String::as_str).collect();
        v.sort_unstable();
        v
    }

    /// Returns the neighbors of a vertex
    pub fn neighbors(&self, name: &str) -> Result<Vec<&str>, GraphError> {
        let neighbors = self
            .adjacency
            .get(name)
            .ok_or_else(|| GraphError::VertexNotFound(name.to_string()))?;
        let mut result: Vec<&str> = neighbors.keys().map(String::as_str).collect();
        result.sort_unstable();
        Ok(result)
    }

    /// Returns the vertices adjacent to both `a` and `b`.
    pub fn common_neighbors(&self, a: &str, b: &str) -> Result<Vec<&str>, GraphError> {
        let a_neighbors = self.neighbors(a)?;
        let b_neighbors: HashSet<&str> = self.neighbors(b)?.into_iter().collect();
        Ok(a_neighbors
            .into_iter()
            .filter(|v| b_neighbors.contains(v))
            .collect())
    }

    /// Returns the degree of a vertex
    pub fn degree(&self, name: &str) -> Result<usize, GraphError> {
        let out_degree = self.neighbors(name)?.len();
        if !self.directed {
            return Ok(out_degree);
        }
        let in_degree = self
            .adjacency
            .values()
            .filter(|neighbors| neighbors.contains_key(name))
            .count();
        Ok(out_degree + in_degree)
    }

    /// Returns all leaf (hanging) vertices (vertices of degree 1).
    pub fn leaves(&self) -> Vec<&str> {
        self.vertices()
            .into_iter()
            .filter(|v| {
                self.degree(v)
                    .expect("vertex from self.vertices() always exists")
                    == 1
            })
            .collect()
    }

    /// Returns the number of arcs in a shortest path from `from` to `to`
    pub fn shortest_path_length(&self, from: &str, to: &str) -> Result<Option<usize>, GraphError> {
        if !self.has_vertex(from) {
            return Err(GraphError::VertexNotFound(from.to_string()));
        }
        if !self.has_vertex(to) {
            return Err(GraphError::VertexNotFound(to.to_string()));
        }
        if from == to {
            return Ok(Some(0));
        }

        // BFS
        let mut visited: HashSet<&str> = HashSet::new();
        visited.insert(from);
        let mut queue: VecDeque<(&str, usize)> = VecDeque::new();
        queue.push_back((from, 0));

        while let Some((current, dist)) = queue.pop_front() {
            for neighbor in self.neighbors(current)? {
                if neighbor == to {
                    return Ok(Some(dist + 1));
                }
                if visited.insert(neighbor) {
                    queue.push_back((neighbor, dist + 1));
                }
            }
        }
        Ok(None)
    }

    /// Returns a copy of the graph with all odd-degree vertices removed.
    pub fn remove_odd_degree_vertices(&self) -> Self {
        let odd_degree_vertices: Vec<&str> = self
            .vertices()
            .into_iter()
            .filter(|v| {
                self.degree(v)
                    .expect("vertex from self.vertices() always exists")
                    % 2
                    == 1
            })
            .collect();

        let mut result = self.clone();
        for v in odd_degree_vertices {
            result
                .remove_vertex(v)
                .expect("vertex from self.vertices() always exists");
        }
        result
    }

    /// Depth-first search from `start` that appends each vertex to
    /// `finish_order` after all of its neighbors have been visited
    /// (post-order), as required by the first pass of Kosaraju's algorithm.
    fn dfs_finish_order<'a>(
        &'a self,
        start: &'a str,
        visited: &mut HashSet<&'a str>,
        finish_order: &mut Vec<&'a str>,
    ) {
        visited.insert(start);
        for neighbor in self
            .neighbors(start)
            .expect("vertex from self.vertices() always exists")
        {
            if !visited.contains(neighbor) {
                self.dfs_finish_order(neighbor, visited, finish_order);
            }
        }
        finish_order.push(start);
    }

    /// Builds the adjacency list of the reversed graph.
    fn reverse_adjacency(&self) -> HashMap<&str, Vec<&str>> {
        let mut reverse: HashMap<&str, Vec<&str>> = self
            .vertices()
            .into_iter()
            .map(|v| (v, Vec::new()))
            .collect();
        for from in self.vertices() {
            for to in self
                .neighbors(from)
                .expect("vertex from self.vertices() always exists")
            {
                reverse.get_mut(to).unwrap().push(from);
            }
        }
        reverse
    }

    /// Returns the strongly connected components of the graph with Kosaraju's algorithm.
    pub fn strongly_connected_components(&self) -> Vec<Vec<&str>> {
        let mut visited: HashSet<&str> = HashSet::new();
        let mut finish_order: Vec<&str> = Vec::new();
        for v in self.vertices() {
            if !visited.contains(v) {
                self.dfs_finish_order(v, &mut visited, &mut finish_order);
            }
        }

        let reverse_adjacency = self.reverse_adjacency();
        let mut visited: HashSet<&str> = HashSet::new();
        let mut components: Vec<Vec<&str>> = Vec::new();
        for &v in finish_order.iter().rev() {
            if visited.contains(v) {
                continue;
            }
            let mut component = Vec::new();
            let mut stack = vec![v];
            while let Some(current) = stack.pop() {
                if !visited.insert(current) {
                    continue;
                }
                component.push(current);
                for &next in &reverse_adjacency[current] {
                    if !visited.contains(next) {
                        stack.push(next);
                    }
                }
            }
            component.sort_unstable();
            components.push(component);
        }
        components
    }

    /// Returns a minimum spanning tree of the graph, built with Prim's algorithm.
    pub fn minimum_spanning_tree(&self) -> Result<Self, GraphError> {
        if self.directed {
            return Err(GraphError::InvalidOperation(
                "minimum spanning tree requires an undirected graph".to_string(),
            ));
        }

        let vertices = self.vertices();
        let mut mst = Graph::new(false);
        for &v in &vertices {
            mst.add_vertex(v)
                .expect("vertex names from self.vertices() are unique");
        }

        let Some(&start) = vertices.first() else {
            return Ok(mst);
        };

        let mut visited: HashSet<&str> = HashSet::new();
        visited.insert(start);
        let mut heap: BinaryHeap<MstEdge> = BinaryHeap::new();
        self.push_frontier_edges(start, &visited, &mut heap)?;

        while visited.len() < vertices.len() {
            let Some(MstEdge {
                weight,
                from,
                to,
                label,
            }) = heap.pop()
            else {
                return Err(GraphError::InvalidOperation(format!(
                    "graph is not connected: no edge reaches the rest of the graph from the tree built so far (started at '{start}')"
                )));
            };
            if visited.contains(to) {
                continue;
            }
            visited.insert(to);
            mst.add_edge(from, to, Some(weight), label)
                .expect("from/to are distinct vertices and the edge is new");
            self.push_frontier_edges(to, &visited, &mut heap)?;
        }

        Ok(mst)
    }

    fn push_frontier_edges<'a>(
        &'a self,
        from: &'a str,
        visited: &HashSet<&'a str>,
        heap: &mut BinaryHeap<MstEdge<'a>>,
    ) -> Result<(), GraphError> {
        for to in self.neighbors(from)? {
            if visited.contains(to) {
                continue;
            }
            let data = self
                .edge_data(from, to)
                .expect("neighbor comes from an edge that exists");
            let weight = data.weight.ok_or_else(|| {
                GraphError::InvalidOperation(format!(
                    "edge '{from}'-'{to}' has no weight; minimum spanning tree requires weighted edges"
                ))
            })?;
            heap.push(MstEdge {
                weight,
                from,
                to,
                label: data.label.clone(),
            });
        }
        Ok(())
    }

    /// Finds the shortest path from `from` to `to` using Dijkstra's algorithm.
    pub fn dijkstra<'a>(
        &'a self,
        from: &'a str,
        to: &'a str,
    ) -> Result<Option<(Vec<&'a str>, f64)>, GraphError> {
        if !self.has_vertex(from) {
            return Err(GraphError::VertexNotFound(from.to_string()));
        }
        if !self.has_vertex(to) {
            return Err(GraphError::VertexNotFound(to.to_string()));
        }
        if from == to {
            return Ok(Some((vec![from], 0.0)));
        }

        let mut distances: HashMap<&str, f64> = HashMap::new();
        let mut previous: HashMap<&str, &str> = HashMap::new();

        for vertex in self.vertices() {
            distances.insert(vertex, f64::INFINITY);
        }
        distances.insert(from, 0.0);

        let mut heap: BinaryHeap<DijkstraState> = BinaryHeap::new();
        heap.push(DijkstraState {
            distance: 0.0,
            vertex: from,
        });
        while let Some(state) = heap.pop() {
            let current = state.vertex;
            let current_distance = state.distance;
            if current_distance > distances[current] {
                continue;
            }
            if current == to {
                break;
            }
            for neighbor in self.neighbors(current)? {
                let edge = self
                    .edge_data(current, neighbor)
                    .expect("neighbor comes from an edge that exists");
                let weight = edge.weight.ok_or_else(|| {
                    GraphError::InvalidOperation(format!(
                        "edge '{current}'-'{neighbor}' has no weight"
                    ))
                })?;
                if !weight.is_finite() || weight < 0.0 {
                    return Err(GraphError::InvalidOperation(format!(
                        "edge '{current}'-'{neighbor}' has an invalid weight"
                    )));
                }
                let new_distance = current_distance + weight;
                if new_distance < distances[neighbor] {
                    distances.insert(neighbor, new_distance);
                    previous.insert(neighbor, current);

                    heap.push(DijkstraState {
                        distance: new_distance,
                        vertex: neighbor,
                    });
                }
            }
        }

        let distance = distances[to];
        if distance == f64::INFINITY {
            return Ok(None);
        }

        let mut path = vec![to];
        let mut current = to;
        while current != from {
            current = *previous.get(current).ok_or_else(|| {
                GraphError::InvalidOperation("failed to reconstruct shortest path".to_string())
            })?;

            path.push(current);
        }
        path.reverse();
        Ok(Some((path, distance)))
    }

    /// Finds paths from `u1` and `u2` to `to` using Bellman-Ford's algorithm.
    pub fn bellman_ford<'a>(
        &'a self,
        u1: &'a str,
        u2: &'a str,
        to: &'a str,
    ) -> Result<[ShortestPathResult<'a>; 2], GraphError> {
        for vertex in [u1, u2, to] {
            if !self.has_vertex(vertex) {
                return Err(GraphError::VertexNotFound(vertex.to_string()));
            }
        }

        let reversed = self.reverse_adjacency();
        let mut edges = Vec::new();
        for u in self.vertices() {
            for &v in &reversed[u] {
                let weight = self.adjacency[v][u]
                    .weight
                    .filter(|w| w.is_finite())
                    .ok_or_else(|| {
                        GraphError::InvalidOperation(format!(
                            "edge '{v}' -> '{u}' requires a finite weight"
                        ))
                    })?;
                edges.push((u, v, weight));
            }
        }
        let mut distances: HashMap<&str, f64> = self
            .vertices()
            .into_iter()
            .map(|v| (v, f64::INFINITY))
            .collect();
        let mut previous = HashMap::new();
        distances.insert(to, 0.0);

        for _ in 1..self.vertex_count() {
            let mut changed = false;
            for &(u, v, weight) in &edges {
                if distances[u] == f64::INFINITY {
                    continue;
                }
                let candidate = distances[u] + weight;
                if !candidate.is_finite() {
                    return Err(GraphError::InvalidOperation(
                        "path weight overflow".to_string(),
                    ));
                }
                if candidate < distances[v] {
                    distances.insert(v, candidate);
                    previous.insert(v, u);
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }

        let mut affected = HashSet::new();
        let mut queue = VecDeque::new();
        for &(u, v, weight) in &edges {
            if distances[u] != f64::INFINITY
                && distances[u] + weight < distances[v]
                && affected.insert(v)
            {
                queue.push_back(v);
            }
        }
        while let Some(u) = queue.pop_front() {
            for &v in &reversed[u] {
                if affected.insert(v) {
                    queue.push_back(v);
                }
            }
        }
        Ok([u1, u2].map(|from| {
            if affected.contains(from) {
                return Err(GraphError::InvalidOperation(format!(
                    "no shortest path from '{from}' to '{to}': a negative cycle affects the path"
                )));
            }
            let distance = distances[from];
            if distance == f64::INFINITY {
                return Ok(None);
            }
            let mut path = vec![from];
            let mut current = from;
            while current != to {
                current = previous[current];
                path.push(current);
            }
            Ok(Some((path, distance)))
        }))
    }

    /// Returns sorted vertices whose shortest distance to `to` is strictly greater than `n`.
    pub fn n_periphery(&self, to: &str, n: f64) -> Result<Vec<&str>, GraphError> {
        if !self.has_vertex(to) {
            return Err(GraphError::VertexNotFound(to.to_string()));
        }
        if !n.is_finite() {
            return Err(GraphError::InvalidOperation("N must be finite".to_string()));
        }

        let vertices = self.vertices();
        let indices: HashMap<&str, usize> = vertices
            .iter()
            .enumerate()
            .map(|(i, &vertex)| (vertex, i))
            .collect();
        let size = vertices.len();
        let mut distances = vec![vec![f64::INFINITY; size]; size];
        for (i, &from) in vertices.iter().enumerate() {
            distances[i][i] = 0.0;
            for (neighbor, edge) in &self.adjacency[from] {
                let weight = edge.weight.filter(|w| w.is_finite()).ok_or_else(|| {
                    GraphError::InvalidOperation(format!(
                        "edge '{from}' -> '{neighbor}' requires a finite weight"
                    ))
                })?;
                let j = indices[neighbor.as_str()];
                distances[i][j] = distances[i][j].min(weight);
            }
        }

        for k in 0..size {
            for i in 0..size {
                if distances[i][k] == f64::INFINITY {
                    continue;
                }
                for j in 0..size {
                    if distances[k][j] == f64::INFINITY {
                        continue;
                    }
                    let candidate = distances[i][k] + distances[k][j];
                    if !candidate.is_finite() {
                        return Err(GraphError::InvalidOperation(
                            "path weight overflow".to_string(),
                        ));
                    }
                    if candidate < distances[i][j] {
                        distances[i][j] = candidate;
                    }
                }
            }
        }

        let target = indices[to];
        let negative_cycles: Vec<usize> = (0..size)
            .filter(|&k| distances[k][k] < 0.0 && distances[k][target] != f64::INFINITY)
            .collect();
        Ok(vertices
            .into_iter()
            .enumerate()
            .filter(|&(i, _)| {
                distances[i][target] > n
                    && !negative_cycles
                        .iter()
                        .any(|&k| distances[i][k] != f64::INFINITY)
            })
            .map(|(_, vertex)| vertex)
            .collect())
    }

    /// Finds the maximum flow from `source` to `sink` using Edmonds-Karp.
    pub fn max_flow(&self, source: &str, sink: &str) -> Result<f64, GraphError> {
        for vertex in [source, sink] {
            if !self.has_vertex(vertex) {
                return Err(GraphError::VertexNotFound(vertex.to_string()));
            }
        }
        if !self.directed {
            return Err(GraphError::InvalidOperation(
                "maximum flow requires a directed graph".to_string(),
            ));
        }
        if source == sink {
            return Err(GraphError::InvalidOperation(
                "source and sink must be different vertices".to_string(),
            ));
        }

        let vertices = self.vertices();
        let indices: HashMap<&str, usize> = vertices
            .iter()
            .enumerate()
            .map(|(i, &vertex)| (vertex, i))
            .collect();
        let mut residual: Vec<Vec<ResidualEdge>> =
            (0..vertices.len()).map(|_| Vec::new()).collect();
        for edge in self.edge_list() {
            let capacity = edge
                .weight
                .filter(|w| w.is_finite() && *w >= 0.0)
                .ok_or_else(|| {
                    GraphError::InvalidOperation(format!(
                        "edge '{}' -> '{}' requires a finite nonnegative capacity",
                        edge.from, edge.to
                    ))
                })?;
            let from = indices[edge.from.as_str()];
            let to = indices[edge.to.as_str()];
            if from == to {
                continue;
            }
            let forward = residual[from].len();
            let reverse = residual[to].len();
            residual[from].push(ResidualEdge {
                to,
                reverse,
                capacity,
            });
            residual[to].push(ResidualEdge {
                to: from,
                reverse: forward,
                capacity: 0.0,
            });
        }

        let source = indices[source];
        let sink = indices[sink];
        let mut total = 0.0;
        loop {
            let mut previous = vec![None; vertices.len()];
            let mut queue = VecDeque::from([source]);
            previous[source] = Some((source, 0));
            'bfs: while let Some(from) = queue.pop_front() {
                for (index, edge) in residual[from].iter().enumerate() {
                    if edge.capacity > 0.0 && previous[edge.to].is_none() {
                        previous[edge.to] = Some((from, index));
                        if edge.to == sink {
                            break 'bfs;
                        }
                        queue.push_back(edge.to);
                    }
                }
            }
            if previous[sink].is_none() {
                return Ok(total);
            }

            let mut amount = f64::INFINITY;
            let mut current = sink;
            while current != source {
                let (from, index) = previous[current].expect("BFS found a path");
                amount = amount.min(residual[from][index].capacity);
                current = from;
            }
            total += amount;
            if !total.is_finite() {
                return Err(GraphError::InvalidOperation(
                    "maximum flow overflow".to_string(),
                ));
            }
            current = sink;
            while current != source {
                let (from, index) = previous[current].expect("BFS found a path");
                let reverse = residual[from][index].reverse;
                residual[from][index].capacity -= amount;
                residual[current][reverse].capacity += amount;
                current = from;
            }
        }
    }

    /// Creates a list of edges from adjacency list.
    pub fn edge_list(&self) -> Vec<Edge> {
        let mut edges = Vec::new();
        for from in self.vertices() {
            let neighbors = &self.adjacency[from];
            let mut to_names: Vec<&String> = neighbors.keys().collect();
            to_names.sort_unstable();
            for to in to_names {
                if !self.directed && from > to.as_str() {
                    // In undirected graph edge (to, from) will be already processed
                    continue;
                }
                let data = &neighbors[to];
                edges.push(Edge {
                    from: from.to_string(),
                    to: to.clone(),
                    weight: data.weight,
                    label: data.label.clone(),
                });
            }
        }
        edges
    }
}

impl Graph {
    pub fn add_vertex(&mut self, name: &str) -> Result<(), GraphError> {
        if self.adjacency.contains_key(name) {
            return Err(GraphError::VertexAlreadyExists(name.to_string()));
        }
        self.adjacency.insert(name.to_string(), HashMap::new());
        Ok(())
    }

    pub fn remove_vertex(&mut self, name: &str) -> Result<(), GraphError> {
        if self.adjacency.remove(name).is_none() {
            return Err(GraphError::VertexNotFound(name.to_string()));
        }
        for neighbors in self.adjacency.values_mut() {
            neighbors.remove(name);
        }
        Ok(())
    }

    pub fn add_edge(
        &mut self,
        from: &str,
        to: &str,
        weight: Option<f64>,
        label: Option<String>,
    ) -> Result<(), GraphError> {
        if !self.has_vertex(from) {
            return Err(GraphError::VertexNotFound(from.to_string()));
        }
        if !self.has_vertex(to) {
            return Err(GraphError::VertexNotFound(to.to_string()));
        }
        if self.has_edge(from, to) {
            return Err(GraphError::EdgeAlreadyExists(
                from.to_string(),
                to.to_string(),
            ));
        }

        let forward = EdgeData {
            weight,
            label: label.clone(),
        };
        self.adjacency
            .get_mut(from)
            .unwrap()
            .insert(to.to_string(), forward);

        if !self.directed && from != to {
            let backward = EdgeData { weight, label };
            self.adjacency
                .get_mut(to)
                .unwrap()
                .insert(from.to_string(), backward);
        }
        Ok(())
    }

    pub fn remove_edge(&mut self, from: &str, to: &str) -> Result<(), GraphError> {
        if !self.has_vertex(from) {
            return Err(GraphError::VertexNotFound(from.to_string()));
        }
        if !self.has_vertex(to) {
            return Err(GraphError::VertexNotFound(to.to_string()));
        }
        if self.adjacency.get_mut(from).unwrap().remove(to).is_none() {
            return Err(GraphError::EdgeNotFound(from.to_string(), to.to_string()));
        }
        if !self.directed && from != to {
            self.adjacency.get_mut(to).unwrap().remove(from);
        }
        Ok(())
    }
}

/// Prints adjacency list in a human-readable format.
impl fmt::Display for Graph {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(
            f,
            "Graph ({}), vertices: {}, edges: {}",
            if self.directed {
                "directed"
            } else {
                "undirected"
            },
            self.vertex_count(),
            self.edge_count(),
        )?;
        for v in self.vertices() {
            let neighbors = &self.adjacency[v];
            if neighbors.is_empty() {
                writeln!(f, "  {v}: (isolated)")?;
                continue;
            }
            let mut to_names: Vec<&String> = neighbors.keys().collect();
            to_names.sort_unstable();
            let items: Vec<String> = to_names
                .into_iter()
                .map(|to| {
                    let d = &neighbors[to];
                    match (d.weight, &d.label) {
                        (None, None) => to.clone(),
                        (Some(w), None) => format!("{to} [weight = {w}]"),
                        (None, Some(l)) => format!("{to} [label = {l}]"),
                        (Some(w), Some(l)) => format!("{to} [weight = {w}, label = {l}]"),
                    }
                })
                .collect();
            writeln!(f, "  {v} -> {}", items.join(", "))?;
        }
        Ok(())
    }
}

impl Graph {
    pub fn print_adjacency_list(&self) {
        print!("{self}");
    }

    /// Exports graph to a file in a human-readable plain text format.
    pub fn save_to_file_text(&self, path: impl AsRef<Path>) -> Result<(), GraphError> {
        fs::write(path, self.to_string())?;
        Ok(())
    }

    /// Serializes graph to a reloadable string in format:
    /// `DIRECTED`/`UNDIRECTED`, then a line with all vertices separated by commas,
    /// then one line per edge: `from,to,weight,label` (`-` = no value).
    fn to_serialized_string(&self) -> String {
        let mut out = String::new();
        out.push_str(if self.directed {
            "DIRECTED\n"
        } else {
            "UNDIRECTED\n"
        });
        out.push_str(&self.vertices().join(","));
        out.push('\n');
        for e in self.edge_list() {
            let weight = e
                .weight
                .map(|w| w.to_string())
                .unwrap_or_else(|| "-".to_string());
            let label = e.label.unwrap_or_else(|| "-".to_string());
            out.push_str(&format!("{},{},{},{}\n", e.from, e.to, weight, label));
        }
        out
    }

    // Exports graph to a file in a reloadable format, described in `to_serialized_string`.
    pub fn save_to_file_serialized(&self, path: impl AsRef<Path>) -> Result<(), GraphError> {
        fs::write(path, self.to_serialized_string())?;
        Ok(())
    }

    /// Same as `save_to_file_serialized`, but writes to any `Write`
    /// (e.g., to reuse logic in module tests).
    #[cfg(test)]
    fn write_reloadable(&self, writer: &mut impl Write) -> io::Result<()> {
        writer.write_all(self.to_serialized_string().as_bytes())
    }
}

// Tests
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn max_flow_example_and_graph_preservation() {
        let g = Graph::parse(include_str!("../data/max_flow.txt")).unwrap();
        let before = g.to_serialized_string();
        assert_eq!(g.max_flow("A", "F").unwrap(), 23.0);
        assert_eq!(g.max_flow("A", "F").unwrap(), 23.0);
        assert_eq!(g.max_flow("F", "A").unwrap(), 0.0);
        assert_eq!(g.to_serialized_string(), before);
    }

    #[test]
    fn max_flow_cancels_previous_flow_with_antiparallel_edges() {
        let g = Graph::from_edges(
            true,
            &[
                ("s", "a", Some(1.0), None),
                ("s", "b", Some(1.0), None),
                ("a", "c", Some(1.0), None),
                ("a", "d", Some(1.0), None),
                ("b", "c", Some(1.0), None),
                ("c", "a", Some(0.25), None),
                ("c", "t", Some(1.0), None),
                ("d", "t", Some(1.0), None),
            ],
        )
        .unwrap();
        assert_eq!(g.max_flow("s", "t").unwrap(), 2.0);
    }

    #[test]
    fn max_flow_handles_fractional_capacities_zero_edges_and_self_loops() {
        let g = Graph::from_edges(
            true,
            &[
                ("s", "s", Some(100.0), None),
                ("s", "a", Some(0.1), None),
                ("a", "t", Some(0.1), None),
                ("s", "t", Some(0.2), None),
                ("s", "b", Some(0.0), None),
                ("b", "t", Some(10.0), None),
                ("t", "t", Some(100.0), None),
            ],
        )
        .unwrap();
        assert!((g.max_flow("s", "t").unwrap() - 0.3).abs() < 1e-12);
        let g = Graph::from_edges(true, &[("s", "t", Some(1e-20), None)]).unwrap();
        assert_eq!(g.max_flow("s", "t").unwrap(), 1e-20);
        let g = Graph::with_vertices(true, &["s", "t"]);
        assert_eq!(g.max_flow("s", "t").unwrap(), 0.0);
    }

    #[test]
    fn max_flow_rejects_invalid_arguments_and_capacities() {
        let g = Graph::with_vertices(true, &["s", "t"]);
        for (source, sink) in [("missing", "t"), ("s", "missing")] {
            assert!(matches!(
                g.max_flow(source, sink),
                Err(GraphError::VertexNotFound(_))
            ));
        }
        assert!(matches!(
            g.max_flow("s", "s"),
            Err(GraphError::InvalidOperation(_))
        ));
        let g = Graph::with_vertices(false, &["s", "t"]);
        assert!(matches!(
            g.max_flow("s", "t"),
            Err(GraphError::InvalidOperation(_))
        ));
        for capacity in [
            None,
            Some(-1.0),
            Some(f64::NAN),
            Some(f64::INFINITY),
            Some(f64::NEG_INFINITY),
        ] {
            let mut g = Graph::with_vertices(true, &["s", "t", "isolated"]);
            g.add_edge("isolated", "isolated", capacity, None).unwrap();
            assert!(matches!(
                g.max_flow("s", "t"),
                Err(GraphError::InvalidOperation(_))
            ));
        }
    }

    #[test]
    fn max_flow_reports_overflow() {
        let g = Graph::from_edges(
            true,
            &[
                ("s", "a", Some(f64::MAX), None),
                ("a", "t", Some(f64::MAX), None),
                ("s", "t", Some(f64::MAX), None),
            ],
        )
        .unwrap();
        assert!(matches!(
            g.max_flow("s", "t"),
            Err(GraphError::InvalidOperation(_))
        ));
    }

    #[test]
    fn max_flow_matches_minimum_cut_on_all_four_vertex_unit_networks() {
        let vertices = ["s", "a", "b", "t"];
        let edges: Vec<_> = (0..4)
            .flat_map(|from| {
                (0..4)
                    .filter(move |&to| from != to)
                    .map(move |to| (from, to))
            })
            .collect();
        for mask in 0..(1 << edges.len()) {
            let mut g = Graph::with_vertices(true, &vertices);
            for (bit, &(from, to)) in edges.iter().enumerate() {
                if mask & (1 << bit) != 0 {
                    g.add_edge(vertices[from], vertices[to], Some(1.0), None)
                        .unwrap();
                }
            }
            let min_cut = (0..4)
                .map(|subset| {
                    let inside = [true, subset & 1 != 0, subset & 2 != 0, false];
                    edges
                        .iter()
                        .enumerate()
                        .filter(|&(bit, &(from, to))| {
                            mask & (1 << bit) != 0 && inside[from] && !inside[to]
                        })
                        .count()
                })
                .min()
                .unwrap();
            assert_eq!(
                g.max_flow("s", "t").unwrap(),
                min_cut as f64,
                "network {mask}"
            );
        }
    }

    #[test]
    fn n_periphery_uses_shortest_incoming_distances_and_strict_threshold() {
        let mut g = Graph::from_edges(
            true,
            &[
                ("a", "target", Some(10.0), None),
                ("a", "b", Some(4.0), None),
                ("b", "target", Some(-2.0), None),
                ("c", "target", Some(2.5), None),
                ("target", "out", Some(1.0), None),
            ],
        )
        .unwrap();
        g.add_vertex("isolated").unwrap();
        assert_eq!(
            g.n_periphery("target", 2.0).unwrap(),
            vec!["c", "isolated", "out"]
        );
        assert_eq!(
            g.n_periphery("target", -1.0).unwrap(),
            vec!["a", "c", "isolated", "out", "target"]
        );
    }

    #[test]
    fn n_periphery_excludes_only_routes_affected_by_negative_cycles() {
        let g = Graph::from_edges(
            true,
            &[
                ("bad", "a", Some(1.0), None),
                ("a", "b", Some(-2.0), None),
                ("b", "a", Some(1.0), None),
                ("b", "target", Some(100.0), None),
                ("bad", "target", Some(20.0), None),
                ("good", "target", Some(5.0), None),
                ("good", "dead", Some(1.0), None),
                ("dead", "dead", Some(-1.0), None),
                ("separate", "separate", Some(-1.0), None),
                ("separate", "target", Some(1.0), None),
            ],
        )
        .unwrap();
        assert_eq!(g.n_periphery("target", 0.0).unwrap(), vec!["dead", "good"]);
    }

    #[test]
    fn n_periphery_handles_undirected_graphs() {
        let mut g = Graph::from_edges(
            false,
            &[("a", "b", Some(2.0), None), ("b", "c", Some(3.0), None)],
        )
        .unwrap();
        g.add_vertex("isolated").unwrap();
        assert_eq!(g.n_periphery("a", 2.0).unwrap(), vec!["c", "isolated"]);

        g.add_edge("a", "c", Some(-1.0), None).unwrap();
        assert_eq!(g.n_periphery("a", -100.0).unwrap(), vec!["isolated"]);
    }

    #[test]
    fn n_periphery_handles_self_loops_and_empty_results() {
        let g = Graph::with_vertices(true, &["a"]);
        assert!(g.n_periphery("a", 0.0).unwrap().is_empty());
        assert_eq!(g.n_periphery("a", -1.0).unwrap(), vec!["a"]);
        let g = Graph::from_edges(true, &[("a", "a", Some(5.0), None)]).unwrap();
        assert!(g.n_periphery("a", 0.0).unwrap().is_empty());
        let g = Graph::from_edges(true, &[("a", "a", Some(-1.0), None)]).unwrap();
        assert!(g.n_periphery("a", -100.0).unwrap().is_empty());
    }

    #[test]
    fn n_periphery_rejects_invalid_input() {
        let g = Graph::with_vertices(true, &["a"]);
        assert!(matches!(
            g.n_periphery("missing", 0.0),
            Err(GraphError::VertexNotFound(_))
        ));
        assert!(matches!(
            Graph::new(true).n_periphery("missing", 0.0),
            Err(GraphError::VertexNotFound(_))
        ));
        for n in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert!(matches!(
                g.n_periphery("a", n),
                Err(GraphError::InvalidOperation(_))
            ));
        }
        for weight in [
            None,
            Some(f64::NAN),
            Some(f64::INFINITY),
            Some(f64::NEG_INFINITY),
        ] {
            let g = Graph::from_edges(true, &[("a", "b", weight, None)]).unwrap();
            assert!(matches!(
                g.n_periphery("a", 0.0),
                Err(GraphError::InvalidOperation(_))
            ));
        }
    }

    #[test]
    fn n_periphery_reports_path_weight_overflow() {
        let g = Graph::from_edges(
            true,
            &[
                ("a", "b", Some(f64::MAX), None),
                ("b", "c", Some(f64::MAX), None),
            ],
        )
        .unwrap();
        assert!(matches!(
            g.n_periphery("c", 0.0),
            Err(GraphError::InvalidOperation(_))
        ));
    }

    #[test]
    fn bellman_ford_returns_both_paths() {
        let g = Graph::from_edges(
            true,
            &[
                ("u1", "a", Some(4.0), None),
                ("u2", "a", Some(1.0), None),
                ("a", "v", Some(-3.0), None),
                ("u1", "v", Some(5.0), None),
            ],
        )
        .unwrap();
        let [first, second] = g.bellman_ford("u1", "u2", "v").unwrap();
        assert_eq!(first.unwrap(), Some((vec!["u1", "a", "v"], 1.0)));
        assert_eq!(second.unwrap(), Some((vec!["u2", "a", "v"], -2.0)));
        let [first, second] = g.bellman_ford("v", "v", "u1").unwrap();
        assert_eq!(first.unwrap(), None);
        assert_eq!(second.unwrap(), None);
        for args in [
            ("missing", "u2", "v"),
            ("u1", "missing", "v"),
            ("u1", "u2", "missing"),
        ] {
            assert!(matches!(
                g.bellman_ford(args.0, args.1, args.2),
                Err(GraphError::VertexNotFound(_))
            ));
        }
    }

    #[test]
    fn bellman_ford_reports_negative_cycle_per_source() {
        let mut g = Graph::from_edges(
            true,
            &[
                ("bad", "a", Some(0.0), None),
                ("a", "a", Some(-1.0), None),
                ("a", "v", Some(1.0), None),
                ("good", "v", Some(3.0), None),
            ],
        )
        .unwrap();
        g.add_vertex("isolated").unwrap();
        let [bad, good] = g.bellman_ford("bad", "good", "v").unwrap();
        assert!(matches!(bad, Err(GraphError::InvalidOperation(_))));
        assert_eq!(good.unwrap(), Some((vec!["good", "v"], 3.0)));
        let [isolated, same] = g.bellman_ford("isolated", "v", "v").unwrap();
        assert_eq!(isolated.unwrap(), None);
        assert_eq!(same.unwrap(), Some((vec!["v"], 0.0)));
        let [same, unreachable] = g.bellman_ford("v", "v", "a").unwrap();
        assert_eq!(same.unwrap(), None);
        assert_eq!(unreachable.unwrap(), None);
    }

    #[test]
    fn bellman_ford_undirected_edges_and_negative_self_loop() {
        let g = Graph::from_edges(false, &[("a", "b", Some(2.0), None)]).unwrap();
        let [first, second] = g.bellman_ford("b", "a", "a").unwrap();
        assert_eq!(first.unwrap(), Some((vec!["b", "a"], 2.0)));
        assert_eq!(second.unwrap(), Some((vec!["a"], 0.0)));
        let g = Graph::from_edges(false, &[("a", "b", Some(-2.0), None)]).unwrap();
        assert!(
            g.bellman_ford("a", "b", "b")
                .unwrap()
                .into_iter()
                .all(|r| r.is_err())
        );
        let g = Graph::from_edges(true, &[("a", "a", Some(-1.0), None)]).unwrap();
        assert!(
            g.bellman_ford("a", "a", "a")
                .unwrap()
                .into_iter()
                .all(|r| r.is_err())
        );
    }

    #[test]
    fn bellman_ford_rejects_invalid_weights() {
        for weight in [
            None,
            Some(f64::NAN),
            Some(f64::INFINITY),
            Some(f64::NEG_INFINITY),
        ] {
            let g = Graph::from_edges(true, &[("a", "b", weight, None)]).unwrap();
            assert!(g.bellman_ford("a", "b", "b").is_err());
        }
    }

    #[test]
    fn new_graph_is_empty() {
        let g = Graph::default();
        assert_eq!(g.vertex_count(), 0);
        assert!(!g.is_directed());
    }

    #[test]
    fn add_and_remove_vertex() {
        let mut g = Graph::new(true);
        g.add_vertex("A").unwrap();
        assert!(g.has_vertex("A"));
        assert!(matches!(
            g.add_vertex("A"),
            Err(GraphError::VertexAlreadyExists(_))
        ));

        g.remove_vertex("A").unwrap();
        assert!(!g.has_vertex("A"));
        assert!(matches!(
            g.remove_vertex("A"),
            Err(GraphError::VertexNotFound(_))
        ));
    }

    #[test]
    fn undirected_edge_is_symmetric() {
        let mut g = Graph::with_vertices(false, &["A", "B"]);
        g.add_edge("A", "B", Some(2.5), None).unwrap();
        assert!(g.has_edge("A", "B"));
        assert!(g.has_edge("B", "A"));
        assert_eq!(g.edge_list().len(), 1);

        g.remove_edge("B", "A").unwrap();
        assert!(!g.has_edge("A", "B"));
        assert!(!g.has_edge("B", "A"));
    }

    #[test]
    fn directed_edge_is_one_way() {
        let mut g = Graph::with_vertices(true, &["A", "B"]);
        g.add_edge("A", "B", None, None).unwrap();
        assert!(g.has_edge("A", "B"));
        assert!(!g.has_edge("B", "A"));
    }

    #[test]
    fn self_loop_counted_once() {
        let mut g = Graph::with_vertices(false, &["A"]);
        g.add_edge("A", "A", Some(1.0), Some("loop".to_string()))
            .unwrap();
        assert_eq!(g.edge_list().len(), 1);
    }

    #[test]
    fn removing_vertex_removes_incident_edges() {
        let mut g = Graph::from_edges(
            true,
            &[
                ("A", "B", None, None),
                ("B", "C", None, None),
                ("C", "A", None, None),
            ],
        )
        .unwrap();
        g.remove_vertex("B").unwrap();
        assert!(!g.has_vertex("B"));
        assert!(!g.has_edge("A", "B"));
        assert!(!g.has_edge("B", "C"));
        assert!(g.has_edge("C", "A"));
    }

    #[test]
    fn add_edge_rejects_missing_vertices_and_duplicates() {
        let mut g = Graph::with_vertices(true, &["A", "B"]);
        assert!(matches!(
            g.add_edge("A", "X", None, None),
            Err(GraphError::VertexNotFound(_))
        ));
        g.add_edge("A", "B", None, None).unwrap();
        assert!(matches!(
            g.add_edge("A", "B", None, None),
            Err(GraphError::EdgeAlreadyExists(_, _))
        ));
    }

    #[test]
    fn clone_is_a_deep_copy() {
        let mut original = Graph::with_vertices(false, &["A", "B"]);
        original.add_edge("A", "B", Some(1.0), None).unwrap();

        let mut copy = original.clone();
        copy.add_vertex("C").unwrap();

        assert!(!original.has_vertex("C"));
        assert_eq!(original.vertex_count(), 2);
        assert_eq!(copy.vertex_count(), 3);
    }

    #[test]
    fn save_and_reload_roundtrip() {
        let mut original = Graph::from_edges(
            true,
            &[
                ("A", "B", Some(3.0), Some("road".to_string()).as_deref()),
                ("B", "C", None, None),
            ],
        )
        .unwrap();
        original.add_vertex("D").unwrap();

        let mut buf = Vec::new();
        original.write_reloadable(&mut buf).unwrap();
        let text = String::from_utf8(buf).unwrap();

        let reloaded = Graph::parse(&text).unwrap();
        assert_eq!(reloaded.is_directed(), original.is_directed());
        assert_eq!(reloaded.vertices(), original.vertices());
        assert_eq!(reloaded.edge_list(), original.edge_list());
    }

    #[test]
    fn common_neighbors_finds_shared_vertices() {
        let g = Graph::from_edges(
            false,
            &[
                ("A", "C", None, None),
                ("B", "C", None, None),
                ("A", "D", None, None),
                ("B", "E", None, None),
            ],
        )
        .unwrap();
        assert_eq!(g.common_neighbors("A", "B").unwrap(), vec!["C"]);
        assert!(g.common_neighbors("A", "E").unwrap().is_empty());
        assert!(matches!(
            g.common_neighbors("A", "X"),
            Err(GraphError::VertexNotFound(_))
        ));
    }

    #[test]
    fn leaves_undirected_are_degree_one_vertices() {
        let g =
            Graph::from_edges(false, &[("A", "B", None, None), ("B", "C", None, None)]).unwrap();
        assert_eq!(g.leaves(), vec!["A", "C"]);
    }

    #[test]
    fn leaves_directed_use_total_degree() {
        let g = Graph::from_edges(true, &[("A", "B", None, None), ("B", "C", None, None)]).unwrap();
        assert_eq!(g.leaves(), vec!["A", "C"]);
    }

    #[test]
    fn isolated_vertex_is_not_a_leaf() {
        let g = Graph::with_vertices(false, &["A", "B", "C"]);
        assert!(g.leaves().is_empty());
    }

    #[test]
    fn remove_odd_degree_vertices_drops_only_odd_degree_ones() {
        let g = Graph::from_edges(
            false,
            &[
                ("A", "B", None, None),
                ("B", "C", None, None),
                ("C", "D", None, None),
                ("D", "A", None, None),
                ("C", "E", None, None),
            ],
        )
        .unwrap();

        let result = g.remove_odd_degree_vertices();
        assert_eq!(result.vertices(), vec!["A", "B", "D"]);
        assert!(result.has_edge("A", "B"));
        assert!(result.has_edge("D", "A"));
        assert!(!result.has_vertex("C"));
        assert!(!result.has_vertex("E"));
    }

    #[test]
    fn remove_odd_degree_vertices_keeps_vertices_turned_odd_by_removal() {
        let g =
            Graph::from_edges(false, &[("A", "B", None, None), ("B", "C", None, None)]).unwrap();

        let result = g.remove_odd_degree_vertices();
        assert_eq!(result.vertices(), vec!["B"]);
        assert_eq!(result.edge_count(), 0);
    }

    #[test]
    fn remove_odd_degree_vertices_keeps_graph_with_only_even_degrees() {
        let g = Graph::from_edges(
            false,
            &[
                ("A", "B", None, None),
                ("B", "C", None, None),
                ("C", "A", None, None),
            ],
        )
        .unwrap();
        let result = g.remove_odd_degree_vertices();
        assert_eq!(result.vertices(), g.vertices());
        assert_eq!(result.edge_list(), g.edge_list());
    }

    #[test]
    fn scc_directed_cycle_is_one_component() {
        let g = Graph::from_edges(
            true,
            &[
                ("A", "B", None, None),
                ("B", "C", None, None),
                ("C", "A", None, None),
            ],
        )
        .unwrap();
        let sccs = g.strongly_connected_components();
        assert_eq!(sccs.len(), 1);
        assert_eq!(sccs[0], vec!["A", "B", "C"]);
    }

    #[test]
    fn scc_dag_has_one_component_per_vertex() {
        let g = Graph::from_edges(true, &[("A", "B", None, None), ("B", "C", None, None)]).unwrap();
        let sccs = g.strongly_connected_components();
        assert_eq!(sccs.len(), 3);
    }

    #[test]
    fn scc_finds_multiple_components_and_connecting_bridge() {
        let g = Graph::from_edges(
            true,
            &[
                ("A", "B", None, None),
                ("B", "A", None, None),
                ("B", "C", None, None),
                ("C", "D", None, None),
                ("D", "C", None, None),
            ],
        )
        .unwrap();
        let mut sccs = g.strongly_connected_components();
        sccs.sort_unstable();
        assert_eq!(sccs, vec![vec!["A", "B"], vec!["C", "D"]]);
    }

    #[test]
    fn scc_undirected_matches_connected_components() {
        let mut g =
            Graph::from_edges(false, &[("A", "B", None, None), ("B", "C", None, None)]).unwrap();
        g.add_vertex("D").unwrap();
        let mut sccs = g.strongly_connected_components();
        sccs.sort_unstable();
        assert_eq!(sccs, vec![vec!["A", "B", "C"], vec!["D"]]);
    }

    #[test]
    fn mst_picks_the_two_cheapest_edges_of_a_triangle() {
        let g = Graph::from_edges(
            false,
            &[
                ("A", "B", Some(1.0), None),
                ("B", "C", Some(2.0), None),
                ("A", "C", Some(3.0), None),
            ],
        )
        .unwrap();
        let mst = g.minimum_spanning_tree().unwrap();
        assert_eq!(mst.edge_count(), 2);
        assert!(mst.has_edge("A", "B"));
        assert!(mst.has_edge("B", "C"));
        assert!(!mst.has_edge("A", "C"));
    }

    #[test]
    fn mst_rejects_directed_graph() {
        let g = Graph::from_edges(true, &[("A", "B", Some(1.0), None)]).unwrap();
        assert!(matches!(
            g.minimum_spanning_tree(),
            Err(GraphError::InvalidOperation(_))
        ));
    }

    #[test]
    fn mst_rejects_disconnected_graph() {
        let mut g = Graph::from_edges(false, &[("A", "B", Some(1.0), None)]).unwrap();
        g.add_vertex("C").unwrap();
        assert!(matches!(
            g.minimum_spanning_tree(),
            Err(GraphError::InvalidOperation(_))
        ));
    }

    #[test]
    fn mst_rejects_unweighted_edge_on_the_frontier() {
        let g = Graph::from_edges(false, &[("A", "B", None, None)]).unwrap();
        assert!(matches!(
            g.minimum_spanning_tree(),
            Err(GraphError::InvalidOperation(_))
        ));
    }

    #[test]
    fn dijkstra_finds_shortest_weighted_path() {
        let g = Graph::from_edges(
            true,
            &[
                ("A", "B", Some(4.0), None),
                ("A", "C", Some(1.5), None),
                ("C", "B", Some(1.0), None),
                ("B", "D", Some(2.0), None),
                ("C", "D", Some(5.0), None),
            ],
        )
        .unwrap();

        let (path, distance) = g.dijkstra("A", "D").unwrap().unwrap();

        assert_eq!(path, vec!["A", "C", "B", "D"]);
        assert!((distance - 4.5).abs() < 1e-10);
    }

    #[test]
    fn dijkstra_returns_none_when_unreachable() {
        let g = Graph::with_vertices(true, &["A", "B"]);

        assert_eq!(g.dijkstra("A", "B").unwrap(), None);
    }

    #[test]
    fn dijkstra_same_vertex_has_zero_distance() {
        let g = Graph::with_vertices(true, &["A"]);

        let (path, distance) = g.dijkstra("A", "A").unwrap().unwrap();

        assert_eq!(path, vec!["A"]);
        assert_eq!(distance, 0.0);
    }

    #[test]
    fn dijkstra_respects_edge_direction() {
        let g = Graph::from_edges(
            true,
            &[("A", "B", Some(2.0), None), ("B", "C", Some(3.0), None)],
        )
        .unwrap();

        assert_eq!(g.dijkstra("A", "C").unwrap().unwrap().1, 5.0);
        assert_eq!(g.dijkstra("C", "A").unwrap(), None);
    }

    #[test]
    fn dijkstra_rejects_negative_weights() {
        let g = Graph::from_edges(
            true,
            &[("A", "B", Some(2.0), None), ("B", "C", Some(-1.0), None)],
        )
        .unwrap();

        assert!(matches!(
            g.dijkstra("A", "C"),
            Err(GraphError::InvalidOperation(_))
        ));
    }

    #[test]
    fn dijkstra_rejects_unweighted_edges() {
        let g = Graph::from_edges(true, &[("A", "B", None, None)]).unwrap();

        assert!(matches!(
            g.dijkstra("A", "B"),
            Err(GraphError::InvalidOperation(_))
        ));
    }

    #[test]
    fn shortest_path_length_same_vertex_is_zero() {
        let g = Graph::with_vertices(false, &["A"]);
        assert_eq!(g.shortest_path_length("A", "A").unwrap(), Some(0));
    }

    #[test]
    fn shortest_path_length_counts_arcs_along_a_chain() {
        let g = Graph::from_edges(
            false,
            &[
                ("A", "B", None, None),
                ("B", "C", None, None),
                ("C", "D", None, None),
            ],
        )
        .unwrap();
        assert_eq!(g.shortest_path_length("A", "D").unwrap(), Some(3));
    }

    #[test]
    fn shortest_path_length_picks_the_shorter_of_two_routes() {
        let g = Graph::from_edges(
            false,
            &[
                ("A", "B", None, None),
                ("B", "C", None, None),
                ("A", "D", None, None),
                ("D", "E", None, None),
                ("E", "C", None, None),
            ],
        )
        .unwrap();
        assert_eq!(g.shortest_path_length("A", "C").unwrap(), Some(2));
    }

    #[test]
    fn shortest_path_length_respects_direction() {
        let g = Graph::from_edges(true, &[("A", "B", None, None), ("B", "C", None, None)]).unwrap();
        assert_eq!(g.shortest_path_length("A", "C").unwrap(), Some(2));
        assert_eq!(g.shortest_path_length("C", "A").unwrap(), None);
    }

    #[test]
    fn shortest_path_length_is_none_when_unreachable() {
        let g = Graph::with_vertices(false, &["A", "B"]);
        assert_eq!(g.shortest_path_length("A", "B").unwrap(), None);
    }

    #[test]
    fn shortest_path_length_rejects_missing_vertices() {
        let g = Graph::with_vertices(false, &["A"]);
        assert!(matches!(
            g.shortest_path_length("A", "X"),
            Err(GraphError::VertexNotFound(_))
        ));
        assert!(matches!(
            g.shortest_path_length("X", "A"),
            Err(GraphError::VertexNotFound(_))
        ));
    }

    #[test]
    fn parse_reports_errors_for_bad_input() {
        assert!(matches!(Graph::parse(""), Err(GraphError::Parse(_))));
        assert!(matches!(
            Graph::parse("DIRECTED\nA,B\nA,B,not-a-number,-\n"),
            Err(GraphError::Parse(_))
        ));
    }
}
