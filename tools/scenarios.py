"""The UI tour driven by shots.py. Each step: act, wait for idle, screenshot."""

def run(vm, only):
    shots = []
    def shot(n):
        if not only or any(n.startswith(o) for o in only):
            vm.shot(n); shots.append(n)
    vm.move(400, 300); vm.idle()
    shot("m3_pointer")
    vm.move(700, 500); vm.btn(True); vm.idle()
    shot("m3_pointer_down")
    vm.btn(False)
    vm.type("hi")
    vm.idle()
    return shots
