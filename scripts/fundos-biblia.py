#!/usr/bin/env python3
"""Desenha os fundos prontos da Bíblia (Configurações › Bíblia › Fundo dos versículos).

Arte original, feita só com o PIL (degradês, brilhos, desfoque e granulado),
sem foto de ninguém. Escura de propósito: a letra branca precisa ler bem.

Gera:
  apps/desktop/src-tauri/fundos/<id>.jpg   1920×1080, vai dentro do programa
  apps/desktop/src/lib/assets/fundos/<id>.jpg  320×180, miniatura da escolha

Uso: python3 scripts/fundos-biblia.py   (o resultado é sempre o mesmo)
"""

import math
import random
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageFilter, ImageStat

W, H = 1920, 1080
ROOT = Path(__file__).resolve().parent.parent
FULL = ROOT / "apps/desktop/src-tauri/fundos"
THUMB = ROOT / "apps/desktop/src/lib/assets/fundos"


def solid(c):
    return Image.new("RGB", (W, H), c)


def rgb(mask):
    return Image.merge("RGB", (mask, mask, mask))


def vgrad(stops):
    """Degradê vertical: [(posição 0..1, cor), ...]."""
    col = Image.new("RGB", (1, H))
    px = col.load()
    for y in range(H):
        t = y / (H - 1)
        for (p0, c0), (p1, c1) in zip(stops, stops[1:]):
            if p0 <= t <= p1:
                k = (t - p0) / (p1 - p0) if p1 > p0 else 0
                k = k * k * (3 - 2 * k)  # suave
                px[0, y] = tuple(round(a + (b - a) * k) for a, b in zip(c0, c1))
                break
    return col.resize((W, H))


def blob(cx, cy, rx, ry, power=2.0, strength=1.0):
    """Máscara de brilho elíptico: 255 no centro, zero na borda da elipse."""
    n = 256
    m = Image.new("L", (n, n))
    px = m.load()
    for y in range(n):
        for x in range(n):
            d = math.hypot((x + 0.5) / n * 2 - 1, (y + 0.5) / n * 2 - 1)
            k = max(0.0, 1 - d)
            k = k * k * (3 - 2 * k)  # sem quina no meio nem na borda
            px[x, y] = round(255 * strength * k ** (power / 2))
    m = m.resize((max(2, round(2 * rx)), max(2, round(2 * ry))), Image.BICUBIC)
    out = Image.new("L", (W, H), 0)
    out.paste(m, (round(cx - rx), round(cy - ry)))
    return out


def light(img, color, mask):
    """Soma luz colorida onde a máscara é clara."""
    return ImageChops.add(img, ImageChops.multiply(solid(color), rgb(mask)))


def vignette(img, k=0.55):
    m = Image.radial_gradient("L").resize((round(W * 1.25), round(H * 1.45)), Image.BICUBIC)
    x, y = (m.width - W) // 2, (m.height - H) // 2
    m = m.crop((x, y, x + W, y + H)).point(lambda v: round(255 - k * 255 * min(1, v / 255) ** 1.6))
    return ImageChops.multiply(img, rgb(m))


def grain(img, sigma=4.0):
    """Granulado fino: tira as faixas do degradê no JPEG."""
    n = Image.effect_noise((W, H), sigma)
    return ImageChops.add(img, rgb(n), 1.0, -128)


