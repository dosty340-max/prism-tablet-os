# Prism — Design Language "Liquid Glass"

This file is the single source of truth. Every number in the code that styles
something comes from here (`src/theme.rs` mirrors these tokens 1:1).

## Canvas

| Token | Value |
|---|---|
| Physical framebuffer | 2560 × 1600, BGRX8888 (virtio-gpu format 2) |
| Logical canvas | 1280 × 800 pt |
| Scale | 2 px / pt — every pt coordinate is snapped to whole pixels |
| Internal pixel format | premultiplied BGRA in a `u32` (`0xAARRGGBB`) |

## Glass material

Applied in exactly this order, per pixel, inside the squircle shape:

1. **Blurred backdrop** — Gaussian, radius 30 pt (σ ≈ 15 pt = 30 px). Within 15 pt of an
   edge the backdrop is sampled from further inside (quadratic falloff, up to 8 pt), so content
   bends and magnifies toward the rim — the "liquid" lensing.
2. **Saturation** × 1.4 (Rec.709 luma pivot).
3. **Tint** — light: white 16 % · dark: black 28 %.
4. **Inner highlight** — 1 px band on the top edge, white 45 % → 0 % fading along the
   curve down to the corner tangent. Plus a directional **rim light** over the outer 9 pt:
   top 14 %, left 10 %, bottom 5.5 %, right 4 % (quadratic falloff) — key light top-left,
   weaker bounce bottom-right.
5. **Outer hairline** — 0.5 pt (1 px). light: white 38 %, dark: white 16 %.
6. **Shadow** — y 12 pt, blur 40 pt (σ 20 pt), black 25 %, drawn only outside the shape.
7. **Specular sheen** — radial white 10 % at the top-left corner, falloff to 0 at
   60 % of the shorter side.

Backdrop sources:

* **Static** — glass over the wallpaper samples a pre-computed blurred + saturated copy of
  the wallpaper (computed once per wallpaper/appearance change).
* **Live** — glass over moving content (apps, icons) blurs the back buffer under it:
  4× box downsample → 3 box-blur passes (≈ Gaussian σ 7.5 px at ¼ res) → bilinear sample.
  Only for the glass rect, only when that rect is damaged.

Variants: `Glass::Regular` (above), `Glass::Thick` (tint ×1.6, used for Control Center
tiles and notification cards so text stays legible), `Glass::Clear` (tint ×0.5, dock).

## Shapes

Continuous "squircle" corners: each corner is the superellipse |u|⁴ + |v|⁴ = 1 spanning
1.7 × the nominal radius (diagonal inset 0.27 r, close to a circular r), so the curvature
starts earlier and has no visible kink. Coverage masks are supersampled 4×4 (8×8 below
20 pt) and cached per size; tiny-skia paths use the same curve.

| Element | Radius |
|---|---|
| Widgets | 28 pt |
| Dock | 32 pt |
| App icons | 22 % of icon size |
| Control Center tiles | 22 pt |
| Notification cards | 22 pt |
| App windows (zoom, split, switcher) | 24 pt |
| Buttons / fields | 12 pt |
| Pills | height / 2 |

## Colour

| Token | Light | Dark |
|---|---|---|
| `label` | #1C1C1E | #FFFFFF |
| `label2` (secondary) | #1C1C1E @ 60 % | #FFFFFF @ 60 % |
| `on-glass` (text on wallpaper glass) | #FFFFFF | #FFFFFF |
| `app-bg` | #F2F2F7 | #0B0B0F |
| `app-card` | #FFFFFF | #1C1C22 |
| `separator` | #3C3C43 @ 18 % | #FFFFFF @ 12 % |

Accent colours (user-selectable): Blue #0A84FF (default), Purple #BF5AF2, Pink #FF375F,
Orange #FF9F0A, Green #30D158, Teal #40C8E0.

Text on the wallpaper is always white with a soft shadow (y 1 pt, blur 3 pt, black 30 %).

## Wallpaper

Generated at 2560 × 1600 at boot. Deep-blue base (#070B2E → #140A3C), three flowing ribbons
built from summed sines; each ribbon is a horizontal gradient purple #7B3FE4 → magenta
#E0399B → orange #FF8A3D with soft glow edges and a thin bright core. Light variant:
periwinkle → lilac base (#8FA4F5 → #C4B0F7), ribbons 18 % toward white with no dark
shading (a near-white light wallpaper made white labels unreadable — mid-tone keeps them legible).
Three wallpapers ("Flow", "Aurora", "Ember") share the generator with different parameters.
Blue-noise-ish dithering (±0.5 LSB hash noise) prevents banding.

## Typography — Inter

| Style | Font | Size pt | Tracking |
|---|---|---|---|
| Lock clock | Inter Display Thin | 112 | −2 % |
| Widget clock | Inter Display Thin | 52 | −1.5 % |
| Large title | Inter Bold | 28 | −0.8 % |
| Title | Inter SemiBold | 17 | −0.4 % |
| Body | Inter Regular | 15 | −0.2 % |
| UI / label | Inter SemiBold | 13 | 0 |
| Icon label | Inter Medium | 11.5 | +0.2 % |
| Caption | Inter Medium | 11 | +0.4 % |

Glyphs are rasterised with fontdue at physical size (pt × 2) and cached; kerning applied.

## Icons

64 pt tiles (dock 58 pt), radius 22 %. Layers, all lit from the same light direction
(top-left, 45°):
1. Diagonal gradient tile (each app has a hue pair).
2. Frosted top layer: white 22 % → 0 % covering the top 55 %, with a 1 px white 50 % rim
   at the top edge.
3. White glyph, vector-drawn, with a 1 pt soft drop shadow (black 18 %) toward
   bottom-right.

## Motion

All motion uses critically-damped-ish springs (semi-implicit Euler, 4 substeps per frame):

| Spring | Stiffness | Damping | Use |
|---|---|---|---|
| `snappy` | 520 | 42 | dock press, toggles |
| `smooth` | 260 | 30 | panels, app open/close |
| `bouncy` | 300 | 20 | unlock follow-through, page settle |

Rubber-banding past an edge: offset' = (1 − 1 / (offset·0.55 / dim + 1)) · dim.
Frame budget 16.7 ms (60 fps). Debug FPS overlay toggled in Control Center.

## Layout (logical pt)

* Status bar: 0–24, time left at x 20, indicators right at x 1260.
* Home widgets column: x 28, width 300, top 44; gaps 14.
* Icon grid: x 372–1252, 6 × 4 cells, y 52–640.
* Page dots: centred, y 662.
* Dock: floating, height 84, bottom margin 12, icons 58 pt, gap 14, divider 1 pt @ 30 %.
* App title bar: height 52, glass, title centred Title style.
