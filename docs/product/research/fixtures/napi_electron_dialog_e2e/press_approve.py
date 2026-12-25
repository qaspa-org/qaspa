import ctypes, re, subprocess, time
x=ctypes.CDLL("libX11.so.6"); t=ctypes.CDLL("libXtst.so.6")
x.XOpenDisplay.argtypes=[ctypes.c_char_p]; x.XOpenDisplay.restype=ctypes.c_void_p
x.XKeysymToKeycode.argtypes=[ctypes.c_void_p,ctypes.c_ulong];x.XKeysymToKeycode.restype=ctypes.c_ubyte
x.XSetInputFocus.argtypes=[ctypes.c_void_p,ctypes.c_ulong,ctypes.c_int,ctypes.c_ulong]
x.XFlush.argtypes=[ctypes.c_void_p]
t.XTestFakeKeyEvent.argtypes=[ctypes.c_void_p,ctypes.c_uint,ctypes.c_int,ctypes.c_ulong]
d=x.XOpenDisplay(None)
assert d, "cannot open isolated X display"
for i in range(40):
 tree=subprocess.check_output(["xwininfo","-root","-tree"],text=True)
 found=re.search(r'^\s*(0x[0-9a-f]+).*?\(\"electron\" \"Electron\"\).*?([1-9][0-9]{2,})x([1-9][0-9]{2,})',tree,re.M)
 if found:
  print("WINDOW",found.group(1),found.group(2),found.group(3),flush=True);x.XSetInputFocus(d,int(found.group(1),16),1,0);x.XFlush(d);time.sleep(.5)
  shift=x.XKeysymToKeycode(d,0xffe1);tab=x.XKeysymToKeycode(d,0xff09);assert shift and tab
  t.XTestFakeKeyEvent(d,shift,1,0);t.XTestFakeKeyEvent(d,tab,1,0);t.XTestFakeKeyEvent(d,tab,0,0);t.XTestFakeKeyEvent(d,shift,0,0);x.XFlush(d);time.sleep(.25)
  key=x.XKeysymToKeycode(d,0xff0d);assert key
  t.XTestFakeKeyEvent(d,key,1,0);t.XTestFakeKeyEvent(d,key,0,0);x.XFlush(d);print("RETURN_SENT",flush=True);break
 time.sleep(.25)
else: raise RuntimeError("no named dialog window")
