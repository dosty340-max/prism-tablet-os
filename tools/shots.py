#!/usr/bin/env python3
"""Headless UI test: boot QEMU, drive the UI over QMP (input-send-event),
screendump every screen to shots/*.png and build shots/sheet.png.

Usage: tools/shots.py [scenario ...]   (default: all)
"""
import os, subprocess, sys, time
sys.path.insert(0, os.path.dirname(__file__))
from qmp import QMP
from PIL import Image, ImageDraw, ImageFont

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
BUILD, SHOTS = os.path.join(ROOT, "build"), os.path.join(ROOT, "shots")
FW = "/opt/homebrew/share/qemu/edk2-aarch64-code.fd"
ACCEL = os.environ.get("ACCEL", "hvf")


class VM:
    def __init__(self):
        os.makedirs(BUILD, exist_ok=True); os.makedirs(SHOTS, exist_ok=True)
        self.sock, self.log = os.path.join(BUILD, "qmp.sock"), os.path.join(BUILD, "serial.log")
        for f in (self.sock, self.log):
            if os.path.exists(f): os.remove(f)
        cpu = "host" if ACCEL == "hvf" else "max"
        self.p = subprocess.Popen([
            "qemu-system-aarch64", "-machine", "virt,gic-version=3", "-accel", ACCEL, "-cpu", cpu,
            "-smp", "1", "-m", "2G", "-bios", FW, "-rtc", "base=localtime",
            "-drive", f"if=none,format=raw,file={ROOT}/dist/tabletos.img,id=hd0", "-device", "virtio-blk-pci,drive=hd0",
            "-device", "virtio-gpu-pci,xres=2560,yres=1600", "-device", "virtio-tablet-pci",
            "-device", "virtio-keyboard-pci", "-nic", "none", "-display", "none",
            "-serial", f"file:{self.log}", "-qmp", f"unix:{self.sock},server,nowait"])
        self.q = QMP(self.sock)
        self.x, self.y = 640, 400
        self.idle_seen = 0

    def serial(self):
        try:
            return open(self.log, errors="replace").read()
        except FileNotFoundError:
            return ""

    def wait_for(self, text, timeout=40):
        t0 = time.time()
        while time.time() - t0 < timeout:
            s = self.serial()
            if text in s: return s
            if "FATAL" in s or "PANIC" in s or "EXCEPTION" in s:
                raise RuntimeError("kernel failure:\n" + s[-3000:])
            time.sleep(0.05)
        raise TimeoutError(f"'{text}' not seen in serial log:\n" + self.serial()[-3000:])

    def idle(self, timeout=10, settle=0.15):
        """Wait until the kernel logs a new 'ui: idle' after our last input."""
        t0 = time.time()
        time.sleep(settle)
        while time.time() - t0 < timeout:
            n = self.serial().count("ui: idle")
            if n > self.idle_seen:
                self.idle_seen = n
                time.sleep(0.05)
                if self.serial().count("ui: idle") == n:
                    return
            time.sleep(0.03)
        print(f"  (warning: no idle after {timeout}s, continuing)")
        self.idle_seen = self.serial().count("ui: idle")

    # --- input -------------------------------------------------------------
    def _abs(self, x, y):
        self.x, self.y = x, y
        return [{"type": "abs", "data": {"axis": "x", "value": int(x / 1280 * 32767)}},
                {"type": "abs", "data": {"axis": "y", "value": int(y / 800 * 32767)}}]

    def move(self, x, y):
        self.q.cmd("input-send-event", events=self._abs(x, y))

    def btn(self, down):
        self.q.cmd("input-send-event", events=[{"type": "btn", "data": {"down": down, "button": "left"}}])

    def tap(self, x, y, hold=0.06):
        self.move(x, y); time.sleep(0.03); self.btn(True); time.sleep(hold); self.btn(False)
        self.idle_seen = self.serial().count("ui: idle")

    def drag(self, x0, y0, x1, y1, dur=0.35, steps=18, hold_end=0.0, release=True):
        self.move(x0, y0); time.sleep(0.03); self.btn(True); time.sleep(0.03)
        for i in range(1, steps + 1):
            t = i / steps
            self.move(x0 + (x1 - x0) * t, y0 + (y1 - y0) * t); time.sleep(dur / steps)
        if hold_end: time.sleep(hold_end)
        if release: self.btn(False)
        self.idle_seen = self.serial().count("ui: idle")

    def key(self, qcode, shift=False):
        ev = lambda k, d: {"type": "key", "data": {"down": d, "key": {"type": "qcode", "data": k}}}
        if shift: self.q.cmd("input-send-event", events=[ev("shift", True)])
        self.q.cmd("input-send-event", events=[ev(qcode, True)]); time.sleep(0.02)
        self.q.cmd("input-send-event", events=[ev(qcode, False)])
        if shift: self.q.cmd("input-send-event", events=[ev("shift", False)])
        time.sleep(0.02)

    def type(self, text):
        names = {" ": "spc", "\n": "ret", ".": "dot", ",": "comma", "-": "minus", "/": "slash",
                 "=": "equal", "'": "apostrophe", ";": "semicolon"}
        shifted = {"!": "1", "?": "slash", ":": "semicolon", "+": "equal", "*": "8", "(": "9", ")": "0"}
        for ch in text:
            if ch in shifted: self.key(shifted[ch], True)
            elif ch.isupper(): self.key(ch.lower(), True)
            else: self.key(names.get(ch, ch))
        self.idle_seen = self.serial().count("ui: idle")

    def shot(self, name):
        path = os.path.join(SHOTS, name + ".png")
        self.q.cmd("screendump", filename=path, format="png")
        for _ in range(50):
            if os.path.exists(path) and os.path.getsize(path) > 0: break
            time.sleep(0.05)
        print("  shot", name)
        return path

    def quit(self):
        try: self.q.cmd("quit")
        except Exception: pass
        self.p.wait(10)


def sheet(names):
    files = [os.path.join(SHOTS, n + ".png") for n in names if os.path.exists(os.path.join(SHOTS, n + ".png"))]
    if not files: return
    cols, tw, th, pad = 4, 640, 400, 16
    rows = (len(files) + cols - 1) // cols
    out = Image.new("RGB", (cols * (tw + pad) + pad, rows * (th + pad + 28) + pad), (18, 18, 22))
    d = ImageDraw.Draw(out)
    try: font = ImageFont.truetype(os.path.join(ROOT, "assets/fonts/Inter-SemiBold.ttf"), 18)
    except Exception: font = None
    for i, f in enumerate(files):
        im = Image.open(f).convert("RGB").resize((tw, th), Image.LANCZOS)
        x, y = pad + (i % cols) * (tw + pad), pad + (i // cols) * (th + pad + 28)
        out.paste(im, (x, y))
        d.text((x, y + th + 4), os.path.basename(f)[:-4], fill=(220, 220, 230), font=font)
    out.save(os.path.join(SHOTS, "sheet.png"))
    print("contact sheet:", os.path.join(SHOTS, "sheet.png"))


import scenarios  # noqa: E402  (tools/scenarios.py: the UI tour)

if __name__ == "__main__":
    vm = VM()
    names = []
    try:
        vm.wait_for("ui: idle", 60)
        vm.idle_seen = vm.serial().count("ui: idle")
        names = scenarios.run(vm, sys.argv[1:])
    finally:
        log = vm.serial()
        vm.quit()
        open(os.path.join(SHOTS, "serial.log"), "w").write(log)
    sheet(names)
