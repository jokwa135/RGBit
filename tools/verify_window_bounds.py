"""Exercise native monitor geometry with one isolated, hardware-free QA window.
Uses only its own process/window, never activates it or moves the user's windows.
"""
import argparse
import ctypes as c
from ctypes import wintypes as w
import json
import os
from pathlib import Path
import subprocess
import time

p=argparse.ArgumentParser()
p.add_argument('--output',required=True,type=Path)
p.add_argument('--exe',type=Path,default=Path(__file__).resolve().parents[1]/'target/debug/rgbit.exe')
a=p.parse_args();a.output.mkdir(parents=True,exist_ok=True)
u=c.WinDLL('user32',use_last_error=True)
u.SetThreadDpiAwarenessContext.argtypes=[c.c_void_p];u.SetThreadDpiAwarenessContext(c.c_void_p(-4))
class MI(c.Structure):_fields_=[('size',w.DWORD),('monitor',w.RECT),('work',w.RECT),('flags',w.DWORD)]
monitors=[]
mc=c.WINFUNCTYPE(w.BOOL,w.HANDLE,w.HDC,c.POINTER(w.RECT),w.LPARAM)
@mc
def monitor_callback(h,dc,rect,param):
    info=MI();info.size=c.sizeof(info);assert u.GetMonitorInfoW(h,c.byref(info))
    monitors.append([info.work.left,info.work.top,info.work.right,info.work.bottom]);return True
u.GetMonitorInfoW.argtypes=[w.HANDLE,c.POINTER(MI)]
u.EnumDisplayMonitors(None,None,monitor_callback,0)
wc=c.WINFUNCTYPE(w.BOOL,w.HWND,w.LPARAM)
handles=[]
env=os.environ.copy();env['RGBIT_CONFIG']=str(a.output/'isolated-config.json')
for key in ['EFRAME_SCREENSHOT_TO','RGBIT_QA_SCREENSHOT_TO','RGBIT_QA_CASE']:env.pop(key,None)
process=subprocess.Popen([str(a.exe),'--preview','--window-check','--tab=fans'],env=env)
@wc
def window_callback(h,param):
    pid=w.DWORD();u.GetWindowThreadProcessId(h,c.byref(pid))
    if pid.value==process.pid and u.IsWindowVisible(h):handles.append(h)
    return True
results=[]
try:
    for _ in range(40):
        handles.clear();u.EnumWindows(window_callback,0)
        if handles:break
        assert process.poll() is None,'QA application exited unexpectedly'
        time.sleep(.25)
    assert handles,'QA window did not appear';hwnd=handles[0]
    time.sleep(1)
    # Validate actual startup before applying any test placement.
    rect=w.RECT();assert u.GetWindowRect(hwnd,c.byref(rect))
    initial=[rect.left,rect.top,rect.right,rect.bottom]
    assert any(rect.left>=m[0] and rect.top>=m[1] and rect.right<=m[2] and rect.bottom<=m[3] for m in monitors),initial
    results.append({'startup':initial,'fits_work_area':True})
    u.SetWindowPos.argtypes=[w.HWND,w.HWND,c.c_int,c.c_int,c.c_int,c.c_int,w.UINT]
    for index,m in enumerate(monitors):
        width=min(1048,m[2]-m[0]-32);height=min(750,m[3]-m[1]-32)
        x=m[0]+(m[2]-m[0]-width)//2;y=m[1]+(m[3]-m[1]-height)//2
        assert u.SetWindowPos(hwnd,None,x,y,width,height,0x0010|0x0004)
        time.sleep(.8)
        assert u.GetWindowRect(hwnd,c.byref(rect))
        bounds=[rect.left,rect.top,rect.right,rect.bottom]
        assert rect.left>=m[0] and rect.top>=m[1] and rect.right<=m[2] and rect.bottom<=m[3],bounds
        capture=a.output/f'monitor-{index+1}.png'
        subprocess.run([os.sys.executable,'-I',str(Path(__file__).with_name('capture_native.py')),'--hwnd',str(hwnd),'--output',str(capture)],check=True,timeout=20)
        results.append({'monitor':index+1,'work':m,'window':bounds,'dpi':u.GetDpiForWindow(hwnd),'capture':str(capture)})
    (a.output/'native-window-check.json').write_text(json.dumps(results,indent=2),encoding='utf-8')
    print(json.dumps(results,indent=2))
finally:
    if handles:
        u.PostMessageW.argtypes=[w.HWND,w.UINT,w.WPARAM,w.LPARAM]
        u.PostMessageW(handles[0],0x0010,0,0)
    process.wait(timeout=10)
    assert process.returncode==0,process.returncode
    print('Owned QA window exited normally. Existing hardware controller was not touched.')
