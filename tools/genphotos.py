#!/usr/bin/env python3
"""Generate the bundled 'photos' (procedural landscapes, 960x640 PNG).
Run once; the PNGs are committed and build.rs converts them to raw BGRA."""
import numpy as np
from PIL import Image, ImageFilter
import os

W, H = 960, 640
OUT = os.path.join(os.path.dirname(__file__), "..", "assets", "photos")
rng = np.random.default_rng(7)
yy, xx = np.mgrid[0:H, 0:W].astype(np.float32)
u, v = xx / W, yy / H

def noise1d(n, octaves=5, seed=0):
    r = np.random.default_rng(seed)
    out = np.zeros(n, np.float32)
    for o in range(octaves):
        k = 2 ** (o + 2)
        pts = r.random(k + 1).astype(np.float32)
        out += np.interp(np.linspace(0, k, n), np.arange(k + 1), pts) / (2 ** o)
    return out / out.max()

def grad(c0, c1, t):
    t = np.clip(t, 0, 1)[..., None]
    return np.array(c0, np.float32) * (1 - t) + np.array(c1, np.float32) * t

def finish(img, name, blur=0.6):
    img = np.clip(img + rng.normal(0, 2.2, img.shape), 0, 255).astype(np.uint8)
    im = Image.fromarray(img, "RGB").filter(ImageFilter.GaussianBlur(blur))
    im.save(os.path.join(OUT, name + ".png"), optimize=True)

def mountains():
    img = grad((255, 170, 120), (90, 120, 200), 1 - v / 0.7)
    sun = np.exp(-(((u - 0.68) ** 2) + ((v - 0.38) ** 2) * 1.0) / 0.004)
    img += sun[..., None] * np.array([255, 230, 180]) * 0.9
    layers = [(0.45, (110, 90, 150), 1), (0.55, (80, 60, 120), 2), (0.66, (50, 40, 85), 3), (0.78, (28, 22, 50), 4)]
    for base, col, s in layers:
        ridge = base - noise1d(W, 6, s) * 0.22
        mask = (v > ridge[None, :]).astype(np.float32)
        haze = 1 - (s - 1) * 0.18
        img = img * (1 - mask[..., None]) + mask[..., None] * (np.array(col) * (0.85 + 0.15 * haze))
    finish(img, "01-mountains")

def ocean():
    img = grad((255, 140, 90), (120, 60, 140), 1 - v / 0.55)
    horizon = 0.56
    sea = v > horizon
    sun = np.exp(-(((u - 0.5) ** 2) * 1.0 + (v - 0.5) ** 2 * 1.0) / 0.0025)
    img += sun[..., None] * np.array([255, 220, 150])
    seacol = grad((200, 110, 110), (30, 30, 70), (v - horizon) / 0.44)
    shimmer = np.exp(-((u - 0.5) ** 2) / 0.004) * (0.5 + 0.5 * np.sin(yy * 1.3 + np.sin(xx * 0.05) * 3)) * np.exp(-(v - horizon) * 3)
    seacol += shimmer[..., None] * np.array([255, 200, 140]) * 0.8
    img = np.where(sea[..., None], seacol, img)
    finish(img, "02-ocean")

def dunes():
    img = grad((250, 215, 170), (120, 170, 230), 1 - v / 0.5)
    for base, c0, c1, s in [(0.55, (230, 150, 90), (190, 100, 60), 11), (0.7, (215, 120, 70), (150, 70, 45), 12), (0.86, (190, 95, 55), (110, 50, 35), 13)]:
        ridge = base - noise1d(W, 3, s) * 0.12
        mask = v > ridge[None, :]
        shade = grad(c0, c1, (v - ridge[None, :]) / 0.2 + (u - 0.5) * 0.6)
        img = np.where(mask[..., None], shade, img)
    finish(img, "03-dunes")

def forest():
    img = grad((210, 230, 220), (120, 160, 150), v)
    for k, (col, s) in enumerate([((150, 180, 170), 21), ((100, 140, 125), 22), ((60, 95, 85), 23), ((25, 50, 45), 24)]):
        base = 0.45 + k * 0.13
        n = noise1d(W, 7, s)
        trees = np.abs(np.sin(xx[0] * (0.05 + k * 0.02) + s)) ** 3 * 0.12
        ridge = base - n * 0.08 - trees
        mask = v > ridge[None, :]
        img = np.where(mask[..., None], np.array(col, np.float32) * (1 - 0.1 * v[..., None]), img)
        img = img * 0.97 + 255 * 0.03 * (1 - v[..., None])
    finish(img, "04-forest", 1.0)

def city():
    img = grad((20, 18, 50), (60, 30, 80), v)
    r = np.random.default_rng(5)
    for _ in range(60):
        cx, cy, rad = r.random() * W, r.random() * H * 0.75, 10 + r.random() * 40
        col = np.array([[255, 160, 80], [255, 90, 140], [120, 180, 255], [255, 220, 140]][r.integers(4)])
        d = np.exp(-((xx - cx) ** 2 + (yy - cy) ** 2) / (rad * rad))
        img += d[..., None] * col * (0.25 + 0.4 * r.random())
    sky = noise1d(W, 4, 31)
    skyline = 0.62 - (np.floor(np.linspace(0, 40, W)) % 3) * 0.04 - sky * 0.15
    mask = v > skyline[None, :]
    img = np.where(mask[..., None], np.array([12, 10, 25], np.float32), img)
    win = mask & ((xx.astype(int) % 14) < 5) & ((yy.astype(int) % 18) < 7) & (r.random((H, W)) > 0.72)
    img[win] = np.array([255, 200, 120])
    finish(img, "05-city")

def flowers():
    img = grad((120, 170, 110), (40, 80, 50), v)
    r = np.random.default_rng(9)
    for _ in range(90):
        cx, cy = r.random() * W, r.random() * H
        rad = 8 + r.random() * 30 * (0.4 + cy / H)
        col = np.array([[255, 120, 160], [255, 200, 90], [250, 250, 255], [200, 120, 255]][r.integers(4)])
        ang = np.arctan2(yy - cy, xx - cx)
        rr = np.sqrt((xx - cx) ** 2 + (yy - cy) ** 2)
        petal = rr < rad * (0.75 + 0.25 * np.cos(ang * 5))
        img = np.where(petal[..., None], col * (1 - 0.3 * rr[..., None] / rad), img)
        img = np.where((rr < rad * 0.22)[..., None], np.array([250, 210, 60]), img)
    finish(img, "06-flowers", 1.2)

os.makedirs(OUT, exist_ok=True)
for f in (mountains, ocean, dunes, forest, city, flowers):
    f(); print("photo", f.__name__)
