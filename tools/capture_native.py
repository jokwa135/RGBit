"""Capture one exact Win32 window without taking focus or sending input.
Usage: python -I tools/capture_native.py --hwnd 123 --output D:/AI/Outputs/RGBit/live.png
Uses built-in Windows GDI only; writes a PNG without external Python packages.
"""
import argparse
import ctypes as c
from ctypes import wintypes as w
from pathlib import Path
import struct
import zlib

p=argparse.ArgumentParser()
p.add_argument('--hwnd',required=True,type=int)
p.add_argument('--output',required=True,type=Path)
p.add_argument('--visible-surface',action='store_true',help='Capture the visible window rectangle from the composed desktop; occluding windows remain visible.')
a=p.parse_args()
u=c.WinDLL('user32',use_last_error=True)
g=c.WinDLL('gdi32',use_last_error=True)
u.SetThreadDpiAwarenessContext.argtypes=[c.c_void_p]
u.SetThreadDpiAwarenessContext(c.c_void_p(-4))
u.GetWindowDC.argtypes=[w.HWND];u.GetWindowDC.restype=w.HDC
u.ReleaseDC.argtypes=[w.HWND,w.HDC]
u.PrintWindow.argtypes=[w.HWND,w.HDC,w.UINT]
g.CreateCompatibleDC.argtypes=[w.HDC];g.CreateCompatibleDC.restype=w.HDC
g.CreateCompatibleBitmap.argtypes=[w.HDC,c.c_int,c.c_int];g.CreateCompatibleBitmap.restype=w.HBITMAP
g.SelectObject.argtypes=[w.HDC,w.HANDLE];g.SelectObject.restype=w.HANDLE
g.DeleteObject.argtypes=[w.HANDLE];g.DeleteDC.argtypes=[w.HDC]
g.GetDIBits.argtypes=[w.HDC,w.HBITMAP,w.UINT,w.UINT,c.c_void_p,c.c_void_p,w.UINT]
g.BitBlt.argtypes=[w.HDC,c.c_int,c.c_int,c.c_int,c.c_int,w.HDC,c.c_int,c.c_int,w.DWORD]
u.GetDC.argtypes=[w.HWND];u.GetDC.restype=w.HDC
h=a.hwnd
assert u.IsWindow(h),'Window no longer exists'
r=w.RECT();assert u.GetWindowRect(h,c.byref(r))
width,height=r.right-r.left,r.bottom-r.top
assert 0<width<12000 and 0<height<12000,(width,height)
dc=u.GetWindowDC(h);mem=g.CreateCompatibleDC(dc);bmp=g.CreateCompatibleBitmap(dc,width,height);old=g.SelectObject(mem,bmp)
try:
    if a.visible_surface:
        screen=u.GetDC(None)
        try:assert g.BitBlt(mem,0,0,width,height,screen,r.left,r.top,0x00CC0020|0x40000000),'Desktop crop failed'
        finally:u.ReleaseDC(None,screen)
    else:
        assert u.PrintWindow(h,mem,2),'PrintWindow failed'
    header=struct.pack('<IiiHHIIiiII',40,width,-height,1,32,0,width*height*4,0,0,0,0)
    info=c.create_string_buffer(header+bytes(1024))
    buf=c.create_string_buffer(width*height*4)
    assert g.GetDIBits(mem,bmp,0,height,buf,info,0)==height
    pixels=buf.raw
    rows=bytearray()
    for y in range(height):
        rows.append(0)
        row=pixels[y*width*4:(y+1)*width*4]
        rgb=bytearray(width*3)
        rgb[0::3]=row[2::4];rgb[1::3]=row[1::4];rgb[2::3]=row[0::4]
        rows.extend(rgb)
    def chunk(kind,data):return struct.pack('>I',len(data))+kind+data+struct.pack('>I',zlib.crc32(kind+data)&0xffffffff)
    png=b'\x89PNG\r\n\x1a\n'+chunk(b'IHDR',struct.pack('>IIBBBBB',width,height,8,2,0,0,0))+chunk(b'IDAT',zlib.compress(rows,6))+chunk(b'IEND',b'')
    a.output.parent.mkdir(parents=True,exist_ok=True);a.output.write_bytes(png)
    print(a.output,width,height)
finally:
    g.SelectObject(mem,old);g.DeleteObject(bmp);g.DeleteDC(mem);u.ReleaseDC(h,dc)
