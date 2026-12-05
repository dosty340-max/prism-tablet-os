# Build log

Timestamps are local time (CET).

## 2026-12-05

- **10:13** Read the brief. Toolchain present: Rust 1.100, QEMU 11.1.3 (HVF), edk2-stable202408, mtools, Pillow. New project folder `tabletos/` (the existing `lumen os/` folder is an unrelated earlier project and was left untouched).
- **10:22** Downloaded Inter 4.1 (OFL). Embedding Inter Display Thin (clock), Inter Regular/Medium/SemiBold/Bold.
- **10:24** Wrote `DESIGN.md` (tokens for glass, shapes, colour, type, motion, layout).
- **10:25** Decisions:
  - One PE image: `efi_main` is the UEFI boot stage; after ExitBootServices it jumps (on a fresh 4 MiB stack) to `kernel::kmain` in the same binary. No `uefi` crate — ~60 lines of raw table offsets.
  - Display: own virtio-gpu-pci 2D driver. edk2's GOP on virtio-gpu is BltOnly (no linear framebuffer), so a driver was needed anyway; it also lets us push only dirty rectangles.
  - Platform discovery from ACPI (MCFG → ECAM, MADT → GICD/GICR), so nothing but the PL011/PL031 addresses is hard-coded.
  - All MMIO goes through inline-asm single `ldr/str` so every trap has a valid ISS — HVF can't emulate `ldp/stp` or writeback MMIO.
  - Own page tables: identity map of 1 TiB in 1 GiB blocks (RAM = WB, everything else device), reusing the firmware's MAIR indices so the switch is safe with the MMU on.