def clouds(seed, scale, sigma=60):
    """Manchas suaves (ruído grande ampliado e desfocado)."""
    random.seed(seed)
    w, h = max(2, W // scale), max(2, H // scale)
    n = Image.effect_noise((w, h), sigma)
    return n.resize((W, H), Image.BICUBIC).filter(ImageFilter.GaussianBlur(scale / 2))


# ---------- os fundos ----------

def azul():
    img = vgrad([(0, (8, 16, 38)), (0.55, (6, 11, 26)), (1, (3, 5, 12))])
    img = light(img, (40, 88, 170), blob(W * 0.5, H * 0.05, W * 0.7, H * 0.75, 2.2, 0.75))
    img = light(img, (20, 60, 120), blob(W * 0.15, H * 0.95, W * 0.5, H * 0.4, 2.5, 0.35))
    return grain(vignette(img, 0.45), 3.5)


def raios():
    img = vgrad([(0, (16, 22, 38)), (1, (5, 7, 13))])
    rays = Image.new("L", (W, H), 0)
    d = ImageDraw.Draw(rays)
    random.seed(7)
    ox, oy = W * 0.5, -H * 0.35
    for _ in range(16):
        a = math.radians(random.uniform(-38, 38) + 90)
        w = math.radians(random.uniform(1.2, 4.5))
        r = H * 2.2
        p1 = (ox + r * math.cos(a - w), oy + r * math.sin(a - w))
        p2 = (ox + r * math.cos(a + w), oy + r * math.sin(a + w))
        d.polygon([(ox, oy), p1, p2], fill=random.randint(40, 110))
    rays = rays.filter(ImageFilter.GaussianBlur(28))
    fade = Image.linear_gradient("L").resize((W, H)).point(lambda v: round(255 - v * 0.85))
    rays = ImageChops.multiply(rays, fade)
    img = light(img, (255, 236, 200), rays.point(lambda v: round(v * 0.55)))
    img = light(img, (255, 225, 170), blob(W * 0.5, 0, W * 0.32, H * 0.38, 2.0, 0.42))
    return grain(vignette(img, 0.4), 3.5)


def amanhecer():
    img = vgrad([(0, (14, 10, 34)), (0.45, (30, 14, 40)), (0.8, (66, 26, 30)), (1, (92, 40, 22))])
    img = light(img, (255, 130, 50), blob(W * 0.5, H * 1.08, W * 0.75, H * 0.42, 2.0, 0.55))
    img = light(img, (255, 190, 110), blob(W * 0.5, H * 1.02, W * 0.3, H * 0.16, 2.0, 0.45))
    return grain(vignette(img, 0.5), 4)


def dourado():
    img = vgrad([(0, (20, 14, 6)), (1, (8, 6, 3))])
    random.seed(11)
    layers = [(70, 26, 18, 140, 28), (40, 12, 26, 90, 12), (60, 5, 34, 60, 4)]
    for r_mean, blur, count, alpha, spread in layers:
        lay = Image.new("L", (W, H), 0)
        d = ImageDraw.Draw(lay)
        n = 0
        while n < count:
            x, y = random.uniform(0, W), random.uniform(0, H)
            # Menos brilho no meio, onde fica o texto.
            dx, dy = (x - W / 2) / (W * 0.36), (y - H / 2) / (H * 0.34)
            if dx * dx + dy * dy < 1 and random.random() < 0.85:
                continue
            r = random.uniform(r_mean * 0.5, r_mean * 1.5)
            d.ellipse([x - r, y - r, x + r, y + r], fill=round(alpha * random.uniform(0.4, 1)))
            n += 1
        lay = lay.filter(ImageFilter.GaussianBlur(blur))
        img = light(img, (255, 190, 90), lay)
    img = light(img, (120, 70, 20), blob(W * 0.5, H * 0.5, W * 0.6, H * 0.6, 2.0, 0.25))
    return grain(vignette(img, 0.5), 3.5)


def estrelas():
    img = vgrad([(0, (6, 8, 22)), (0.6, (12, 10, 32)), (1, (22, 14, 40))])
    # Faixa da via láctea, bem fraca, na diagonal.
    band = Image.new("L", (W, H), 0)
    ImageDraw.Draw(band).polygon([(-200, H * 0.9), (W * 0.35, -100), (W * 0.62, -100), (W * 0.1, H + 100)], fill=90)
    band = ImageChops.multiply(band.filter(ImageFilter.GaussianBlur(140)), clouds(3, 24, 70))
    img = light(img, (110, 90, 170), band.point(lambda v: round(v * 0.6)))
    random.seed(5)
    stars = Image.new("L", (W, H), 0)
    d = ImageDraw.Draw(stars)
    for _ in range(1100):
        x, y = random.uniform(0, W), random.uniform(0, H)
        r = random.choice([0.6, 0.7, 0.8, 1.0, 1.2, 1.6])
        d.ellipse([x - r, y - r, x + r, y + r], fill=random.randint(60, 230))
    big = Image.new("L", (W, H), 0)
    d = ImageDraw.Draw(big)
    for _ in range(40):
        x, y = random.uniform(0, W), random.uniform(0, H)
        d.ellipse([x - 2.2, y - 2.2, x + 2.2, y + 2.2], fill=255)
    glow = big.filter(ImageFilter.GaussianBlur(6)).point(lambda v: min(255, v * 3))
    img = light(img, (235, 240, 255), stars.filter(ImageFilter.GaussianBlur(0.5)))
    img = light(img, (200, 210, 255), glow.point(lambda v: round(v * 0.5)))
    img = light(img, (235, 240, 255), big.filter(ImageFilter.GaussianBlur(0.8)))
    return grain(vignette(img, 0.35), 2.5)


def pergaminho():
    base = solid((40, 28, 17))
    tex = ImageChops.add(clouds(21, 64, 50), clouds(22, 12, 30), 2.0, 0)
    tex = tex.point(lambda v: round(max(0, min(255, (v - 100) * 1.6))))
    img = light(base, (60, 42, 24), tex)
    img = light(img, (90, 62, 34), blob(W * 0.45, H * 0.4, W * 0.55, H * 0.55, 2.0, 0.5))
    return grain(vignette(img, 0.65), 6)


def mar():
    img = vgrad([(0, (5, 26, 34)), (0.6, (4, 18, 26)), (1, (2, 9, 14))])
    waves = Image.new("L", (W, H), 0)
    d = ImageDraw.Draw(waves)
    random.seed(9)
    for i in range(7):
        y0 = H * (0.45 + i * 0.09)
        amp = random.uniform(30, 70)
        freq = random.uniform(1.0, 1.8)
        ph = random.uniform(0, math.tau)
        pts = [(x, y0 + amp * math.sin(ph + freq * math.tau * x / W)) for x in range(-20, W + 21, 20)]
        d.line(pts, fill=random.randint(70, 140), width=random.randint(14, 30))
    waves = waves.filter(ImageFilter.GaussianBlur(22))
    img = light(img, (40, 150, 160), waves.point(lambda v: round(v * 0.45)))
    img = light(img, (30, 120, 140), blob(W * 0.5, H * 0.1, W * 0.7, H * 0.6, 2.2, 0.4))
    return grain(vignette(img, 0.45), 3.5)


def vinho():
    img = vgrad([(0, (32, 8, 16)), (1, (12, 3, 7))])
    img = light(img, (150, 30, 50), blob(W * 0.3, H * 0.2, W * 0.75, H * 0.8, 2.3, 0.55))
    streak = Image.new("L", (W, H), 0)
    ImageDraw.Draw(streak).polygon([(W * 0.55, -50), (W * 0.75, -50), (W * 0.35, H + 50), (W * 0.15, H + 50)], fill=60)
    img = light(img, (255, 160, 170), streak.filter(ImageFilter.GaussianBlur(120)).point(lambda v: round(v * 0.5)))
    return grain(vignette(img, 0.5), 3.5)


FUNDOS = [azul, raios, amanhecer, dourado, estrelas, pergaminho, mar, vinho]


def main():
    FULL.mkdir(parents=True, exist_ok=True)
    THUMB.mkdir(parents=True, exist_ok=True)
    for f in FUNDOS:
        random.seed(f.__name__)
        img = f()
        # O meio (onde fica o texto) tem que ser escuro para a letra branca ler bem.
        mid = img.crop((W // 4, H // 4, W * 3 // 4, H * 3 // 4)).convert("L")
        luma = ImageStat.Stat(mid).mean[0]
        assert luma < 75, f"{f.__name__}: meio claro demais ({luma:.0f})"
        img.save(FULL / f"{f.__name__}.jpg", quality=86, optimize=True, progressive=True)
        img.resize((320, 180), Image.LANCZOS).save(THUMB / f"{f.__name__}.jpg", quality=82, optimize=True)
        size = (FULL / f"{f.__name__}.jpg").stat().st_size // 1024
        print(f"{f.__name__:11} meio {luma:4.0f}/255  {size} KB")


if __name__ == "__main__":
    main()
