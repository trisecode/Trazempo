#!/usr/bin/env python3
"""Genera los efectos de sonido de Trazempo en WAV PCM16 estéreo a 48 kHz.

Cada efecto se construye a partir de grabaciones CC0 (Kenney, OpenGameArt) y, cuando
conviene, de síntesis por código (aire, fricción, capas de viento). También convierte la
música y la narración generadas a 48 kHz y escribe `manifest.json` con origen, licencia,
duración, pico y SHA-256 de cada archivo.

Uso desde la raíz del repositorio:

    uv run --with numpy --with scipy python audios/generar_efectos.py \
        --fuentes target/audio-src/src --descargas target/audio-src/descargas --salida audios
"""
from __future__ import annotations

import argparse
import hashlib
import json
import subprocess
import wave
from pathlib import Path

import numpy as np
from scipy import signal

SR = 48000

FUENTES = {
    "kenney_impact": {"nombre": "Impact Sounds", "autor": "Kenney (kenney.nl)",
                      "url": "https://kenney.nl/assets/impact-sounds", "licencia": "CC0 1.0"},
    "kenney_rpg": {"nombre": "RPG Audio", "autor": "Kenney (kenney.nl)",
                   "url": "https://kenney.nl/assets/rpg-audio", "licencia": "CC0 1.0"},
    "oga_cuero": {"nombre": "Footsteps Leather, Cloth, Armor", "autor": "HaelDB",
                  "url": "https://opengameart.org/content/footsteps-leather-cloth-armor",
                  "licencia": "CC0 (también OGA-BY 3.0)"},
    "oga_owlish": {"nombre": "Sound Effects Pack", "autor": "OwlishMedia",
                   "url": "https://opengameart.org/content/sound-effects-pack", "licencia": "CC0"},
    "oga_punch": {"nombre": "Punch", "autor": "Iwan 'qubodup' Gabovitch",
                  "url": "https://opengameart.org/content/punch", "licencia": "CC0"},
    "oga_hits": {"nombre": "37 hits/punches", "autor": "qubodup",
                 "url": "https://opengameart.org/content/37-hitspunches", "licencia": "CC0"},
    "oga_hurt": {"nombre": "Hurt / Death sound effect for character", "autor": "Badre-Eddine",
                 "url": "https://opengameart.org/content/hurt-death-sound-effect-for-character",
                 "licencia": "CC0"},
    "oga_manhurt": {"nombre": "Man hurt sounds", "autor": "Aharabada",
                    "url": "https://opengameart.org/content/man-hurt-sounds", "licencia": "CC0"},
    "oga_wind": {"nombre": "wind1", "autor": "Luke.RUSTLTD",
                 "url": "https://opengameart.org/content/wind1", "licencia": "CC0"},
    "oga_shortwind": {"nombre": "Short wind sound", "autor": "remaxim",
                      "url": "https://opengameart.org/content/short-wind-sound", "licencia": "CC0"},
    "oga_birds": {"nombre": "Ambient Bird Sounds", "autor": "isaiah658",
                  "url": "https://opengameart.org/content/ambient-bird-sounds", "licencia": "CC0"},
    "oga_forest": {"nombre": "Forest bird sounds", "autor": "pauliuw",
                   "url": "https://opengameart.org/content/forest-bird-sounds", "licencia": "CC0"},
    "oga_breathing": {"nombre": "Breathing Tired", "autor": "mikeask",
                      "url": "https://opengameart.org/content/breathing-tired", "licencia": "CC0"},
    "oga_accion": {"nombre": "Action Theme Song", "autor": "Ogrebane",
                   "url": "https://opengameart.org/content/action-theme-song", "licencia": "CC0"},
    "sintesis": {"nombre": "Síntesis por código", "autor": "audios/generar_efectos.py",
                 "url": None, "licencia": "CC0"},
    "musica_ia": {"nombre": "Música instrumental generada con IA (MiniMax)", "autor": "MiniMax",
                  "url": None, "licencia": "Generado para este proyecto"},
    "voz_ia": {"nombre": "Narración de prueba con TTS (MiniMax)", "autor": "MiniMax",
               "url": None, "licencia": "Generado para este proyecto"},
}

REGISTRO: list[dict] = []


# ---------------------------------------------------------------- utilidades de audio

def db2lin(db: float) -> float:
    return 10.0 ** (db / 20.0)


def pico_db(x: np.ndarray) -> float:
    p = float(np.max(np.abs(x))) if x.size else 0.0
    return 20.0 * np.log10(p) if p > 0 else float("-inf")


def normalizar(x: np.ndarray, pico_dbfs: float) -> np.ndarray:
    p = float(np.max(np.abs(x))) if x.size else 0.0
    return x * (db2lin(pico_dbfs) / p) if p > 0 else x


def decodificar(path: Path, canales: int = 1) -> np.ndarray:
    """Decodifica con FFmpeg a float64 a 48 kHz (mono o estéreo)."""
    cmd = ["ffmpeg", "-v", "error", "-nostdin", "-i", str(path), "-f", "f32le",
           "-ac", str(canales), "-ar", str(SR), "-"]
    raw = subprocess.run(cmd, capture_output=True, check=True).stdout
    x = np.frombuffer(raw, dtype=np.float32).astype(np.float64)
    return x.reshape(-1, canales) if canales == 2 else x


