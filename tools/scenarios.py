"""The UI tour driven by shots.py. Each step: act, wait for idle, screenshot.
Coordinates are logical points (1280x800)."""
import time

def grid(i):  # page-0 icon centre
    return 372 + (i % 6) * 146.67 + 73.3, 60 + (i // 6) * 147 + 32

APPS = ["settings", "notes", "sketch", "photos", "files", "calculator", "clock", "monitor", "terminal", "calendar", "reminders", "converter"]

def perf(vm):
    """Animations only, no screendumps in between (a screendump stalls the
    guest's GPU flush while QEMU encodes the PNG). Prints the kernel's
    per-burst frame stats for each step."""
    import re
    def step(name, f):
        n0 = vm.serial().count("burst")
        f(); vm.idle(); time.sleep(0.3)
        bursts = re.findall(r"burst (\d+) frames (\d+) fps, worst ([\d.]+) ms \(avg draw ([\d.]+) present ([\d.]+)", vm.serial())[n0:]
        big = max(bursts, key=lambda b: int(b[0])) if bursts else ("0",) * 5
        print(f"  perf {name:<22} {big[0]:>4} frames  {big[1]:>3} fps  worst {big[2]:>6} ms  draw {big[3]:>5}  present {big[4]:>5}")
    step("unlock", lambda: vm.drag(640, 780, 640, 300, dur=0.25))
    step("page swipe", lambda: vm.drag(1100, 450, 400, 450, dur=0.3))
    step("page back", lambda: vm.drag(300, 450, 1100, 450, dur=0.3))
    step("control center", lambda: vm.drag(1100, 5, 1100, 500, dur=0.3))
    step("cc close", lambda: vm.key("esc"))
    step("notifications", lambda: vm.drag(200, 5, 200, 520, dur=0.3))
    step("nc close", lambda: vm.key("esc"))
    for i, name in [(1, "notes"), (3, "photos"), (5, "calculator")]:
        step(f"open {name}", lambda i=i: vm.tap(*grid(i)))
        step(f"close {name}", lambda: vm.drag(640, 795, 640, 450, dur=0.25))
    step("switcher", lambda: vm.drag(640, 795, 640, 560, dur=0.25, hold_end=0.5))
    step("switcher close", lambda: vm.key("esc"))
    return []

def run(vm, only):
    if only == ["perf"]:
        return perf(vm)
    shots = []
    def shot(n):
        if not only or any(n.startswith(o) for o in only):
            vm.shot(n); shots.append(n)
    def esc():
        vm.key("esc"); vm.idle()
    def app(i):
        x, y = grid(i); vm.tap(x, y); vm.idle()

    vm.move(1300, 900)
    shot("01_lock")
    vm.drag(640, 780, 640, 560, dur=0.25, release=False); vm.idle(timeout=3)
    shot("02_unlock_drag")
    vm.btn(False); vm.idle()
    shot("03_home")
    vm.move(640, 746); vm.idle()
    shot("04_dock_magnify")
    vm.drag(1100, 450, 400, 450, dur=0.3); vm.idle()
    shot("05_home_page2")
    vm.drag(300, 450, 1100, 450, dur=0.3); vm.idle()
    vm.drag(1100, 5, 1100, 500, dur=0.3); vm.idle()
    shot("06_control_center")
    vm.tap(926 + 86 * 2 + 36, 56 + 36); vm.idle()     # dark mode tile -> light
    shot("07_cc_light")
    vm.tap(926 + 86 * 2 + 36, 56 + 36); vm.idle()     # back to dark
    vm.tap(926 + 86 * 3 + 36, 56 + 36); vm.idle()     # FPS overlay on
    esc()
    vm.drag(200, 5, 200, 520, dur=0.3); vm.idle()
    shot("08_notifications")
    vm.drag(300, 140, 1000, 140, dur=0.25); vm.idle()
    shot("09_notif_dismissed")
    esc()
    for i, name in enumerate(APPS):
        app(i)
        if name == "notes":
            vm.type("Hello from Prism. Glass, springs and fonts!"); vm.idle()
        if name == "sketch":
            vm.drag(500, 300, 900, 500, dur=0.4); vm.drag(500, 500, 900, 260, dur=0.4); vm.idle()
        if name == "calculator":
            vm.type("12*7+3="); vm.idle()
        if name == "terminal":
            vm.type("neofetch\n"); vm.type("ls /\n"); vm.idle()
        shot(f"1{i:01x}_app_{name}" if i < 10 else f"2{i-10}_app_{name}")
        esc()
    # photos viewer
    app(3); vm.tap(200, 200); vm.idle()
    shot("30_photo_viewer")
    esc()
    # split view: open Notes, show dock, drag Calculator to the right edge
    app(1)
    vm.drag(640, 795, 640, 740, dur=0.2); vm.idle()
    shot("31_in_app_dock")
    vm.drag(388 + 72 * 5, 746, 1150, 400, dur=0.5); vm.idle()
    shot("32_split_view")
    vm.drag(640, 400, 420, 400, dur=0.3); vm.idle()            # divider -> snaps to 1/3
    shot("32b_split_33_66")
    vm.drag(427, 400, 640, 400, dur=0.3); vm.idle()
    # app switcher: swipe up and hold
    vm.drag(640, 795, 640, 560, dur=0.25, hold_end=0.5); vm.idle()
    shot("33_switcher")
    vm.drag(640, 420, 640, 120, dur=0.12); vm.idle()           # flick the centre card up
    shot("33b_switcher_card_closed")
    esc(); esc()
    vm.key("f2"); vm.idle()
    shot("34_home_fps")
    return shots
