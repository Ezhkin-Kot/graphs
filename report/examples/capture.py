#!/usr/bin/env python3
"""Обновить протоколы CLI и локальные копии исходников и данных для отчёта. Запуск из любой директории."""
from pathlib import Path
import re
import shutil
import subprocess

ROOT = Path(__file__).resolve().parents[2]
GRAPH = ROOT / 'graph'
OUT = Path(__file__).resolve().parent
CASES = {
    '01-class': ('undirected_unweighted.txt', ['av K', 'ae J K 2 bridge', 'ae J K', 're J K', 'rv K', 'rv X', 'save /tmp/graphs-report-roundtrip.txt', 'load /tmp/graphs-report-roundtrip.txt', 'print']),
    '02-common': ('undirected_unweighted.txt', ['cn B C', 'cn A I', 'cn A X']),
    '03-leaves': ('with_leaves.txt', ['leaves']),
    '04-odd': ('odd_degree_removal_example.txt', ['print', 'rod', 'print']),
    '05-bfs': ('shortest_path_example.txt', ['sp-bfs A D', 'sp-bfs D A', 'sp-bfs A A', 'sp-bfs A G']),
    '06-scc': ('scc_example.txt', ['scc']),
    '07-mst': ('mst_exapmle.txt', ['mst', 'load data/undirected_weighted.txt', 'mst']),
    '08-dijkstra': ('dijkstra.txt', ['sp A H', 'sp A I', 'sp A A']),
    '09-bellman': ('bellman_ford.txt', ['bf A B G', 'bf G G A', 'bf G G G']),
    '10-periphery': ('n_periphery.txt', ['np H 4', 'np H 3']),
    '10-negative': ('n_periphery_negative_cycle.txt', ['np H 2', 'np H 5']),
    '11-flow': ('max_flow.txt', ['mf A F', 'mf F A', 'mf A A', 'mf A F']),
    '11-rerouting': ('max_flow_rerouting.txt', ['mf s t']),
    '11-fractional': ('max_flow_fractional.txt', ['mf s t', 'mf s z']),
}

def main():
    subprocess.run(['cargo', 'build', '--quiet'], cwd=GRAPH, check=True)
    for name, (file, commands) in CASES.items():
        commands = commands + ['exit']
        result = subprocess.run([str(GRAPH / 'target/debug/graph'), 'data/' + file],
                                cwd=GRAPH, input='\n'.join(commands) + '\n', text=True,
                                stdout=subprocess.PIPE, stderr=subprocess.STDOUT, check=True)
        pending = iter(commands)
        transcript = re.sub(r'(?m)^> ', lambda _: '> ' + next(pending) + '\n', result.stdout)
        (OUT / (name + '.txt')).write_text('$ cargo run -- data/' + file + '\n' + transcript, encoding='utf-8')
    resources = OUT.parent / 'resources'
    (resources / 'data').mkdir(parents=True, exist_ok=True)
    for source in sorted((GRAPH / 'data').glob('*.txt')):
        shutil.copyfile(source, resources / 'data' / source.name)
    shutil.copyfile(GRAPH / 'src/graph.rs', resources / 'graph.rs')
    print(f'Записано {len(CASES)} протоколов в {OUT}; копии исходников и данных обновлены в {resources}')

if __name__ == '__main__':
    main()
