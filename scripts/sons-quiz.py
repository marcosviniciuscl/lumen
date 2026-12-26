#!/usr/bin/env python3
"""Desenha os sons do quiz (arte própria, sintetizada aqui, sem gravações de terceiros).

  tique.wav, taque.wav  relógio: um por segundo nas contagens ("Resposta em 3", "Próxima pergunta
                        em 10") e nos últimos 10 s do tempo de resposta
  passagem.wav          "vuuush" quando entra a próxima pergunta
  plim.wav              a resposta certa aparece
  fanfarra.wav          ranking final
  entrou.wav            alguém entrou na sala de espera

    python3 scripts/sons-quiz.py

Grava WAV (44,1 kHz, 16 bits, mono) em apps/desktop/src/lib/assets/sons/. O programa leva os
mesmos arquivos (`include_bytes!` em src-tauri/src/sound.rs) e a interface também (sem libmpv e na
demonstração). Mudou algum som, rode de novo e confira os dois lados.
"""
import math
import os
import random
import struct
import wave

RATE = 44100
OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'apps', 'desktop', 'src', 'lib', 'assets', 'sons')
TAU = 2 * math.pi


def silence(sec):
    return [0.0] * int(sec * RATE)


def mix(dst, src, at=0.0, gain=1.0):
    i0 = int(at * RATE)
    if len(dst) < i0 + len(src):
        dst.extend([0.0] * (i0 + len(src) - len(dst)))
    for i, v in enumerate(src):
        dst[i0 + i] += v * gain
    return dst


def decay_sine(f, sec, tau):
    return [math.exp(-i / RATE / tau) * math.sin(TAU * f * i / RATE) for i in range(int(sec * RATE))]


def noise_burst(sec, tau, rng):
    return [rng.uniform(-1, 1) * math.exp(-i / RATE / tau) for i in range(int(sec * RATE))]


def highpass(x, fc):
    """Passa-altas de um polo: tira o grave que embola nas caixas da igreja."""
    a = math.exp(-TAU * fc / RATE)
    out, px, py = [], 0.0, 0.0
    for v in x:
        py = a * (py + v - px)
        px = v
        out.append(py)
    return out


def fade(x, fin, fout):
    n_in, n_out = max(1, int(fin * RATE)), max(1, int(fout * RATE))
    for i in range(min(n_in, len(x))):
        x[i] *= i / n_in
    for i in range(min(n_out, len(x))):
        x[-1 - i] *= i / n_out
    return x


def normalize(x, peak_db):
    peak = max(abs(v) for v in x) or 1.0
    g = 10 ** (peak_db / 20) / peak
    return [v * g for v in x]


# Silêncio no começo de cada som: a saída de som que abre (a libmpv fecha quando fica parada)
# às vezes engole os primeiros milissegundos, e lá vai o estalo do relógio.
LEAD = 0.08


def save(name, x):
    x = silence(LEAD) + x
    os.makedirs(OUT, exist_ok=True)
    path = os.path.join(OUT, name)
    with wave.open(path, 'wb') as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(RATE)
        w.writeframes(b''.join(struct.pack('<h', max(-32767, min(32767, int(v * 32767)))) for v in x))
    print(f'{path}: {len(x) / RATE:.2f} s')


def clock(f1, f2, body, seed):
    """Batida de relógio de corda: o estalo, o metal (duas ressonâncias agudas) e a caixa de madeira."""
    rng = random.Random(seed)
    x = silence(0.14)
    mix(x, noise_burst(0.004, 0.0008, rng), gain=0.6)
    mix(x, decay_sine(f1, 0.14, 0.008), gain=0.9)
    mix(x, decay_sine(f2, 0.14, 0.004), gain=0.5)
    mix(x, decay_sine(body, 0.14, 0.02), gain=0.35)
    return normalize(fade(highpass(x, 300), 0.0005, 0.02), -3)