def filtro(x: np.ndarray, tipo: str, fc, orden: int = 2) -> np.ndarray:
    sos = signal.butter(orden, fc, tipo, fs=SR, output="sos")
    return signal.sosfilt(sos, x, axis=0)


def shelf(x: np.ndarray, fc: float, ganancia_db: float, tipo: str = "low") -> np.ndarray:
    """Ecualizador de estante RBJ (pendiente 1)."""
    a_ = 10.0 ** (ganancia_db / 40.0)
    w0 = 2.0 * np.pi * fc / SR
    alpha = np.sin(w0) / 2.0 * np.sqrt(2.0)
    cw = np.cos(w0)
    if tipo == "low":
        b = [a_ * ((a_ + 1) - (a_ - 1) * cw + 2 * np.sqrt(a_) * alpha),
             2 * a_ * ((a_ - 1) - (a_ + 1) * cw),
             a_ * ((a_ + 1) - (a_ - 1) * cw - 2 * np.sqrt(a_) * alpha)]
        a = [(a_ + 1) + (a_ - 1) * cw + 2 * np.sqrt(a_) * alpha,
             -2 * ((a_ - 1) + (a_ + 1) * cw),
             (a_ + 1) + (a_ - 1) * cw - 2 * np.sqrt(a_) * alpha]
    else:
        b = [a_ * ((a_ + 1) + (a_ - 1) * cw + 2 * np.sqrt(a_) * alpha),
             -2 * a_ * ((a_ - 1) + (a_ + 1) * cw),
             a_ * ((a_ + 1) + (a_ - 1) * cw - 2 * np.sqrt(a_) * alpha)]
        a = [(a_ + 1) - (a_ - 1) * cw + 2 * np.sqrt(a_) * alpha,
             2 * ((a_ - 1) - (a_ + 1) * cw),
             (a_ + 1) - (a_ - 1) * cw - 2 * np.sqrt(a_) * alpha]
    b = np.array(b) / a[0]
    a = np.array(a) / a[0]
    return signal.lfilter(b, a, x, axis=0)


def _aplicar(x: np.ndarray, curva: np.ndarray) -> np.ndarray:
    return x * (curva[:, None] if x.ndim == 2 else curva)


