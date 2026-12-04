#!/usr/bin/env python3
"""Prepare identical fixtures for Linux/Windows DesktopUi replay; never edit game."""
from pathlib import Path
import argparse,shutil
p=argparse.ArgumentParser();p.add_argument('--platform',choices=['linux','windows'],required=True);a=p.parse_args()
R=Path(__file__).resolve().parents[1];dest=R/'pruebas-windows'/('replay-'+a.platform);dest.mkdir(parents=True,exist_ok=True)
for file in ['casos.tsv','casos.json']:shutil.copy2(R/'auditoria-funcional'/file,dest/file)
shutil.copytree(R/'auditoria-funcional/fixtures',dest/'fixtures',dirs_exist_ok=True)
print('Replay inputs ready:',dest)