def whoosh():
    """Ruído num filtro passa-faixa que sobe e desce: o ar passando, a pergunta indo embora."""
    rng = random.Random(3)
    dur = 0.85
    n = int(dur * RATE)
    # Dois filtros em cascata (mais seletivo: menos chiado agudo).
    low = band = low2 = band2 = 0.0
    out = []
    for i in range(n):
        t = i / n
        fc = 250 + 2600 * math.sin(math.pi * min(1.0, t * 1.15)) ** 2
        f = 2 * math.sin(math.pi * fc / RATE)
        v = rng.uniform(-1, 1)
        low += f * band
        high = v - low - 0.5 * band
        band += f * high
        low2 += f * band2
        high2 = band - low2 - 0.5 * band2
        band2 += f * high2
        env = (t / 0.45) ** 1.6 if t < 0.45 else ((1 - t) / 0.55) ** 1.3
        out.append(band2 * env)
    return normalize(fade(out, 0.005, 0.03), -4)


def bell(f, dur, amp=1.0):
    """Sino de metal (parciais de um glockenspiel), ataque curto e decaimento longo."""
    parts = [(1.0, 1.0, 0.9), (2.0, 0.35, 0.55), (2.76, 0.28, 0.4), (5.4, 0.1, 0.2), (8.93, 0.04, 0.1)]
    n = int(dur * RATE)
    out = [0.0] * n
    for ratio, a, tau in parts:
        fr = f * ratio
        if fr > RATE / 2.2:
            continue
        for i in range(n):
            t = i / RATE
            out[i] += amp * a * math.exp(-t / tau) * math.sin(TAU * fr * t)
    return fade(out, 0.003, 0.05)


def ding():
    x = silence(1.5)
    mix(x, bell(1046.5, 1.4), 0.0)          # dó
    mix(x, bell(1568.0, 1.35, 0.85), 0.11)  # sol, logo depois: "plim"
    return normalize(fade(x, 0.0, 0.05), -4)


def brass(f, dur, amp=1.0):
    """Metal sintetizado: harmônicos que ganham brilho no ataque e um vibrato leve no fim."""
    n = int(dur * RATE)
    out = [0.0] * n
    ph = 0.0
    for i in range(n):
        t = i / RATE
        env = min(1.0, t / 0.025) * (1.0 if t < dur - 0.08 else max(0.0, (dur - t) / 0.08))
        bright = min(1.0, t / 0.06)
        vib = 0.004 * math.sin(TAU * 5.5 * t) if t > 0.15 else 0.0
        ph += TAU * f * (1 + vib) / RATE
        s = 0.0
        for h in range(1, 9):
            s += math.sin(h * ph) / h ** (1.6 - 0.6 * bright)
        out[i] = amp * env * s
    return out


def fanfare():
    x = silence(2.0)
    for at, f, d in [(0.0, 392.0, 0.12), (0.13, 523.25, 0.12), (0.26, 659.25, 0.12), (0.39, 783.99, 0.24)]:
        mix(x, brass(f, d), at)
    for f in (523.25, 659.25, 783.99, 1046.5):  # dó maior, o acorde final
        mix(x, brass(f, 1.25), 0.68, 0.5)
    return normalize(fade(highpass(x, 120), 0.002, 0.15), -3)


def pop():
    """Bolha que estoura: o tom sobe rápido e some."""
    dur = 0.12
    out, ph = [], 0.0
    for i in range(int(dur * RATE)):
        t = i / RATE
        f = 380 + 900 * (1 - math.exp(-t / 0.012))
        ph += TAU * f / RATE
        out.append(math.exp(-t / 0.03) * min(1.0, t / 0.002) * math.sin(ph))
    return normalize(fade(out, 0.0, 0.02), -9)


if __name__ == '__main__':
    save('tique.wav', clock(3400, 5200, 1500, 1))
    save('taque.wav', clock(2300, 3600, 1000, 2))
    save('passagem.wav', whoosh())
    save('plim.wav', ding())
    save('fanfarra.wav', fanfare())
    save('entrou.wav', pop())
