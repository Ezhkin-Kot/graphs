#!/usr/bin/env python3
"""Build a report-only harness from the original UI source; capture test1.json."""
from pathlib import Path
import argparse
import json
import os
import subprocess

ROOT = Path(__file__).resolve().parents[2]
EXAMPLES = Path(__file__).resolve().parent


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--inspect', action='store_true')
    parser.add_argument('--build-only', action='store_true')
    parser.add_argument('--at', type=int, default=7900)
    args = parser.parse_args()
    build = Path('/tmp/graph-report-mesh-capture')
    build.mkdir(exist_ok=True)
    manifest = f'''[package]
name = "graph-report-mesh-capture"
version = "0.1.0"
edition = "2024"

[[bin]]
name = "graph-report-mesh-capture"
path = {json.dumps(str(EXAMPLES / 'mesh_capture.rs'))}

[dependencies]
mesh-sim = {{ path = {json.dumps(str(ROOT / 'mesh-sim'))} }}
eframe = {{ version = "=0.33.3", default-features = false, features = ["default_fonts", "glow", "x11", "wayland"] }}
image = {{ version = "0.25", default-features = false, features = ["png"] }}
serde_json = "1"
'''
    (build/'Cargo.toml').write_text(manifest)
    env = dict(os.environ, GRAPH_REPORT_ROOT=str(ROOT))
    subprocess.run(['cargo', 'build', '--offline', '--manifest-path', str(build/'Cargo.toml'),
                    '--target-dir', str(ROOT/'mesh-sim/target')], env=env, check=True)
    binary = ROOT/'mesh-sim/target/debug/graph-report-mesh-capture'
    scenario = ROOT/'mesh-sim/scenarios/test1.json'
    if args.build_only:
        print(binary)
        return
    if args.inspect:
        subprocess.run([str(binary), str(scenario), '--inspect'], check=True)
        return
    screenshots = ROOT/'report/screenshots'
    subprocess.run([str(binary), str(scenario), str(screenshots/'12-mesh-overview.png')], check=True)
    subprocess.run([str(binary), str(scenario), str(screenshots/'12-mesh-animation.png'), str(args.at)], check=True)


if __name__ == '__main__':
    main()
