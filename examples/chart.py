"""Author Energía del año, a 4-second Full HD animated chart, as a v3 graph."""

import argparse
from pathlib import Path

from trazempo.graph import GraphError, SceneGraph, rect

WIDTH, HEIGHT = 1920, 1080
BACKDROP = (18, 22, 38, 255)
PANEL = (29, 35, 55, 255)
RULE = (57, 66, 92, 255)
MUTED = (164, 178, 206, 255)
CREAM = (246, 241, 227, 255)
QUARTERS = (
    (46, (87, 222, 201, 255)),
    (63, (171, 174, 255, 255)),
    (72, (245, 215, 108, 255)),
    (91, (255, 133, 124, 255)),
)


def label(scene, node_id, text, x, y, size, color, *, align="left", parent=None, order=20):
    # SceneGraph.shape accepts the v3 shape object; no SDK extension is needed.
    return scene.shape(node_id, {
        "geometry": {"kind": "text", "text": text, "origin": [x, y],
                     "size": size, "align": align},
        "fill": list(color),
    }, parent=parent, order=order)


def reveal(scene, node_id, start, end, offset):
    scene.set_keyframes(node_id, "y", [(start, offset, "ease_out"), (end, 0, "hold")])
    scene.set_keyframes(node_id, "opacity", [(start, 0, "ease_out"), (end, 1, "hold")])


def build_scene() -> SceneGraph:
    scene = SceneGraph(WIDTH, HEIGHT, duration=4, fps=24)
    scene.shape("backdrop", rect((0, 0), (WIDTH, HEIGHT), fill=BACKDROP), order=-30)
    scene.shape("header-rule", rect((104, 148), (1712, 2), fill=RULE), order=-20)
    scene.shape("panel", rect((830, 185), (986, 745), fill=PANEL), order=-20)
    scene.shape("footer-rule", rect((104, 976), (1712, 2), fill=RULE), order=11)
    for index, (_, color) in enumerate(QUARTERS):
        scene.shape(f"swatch-{index}", rect((104 + index * 18, 107), (12, 12), fill=color))
    label(scene, "series", "OBSERVATORIO / 01", 198, 122, 22, MUTED)
    label(scene, "year", "INFORME 2025", 1816, 122, 22, MUTED, align="right")
    label(scene, "note", "DATOS ILUSTRATIVOS", 104, 1022, 20, MUTED)
    label(scene, "period", "ENERO - DICIEMBRE", 1816, 1022, 20, MUTED, align="right")

    title = scene.group("title", order=20)
    first = label(scene, "title-energia", "ENERGÍA", 104, 346, 106, CREAM, parent=title)
    second = label(scene, "title-ano", "DEL AÑO", 104, 512, 106, CREAM, parent=title)
    reveal(scene, first, 0.06, 0.61, 38)
    reveal(scene, second, 0.22, 0.81, 38)
    scene.shape("dek-rule", rect((104, 542), (82, 5), fill=QUARTERS[0][1]))
    label(scene, "dek", "ELECTRICIDAD LIMPIA", 104, 597, 33, CREAM)
    label(scene, "subtitle", "POR TRIMESTRE / 2025", 104, 644, 23, MUTED)

    label(scene, "plot-title", "CUOTA RENOVABLE", 882, 252, 34, CREAM)
    label(scene, "plot-unit", "EN PORCENTAJE", 1764, 252, 20, MUTED, align="right")
    baseline, points_per_percent = 780, 4.6
    for value in range(0, 101, 20):
        y = round(baseline - value * points_per_percent)
        if value:
            scene.shape(f"grid-{value}", rect((962, y), (802, 2), fill=RULE), order=-5)
        label(scene, f"tick-{value}", str(value), 925, y + 9, 20, MUTED, align="right")

    for index, (value, color) in enumerate(QUARTERS):
        quarter = index + 1
        x = 1032 + index * 208
        h = value * points_per_percent
        top = baseline - h
        start, end = 0.44 + index * 0.20, 1.92 + index * 0.22
        bar = scene.shape(f"bar-{quarter}", rect((x - 56, 0), (112, h), fill=color))
        # The footer covers the lower part until it slides above the baseline.
        # Translation keeps the bar width constant without a new scaling channel.
        scene.set_keyframes(bar, "y", [(start, baseline, "ease_in_out"), (end, top, "hold")])
        scene.shape(f"bar-highlight-{quarter}", rect((x - 56, 0), (6, h), fill=(255, 255, 255, 48)),
                    parent=bar)
        amount = label(scene, f"amount-{quarter}", f"{value}%", x, top - 21, 29, color, align="center")
        reveal(scene, amount, end - 0.10, end + 0.23, 8)
        scene.shape(f"quarter-mark-{quarter}", rect((x - 3, 807), (6, 6), fill=color), order=20)
        label(scene, f"quarter-{quarter}", f"T{quarter}", x, 860, 29, CREAM, align="center")

    scene.shape("plot-footer", rect((830, baseline), (986, 930 - baseline), fill=PANEL), order=10)
    scene.shape("below-panel", rect((830, 930), (986, HEIGHT - 930), fill=BACKDROP), order=10)
    scene.shape("baseline", rect((962, baseline), (802, 2), fill=MUTED), order=11)

    peak, peak_color = max(QUARTERS)
    summary = scene.group("summary", order=20)
    label(scene, "peak-value", f"{peak}%", 104, 870, 101, peak_color, parent=summary)
    label(scene, "peak-label", "PICO ANUAL", 440, 828, 28, CREAM, parent=summary)
    label(scene, "peak-quarter", "CUARTO TRIMESTRE", 440, 868, 20, MUTED, parent=summary)
    reveal(scene, summary, 2.50, 3.07, 20)
    return scene


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--validator", type=Path, required=True, help="prebuilt validate_graph executable")
    parser.add_argument("output", type=Path, help="new project directory for graph.json")
    args = parser.parse_args()
    try:
        build_scene().save(args.output, validator=args.validator)
    except GraphError as error:
        parser.exit(1, f"{error}\n")
    except (OSError, TypeError, ValueError) as error:
        parser.exit(1, f"error: {error}\n")
    print("Saved graph.json.")


if __name__ == "__main__":
    main()
