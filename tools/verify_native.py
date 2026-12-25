"""Native screenshot and offline CLI acceptance. No hardware or audio is used.
Build first: RGBAPP_NO_MANIFEST=1 cargo build --workspace --features shots
Run: python -I tools/verify_native.py --output D:/AI/Outputs/RGBit/qa/round2
"""
import argparse
import ctypes
import json
import os
from pathlib import Path
import subprocess

ROOT=Path(__file__).resolve().parents[1]
p=argparse.ArgumentParser()
p.add_argument("--output",required=True,type=Path)
p.add_argument("--bin-dir",type=Path,default=ROOT/"target"/"debug")
a=p.parse_args()
a.output.mkdir(parents=True,exist_ok=True)

jobs=[(tab,size,["--device=preview-2"] if tab=="headers" else [])
      for size in ["1040x720","900x1538","900x640","720x560"]
      for tab in ["lighting","headers","keyboard","fans","settings"]]
captures=[]
jobs += [("fans-hot","900x1538",[]),("fans-manual","900x640",[]),
         ("fans-sensor-error","720x560",[]),("settings-save-error","720x560",[]),
         ("lighting-long-profile","720x560",[]),("settings-long-profile","720x560",[]),("lighting-empty","720x560",[])]
jobs += [(f"{tab}-zoom150","900x640",["--zoom=1.5"]) for tab in ["lighting","keyboard","fans","settings"]]
for label,size,extra in jobs:
    screenshot=a.output/f"{label}-{size}.png"
    env=os.environ.copy()
    env["EFRAME_SCREENSHOT_TO"]=str(screenshot)
    env["RGBIT_CONFIG"]=str(a.output/"preview-config.json")
    tab=label.split("-",1)[0]
    tab="lighting" if tab=="headers" else tab
    env["RGBIT_QA_CASE"]=label.split("-",1)[1] if "-" in label else ""
    result=subprocess.run([str(a.bin_dir/"rgbit.exe"),"--preview",f"--tab={tab}",f"--size={size}",*extra],env=env,capture_output=True,timeout=45)
    assert result.returncode==0,(label,result.stderr.decode(errors="replace"))
    assert screenshot.read_bytes()[:8]==b"\x89PNG\r\n\x1a\n",screenshot
    print("CAPTURE",screenshot)
    captures.append(str(screenshot))

env=os.environ.copy()
env["RGBIT_IR_CONFIG"]=str(a.output/"ir-config.json")
for size in ["1000x760","900x1538","720x560"]:
    screenshot=a.output/f"remote-{size}.png"
    env["EFRAME_SCREENSHOT_TO"]=str(screenshot)
    r=subprocess.run([str(a.bin_dir/"rgbit-ir.exe"),"--preview",f"--size={size}"],env=env,capture_output=True,timeout=45)
    assert r.returncode==0,r.stderr
    assert screenshot.read_bytes()[:8]==b"\x89PNG\r\n\x1a\n"
    print("CAPTURE",screenshot)
    captures.append(str(screenshot))
env.pop("EFRAME_SCREENSHOT_TO")

def cli(*args,ok=True):
    r=subprocess.run([str(a.bin_dir/"rgbit-ir.exe"),*args],env=env,capture_output=True,timeout=20)
    assert (r.returncode==0)==ok,(args,r.returncode,r.stderr.decode(errors="replace"))
    return r

signal=json.loads(cli("validate","NEC 00 FF 45 BA").stdout)
assert signal["pulses"]==67
cli("validate","NEC 00FF4500",ok=False)
fixture={"output":"Not a real audio endpoint","input":"","buttons":[{"group":"Fan hub","name":"Power","timings":signal["timings"]}]}
Path(env["RGBIT_IR_CONFIG"]).write_text(json.dumps(fixture),encoding="utf-8")
assert len(json.loads(cli("list").stdout))==1
result=json.loads(cli("send","Fan hub/Power","--dry-run").stdout)
assert result["audio_sent"] is False and result["pulses"]==67
cli("send","Missing/Power","--dry-run",ok=False)
# Invalid settings must fail without being silently replaced.
bad=b"{invalid settings retained for QA"
Path(env["RGBIT_IR_CONFIG"]).write_bytes(bad)
cli("list",ok=False)
assert Path(env["RGBIT_IR_CONFIG"]).read_bytes()==bad

# Check the Windows executable resource, not merely the ICO source file.
k=ctypes.WinDLL("kernel32",use_last_error=True)
k.LoadLibraryExW.argtypes=[ctypes.c_wchar_p,ctypes.c_void_p,ctypes.c_uint]
k.LoadLibraryExW.restype=ctypes.c_void_p
k.FindResourceW.argtypes=[ctypes.c_void_p,ctypes.c_void_p,ctypes.c_void_p]
k.FindResourceW.restype=ctypes.c_void_p
k.FreeLibrary.argtypes=[ctypes.c_void_p]
for name in ["rgbit.exe","rgbit-ir.exe"]:
    h=k.LoadLibraryExW(str((a.bin_dir/name).resolve()),None,2)
    assert h,ctypes.get_last_error()
    assert k.FindResourceW(h,ctypes.c_void_p(1),ctypes.c_void_p(14)),f"missing executable icon: {name}"
    k.FreeLibrary(h)
assert len(captures)==34
(a.output/"captures.json").write_text(json.dumps(captures,indent=2),encoding="utf-8")
print(f"PASS: {len(captures)} native captures; NEC validation, invalid input, saved-code listing, dry-run routing, missing-code errors, corrupt-config preservation; both executable icons.")