def fundidos(x: np.ndarray, entrada_ms: float = 0.5, salida_ms: float = 12.0) -> np.ndarray:
    """Fundidos de coseno alzado para evitar clics sin suavizar el ataque."""
    x = x.copy()
    n = len(x)
    a = min(int(entrada_ms * SR / 1000), n // 2)
    b = min(int(salida_ms * SR / 1000), n // 2)
    if a > 0:
        x[:a] = _aplicar(x[:a], 0.5 - 0.5 * np.cos(np.linspace(0.0, np.pi, a)))
    if b > 0:
        x[-b:] = _aplicar(x[-b:], 0.5 + 0.5 * np.cos(np.linspace(0.0, np.pi, b)))
    return x


def _magnitud(x: np.ndarray) -> np.ndarray:
    return np.abs(x) if x.ndim == 1 else np.max(np.abs(x), axis=1)


def recortar_inicio(x: np.ndarray, umbral_db: float = -30.0, previo_ms: float = 1.0) -> np.ndarray:
    """Deja el ataque al principio del archivo, importante para sincronizar con el contacto."""
    m = _magnitud(x)
    if m.size == 0:
        return x
    thr = float(np.max(m)) * db2lin(umbral_db)
    i = int(np.argmax(m >= thr))
    return x[max(0, i - int(previo_ms * SR / 1000)):]


def recortar_final(x: np.ndarray, umbral_db: float = -50.0, cola_ms: float = 20.0) -> np.ndarray:
    m = _magnitud(x)
    if m.size == 0:
        return x
    thr = float(np.max(m)) * db2lin(umbral_db)
    idx = np.nonzero(m >= thr)[0]
    if idx.size == 0:
        return x
    return x[:min(len(x), int(idx[-1]) + int(cola_ms * SR / 1000))]


def envolvente(x: np.ndarray, ventana_ms: float = 10.0, salto_ms: float = 5.0):
    m = _magnitud(x)
    v = max(1, int(ventana_ms * SR / 1000))
    h = max(1, int(salto_ms * SR / 1000))
    n = max(1, (len(m) - v) // h + 1)
    env = np.array([np.sqrt(np.mean(m[i * h:i * h + v] ** 2)) for i in range(n)])
    return env, h


def segmentos(x: np.ndarray, separacion_s: float = 0.22, umbral_db: float = -26.0,
              margen_ms: float = 4.0, cola_ms: float = 60.0, min_s: float = 0.08):
    """Trozos individuales (pisadas, respiraciones) separados por silencios."""
    env, h = envolvente(x)
    thr = float(env.max()) * db2lin(umbral_db)
    activos = env >= thr
    grupos: list[tuple[int, int]] = []
    inicio = None
    for i, a in enumerate(activos):
        if a and inicio is None:
            inicio = i
        elif not a and inicio is not None:
            grupos.append((inicio, i))
            inicio = None
    if inicio is not None:
        grupos.append((inicio, len(activos)))
    fusion: list[tuple[int, int]] = []
    for g in grupos:
        if fusion and (g[0] - fusion[-1][1]) * h / SR < separacion_s:
            fusion[-1] = (fusion[-1][0], g[1])
        else:
            fusion.append(g)
    trozos = []
    for k, (a, _b) in enumerate(fusion):
        ini = max(0, a * h - int(margen_ms * SR / 1000))
        fin = fusion[k + 1][0] * h - int(8 * SR / 1000) if k + 1 < len(fusion) else len(x)
        s = recortar_final(x[ini:fin], -50.0, cola_ms)
        if len(s) / SR >= min_s:
            trozos.append(fundidos(s, 0.5, 12.0))
    return trozos


def mezclar(capas, duracion_s: float | None = None) -> np.ndarray:
    """Suma capas (señal, instante en s, ganancia lineal) en un mismo archivo."""
    n = max(int(round(t * SR)) + len(s) for s, t, _g in capas)
    if duracion_s is not None:
        n = int(duracion_s * SR)
    buf = np.zeros(n)
    for s, t, g in capas:
        i = int(round(t * SR))
        if i >= n:
            continue
        j = min(n, i + len(s))
        buf[i:j] += g * s[:j - i]
    return buf


def campana(n: int, pos_pico: float = 0.5, expo: float = 1.0) -> np.ndarray:
    u = np.linspace(0.0, 1.0, n)
    return np.where(u < pos_pico,
                    np.sin(0.5 * np.pi * u / pos_pico) ** (2 * expo),
                    np.cos(0.5 * np.pi * (u - pos_pico) / (1 - pos_pico)) ** (2 * expo))


# ---------------------------------------------------------------- síntesis

def _soplido_mono(n: int, dur_s: float, f_ini: float, f_pico: float, f_fin: float,
                  ancho_oct: float, pos_pico: float, rng: np.random.Generator) -> np.ndarray:
    nperseg, solape = 1024, 768
    f, t, z = signal.stft(rng.standard_normal(n), fs=SR, nperseg=nperseg, noverlap=solape)
    u = np.clip(t / dur_s, 0.0, 1.0)
    fc = np.where(u < pos_pico,
                  f_ini * (f_pico / f_ini) ** (u / pos_pico),
                  f_pico * (f_fin / f_pico) ** ((u - pos_pico) / (1.0 - pos_pico)))
    lf = np.log2(np.maximum(f, 20.0))[:, None]
    mascara = np.exp(-0.5 * ((lf - np.log2(fc)[None, :]) / (ancho_oct / 2.355)) ** 2)
    _, y = signal.istft(z * mascara, fs=SR, nperseg=nperseg, noverlap=solape)
    y = y[:n] if len(y) >= n else np.pad(y, (0, n - len(y)))
    return y


def soplido(dur_s: float, f_ini: float, f_pico: float, f_fin: float, ancho_oct: float = 1.4,
            pos_pico: float = 0.55, semilla: int = 1, esterero: bool = True) -> np.ndarray:
    """Desplazamiento de aire: ruido con banda que sube y baja, y envolvente de campana."""
    n = int(dur_s * SR)
    rng = np.random.default_rng(semilla)
    canales = [_soplido_mono(n, dur_s, f_ini, f_pico, f_fin, ancho_oct, pos_pico, rng)
               for _ in range(2 if esterero else 1)]
    y = _aplicar(np.stack(canales, axis=1) if esterero else canales[0], campana(n, pos_pico))
    return y / (np.max(np.abs(y)) or 1.0)


def friccion(dur_s: float, f_lo: float, f_hi: float, semilla: int = 3, ataque_ms: float = 8.0,
             caida: float = 3.0, grano_hz: float = 70.0) -> np.ndarray:
    """Fricción de suela contra el suelo: ruido filtrado con grano irregular y caída."""
    n = int(dur_s * SR)
    rng = np.random.default_rng(semilla)
    x = filtro(rng.standard_normal(n), "bandpass", [f_lo, f_hi], 2)
    grano = filtro(rng.standard_normal(n), "lowpass", grano_hz, 2)
    grano = grano / (np.max(np.abs(grano)) or 1.0)
    x = x * (0.55 + 0.45 * grano)
    t = np.arange(n) / SR
    x = x * np.minimum(1.0, t / (ataque_ms / 1000.0)) * np.exp(-caida * t / dur_s)
    return x / (np.max(np.abs(x)) or 1.0)


def aire_sobre_viento(x: np.ndarray, nivel_db: float = -16.0, semilla: int = 5) -> np.ndarray:
    """Viento estéreo: la grabación mono más una capa de aire agudo que sigue su envolvente."""
    env, h = envolvente(x, 400.0, 100.0)
    env = np.interp(np.arange(len(x)), np.arange(len(env)) * h, env)
    env = env / (env.max() or 1.0)
    rng = np.random.default_rng(semilla)
    aire = filtro(rng.standard_normal((len(x), 2)), "bandpass", [1500.0, 8000.0], 2)
    aire = aire * env[:, None]
    rms_x = float(np.sqrt(np.mean(x ** 2)))
    rms_a = float(np.sqrt(np.mean(aire ** 2))) or 1.0
    aire = aire * (db2lin(nivel_db) * rms_x / rms_a)
    return np.stack([x, x], axis=1) + aire


# ---------------------------------------------------------------- salida y registro

def escribir_wav(path: Path, x: np.ndarray) -> tuple[int, float]:
    """WAV PCM16 estéreo a 48 kHz con cabecera RIFF de 44 bytes."""
    if x.ndim == 1:
        x = np.stack([x, x], axis=1)
    pcm = np.clip(np.round(x * 32767.0), -32768, 32767).astype("<i2")
    path.parent.mkdir(parents=True, exist_ok=True)
    with wave.open(str(path), "wb") as w:
        w.setnchannels(2)
        w.setsampwidth(2)
        w.setframerate(SR)
        w.writeframes(pcm.tobytes())
    m = _magnitud(x)
    pico = float(np.max(m)) or 1e-12
    onset = int(np.argmax(m >= pico * db2lin(-30.0)))
    return len(x), 1000.0 * onset / SR


def registrar(salida: Path, ruta: str, x: np.ndarray, categoria: str, descripcion: str,
              fuentes: list[tuple[str, str | None]], extra: dict | None = None) -> np.ndarray:
    path = salida / ruta
    frames, onset_ms = escribir_wav(path, x)
    datos = path.read_bytes()
    m = _magnitud(x)
    entrada = {
        "ruta": ruta,
        "categoria": categoria,
        "descripcion": descripcion,
        "duracion_s": round(frames / SR, 3),
        "sample_frames": frames,
        "pico_dbfs": round(pico_db(x), 2),
        "onset_ms": round(onset_ms, 2),
        "sha256": hashlib.sha256(datos).hexdigest(),
        "origen": [],
    }
    for fid, archivo in fuentes:
        f = dict(FUENTES[fid])
        if archivo:
            f["archivo_origen"] = archivo
        entrada["origen"].append(f)
    if extra:
        entrada.update(extra)
    REGISTRO.append(entrada)
    print(f"  {ruta:44s} {frames / SR:6.2f} s  pico {pico_db(x):6.1f} dBFS  onset {onset_ms:6.1f} ms")
    return x


# ---------------------------------------------------------------- categorías

def construir_pasos(F: Path, salida: Path) -> dict[str, list[np.ndarray]]:
    print("pasos")
    pasos: dict[str, list[np.ndarray]] = {}

    # Zapatillas: pisadas reales de zapatillas de correr sobre madera (21 pasos a ~146 ppm).
    rs = decodificar(F / "oga_owlish/Footsteps/running-shoes-2.wav")
    trozos = segmentos(rs, separacion_s=0.2, umbral_db=-18.0)
    cand = [s for s in trozos if 0.08 <= len(s) / SR <= 0.45]
    cand.sort(key=lambda s: -float(np.max(np.abs(s))))
    print(f"  running-shoes-2: {len(trozos)} pisadas detectadas, se usan las 4 más definidas")
    pasos["zapatilla"] = []
    for i, s in enumerate(cand[:4]):
        # Paso bajo: la goma de la zapatilla da un golpe sordo, sin el chasquido del tacón de cuero.
        s = filtro(filtro(recortar_inicio(s), "highpass", 90.0), "lowpass", 2200.0)
        s = fundidos(recortar_final(s, -38.0, 40.0), 0.5, 20.0)
        pasos["zapatilla"].append(registrar(
            salida, f"pasos/paso_zapatilla_{i + 1:02d}.wav", normalizar(s, -8.0), "pasos",
            "Pisada de zapatilla sobre suelo duro",
            [("oga_owlish", "Footsteps/running-shoes-2.wav")]))

    # Botas de cuero: pisada de cuero sobre madera hueca más el peso seco del tacón.
    pasos["bota_cuero"] = []
    for i, nombre in enumerate(("step_lth1", "step_lth2", "step_lth33", "step_lth4")):
        cuero = decodificar(F / f"oga_footsteps-leather-cloth-armor/footsteps/{nombre}.ogg")
        tacon = decodificar(F / f"kenney_impact-sounds/Audio/footstep_wood_00{i}.ogg")
        cuero = filtro(recortar_inicio(cuero), "highpass", 70.0)
        tacon = recortar_inicio(tacon)
        m = mezclar([(normalizar(cuero, -6.0), 0.0, 1.0), (normalizar(tacon, -6.0), 0.004, 0.5)])
        m = fundidos(recortar_final(m, -50.0, 25.0), 0.5, 15.0)
        pasos["bota_cuero"].append(registrar(
            salida, f"pasos/paso_bota_cuero_{i + 1:02d}.wav", normalizar(m, -7.0), "pasos",
            "Pisada de bota de cuero con tacón sobre suelo duro",
            [("oga_cuero", f"footsteps/{nombre}.ogg"),
             ("kenney_impact", f"Audio/footstep_wood_00{i}.ogg")]))

    # Botas pesadas: pisada firme de bota sobre grava, refuerzo metálico y cuerpo grave.
    pasos["bota_pesada"] = []
    for i, sufijo in enumerate(("", " (2)", " (3)", " (4)")):
        dura = decodificar(F / f"oga_owlish/Footsteps/hard-footstep{i + 1}.wav")
        metal = decodificar(F / f"oga_footsteps-leather-cloth-armor/footsteps/step_metal{sufijo}.ogg")
        grave = decodificar(F / f"kenney_impact-sounds/Audio/impactSoft_heavy_00{i}.ogg")
        dura, metal, grave = recortar_inicio(dura), recortar_inicio(metal), recortar_inicio(grave)
        # La pisada original es sobre grava: se atenúa el crujido para dejar el golpe grave.
        dura = filtro(dura, "lowpass", 1800.0)
        m = mezclar([(normalizar(dura, -6.0), 0.0, 1.0),
                     (normalizar(metal, -6.0), 0.0, 0.35),
                     (normalizar(grave, -6.0), 0.0, 0.65)])
        m = shelf(m, 120.0, 3.0, "low")
        m = fundidos(recortar_final(m, -50.0, 30.0), 0.5, 20.0)
        pasos["bota_pesada"].append(registrar(
            salida, f"pasos/paso_bota_pesada_{i + 1:02d}.wav", normalizar(m, -6.0), "pasos",
            "Pisada de bota pesada con refuerzo metálico",
            [("oga_owlish", f"Footsteps/hard-footstep{i + 1}.wav"),
             ("oga_cuero", f"footsteps/step_metal{sufijo}.ogg"),
             ("kenney_impact", f"Audio/impactSoft_heavy_00{i}.ogg")]))
    return pasos


def construir_movimiento(F: Path, salida: Path, pasos: dict[str, list[np.ndarray]]) -> None:
    print("movimiento")
    tela = decodificar(F / "oga_owlish/Cloth, Rustle/320141__owlstorm__blanket-movement-3.wav")
    tela = filtro(tela, "highpass", 250.0)
    v = int(0.9 * SR)
    ventanas = [tela[i:i + v] for i in range(0, len(tela) - v + 1, int(0.1 * SR))]
    ventanas.sort(key=lambda s: -float(np.sqrt(np.mean(s ** 2))))
    roce_largo = fundidos(ventanas[0], 30.0, 80.0)

    # Carrera: seis pasos seguidos a cadencia de carrera, con roce de ropa entre zancadas.
    for nombre, intervalo, semilla in (("zapatilla", 0.30, 21), ("bota_cuero", 0.33, 22),
                                       ("bota_pesada", 0.37, 23)):
        rng = np.random.default_rng(semilla)
        capas = []
        t = 0.0
        for k in range(6):
            capas.append((pasos[nombre][k % 4], t, db2lin(float(rng.uniform(-1.2, 0.8)))))
            t += intervalo + float(rng.uniform(-0.008, 0.008))
        for k in range(3):
            capas.append((roce_largo, k * 2 * intervalo + 0.03, db2lin(-13.0)))
        m = fundidos(mezclar(capas), 1.0, 30.0)
        registrar(salida, f"movimiento/carrera_{nombre}.wav", normalizar(m, -6.0), "movimiento",
                  f"Carrera de seis pasos ({nombre.replace('_', ' ')}) con roce de ropa",
                  [("oga_owlish", "Cloth, Rustle/320141__owlstorm__blanket-movement-3.wav")],
                  extra={"pasos_usados": [f"pasos/paso_{nombre}_{i + 1:02d}.wav" for i in range(4)]})

    # Frenada: apoyo inicial más fricción de la suela contra el suelo.
    raspado = decodificar(F / "oga_owlish/Impacts/scrape1.wav")
    raspado = filtro(recortar_inicio(raspado), "highpass", 300.0)
    raspado = normalizar(raspado, -6.0)
    fr1 = friccion(0.38, 1200.0, 6000.0, semilla=11)
    m1 = mezclar([(raspado, 0.0, 0.5), (fr1, 0.01, 0.6), (pasos["zapatilla"][0], 0.0, 0.7)])
    registrar(salida, "movimiento/frenada_01.wav", normalizar(fundidos(m1, 0.5, 30.0), -6.0),
              "movimiento", "Frenada corta de zapatilla",
              [("oga_owlish", "Impacts/scrape1.wav"), ("sintesis", "friccion()"),
               ("oga_owlish", "Footsteps/running-shoes-2.wav")])
    fr2 = friccion(0.62, 500.0, 3500.0, semilla=12, caida=2.5)
    m2 = mezclar([(raspado, 0.0, 0.45), (fr2, 0.01, 0.7), (pasos["bota_pesada"][0], 0.0, 0.8)])
    registrar(salida, "movimiento/frenada_02.wav", normalizar(fundidos(m2, 0.5, 40.0), -5.0),
              "movimiento", "Frenada larga de bota",
              [("oga_owlish", "Impacts/scrape1.wav"), ("sintesis", "friccion()"),
               ("oga_owlish", "Footsteps/hard-footstep1.wav")])

    # Roce de ropa: movimientos de tela reales.
    b6 = decodificar(F / "oga_owlish/Cloth, Rustle/320144__owlstorm__blanket-movement-6.wav")
    b3 = decodificar(F / "oga_owlish/Cloth, Rustle/320141__owlstorm__blanket-movement-3.wav")
    k3 = decodificar(F / "kenney_rpg-audio/Audio/cloth3.ogg")
    b6 = filtro(recortar_inicio(b6), "highpass", 250.0)
    b3 = filtro(recortar_inicio(b3), "highpass", 250.0)
    k3 = filtro(recortar_inicio(k3), "highpass", 150.0)
    v = int(1.1 * SR)
    ventanas = [(i, b3[i:i + v]) for i in range(0, len(b3) - v + 1, int(0.1 * SR))]
    ventanas.sort(key=lambda it: -float(np.sqrt(np.mean(it[1] ** 2))))
    primera = ventanas[0]
    segunda = next((it for it in ventanas if abs(it[0] - primera[0]) >= v), ventanas[-1])
    for n, (s, fuente, archivo) in enumerate((
            (b6, "oga_owlish", "Cloth, Rustle/320144__owlstorm__blanket-movement-6.wav"),
            (primera[1], "oga_owlish", "Cloth, Rustle/320141__owlstorm__blanket-movement-3.wav"),
            (segunda[1], "oga_owlish", "Cloth, Rustle/320141__owlstorm__blanket-movement-3.wav"),
            (k3, "kenney_rpg", "Audio/cloth3.ogg"))):
        s = fundidos(recortar_final(s, -45.0, 60.0), 8.0, 60.0)
        registrar(salida, f"movimiento/roce_ropa_{n + 1:02d}.wav", normalizar(s, -9.0), "movimiento",
                  "Roce de ropa", [(fuente, archivo)])

    # Viento de movimiento: ráfaga real recortada y soplido sintetizado más amplio.
    corto = decodificar(F / "oga_viento_corto/oga_short-wind.wav")
    corto = recortar_inicio(corto)
    n = int(1.2 * SR)
    seg = corto[:n] if len(corto) >= n else np.pad(corto, (0, n - len(corto)))
    m = _aplicar(normalizar(seg, -6.0), campana(n, 0.45))
    registrar(salida, "movimiento/viento_movimiento_01.wav", normalizar(m, -9.0), "movimiento",
              "Ráfaga de viento al pasar corriendo", [("oga_shortwind", "oga_short-wind.wav")])
    n2 = int(1.8 * SR)
    grave = soplido(1.8, 150.0, 520.0, 160.0, ancho_oct=1.8, pos_pico=0.5, semilla=31)
    agudo = soplido(1.8, 900.0, 3200.0, 1000.0, ancho_oct=1.6, pos_pico=0.5, semilla=32)
    m2 = grave + 0.35 * agudo
    m2 = _aplicar(m2, campana(n2, 0.5))
    registrar(salida, "movimiento/viento_movimiento_02.wav", normalizar(m2, -8.0), "movimiento",
              "Viento amplio de desplazamiento", [("sintesis", "soplido()")])


def construir_golpes(F: Path, salida: Path) -> None:
    print("golpes")
    qb = [recortar_inicio(decodificar(F / f"oga_qubodup-punch/qubodupPunch/qubodupPunch0{n}.flac"))
          for n in range(1, 6)]
    kh = [recortar_inicio(decodificar(F / f"kenney_impact-sounds/Audio/impactPunch_heavy_00{n}.ogg"))
          for n in range(5)]
    km = [recortar_inicio(decodificar(F / f"kenney_impact-sounds/Audio/impactPunch_medium_00{n}.ogg"))
          for n in range(5)]
    hit = recortar_inicio(decodificar(F / "oga_owlish/Impacts/hit.wav"))
    recetas = [(qb[0], kh[0], 0.75, 0.0), (qb[3], km[1], 0.70, 0.45),
               (qb[4], kh[2], 0.75, 0.0), (qb[1], kh[4], 0.70, 0.40)]
    for i, (base, cuerpo, g_cuerpo, g_hit) in enumerate(recetas):
        capas = [(normalizar(base, -6.0), 0.0, 1.0), (normalizar(cuerpo, -6.0), 0.0, g_cuerpo)]
        fuentes = [("oga_punch", f"qubodupPunch/qubodupPunch0{[0, 3, 4, 1][i] + 1}.flac"),
                   ("kenney_impact", "Audio/impactPunch_heavy_00{}.ogg".format([0, 1, 2, 4][i])
                    if i != 1 else "Audio/impactPunch_medium_001.ogg")]
        if g_hit:
            capas.append((normalizar(hit, -6.0), 0.0, g_hit))
            fuentes.append(("oga_owlish", "Impacts/hit.wav"))
        m = fundidos(recortar_final(mezclar(capas), -50.0, 30.0), 0.5, 20.0)
        registrar(salida, f"golpes/punal_{i + 1:02d}.wav", normalizar(m, -2.0), "golpes",
                  "Puñetazo: golpe seco con cuerpo grave", fuentes)

    for i, (dur, fi, fp, ff, semilla) in enumerate((
            (0.28, 500.0, 2600.0, 700.0, 41), (0.45, 350.0, 2200.0, 450.0, 42),
            (0.80, 250.0, 1800.0, 300.0, 43))):
        n = int(dur * SR)
        a = soplido(dur, fi, fp, ff, semilla=semilla)
        b = soplido(dur, 2500.0, 7000.0, 3000.0, ancho_oct=1.2, semilla=semilla + 10)
        m = _aplicar(a + 0.25 * b, campana(n, 0.55))
        registrar(salida, f"golpes/aire_{i + 1:02d}.wav", normalizar(m, -6.0), "golpes",
                  "Desplazamiento del aire (soplido)", [("sintesis", "soplido()")])

    suaves = [recortar_inicio(decodificar(F / f"kenney_impact-sounds/Audio/impactSoft_heavy_00{n}.ogg"))
              for n in (0, 2, 4)]
    for i, nhit in enumerate((9, 12, 19)):
        golpe = recortar_inicio(decodificar(F / f"oga_golpes/hits/hit{nhit:02d}.mp3.flac"))
        m = mezclar([(normalizar(golpe, -6.0), 0.0, 1.0), (normalizar(suaves[i], -6.0), 0.0, 0.6)])
        m = fundidos(recortar_final(m, -50.0, 30.0), 0.5, 20.0)
        registrar(salida, f"golpes/impacto_{i + 1:02d}.wav", normalizar(m, -2.0), "golpes",
                  "Impacto sobre el cuerpo",
                  [("oga_hits", f"hits/hit{nhit:02d}.mp3.flac"),
                   ("kenney_impact", "Audio/impactSoft_heavy_00{}.ogg".format((0, 2, 4)[i]))])


def construir_personajes(F: Path, salida: Path) -> None:
    print("personajes")
    hombre = decodificar(F / "oga_owlish/Human/breath-male.wav")
    hombre = filtro(recortar_inicio(hombre), "highpass", 80.0)[: int(6.0 * SR)]
    registrar(salida, "personajes/respiracion_01.wav",
              normalizar(fundidos(hombre, 40.0, 250.0), -9.0), "personajes",
              "Respiración agitada (jadeo continuo, voz masculina)",
              [("oga_owlish", "Human/breath-male.wav")])
    jadeo = decodificar(F / "oga_owlish/Human/gasp1.wav")
    jadeo = filtro(recortar_inicio(jadeo, -35.0, 20.0), "highpass", 80.0)
    registrar(salida, "personajes/respiracion_02.wav",
              normalizar(fundidos(recortar_final(jadeo, -45.0, 120.0), 20.0, 200.0), -9.0),
              "personajes", "Respiración entrecortada de esfuerzo",
              [("oga_owlish", "Human/gasp1.wav")])
    cansada = decodificar(F / "oga_sueltos/oga_breathing-tired.wav")
    cansada = filtro(recortar_inicio(cansada, -35.0, 20.0), "highpass", 80.0)
    registrar(salida, "personajes/respiracion_03.wav",
              normalizar(fundidos(recortar_final(cansada, -45.0, 120.0), 20.0, 200.0), -9.0),
              "personajes", "Respiración cansada (tres inhalaciones y tres exhalaciones)",
              [("oga_breathing", "oga_breathing-tired.wav")])

    g1 = decodificar(F / "oga_esfuerzo/4.mp3")
    g2 = decodificar(F / "oga_esfuerzo/16.mp3")
    dolor = decodificar(F / "oga_esfuerzo/oga_man-hurt.ogg")
    trozos = segmentos(dolor, separacion_s=0.15, umbral_db=-24.0)
    trozos.sort(key=lambda s: len(s))
    print(f"  man-hurt: {len(trozos)} sonidos vocales detectados")
    for n, (s, fuente, archivo) in enumerate((
            (g1, "oga_hurt", "4.mp3"), (g2, "oga_hurt", "16.mp3"),
            (trozos[0], "oga_manhurt", "oga_man-hurt.ogg"),
            (trozos[1], "oga_manhurt", "oga_man-hurt.ogg"))):
        s = filtro(recortar_inicio(s, -32.0, 2.0), "highpass", 70.0)
        s = fundidos(recortar_final(s, -45.0, 60.0), 1.0, 40.0)
        registrar(salida, f"personajes/esfuerzo_{n + 1:02d}.wav", normalizar(s, -4.0), "personajes",
                  "Gruñido de esfuerzo", [(fuente, archivo)])

    mujer = decodificar(F / "oga_owlish/Human/freakedbreath.wav")
    mujer = filtro(recortar_inicio(mujer, -32.0, 2.0), "highpass", 80.0)
    registrar(salida, "personajes/exhalacion_01.wav",
              normalizar(fundidos(recortar_final(mujer, -45.0, 80.0), 1.0, 60.0), -6.0), "personajes",
              "Exhalación marcada", [("oga_owlish", "Human/freakedbreath.wav")])
    f2 = decodificar(F / "oga_owlish/Human/breath-female2.wav")
    respiros = segmentos(f2, separacion_s=0.10, umbral_db=-20.0)
    print(f"  breath-female2: {len(respiros)} respiraciones detectadas")
    respiros.sort(key=lambda s: -float(np.sqrt(np.mean(s ** 2))))
    s = filtro(respiros[0], "highpass", 80.0)
    registrar(salida, "personajes/exhalacion_02.wav",
              normalizar(fundidos(recortar_final(s, -20.0, 50.0), 5.0, 60.0), -6.0), "personajes",
              "Exhalación de jadeo", [("oga_owlish", "Human/breath-female2.wav")])


def construir_ambiente(F: Path, salida: Path) -> None:
    print("ambiente")
    for n, archivo in ((1, "oga_wind1.wav"), (2, "oga_wind4.wav")):
        viento = decodificar(F / f"oga_sueltos/{archivo}")
        m = aire_sobre_viento(viento, nivel_db=-16.0, semilla=50 + n)
        m = fundidos(recortar_final(m, -45.0, 500.0), 300.0, 800.0)
        registrar(salida, f"ambiente/viento_suave_{n:02d}.wav", normalizar(m, -14.0), "ambiente",
                  "Viento suave continuo", [("oga_wind", archivo), ("sintesis", "aire_sobre_viento()")])

    grillos = decodificar(F / "oga_owlish/Ambience/night-crickets-ambience-on-rural-property.wav", 2)
    grillos = grillos[: int(60.0 * SR)]
    registrar(salida, "ambiente/ambiente_exterior_01.wav",
              normalizar(fundidos(grillos, 500.0, 1500.0), -12.0), "ambiente",
              "Ambiente exterior nocturno (grillos)",
              [("oga_owlish", "Ambience/night-crickets-ambience-on-rural-property.wav")])
    aves = decodificar(F / "oga_sueltos/oga_ambient-bird-sounds.ogg", 2)
    aves = filtro(aves, "highpass", 150.0)
    registrar(salida, "ambiente/ambiente_exterior_02.wav",
              normalizar(fundidos(recortar_final(aves, -50.0, 300.0), 300.0, 1000.0), -12.0),
              "ambiente", "Ambiente exterior diurno (aves)", [("oga_birds", "oga_ambient-bird-sounds.ogg")])

    for n, idx in enumerate((2, 4, 5)):
        canto = decodificar(F / f"oga_forest-birds/Forest Birds/Forest Birds {idx}.wav")
        canto = filtro(recortar_inicio(canto, -35.0, 30.0), "highpass", 150.0)
        registrar(salida, f"ambiente/sonidos_naturales_{n + 1:02d}.wav",
                  normalizar(fundidos(recortar_final(canto, -45.0, 200.0), 30.0, 300.0), -10.0),
                  "ambiente", "Canto de aves",
                  [("oga_forest", f"Forest Birds/Forest Birds {idx}.wav")])


def convertir_generados(D: Path, salida: Path) -> None:
    print("música y narración")
    for nombre, (archivo, nodo, fid, descripcion) in MUSICA.items():
        x = decodificar(D / archivo, 2)
        registrar(salida, f"musica/{nombre}.wav", normalizar(x, -1.5), "musica", descripcion,
                  [(fid, archivo)], extra={"node_id": nodo} if nodo else None)
    for nombre, (nodo, voz) in nodo_voz.items():
        x = decodificar(D / f"{nombre}.mp3", 2)
        x = filtro(recortar_inicio(x, -40.0, 30.0), "highpass", 70.0)
        x = fundidos(recortar_final(x, -50.0, 150.0), 5.0, 80.0)
        registrar(salida, f"narracion/{nombre}.wav", normalizar(x, -3.0), "narracion",
                  "Narración de prueba en español", [("voz_ia", None)],
                  extra={"node_id": nodo, "voice_id": voz})


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--fuentes", required=True, type=Path)
    ap.add_argument("--descargas", required=True, type=Path)
    ap.add_argument("--salida", required=True, type=Path)
    args = ap.parse_args()

    pasos = construir_pasos(args.fuentes, args.salida)
    construir_movimiento(args.fuentes, args.salida, pasos)
    construir_golpes(args.fuentes, args.salida)
    construir_personajes(args.fuentes, args.salida)
    construir_ambiente(args.fuentes, args.salida)
    convertir_generados(args.descargas, args.salida)

    manifiesto = {
        "formato": {"contenedor": "WAV RIFF", "codec": "PCM 16 bits little-endian",
                    "canales": 2, "sample_rate": SR, "cabecera_bytes": 44},
        "generado_por": "audios/generar_efectos.py",
        "archivos": sorted(REGISTRO, key=lambda e: e["ruta"]),
    }
    (args.salida / "manifest.json").write_text(
        json.dumps(manifiesto, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(f"\n{len(REGISTRO)} archivos escritos en {args.salida}")


MUSICA = {
    "musica_cinematografica": ("musica_cinematografica.mp3", "475532566446415", "musica_ia",
                               "Música instrumental cinematográfica, tensa y creciente"),
    "musica_accion": ("musica_cc0/action_game_theme.wav", None, "oga_accion",
                      "Música instrumental de acción, percusión y ritmo constante"),
}
nodo_voz = {
    "narracion_prueba_varon_grave": ("475524221129083", "Spanish_Deep-tonedMan"),
    "narracion_prueba_narrador": ("475527227474294", "Spanish_CaptivatingStoryteller"),
    "narracion_prueba_mujer": ("475525301580153", "Spanish_SereneWoman"),
}

if __name__ == "__main__":
    main()
