import ctypes, sys, time
x = ctypes.cdll.LoadLibrary("libX11.so.6"); t = ctypes.cdll.LoadLibrary("libXtst.so.6")
x.XOpenDisplay.restype = ctypes.c_void_p
x.XDefaultRootWindow.restype = ctypes.c_ulong; x.XDefaultRootWindow.argtypes=[ctypes.c_void_p]
x.XStringToKeysym.restype = ctypes.c_ulong
x.XKeysymToKeycode.argtypes=[ctypes.c_void_p, ctypes.c_ulong]
d = x.XOpenDisplay(b":99")
def flush(): x.XFlush(ctypes.c_void_p(d)); x.XSync(ctypes.c_void_p(d), 0)
def move(px,py):
    t.XTestFakeMotionEvent(ctypes.c_void_p(d), -1, px, py, 0); flush(); time.sleep(0.15)
def click(px,py,b=1):
    move(px,py); t.XTestFakeButtonEvent(ctypes.c_void_p(d), b, 1, 0); flush(); time.sleep(0.08)
    t.XTestFakeButtonEvent(ctypes.c_void_p(d), b, 0, 0); flush(); time.sleep(0.4)
def drag(x1,y1,x2,y2):
    move(x1,y1); t.XTestFakeButtonEvent(ctypes.c_void_p(d),1,1,0); flush(); time.sleep(0.2)
    for i in range(1,11):
        move(int(x1+(x2-x1)*i/10), int(y1+(y2-y1)*i/10))
    t.XTestFakeButtonEvent(ctypes.c_void_p(d),1,0,0); flush(); time.sleep(0.5)
def key(combo):
    names = combo.split("+"); m={"ctrl":"Control_L","shift":"Shift_L","alt":"Alt_L"}
    codes=[x.XKeysymToKeycode(ctypes.c_void_p(d), x.XStringToKeysym(m.get(n.lower(),n).encode())) for n in names]
    for c in codes: t.XTestFakeKeyEvent(ctypes.c_void_p(d), c, 1, 0); flush(); time.sleep(0.05)
    for c in reversed(codes): t.XTestFakeKeyEvent(ctypes.c_void_p(d), c, 0, 0); flush(); time.sleep(0.05)
    time.sleep(0.4)
def resize(w,h):
    root = x.XDefaultRootWindow(ctypes.c_void_p(d))
    r=ctypes.c_ulong(); p=ctypes.c_ulong(); ch=ctypes.POINTER(ctypes.c_ulong)(); n=ctypes.c_uint()
    x.XQueryTree(ctypes.c_void_p(d), ctypes.c_ulong(root), ctypes.byref(r), ctypes.byref(p), ctypes.byref(ch), ctypes.byref(n))
    for i in range(n.value):
        x.XMoveResizeWindow(ctypes.c_void_p(d), ctypes.c_ulong(ch[i]), 0, 0, w, h)
    flush(); time.sleep(1)
for cmd in sys.argv[1:]:
    op, *a = cmd.split(":")
    if op=="click": click(*map(int,a[0].split(",")))
    elif op=="rclick": click(*map(int,a[0].split(",")), b=3)
    elif op=="move": move(*map(int,a[0].split(",")))
    elif op=="drag": drag(*map(int,a[0].split(",")))
    elif op=="key": key(a[0])
    elif op=="resize": resize(*map(int,a[0].split(",")))
    elif op=="wheel":
        px,py,n=map(int,a[0].split(",")); b=4 if n>0 else 5
        for _ in range(abs(n)): click(px,py,b)
    elif op=="sleep": time.sleep(float(a[0]))
