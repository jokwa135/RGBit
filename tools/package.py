"""Stage a portable build without exporting this PC's saved settings.
Build: cargo build --workspace --release
Run: python -I tools/package.py --output D:/AI/Outputs/RGBit/release-0.2.0
"""
import argparse
from pathlib import Path
import shutil
import zipfile

ROOT=Path(__file__).resolve().parents[1]
p=argparse.ArgumentParser()
p.add_argument("--output",required=True,type=Path)
a=p.parse_args()
assert not a.output.exists() or not any(a.output.iterdir()),"Use a new empty output directory"
a.output.mkdir(parents=True,exist_ok=True)
folder=a.output/"RGBit"
folder.mkdir()
for name in ["rgbit.exe","rgbit-ir.exe"]:
    source=ROOT/"target"/"release"/name
    assert source.is_file(),f"Build is missing: {source}"
    shutil.copy2(source,folder/name)
for name in ["PawnIOLib.dll","SmbusPIIX4.bin","LpcIO.bin"]:
    source=ROOT/"dist"/name
    assert source.is_file(),f"Required hardware library is missing: {source}"
    shutil.copy2(source,folder/name)
for name in ["README.md","LICENSE","COPYING-GPL3"]:
    shutil.copy2(ROOT/name,folder/name)
licenses=folder/"licenses"
licenses.mkdir()
for file in (ROOT/"assets").glob("*-OFL.txt"):
    shutil.copy2(file,licenses/file.name)
shutil.copy2(ROOT/"assets"/"rgbit.ico",folder/"rgbit.ico")
archive=a.output/"RGBit-windows-x64.zip"
with zipfile.ZipFile(archive,"w",compression=zipfile.ZIP_DEFLATED,compresslevel=9) as z:
    for file in sorted(folder.rglob("*")):
        if file.is_file():z.write(file,file.relative_to(a.output))
with zipfile.ZipFile(archive) as z:
    assert z.testzip() is None
    assert not any(x.endswith(("config.json","ir-config.json","rgbit.log")) for x in z.namelist())
print(archive)
print("Packaged",len([f for f in folder.rglob('*') if f.is_file()]),"files. Existing personal settings were not exported.")