- **10:27** First build compiled clean.
- **10:28** First boot under HVF: UEFI → ACPI → EBS → heap (1859 MiB) → MMU → GICv3 + vtimer 1 kHz → PCI scan → virtio-gpu 2560×1600 → wallpaper generated in 47 ms → presented. Screendump verified: purple→magenta→orange silk ribbons on deep blue, no banding.
- **10:29** Milestone 1 committed.
- **10:31** M2: `mem.rs` (UEFI memory map → largest conventional region becomes the heap; size-class free lists + coalescing first-fit for big blocks), `time.rs` (PL031 RTC epoch + generic timer → wall clock, civil-date conversion), GICv3 + virtual timer IRQ at 1 kHz, PL011 log with a 32 KiB in-memory ring (for `dmesg`). Boot self-test: heap patterns + accounting, calendar maths (asserts against Python-verified dates), ≥10 timer IRQs in 20 ms (got 17 under HVF).
- **10:33** M3: virtio-input driver (64 posted 8-byte event buffers, queries device name + ABS ranges from device config), `input.rs` router (tablet ABS → logical points, BTN_LEFT/BTN_TOUCH → Down/Up, keycodes → US chars with shift). `compositor.rs`: back buffer, damage union, live-glass damage expansion, present = copy dirty rect to the GPU backing (applying brightness) + TRANSFER_TO_HOST_2D + RESOURCE_FLUSH. `tools/shots.py` + `tools/scenarios.py` drive QEMU over QMP.
- **10:34** Bug: harness never saw `ui: idle` after pointer moves — idle was only logged on a busy→idle transition and a single rendered frame didn't count as busy. Fix: a frame rendered this iteration marks the loop busy.
- **10:35** Verified: pointer drawn anti-aliased at the injected position, pressed state shrinks it, typed keys logged. Font load (5 Inter faces) 606 ms — acceptable at boot. M2 and M3 committed together (the self-test and input loop share `kernel.rs`).
- **10:37** Bundled photos: `tools/genphotos.py` renders six procedural landscapes (numpy) to PNG once; `build.rs` decodes them with the `png` build-dependency into raw premultiplied BGRA in `OUT_DIR` and generates `photos.rs` with `include_bytes!` — the kernel has no PNG decoder.
- **10:40** M4: `gfx.rs` — premultiplied BGRA canvas with clip, cached superellipse corner masks, solid/gradient squircle fill, rings, AA circles, sprites (plain + bilinear scaled + squircle-masked), tiny-skia bridge (temp pixmap over bounds∩clip, RGBA→BGRA swizzle), 3-pass box blur, ¼-res downsample, 9-slice cached Gaussian shadows, Liquid Glass with static (pre-baked) or live (blur-what's-under) backdrop. `text.rs` — fontdue glyph cache, kerning, tracking, gamma 0.85, cached blurred glyphs for text shadows. `anim.rs` springs + rubber band. `icons.rs` — 13 vector glass icons.
- **10:41** Bug: `anim::selftest` panicked — my assertion expected rubber(10000, 100) within 1 of 100, but the curve is 98.2 there (asymptotic). The test was wrong, not the curve; relaxed to < 2 and added a "compresses" check. The panic message on serial made it a 1-minute fix.
- **10:43** Review of first glass shot: material looked flat/dark in dark mode; light wallpaper was near-white with muddy dark ribbon shading and unreadable white labels.
  Fixes: edge lensing (backdrop sampled from inside within 15 pt of the edge) + directional rim light; light wallpaper re-tuned to periwinkle/lilac with no dark shading. Re-shot: live glass now visibly refracts the green card at its edge, rim reads as a lit edge, labels readable. DESIGN.md updated to match.
- **10:41** M4 committed.
- **10:45–11:00** M5–M7 written: `shell.rs` (boot logo → lock → home state machine, gesture recogniser, zoom open/close from the icon, in-app dock, drag-to-split, switcher, CC, NC, banners), `home.rs` (status bar, widgets, 6×4 grid, dock with magnification and recents, lock screen, CC tiles), `ui.rs` (glass title bar, buttons, toggles, segmented controls, rows, sliders), `sched.rs` (cooperative per-task CPU accounting, nested time subtracted), `data.rs` (notes, reminders, notifications, a flat in-memory file system, system history) and 13 apps. M5/M6/M7 share `shell.rs` and were brought up together, so they landed as one commit rather than three.
- **11:01** First compile of the shell and apps: three errors. `f64::fract` and `f32::ceil` aren't available in `no_std` (switched to `libm::trunc`/`ceilf`), and a borrow conflict in the Terminal (`self.cwd` captured by a closure while `self.out` mutated).
- **11:03** First full UI tour (`tools/scenarios.py`, 30 steps). **Kernel panic** on the notification swipe-to-dismiss: `index out of bounds … 18446744073709546520` in the glass shader. The swiped card's rect went off the left edge, and glass clamps its lensed sample position to the *shape* bounds, not the screen, so it read pixel −5096. Fix: clamp sample bounds to the screen too. The panic handler printed file:line on serial, so this took one look.
- **11:05** All 30 screens render. M5–M7 committed.
- **11:06** Screenshot review:
  - Calculator display hidden under the title bar (keypad sized from the full body height). Fix: keypad capped at 58 % of the body height.
  - The FPS overlay (top centre) covered every app's title. Fix: moved to the bottom-left corner.
- **11:07** Performance. Added per-burst frame stats to the `ui: idle` log line (frames, effective fps, worst frame, avg draw/present). The worst frames were 500–800 ms, and every one sat right after a screenshot. Cause: QMP `screendump` encodes the PNG on QEMU's main loop, and the guest's next virtio-gpu flush blocks on it. This is a harness artifact, not the OS. Added `tools/shots.py perf`, which animates without screenshots in between.
- **11:12** Clean numbers: paging 57–59 fps, but Control Center 30, Notification Center 25, app open 27–29. Present is ~1 ms; drawing is the cost (~30 ms per frame).
- **11:14–11:30** Optimisation, in order of payoff:
  1. Base-layer cache: while only an overlay or the open/close zoom moves, the home or app layer underneath is drawn once, snapshotted, then restored with memcpy.
  2. Icons pre-rendered during the boot logo (≈5 ms each × 39 sizes; first unlock was hitching 160 ms).
  3. `Shape::row` coverage: per-pixel branching replaced with span fills, with only corner bands touching the table.
  4. Glass interior fast path: away from edges and the sheen disc a pixel is just `backdrop·keep + tint`.
  5. Notification cards on the NC sheet use the static glass backdrop instead of a live blur.
  6. Base layer not drawn under the opaque NC sheet; Control Center's dim fused into the cached-base copy.
  7. Bilinear blit (app zoom) reuses horizontally interpolated source rows, so at 2× upscale each row is computed once for two output rows.
  8. LTO + codegen-units = 1 (no measurable change, kept).

  Result: CC 50, NC 54–57, app open 49–50, app close 50–52, paging 58–60, switcher 55–57 fps.
- **11:30** Review fixes:
  - Terminal glyphs looked ragged ("pri sm", "MM" overlapping): Inter is proportional, so each glyph is now centred in a wider fixed cell.
  - Calendar app day numbers were 11.5 pt in 80 pt cells: month grid type now scales with the cell, and the "today" disc is capped to the number size.
- **11:33** M8 committed.
- **11:35** Tour extended with split-divider snap (1/3) and switcher flick-to-close. Wrote README.md (build, QEMU, UTM import) and RESULT.md.
