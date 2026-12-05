"""The UI tour driven by shots.py. Each step: act, wait for idle, screenshot."""

def run(vm, only):
    shots = []
    def shot(n):
        if not only or any(n.startswith(o) for o in only):
            vm.shot(n); shots.append(n)
    vm.move(1200, 300); vm.idle()
    shot("m4_glass")
    vm.tap(1200, 300); vm.idle()
    shot("m4_glass_moved")
    vm.type("d"); vm.idle()
    shot("m4_glass_light")
    return shots
