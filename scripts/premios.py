"""Uso: python scripts/premios.py ui/public/premios core/src/premios.json

Dibuja los premios de K-Fitness (ui/public/premios/<id>.svg) con un mismo estilo: contorno oscuro grueso, colores
planos con una sombra y un brillo."""
import math, os, sys

OUT = sys.argv[1]
INK = "#1d2a2b"
STYLE = ('<style>.o{stroke:#1d2a2b;stroke-width:4;stroke-linejoin:round;stroke-linecap:round}'
         '.t{stroke:#1d2a2b;stroke-width:3;stroke-linejoin:round;stroke-linecap:round}'
         '.p{stroke:#1d2a2b;stroke-width:8;stroke-linejoin:round;stroke-linecap:round}</style>')
W = {}


def svg(name, body, shadow=(64, 118, 38)):
    sh = f'<ellipse cx="{shadow[0]}" cy="{shadow[1]}" rx="{shadow[2]}" ry="5" fill="#000" opacity=".22"/>' if shadow else ""
    W[name] = f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 128 128">{STYLE}{sh}{body}</svg>'


def o(shape, fill):
    """Una forma con contorno."""
    return shape.replace("/>", f' class="o" fill="{fill}"/>', 1)


def t(shape, fill="none", w=None):
    sw = f' stroke-width="{w}"' if w else ""
    return shape.replace("/>", f' class="t" fill="{fill}"{sw}/>', 1)


def blob(shapes, fill):
    """Varias formas como una sola: el contorno solo por fuera."""
    s = "".join(shapes)
    return f'<g class="p" fill="{INK}">{s}</g><g fill="{fill}">{s}</g>'


def shine(d, w=3.5, op=.6, color="#fff"):
    return f'<path d="{d}" stroke="{color}" stroke-width="{w}" fill="none" stroke-linecap="round" opacity="{op}"/>'


def line(d, color, w=2.5, op=1):
    return f'<path d="{d}" stroke="{color}" stroke-width="{w}" fill="none" stroke-linecap="round" stroke-linejoin="round" opacity="{op}"/>'


def P(d):
    return f'<path d="{d}"/>'


def C(x, y, r):
    return f'<circle cx="{x}" cy="{y}" r="{r}"/>'


def E(x, y, rx, ry, rot=0):
    tr = f' transform="rotate({rot} {x} {y})"' if rot else ""
    return f'<ellipse cx="{x}" cy="{y}" rx="{rx}" ry="{ry}"{tr}/>'


def R(x, y, w, h, r=0, rot=0):
    tr = f' transform="rotate({rot} {x + w / 2} {y + h / 2})"' if rot else ""
    return f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{r}"{tr}/>'


def fill(shape, color, op=1):
    op = f' opacity="{op}"' if op != 1 else ""
    return shape.replace("/>", f' fill="{color}"{op}/>', 1)


# Colores
CRUST, CRUST_D, CRUST_L = "#e3a35a", "#c4843d", "#f6cd92"
CHOC, CHOC_D, CHOC_L = "#6b3a22", "#4a2616", "#8f5534"
CREAM = "#fff6e6"
CHEESE, CHEESE_D = "#f8d26a", "#e9b94b"
TOMATO = "#e0583e"
LETTUCE, LETTUCE_D = "#86c95e", "#62ab45"
PINK, PINK_D = "#f58fb4", "#e2709a"
MEAT, MEAT_D = "#8a4b2e", "#6d3820"
WHITE = "#f5f1e4"
YEL, ORA, RED, BLUE, GREEN, LILA = "#f8cc4a", "#ff8350", "#e0483a", "#a6daf5", "#a5dc79", "#c9a5ff"
PLATE, PLATE_D = "#e8eef0", "#c9d3d6"


def plate(cx=64, cy=102, rx=52, ry=12):
    return o(E(cx, cy, rx, ry), PLATE) + line(f"M{cx - rx + 10} {cy + 2}Q{cx} {cy + ry + 4} {cx + rx - 10} {cy + 2}", PLATE_D, 3)


def sprinkles(pts, colors=(YEL, BLUE, WHITE, GREEN, ORA)):
    out = ""
    for k, (x, y, a) in enumerate(pts):
        dx, dy = 2.6 * math.cos(math.radians(a)), 2.6 * math.sin(math.radians(a))
        out += line(f"M{x - dx:.1f} {y - dy:.1f}L{x + dx:.1f} {y + dy:.1f}", colors[k % len(colors)], 4)
    return out


# ---------------------------------------------------------------- Salado
def pizza_slice(dx=0, dy=0, rot=0, small=False):
    g = (o(P("M24 36Q64 22 104 36L66 112Q64 116 62 112Z"), CHEESE)
         + fill(P("M98 44L66 111L73 88Q86 64 98 44Z"), CHEESE_D)
         + fill(P("M28 42Q64 30 100 42L97 48Q64 37 31 48Z"), TOMATO)
         + o(P("M18 33Q64 15 110 33Q113 41 104 44Q64 28 24 44Q15 41 18 33Z"), CRUST)
         + shine("M30 30Q64 20 98 30", 3.5, .8, CRUST_L)
         + "".join(t(C(x, y, r), "#cf4433") for x, y, r in [(52, 55, 8), (79, 56, 7.5), (64, 80, 7), (66, 98, 4.5)])
         + "".join(fill(C(x, y, r), "#a93226") for x, y, r in [(49, 57, 1.6), (55, 53, 1.4), (81, 58, 1.5), (62, 82, 1.4)])
         + line("M48 51q3-3 7-2M75 52q3-2 6-1M60 77q3-2 6-1", "#f2998a", 2)
         + t(E(51, 72, 6.5, 3.6, -30), "#5fae4e", 2.5))
    return f'<g transform="translate({dx} {dy}) rotate({rot} 64 64)">{g}</g>'


svg("pizza-media", f'<g transform="translate(-10 4) scale(.82)">{pizza_slice(rot=-12)}</g><g transform="translate(30 10) scale(.82)">{pizza_slice(rot=14)}</g>')

pep = "".join(t(C(x, y, 6.5), "#cf4433") for x, y in [(46, 46), (80, 44), (64, 62), (40, 74), (86, 76), (62, 90)])
svg("pizza", o(C(64, 66, 50), CRUST) + fill(C(64, 66, 43), TOMATO) + o(C(64, 66, 40), CHEESE)
    + fill(P("M64 66L104 66A40 40 0 0 1 84 100Z"), CHEESE_D, .5)
    + line("M64 26V106M29 46L99 86M29 86L99 46", "#d9a441", 2.5)
    + pep + "".join(t(E(x, y, 5, 3, a), "#5fae4e", 2.5) for x, y, a in [(54, 54, 30), (74, 82, -20), (90, 60, 60)])
    + shine("M24 50Q32 28 54 20", 4, .6, CRUST_L), (64, 120, 44))


def burger(double=False):
    top = 30 if double else 38
    s = o(P("M22 92Q22 106 36 106H92Q106 106 106 92Z"), CRUST)  # pan de abajo
    y = 88
    layers = [("meat", 0)] + ([("cheese", 0), ("meat", 0)] if double else [])
    s2 = ""
    s2 += o(P(f"M18 {y}Q64 {y + 8} 110 {y}L110 {y - 5}Q64 {y - 1} 18 {y - 5}Z"), LETTUCE)
    y -= 5
    for kind, _ in layers:
        if kind == "meat":
            s2 += o(R(20, y - 13, 88, 14, 7), MEAT) + line(f"M30 {y - 8}h10M52 {y - 5}h12M76 {y - 9}h10", MEAT_D, 2.5)
            y -= 13
        else:
            s2 += o(P(f"M18 {y}L110 {y}L104 {y - 6}L94 {y + 6}L84 {y - 6}H32L28 {y + 5}L22 {y - 6}Z"), CHEESE)
            y -= 5
    s2 += o(P(f"M16 {y}L112 {y}L104 {y - 8}L92 {y + 4}L80 {y - 8}H44L38 {y + 5}L28 {y - 8}Z"), CHEESE)
    s2 += "".join(o(E(x, y - 6, 12, 4), TOMATO) for x in (40, 66, 90))
    bun = o(P(f"M18 {y - 6}Q18 {top - 18} 64 {top - 20}Q110 {top - 18} 110 {y - 6}Z"), CRUST)
    bun += fill(P(f"M88 {top - 12}Q108 {top - 4} 108 {y - 8}L100 {y - 8}Q100 {top + 6} 88 {top - 12}Z"), CRUST_D, .6)
    bun += "".join(fill(E(x, yy, 2.4, 1.3, a), "#fff1c8") for x, yy, a in [(44, top - 6, -20), (58, top - 10, 10), (72, top - 8, -10), (84, top - 2, 25), (52, top + 2, 15), (66, top, -5), (36, top + 4, -30)])
    bun += shine(f"M30 {top + 6}Q36 {top - 10} 56 {top - 14}", 4, .7, CRUST_L)
    return s + s2 + bun


svg("hamburguesa", burger())
svg("hamburguesa-doble", burger(True))

fries = "".join(o(R(x, y, 9, 46, 2, a), "#f6c64e") for x, y, a in [(34, 22, -12), (44, 16, -5), (54, 12, 3), (64, 14, -2), (74, 16, 6), (84, 22, 12), (49, 24, 8), (69, 22, -8)])
svg("patatas-fritas", fries + o(P("M30 52H98L90 112H38Z"), RED) + o(P("M30 52Q64 70 98 52L96 66Q64 82 32 66Z"), "#c93a2e")
    + fill(P("M84 70L92 64L88 108H80Z"), "#c93a2e", .7) + o(C(64, 92, 9), YEL) + line("M59 92h10M64 87v10", RED, 3) + shine("M38 72L42 106", 3.5, .5))

cubes = "".join(o(R(x, y, 17, 15, 5, a), "#f0c25a") + fill(R(x + 3, y + 10, 11, 3, 1.5, a), "#d9a441", .8) for x, y, a in [(28, 74, -8), (46, 76, 6), (64, 76, -4), (82, 74, 8), (36, 62, 10), (55, 62, -6), (74, 62, 5), (46, 50, -10), (64, 50, 8)])
svg("bravas", plate(64, 94, 54, 14) + cubes + line("M34 60l8-6l8 8l8-8l8 8l8-8l8 8l8-6", "#c9302a", 5) + line("M40 74l8-5l8 6l8-6l8 6l8-6l6 4", "#fff4d6", 4), (64, 116, 48))

def bag(main, dark, window, extra=""):
    body = o(P("M30 26Q24 66 30 104H98Q104 66 98 26Z"), main)
    body += fill(P("M86 26Q96 66 88 104H98Q104 66 98 26Z"), dark, .8)
    crimp = o(R(26, 16, 76, 12, 3), dark) + line("M34 18v8M42 18v8M50 18v8M58 18v8M66 18v8M74 18v8M82 18v8M90 18v8", INK, 2, .35)
    crimp2 = o(R(26, 102, 76, 12, 3), dark) + line("M34 104v8M42 104v8M50 104v8M58 104v8M66 104v8M74 104v8M82 104v8M90 104v8", INK, 2, .35)
    return body + crimp + crimp2 + window + extra + shine("M38 34Q34 64 38 96", 4, .45)


chip = lambda x, y, r=11, a=0, c="#f8d878": t(E(x, y, r, r * .72, a), c) + line(f"M{x - r * .5:.1f} {y:.1f}q{r * .5:.1f} {-r * .35:.1f} {r:.1f} 0", "#e3b44a", 2)
svg("patatas-bolsa", bag(YEL, "#e5a92e", o(E(64, 64, 24, 20), "#fff4cf") + chip(56, 60, 10, -15) + chip(70, 68, 10, 20) + chip(64, 56, 8, 5)))
tri = lambda x, y, a, c="#f2b84b": f'<g transform="rotate({a} {x} {y})">' + t(P(f"M{x - 10} {y + 8}L{x} {y - 10}L{x + 10} {y + 8}Z"), c) + "</g>"
svg("nachos-bolsa", bag(RED, "#b8352a", o(E(64, 64, 24, 20), "#ffe7c2") + tri(56, 64, -15) + tri(72, 66, 20) + tri(64, 58, 0, "#e6a23c")))
puff = lambda x, y, a: f'<g transform="rotate({a} {x} {y})">' + t(P(f"M{x - 9} {y}q3-6 6 0t6 0t6 0"), "none", 7) + line(f"M{x - 9} {y}q3-6 6 0t6 0t6 0", "#f39b3a", 3.5) + "</g>"
svg("gusanitos", bag("#ff9e4a", "#e27a2a", o(E(64, 64, 24, 20), "#fff1d6") + puff(58, 60, -20) + puff(70, 68, 25) + puff(62, 72, -5)))


def tube(y0, h, extra=""):
    x0, w = 40, 48
    s = o(P(f"M{x0} {y0}V{y0 + h}Q{x0 + w / 2} {y0 + h + 8} {x0 + w} {y0 + h}V{y0}Z"), RED)
    s += fill(P(f"M{x0 + w - 10} {y0 + 2}V{y0 + h + 2}Q{x0 + w - 4} {y0 + h + 1} {x0 + w} {y0 + h}V{y0}Z"), "#b8352a", .8)
    s += o(E(x0 + w / 2, y0, w / 2 + 2, 7), "#d9d9d9") + fill(E(x0 + w / 2, y0 - 1, w / 2 - 4, 4.5), "#f2f2f2")
    cy = y0 + h * .55
    s += o(E(64, cy, 15, 11), "#f8d878") + line(f"M54 {cy}q10-7 20 0", "#e3b44a", 2.5) + line(f"M56 {cy + 4}q8-5 16 0", "#e3b44a", 2, .7)
    s += line(f"M46 {y0 + 12}V{y0 + h - 6}", "#fff", 4, .45) + extra
    return s


svg("pringles", tube(42, 64))
svg("pringles-grande", tube(18, 90) + chip(98, 106, 11, -10) + chip(22, 106, 10, 15) + chip(102, 92, 9, 30), (64, 118, 44))

bucket = o(P("M32 52H96L88 114H40Z"), WHITE) + "".join(fill(P(f"M{x} 52H{x + 9}L{x + 7.6} 114H{x + 3}Z" if False else f"M{x} 52L{x + 9} 52L{x + 9 - (x + 4.5 - 64) * .13:.1f} 114L{x - (x + 4.5 - 64) * .13:.1f} 114Z"), RED) for x in (36, 54, 72, 88) if x + 9 <= 97)
pop = blob([C(x, y, r) for x, y, r in [(40, 50, 9), (52, 44, 10), (64, 40, 11), (77, 44, 10), (88, 50, 9), (46, 36, 8), (60, 30, 9), (74, 32, 8), (84, 38, 7), (66, 22, 7)]], "#fff3cf")
pop += "".join(fill(C(x, y, 2.2), "#f2c14e") for x, y in [(52, 44), (64, 34), (76, 42), (58, 28), (86, 48), (44, 50)])
svg("palomitas", pop + bucket + o(P("M32 52H96"), "none") + shine("M40 60L44 106", 3.5, .5))

svg("kebab", o(P("M26 58Q64 46 102 58L100 64H28Z"), "#e2b46c")
    + "".join(o(E(x, y, 10, 7, a), MEAT) for x, y, a in [(38, 54, -20), (56, 48, 10), (74, 48, -10), (90, 54, 20)])
    + "".join(o(E(x, y, 9, 5, a), LETTUCE) for x, y, a in [(32, 50, -40), (48, 42, 10), (66, 40, -10), (84, 44, 25), (96, 52, 50)])
    + "".join(o(C(x, y, 5), TOMATO) for x, y in [(44, 48), (80, 46), (62, 44)])
    + line("M34 58Q50 50 62 58T94 56", WHITE, 4, .95)
    + o(P("M20 58H108A44 50 0 0 1 20 58Z"), "#efcb86") + fill(P("M80 60H108A44 50 0 0 1 72 106Q96 90 80 60Z"), "#d9a95c", .7)
    + line("M34 76Q50 90 70 92", "#d9a95c", 2.5) + shine("M30 66Q36 84 54 94", 3.5, .5) + o(P("M30 92Q64 112 98 92L92 112H36Z"), WHITE) + line("M40 102h48", "#d8d3c6", 2.5))
svg("shawarma", f'<g transform="rotate(-28 64 66)">' + o(R(34, 24, 60, 86, 22), "#ecd2a0") + fill(R(76, 26, 16, 82, 10), "#d9b77a", .7)
    + o(P("M34 82H94V96Q94 110 80 110H48Q34 110 34 96Z"), "#f4f1ea") + line("M40 88h48M40 96h48", "#d8d3c6", 2)
    + o(E(64, 30, 30, 11), "#ecd2a0") + fill(E(64, 30, 25, 7.5), MEAT) + "".join(fill(C(x, y, 3), c) for x, y, c in [(52, 29, LETTUCE), (64, 32, TOMATO), (74, 28, LETTUCE), (60, 26, WHITE), (70, 33, LETTUCE_D)])
    + "</g>")
svg("campero", o(E(64, 86, 50, 16), "#e8b46a") + o(P("M14 80Q64 94 114 80Q114 70 104 70H24Q14 70 14 80Z"), LETTUCE)
    + o(P("M18 72Q64 84 110 72L110 66Q64 76 18 66Z"), "#f0a7a0") + o(P("M20 66Q64 74 108 66L106 60Q64 66 22 60Z"), CHEESE)
    + "".join(o(E(x, 60, 11, 4), TOMATO) for x in (38, 64, 90))
    + o(P("M16 58Q16 26 64 24Q112 26 112 58Q112 64 104 64H24Q16 64 16 58Z"), "#e8b46a")
    + fill(P("M90 30Q110 38 110 58L100 60Q100 40 90 30Z"), CRUST_D, .5) + shine("M28 44Q34 30 54 28", 4, .7, CRUST_L)
    + "".join(fill(C(x, y, 1.6), "#c98a43") for x, y in [(46, 38), (60, 34), (74, 36), (86, 42), (54, 46), (70, 46)]), (64, 106, 46))
svg("bocadillo-calamares", o(P("M10 84Q8 64 30 62H98Q120 64 118 84Q118 96 100 96H28Q10 96 10 84Z"), CRUST)
    + "".join(o(E(x, 60, 10, 7), "#f3dca2") + fill(E(x, 60, 4.5, 3), "#c9963f") for x in (26, 46, 66, 86, 104))
    + o(P("M10 60Q12 36 34 38H94Q118 36 118 60Q118 62 110 62H18Q10 62 10 60Z"), CRUST)
    + line("M34 44l8 8M54 42l8 8M74 42l8 8M94 44l8 8", CRUST_D, 3) + shine("M20 50Q22 42 32 42", 3.5, .7, CRUST_L)
    + fill(P("M96 66Q104 72 100 80"), "none") + o(P("M104 40l10-12l4 4l-10 12Z"), "#f5e88a"), (64, 104, 52))
svg("perrito", o(P("M10 70Q10 96 36 98H92Q118 96 118 70Z"), CRUST) + o(R(8, 56, 112, 20, 10), "#c9573a")
    + fill(R(14, 58, 100, 5, 2.5), "#e07a5a", .9) + line("M18 62q6-6 12 0t12 0t12 0t12 0t12 0t12 0t12 0t10 0", YEL, 4)
    + o(P("M14 66Q14 50 36 52H92Q114 50 114 66Q110 72 100 70H28Q18 72 14 66Z"), CRUST) + shine("M24 60Q28 54 40 54", 3.5, .7, CRUST_L), (64, 108, 50))
nach = "".join(f'<g transform="rotate({a} {x} {y})">' + o(P(f"M{x - 13} {y + 10}L{x} {y - 13}L{x + 13} {y + 10}Z"), "#f2b84b") + "</g>" for x, y, a in [(42, 70, -20), (64, 62, 5), (86, 70, 25), (52, 82, 15), (76, 82, -15), (64, 76, 40)])
svg("nachos-queso", plate(64, 98, 54, 14) + nach + fill(P("M36 72Q50 60 62 70Q74 58 90 70Q96 80 84 82Q70 76 60 84Q46 80 36 72Z"), "#ffcf3a", .95)
    + "".join(fill(C(x, y, 2.6), c) for x, y, c in [(48, 70, LETTUCE_D), (70, 66, TOMATO), (82, 76, LETTUCE_D), (58, 78, TOMATO)]), (64, 116, 48))


def taco(dx, rot):
    g = (o(P("M20 92Q20 44 64 44Q108 44 108 92Z"), "#f3c870") + "".join(o(E(x, 56, 9, 6, a), LETTUCE) for x, a in [(36, -30), (52, -10), (68, 10), (84, 30)])
         + "".join(o(C(x, 60, 5), TOMATO) for x in (44, 62, 78)) + fill(P("M26 64Q64 52 102 64L100 70Q64 60 28 70Z"), MEAT)
         + o(P("M20 92Q22 56 64 54Q106 56 108 92Z"), "#f3c870") + line("M34 80q6-3 10 0M70 72q6-3 10 0M50 66q6-3 10 0", "#d9a441", 2.5))
    return f'<g transform="translate({dx} 0) rotate({rot} 64 80) scale(.8) translate(16 18)">{g}</g>'


svg("tacos", taco(-18, -8) + taco(18, 8), (64, 114, 48))
wing = lambda x, y, a: f'<g transform="rotate({a} {x} {y})">' + o(P(f"M{x - 16} {y}Q{x - 18} {y - 14} {x - 4} {y - 14}Q{x + 6} {y - 16} {x + 12} {y - 8}Q{x + 20} {y - 4} {x + 16} {y + 4}Q{x + 8} {y + 10} {x - 4} {y + 8}Q{x - 14} {y + 8} {x - 16} {y}Z"), "#c8642d") + line(f"M{x - 8} {y - 6}q6-3 12 0", "#e48a4a", 2.5) + "</g>"
svg("alitas", plate(64, 96, 52, 14) + wing(44, 76, -15) + wing(82, 78, 20) + wing(62, 64, 5) + wing(46, 56, -30) + wing(84, 56, 25) + o(E(98, 92, 9, 5), WHITE), (64, 116, 46))
nug = lambda x, y, a: f'<g transform="rotate({a} {x} {y})">' + o(P(f"M{x - 12} {y - 2}Q{x - 12} {y - 11} {x - 2} {y - 10}Q{x + 12} {y - 12} {x + 12} {y}Q{x + 13} {y + 10} {x} {y + 9}Q{x - 13} {y + 10} {x - 12} {y - 2}Z"), "#e9ad50") + "".join(fill(C(x + dx, y + dy, 1.4), "#c98a35") for dx, dy in [(-5, -3), (4, -5), (6, 3), (-3, 4)]) + "</g>"
svg("nuggets", o(P("M24 60H104L96 112H32Z"), YEL) + fill(P("M88 60H104L96 112H86Z"), "#e5a92e", .8) + nug(46, 54, -15) + nug(68, 48, 10) + nug(88, 56, 25) + nug(58, 62, 30)
    + o(P("M24 60H104L101 74H27Z"), YEL) + o(P("M18 60Q14 44 24 40L40 58Z"), "#e5a92e") + o(P("M110 60Q114 44 104 40L88 58Z"), "#e5a92e") + shine("M34 78L38 106", 3.5, .5))
cro = lambda x, y, a: f'<g transform="rotate({a} {x} {y})">' + o(R(x - 16, y - 8, 32, 16, 8), "#d99043") + "".join(fill(C(x + dx, y + dy, 1.5), "#a7652a") for dx, dy in [(-9, -2), (-3, 3), (4, -3), (10, 2)]) + shine(f"M{x - 10} {y - 4}h12", 2.5, .5, "#f3c27d") + "</g>"
svg("croquetas", plate(64, 96, 52, 14) + cro(42, 84, -8) + cro(78, 86, 10) + cro(52, 70, 6) + cro(80, 70, -12) + t(E(100, 66, 6, 3, 30), "#5fae4e", 2.5), (64, 116, 46))

# ---------------------------------------------------------------- Bollería
def donut(icing, icing_d, spr=True, chocolate_lines=False):
    s = o(E(64, 78, 45, 31), "#c98547") + o(E(64, 70, 45, 31), "#e3a865")
    s += blob([E(64, 66, 38, 24), E(44, 89, 5, 6), E(70, 93, 4.5, 5.5), E(88, 87, 4, 5), E(32, 77, 3.5, 4.5)], icing)
    s += fill(P("M30 70Q40 88 64 90Q88 88 98 70Q92 84 64 86Q38 84 30 70Z"), icing_d)
    s += o(E(64, 64, 12, 7), "#c98547") + fill(E(64, 66.5, 8.5, 4), "#5a3a22")
    s += shine("M38 60Q46 48 64 46", 4, .55)
    if spr:
        s += sprinkles([(44.5, 66.5, -30), (54.5, 53.5, 10), (80, 52, 45), (90, 62.5, -35), (78.5, 78.5, 10), (52, 80.5, 35), (68, 49, -25), (94, 73, 65), (37, 74, 25), (64, 81.5, -15)])
    if chocolate_lines:
        s += line("M36 64Q50 54 58 58M70 56Q84 52 92 62M40 76Q52 84 60 78M72 80Q84 82 90 74", "#a5673f", 3)
    return s


svg("donut", donut(PINK, PINK_D))
svg("donut-chocolate", donut(CHOC, CHOC_D, False, True))


def mini(x, y, s=1.0):
    g = (o(E(0, 5, 17, 11), "#c98547") + o(E(0, 2, 17, 11), CHOC) + o(E(0, 0, 5, 3), "#c98547") + fill(E(0, 1, 3.2, 1.6), "#5a3a22")
         + shine("M-11 -3Q-6 -9 2 -9", 2.5, .5))
    return f'<g transform="translate({x} {y}) scale({s})">{g}</g>'


svg("donettes", o(P("M22 34Q18 74 24 108H104Q110 74 106 34Z"), WHITE) + o(R(18, 24, 92, 12, 3), "#5b8fd6") + line("M28 26v8M38 26v8M48 26v8M58 26v8M68 26v8M78 26v8M88 26v8M98 26v8", INK, 2, .3)
    + o(R(30, 46, 68, 52, 12), "#dff1fb") + mini(50, 64) + mini(78, 66) + mini(64, 84) + mini(46, 86, .9)
    + fill(R(22, 100, 84, 8, 2), "#5b8fd6") + shine("M30 42L32 100", 3.5, .5))


def croissant(choc=False):
    s = (o(E(23, 88, 9, 14, -48), "#d48b3c") + o(E(105, 88, 9, 14, 48), "#d48b3c") + o(E(41, 75, 14, 21, -28), "#e39d4a")
         + o(E(87, 75, 14, 21, 28), "#e39d4a") + o(E(64, 68, 17, 27), "#eeae58")
         + fill(P("M50 80Q64 98 78 80Q74 94 64 95Q54 94 50 80Z"), "#cf8a3a")
         + shine("M56 50Q62 44 70 46M33 62Q38 56 45 57M83 57Q89 56 94 62M18 82Q21 78 25 78M103 78Q107 78 110 82", 3.5, 1, "#f8d59a"))
    if choc:
        s += line("M30 58L40 80M48 50L56 88M62 44L66 92M76 46L72 90M88 54L80 86M100 66L90 82", CHOC, 3.5)
        s += o(E(14, 96, 6, 4, -40), CHOC) + o(E(114, 96, 6, 4, 40), CHOC)
    else:
        s += line("M58 66q6 3 12 0M58 76q6 3 12 0", "#c47d33", 2.5)
    return s


svg("cruasan", croissant())
svg("cruasan-chocolate", croissant(True))
svg("napolitana", o(R(18, 44, 92, 52, 14), "#e7a650") + fill(R(18, 76, 92, 20, 10), "#cf8a3a", .7)
    + o(E(20, 70, 6, 12), CHOC) + o(E(108, 70, 6, 12), CHOC)
    + line("M34 50q4 8 0 16M54 48q4 8 0 16M74 48q4 8 0 16M94 50q4 8 0 16", "#c47d33", 3)
    + "".join(fill(E(x, y, 2.4, 1.3, a), "#fff1c8") for x, y, a in [(42, 56, 20), (62, 54, -10), (84, 58, 30), (50, 62, -20), (72, 64, 10)])
    + shine("M26 54Q30 48 40 48", 3.5, .7, "#f8d59a"), (64, 104, 48))
svg("palmera", o(P("M64 104C30 82 14 62 22 42C30 22 54 22 64 40C74 22 98 22 106 42C114 62 98 82 64 104Z"), CHOC)
    + line("M64 96C38 78 28 62 34 46C40 34 54 34 60 46M64 96C90 78 100 62 94 46C88 34 74 34 68 46", CHOC_D, 3)
    + line("M64 86C46 72 40 62 44 52M64 86C82 72 88 62 84 52", CHOC_D, 2.5, .8)
    + fill(P("M60 46Q64 56 68 46Q66 62 64 70Q62 62 60 46Z"), "#e3a865") + shine("M30 46Q34 34 46 32", 4, .5))
spiral = "M64 70" + "".join(f"L{64 + r * math.cos(a):.1f} {70 + r * .62 * math.sin(a):.1f}" for a, r in ((k * .35, 3 + k * 1.05) for k in range(1, 46)))
svg("ensaimada", o(E(64, 74, 50, 32), "#e9b062") + line(spiral, INK, 8) + line(spiral, "#f2c27a", 4.5)
    + "".join(fill(C(x, y, 1.6), "#fffaf0") for x, y in [(40, 66), (52, 58), (66, 62), (82, 66), (92, 76), (76, 84), (56, 84), (44, 78), (62, 72), (88, 60), (34, 74), (70, 92), (50, 92), (100, 70)])
    + "".join(fill(C(x, y, 1), "#fffaf0") for x, y in [(46, 62), (60, 66), (74, 60), (86, 72), (68, 80), (54, 76), (40, 84), (80, 90)]), (64, 112, 46))


def cupcake(cx, cy, s, top, top_d, chips=False, paper=WHITE, paper_d=PLATE_D):
    g = (o(P("M-22 0L-17 30H17L22 0Z"), paper) + line("M-14 2l3 26M-5 2l1 26M5 2l-1 26M14 2l-3 26", paper_d, 2.5)
         + blob([E(0, -2, 26, 9), C(-12, -10, 12), C(0, -16, 14), C(12, -10, 12)], top)
         + fill(P("M-24 -4Q0 8 24 -4Q20 4 0 6Q-20 4 -24 -4Z"), top_d) + shine("M-14 -16Q-10 -24 0 -26", 3, .5))
    if chips:
        g += "".join(fill(R(x, y, 4.5, 3.5, 1.4), CHOC_D) for x, y in [(-12, -14), (2, -22), (10, -12), (-4, -8), (-18, -6), (14, -4)])
    return f'<g transform="translate({cx} {cy}) scale({s})">{g}</g>'


svg("magdalenas", cupcake(42, 70, 1.0, "#e9b062", "#d0923f", paper="#f6d6dc", paper_d="#e5aab4") + cupcake(86, 76, 1.0, "#e9b062", "#d0923f", paper="#cfe6f5", paper_d="#9cc4e0"), (64, 112, 48))
svg("muffin", cupcake(64, 64, 1.5, CHOC_L, CHOC, True, "#e7b05b", "#c4843d"), (64, 112, 36))


def loaf_slice(base, dark, marble=False):
    s = o(P("M16 58L80 40L112 54L48 74Z"), dark) + o(P("M16 58L48 74V106L16 92Z"), base) + o(P("M48 74L112 54V88L48 106Z"), base)
    s += fill(P("M48 74L112 54V60L48 80Z"), dark, .9)
    if marble:
        s += line("M56 86Q70 78 80 86T104 78M54 98Q68 90 84 96T108 88", CHOC, 5)
        s += line("M22 70Q30 76 26 84M36 86Q42 80 44 94", CHOC, 4)
    s += "".join(fill(C(x, y, 1.6), dark) for x, y in [(60, 82), (74, 90), (92, 76), (100, 86), (66, 96), (26, 76), (36, 92)])
    s += shine("M24 62L70 48", 3, .6, "#fff5d6")
    return s


ridges = "".join(line(f"M{x} {60 + abs(x - 64) * .12:.0f}Q{x + (x - 64) * .08:.0f} 84 {x} {102 - abs(x - 64) * .22:.0f}", "#c98a3c", 2.5) for x in (30, 44, 58, 72, 86, 100))
svg("bizcocho", o(P("M18 60V90Q18 106 64 106Q110 106 110 90V60Z"), "#e7b25c") + ridges + o(E(64, 60, 46, 16), "#f3cf7a") + o(E(64, 58, 12, 5), "#c98a3c")
    + "".join(fill(C(x, y, 1.6), "#fffaf0") for x, y in [(34, 58), (44, 52), (58, 50), (78, 50), (90, 54), (98, 60), (84, 66), (64, 68), (44, 66), (72, 58), (52, 60)])
    + shine("M26 70Q28 86 36 96", 3.5, .5, "#fff3d0"), (64, 112, 48))
svg("bizcocho-chocolate", loaf_slice("#f0d396", "#7a4527", True), (64, 112, 48))
svg("brownie", o(P("M20 68L64 52L108 68L64 84Z"), CHOC) + o(P("M20 68L64 84V104L20 88Z"), CHOC_L) + o(P("M64 84L108 68V88L64 104Z"), "#7a4527")
    + line("M24 76L60 90M68 90L104 76", CHOC_D, 2.5, .6) + line("M40 62l10 4M62 58l8 6M78 64l10 2M56 70l8 2", "#9a6040", 3, .8)
    + o(P("M56 58Q60 50 68 54Q74 58 68 64Q60 66 56 58Z"), "#d9b07a") + line("M60 56q4 3 8 4", "#a77a4a", 2), (64, 112, 46))
churro = lambda x1, y1, x2, y2: line(f"M{x1} {y1}L{x2} {y2}", INK, 13) + line(f"M{x1} {y1}L{x2} {y2}", "#e6a44f", 8) + line(f"M{x1} {y1}L{x2} {y2}", "#c4843d", 2, .9)
svg("churros", churro(72, 70, 98, 18) + churro(80, 74, 112, 30) + churro(64, 74, 80, 16)
    + o(P("M22 60H82V96Q82 112 66 112H38Q22 112 22 96Z"), WHITE) + o(P("M82 70Q100 70 100 82Q100 94 82 94"), "none")
    + o(E(52, 60, 30, 8), "#f0ece0") + fill(E(52, 61, 25, 5.5), CHOC) + shine("M30 70L32 100", 3.5, .5, "#fff"))
grid = "".join(line(f"M{30 + k * 14} 34V96", "#c4843d", 3) for k in range(1, 5)) + "".join(line(f"M26 {38 + k * 12}H102", "#c4843d", 3) for k in range(1, 5))
svg("gofre", f'<g transform="rotate(-8 64 66)">' + o(R(22, 30, 84, 70, 14), "#eab05a") + grid + fill(R(80, 32, 24, 66, 10), "#c4843d", .35)
    + line("M30 46Q50 36 64 52T96 50M34 74Q52 62 68 78T98 76", CHOC_D, 7) + line("M30 46Q50 36 64 52T96 50M34 74Q52 62 68 78T98 76", CHOC, 4) + "</g>")
stack = "".join(o(E(64, y, 46, 12), "#e7ad5c") + fill(P(f"M18 {y}Q64 {y + 16} 110 {y}Q110 {y + 6} 64 {y + 13}Q18 {y + 6} 18 {y}Z"), "#c98a3c", .6) for y in (96, 82, 68))
svg("tortitas", plate(64, 104, 54, 12) + stack + o(E(64, 60, 40, 10), "#f2c26f")
    + fill(P("M30 58Q48 48 70 54Q90 50 96 60Q92 68 80 66Q82 80 76 80Q72 72 70 66Q56 70 50 68Q48 82 42 80Q42 72 40 66Q30 66 30 58Z"), "#a8561d", .95)
    + o(R(56, 48, 16, 10, 3), "#fff0a8") + shine("M60 50h8", 2.5, .8), (64, 118, 48))
svg("crepe", plate(64, 98, 52, 14) + o(P("M18 86L64 34L110 86Q64 98 18 86Z"), "#f0cf86") + fill(P("M64 34L110 86Q96 90 84 91Z"), "#dcb064")
    + line("M30 80Q50 60 64 44M64 44Q80 64 96 82", "#d6a85a", 2.5) + line("M26 84Q64 92 102 84", CHOC, 6) + line("M50 66Q64 56 78 64", CHOC, 5)
    + "".join(fill(C(x, y, 2), "#fff") for x, y in [(56, 62), (70, 70), (62, 76), (80, 76)]), (64, 116, 48))
svg("tostada-cacao", o(P("M24 104V54Q14 50 16 36Q20 22 40 24Q52 14 64 16Q78 14 88 24Q108 22 112 36Q114 50 104 54V104Z"), "#d99a48")
    + o(P("M32 98V54Q24 50 26 40Q30 30 44 32Q54 24 64 25Q74 24 84 32Q98 30 102 40Q104 50 96 54V98Z"), "#f3d49a")
    + fill(P("M34 92V56Q28 50 30 42Q36 34 46 37Q56 30 64 31Q74 30 82 37Q94 34 98 42Q100 50 94 56V92Z"), CHOC_L)
    + line("M42 50Q56 44 70 52T90 50M40 68Q58 62 74 70T92 66M44 84Q60 78 76 84", CHOC, 3) + shine("M40 44Q44 38 52 38", 3.5, .5))
cookie = lambda x, y, s: f'<g transform="translate({x} {y}) scale({s})">' + o(C(0, 0, 26), "#e2a85a") + fill(P("M8 -22Q26 -8 18 16Q10 24 -2 26Q20 14 8 -22Z"), "#c98a3c", .6) + "".join(fill(R(dx, dy, 6, 5, 2), CHOC_D) for dx, dy in [(-12, -12), (4, -16), (8, 2), (-8, 6), (-18, 2), (-2, 14), (12, 12)]) + "</g>"
svg("galletas", cookie(46, 78, .9) + cookie(76, 62, 1.0), (64, 112, 44))
oreo = lambda x, y: f'<g transform="translate({x} {y})">' + o(E(0, 8, 26, 9), "#2f2a2a") + o(R(-26, -2, 52, 10, 4), CREAM) + o(E(0, -4, 26, 9), "#2f2a2a") + line("M-14 -6q4-3 8 0M2 -6q4-3 8 0M-6 -1q4-3 8 0", "#4a4343", 2.5) + "</g>"
svg("galletas-rellenas", oreo(48, 92) + oreo(80, 80) + oreo(56, 60), (64, 112, 44))


def cake_slice(sponge, layer, top, top_edge, extra="", layer2=None):
    s = o(E(64, 104, 54, 11), PLATE) + line("M22 104Q64 120 106 104", PLATE_D, 3)
    s += o(P("M16 68L110 58L110 94L16 104Z"), sponge)
    s += fill(P("M16 80L110 70L110 74L16 84ZM16 90L110 80L110 84L16 94Z"), layer)
    if layer2:
        s += fill(P("M16 85L110 75L110 79L16 89Z"), layer2, .9)
    s += fill(P("M90 60L110 58L110 94L90 96Z"), "#000", .12)
    s += o(P("M16 68L86 38Q104 42 110 58Z"), top)
    s += o(P(top_edge), top) + extra
    return s


EDGE = "M16 68L110 58L110 64Q104 70 100 63Q95 70 90 64Q84 71 78 65Q72 72 66 66Q58 73 52 68Q44 74 38 70Q30 75 26 70Q20 73 16 72Z"
straw = (o(C(74, 51, 8), "#fffaf2") + o(P("M71 28Q62 31 64 41Q68 51 76 53Q84 49 86 41Q87 31 79 28Q75 26 71 28Z"), "#e0384a")
         + shine("M80 33Q85 36 84 42", 2.5, .7) + "".join(fill(E(x, y, 1, 1.5), YEL) for x, y in [(70, 37), (76, 42), (70, 45), (80, 47), (75, 34)])
         + t(P("M68 28L72 22L75 27L80 22L80 29Z"), "#5fae4e", 2.5))
svg("pastel", cake_slice("#f3d19a", CREAM, "#fff1f4", EDGE, straw, "#e0475a"), None)
svg("tarta-chocolate", cake_slice(CHOC_L, "#3f2014", CHOC, EDGE, o(C(74, 50, 7), CHOC_L) + o(C(76, 40, 6), "#c0303a") + line("M76 34q2-5 6-6", INK, 2.5) + line("M30 64l6-2M48 56l6-2M92 50l5 1", "#a5673f", 2.5)), None)
svg("tarta-queso", cake_slice("#fbe7b0", "#fbe7b0", "#f8e0a4", "M16 68L110 58L110 64L16 74Z", fill(P("M24 66L84 42Q100 46 106 56Z"), "#c2304a") + "".join(o(C(x, y, 4.5), "#7b2a6a") for x, y in [(60, 52), (74, 48), (86, 52), (68, 58)]) + fill(P("M16 96L110 86L110 94L16 104Z"), "#d9a45a")), None)
svg("tiramisu", o(R(20, 44, 88, 62, 10), "#f7f1e3") + fill(R(20, 60, 88, 8), "#a86a3c") + fill(R(20, 80, 88, 8), "#a86a3c")
    + o(R(20, 40, 88, 12, 6), "#7a4527") + "".join(fill(C(x, y, 1.4), "#4a2616") for x, y in [(30, 44), (44, 47), (58, 43), (72, 46), (86, 44), (98, 47), (38, 43), (66, 48), (92, 42)])
    + fill(R(22, 90, 84, 14, 6), "#000", .05) + t(R(20, 40, 88, 66, 10), "none", 4) + shine("M28 58V96", 3.5, .5), (64, 112, 46))
ring = blob([E(64, 66, 52, 28)], "#e8a95a") + fill(E(64, 72, 48, 20), "#cf8a3a", .4) + o(E(64, 62, 28, 9), "#fff6e6") + fill(E(64, 63.5, 24, 6), "#f0e6d0")
svg("roscon", ring + "".join(o(R(x, y, 9, 6, 2, a), c) for x, y, a, c in [(26, 50, -20, "#e0384a"), (44, 36, 10, "#7fd36b"), (70, 34, -10, "#f8a531"), (92, 44, 20, "#e0384a"), (98, 66, 30, "#7fd36b"), (30, 72, -30, "#f8a531"), (60, 86, 0, "#e0384a"), (84, 84, 15, "#f8a531")])
    + "".join(fill(C(x, y, 1.8), "#fffaf0") for x, y in [(36, 46), (54, 40), (80, 40), (100, 54), (92, 78), (70, 90), (44, 86), (24, 62)]) + shine("M24 54Q30 40 46 34", 3.5, .55), (64, 108, 50))
svg("turron", o(P("M16 64L84 44L112 58L44 80Z"), "#fff3dc") + o(P("M16 64L44 80V100L16 84Z"), "#f6e6c4") + o(P("M44 80L112 58V78L44 100Z"), "#efdcb4")
    + "".join(o(E(x, y, 5, 3.2, a), "#c98a4a") for x, y, a in [(50, 88, -15), (70, 82, -15), (92, 74, -15), (26, 76, 30), (36, 86, 30), (60, 94, -15), (82, 86, -15)])
    + "".join(fill(E(x, y, 4, 2.4, -15), "#d9a560") for x, y in [(40, 62), (62, 58), (82, 54), (54, 68), (74, 64)])
    + o(P("M16 64L84 44L84 50L16 70Z"), "#f2f0e6"), (64, 110, 50))

# ---------------------------------------------------------------- Dulces
svg("chuches", blob([C(58, 40, 17), C(44, 27, 6.5), C(72, 27, 6.5), E(58, 78, 21, 25), E(37, 68, 7, 10, -30), E(79, 68, 7, 10, 30), C(44, 100, 9.5), C(72, 100, 9.5)], "#7fd36b")
    + fill(P("M66 58Q80 72 74 98Q84 84 78 66Z"), "#5db84c") + fill(E(58, 80, 11, 13), "#b4ec9f", .7)
    + shine("M46 36Q48 28 56 26M44 70Q45 62 51 58", 3.5, .75) + fill(C(52, 41, 2.6), INK) + fill(C(64, 41, 2.6), INK) + t(P("M54 48Q58 51 62 48"), "none", 2.5)
    + o(P("M84 106L74 98L75 114ZM110 106L120 98L119 114Z"), YEL) + o(E(97, 106, 13, 9), ORA) + line("M90 98Q88 106 92 114M100 97Q97 106 101 115", WHITE, 3, .8))
svg("chocolatina", f'<g transform="rotate(-20 64 64)">' + o(R(18, 46, 92, 36, 8), CHOC) + line("M40 50v28M62 50v28M84 50v28", CHOC_D, 3) + fill(R(22, 50, 14, 8, 3), CHOC_L)
    + o(P("M58 42H112V86H58L64 76L58 68L64 60L58 52Z"), "#d93a48") + o(R(74, 54, 30, 20, 4), WHITE) + line("M80 64h18", "#d93a48", 4) + "</g>")
squares = "".join(o(R(x, y, 18, 16, 3), CHOC) + fill(R(x + 3, y + 3, 12, 4, 2), CHOC_L) for x in (24, 44, 64) for y in (34, 52, 70))
svg("chocolate", f'<g transform="rotate(-12 64 64)">' + o(R(20, 30, 88, 74, 6), "#dfe3e6") + line("M90 32L104 46M84 32L106 54", "#b9c0c6", 2) + o(R(20, 64, 88, 40, 6), "#5577c9") + squares + fill(R(22, 86, 84, 16, 4), "#5577c9") + o(R(20, 86, 88, 18, 6), "#5577c9") + line("M30 95h30", "#fff", 3, .6) + "</g>")
bon = lambda x, y, c, top: f'<g transform="translate({x} {y})">' + o(P("M-15 4L-12 16H12L15 4Z"), "#b5793e") + line("M-8 6l1 9M0 6v9M8 6l-1 9", "#8a5a2a", 2) + o(C(0, -2, 14), c) + top + shine("M-8 -8Q-4 -13 2 -13", 2.5, .5) + "</g>"
svg("bombones", bon(40, 84, CHOC, line("M-8 -2q4-4 8 0t8 0", CHOC_L, 2.5)) + bon(88, 84, "#f0e6d0", line("M-7 0l14-6", CHOC, 3)) + bon(64, 58, "#d9a54a", "".join(fill(C(dx, dy, 1.8), "#8a5a2a") for dx, dy in [(-5, -6), (3, -8), (6, 0), (-2, 2), (-7, 4)])), (64, 112, 44))
svg("huevo-sorpresa", o(P("M30 76Q30 30 64 26Q98 30 98 76Z"), CHOC) + fill(P("M84 36Q98 50 98 76H88Q90 52 84 36Z"), CHOC_D, .8)
    + o(E(64, 76, 30, 8), "#f8e6c8") + o(R(46, 58, 36, 26, 13), YEL) + fill(R(46, 72, 36, 12, 6), "#e5a92e")
    + o(P("M26 84Q64 98 102 84L100 92Q64 108 28 92Z"), CHOC) + shine("M40 48Q46 36 56 34", 3.5, .5))
lol = "".join(f'<path d="M64 46 A{r} {r} 0 0 1 {64 + r * math.cos(a):.1f} {46 + r * math.sin(a):.1f}" stroke="{c}" stroke-width="7" fill="none" stroke-linecap="round"/>' for r, a, c in [(8, 3.5, "#fff"), (16, 4.2, "#fff"), (24, 4.8, "#fff")])
svg("piruleta", line("M64 70V118", INK, 9) + line("M64 70V118", "#f5f1e4", 5) + o(C(64, 46, 32), "#ef5a7a")
    + "".join(f'<path d="M{64 + 30 * math.cos(math.radians(a)):.1f} {46 + 30 * math.sin(math.radians(a)):.1f}Q64 46 {64 + 30 * math.cos(math.radians(a + 40)):.1f} {46 + 30 * math.sin(math.radians(a + 40)):.1f}" fill="{c}"/>' for a, c in zip(range(0, 360, 60), ["#f8cc4a", "#7fd3e0", "#a5dc79", "#f8cc4a", "#7fd3e0", "#a5dc79"]))
    + t(C(64, 46, 32), "none", 4) + fill(C(64, 46, 6), "#fff") + shine("M44 30Q50 22 60 20", 4, .7), (64, 122, 14))
svg("algodon", line("M64 70V120", INK, 9) + line("M64 70V120", "#f5f1e4", 5)
    + blob([C(x, y, r) for x, y, r in [(64, 44, 26), (42, 50, 18), (86, 50, 18), (52, 26, 16), (78, 28, 16), (64, 66, 14), (46, 66, 11), (82, 66, 11)]], "#f9a9c9")
    + fill(C(76, 54, 14), "#f28db6", .6) + shine("M44 36Q48 24 60 20M36 50Q38 44 44 42", 4, .7), (64, 122, 14))

# ---------------------------------------------------------------- Helados
svg("helado", f'<defs><clipPath id="k"><path d="M43 66L85 66L66 117Q64 121 62 117Z"/></clipPath></defs>'
    + o(P("M43 66L85 66L66 117Q64 121 62 117Z"), "#e5a95c")
    + '<g clip-path="url(#k)">' + fill(P("M73 66L62 117L85 66Z"), "#cf8f45", .5) + line("M38 74L70 118M50 66L82 108M62 62L90 98M90 74L58 118M78 66L46 108M66 62L38 98", "#b9783a", 2.5) + "</g>"
    + blob([C(64, 52, 23), E(64, 67, 25, 7), C(49, 74, 4.5), C(76, 75, 5)], "#f59ab5") + fill(P("M41 62Q52 72 87 62Q84 70 64 72Q44 70 41 62Z"), "#e57d9c")
    + blob([C(64, 32, 17), E(64, 43, 19, 5.5), C(53, 48, 3.5)], "#9fe3c4") + fill(P("M47 40Q56 48 81 40Q78 47 64 48Q50 47 47 40Z"), "#7cccaa")
    + "".join(fill(R(x, y, 5, 3.5, 1.5, a), "#4a2c1e") for x, y, a in [(56, 28, 20), (70, 35, -25), (64, 22, 0), (57, 39, -10)])
    + shine("M45 50Q47 39 56 34", 3.5, .6) + t(P("M68 12Q70 4 79 2")) + o(C(68, 16, 6.5), "#d63a3a") + fill(C(66, 14, 1.8), "#fff", .8), (64, 122, 20))
svg("bombon-helado", line("M64 92V122", INK, 12) + line("M64 92V122", "#e8c48a", 8)
    + o(R(36, 14, 56, 84, 26), CHOC) + o(P("M36 40Q36 14 62 14Q92 14 92 40Q92 46 86 44Q82 34 74 38Q70 44 62 40Q54 34 46 40Q40 46 36 40Z"), "#fff3df")
    + fill(R(76, 20, 12, 74, 6), CHOC_D, .6) + line("M44 56L48 88", CHOC_L, 4, .7) + line("M54 70l8-4M66 82l8-4", CHOC_L, 2.5, .8), (64, 122, 16))
svg("polo", line("M64 96V122", INK, 12) + line("M64 96V122", "#e8c48a", 8)
    + o(P("M38 100V40Q38 12 64 12Q90 12 90 40V100Z"), "#ff6b5b") + o(P("M38 72H90V100H38Z"), YEL) + o(P("M38 52H90V72H38Z"), "#ff9e4a")
    + fill(R(76, 18, 12, 80, 6), "#000", .1) + shine("M46 24Q48 18 56 16M46 30V92", 3.5, .55), (64, 122, 16))
svg("tarrina", o(P("M26 46L34 108Q36 114 42 114H86Q92 114 94 108L102 46Z"), "#f5f1e4") + fill(P("M26 62H102L100 80H28Z"), "#d64a6a")
    + line("M40 70h48", "#fff", 3, .7) + o(E(64, 46, 40, 10), "#d9d4c4") + blob([C(48, 40, 10), C(64, 34, 12), C(80, 40, 10)], "#f7d9a8")
    + fill(C(58, 32, 2.5), CHOC) + fill(C(74, 38, 2.5), CHOC) + o(P("M84 40L108 14Q112 12 114 16L90 44Z"), "#e8eef0") + o(E(110, 14, 6, 4, -45), "#e8eef0") + shine("M36 66L42 106", 3.5, .5))


def tall_glass(drink, drink_d, top, extra=""):
    s = fill(P("M36 30L92 30L84 114H44Z"), "#d9eef5", .3)
    s += line("M74 50L86 8L100 4", INK, 10) + line("M74 50L86 8L100 4", RED, 5) + line("M80 30l2-8M84 14l1-4", WHITE, 5, .9)
    s += fill(P("M38 48H90L84 112H44Z"), drink) + fill(P("M78 48H90L84 112H76Z"), drink_d)
    s += blob([E(64, 44, 28, 8), C(50, 38, 10), C(64, 32, 12), C(78, 38, 10)], top) + extra
    s += line("M44 54L50 106", "#fff", 4, .5) + t(P("M36 30L92 30L84 114H44Z"), "none", 4)
    return s


svg("batido", tall_glass("#f59ab5", "#e57d9c", "#fff6ef", o(C(66, 22, 6), "#d63a3a") + t(P("M66 16Q68 8 76 6"))))
svg("frappe", tall_glass("#a8774f", "#8c5f3c", "#fff6ef", line("M50 30Q58 22 64 30T80 30", CHOC, 3.5) + "".join(fill(C(x, y, 1.5), CHOC) for x, y in [(56, 36), (70, 34), (62, 40)])))

svg("cola", f'<path d="M36 32L92 32L85 112Q84 116 80 116L48 116Q44 116 43 112Z" fill="#d9eef5" opacity=".3"/>'
    + line("M73 64L81 20L95 13", INK, 10) + line("M73 64L81 20L95 13", ORA, 5) + line("M77.5 40l1.4-8M80 26l1-5", WHITE, 5, .9)
    + fill(P("M38.5 50L89.5 50L85 110Q84 113 80 113L48 113Q44 113 43 110Z"), "#6b3320") + fill(P("M78 52L88 52L84 110Q83 113 80 113L76 113Z"), "#552616")
    + fill(P("M38 46Q64 40 90 46L89.5 52Q64 47 38.5 52Z"), "#e8c9a0")
    + t(R(46, 58, 15, 15, 3.5, -12), "#cfeaf3", 2.5).replace('fill="#cfeaf3"', 'fill="#cfeaf3" opacity=".75"') + t(R(64, 70, 13, 13, 3, 16), "#cfeaf3", 2.5).replace('fill="#cfeaf3"', 'fill="#cfeaf3" opacity=".75"')
    + "".join(f'<circle cx="{x}" cy="{y}" r="{r}" fill="none" stroke="#f5f1e4" stroke-width="1.8" opacity=".75"/>' for x, y, r in [(54, 90, 2), (60, 100, 1.6), (70, 94, 2.2), (50, 104, 1.5), (76, 104, 1.8), (58, 82, 1.4)])
    + line("M44 38L50 106", "#fff", 4, .55) + t(P("M36 32L92 32L85 112Q84 116 80 116L48 116Q44 116 43 112Z"), "none", 4)
    + o(C(92, 34, 11), "#f2e35a") + fill(C(92, 34, 7), "#f8f1a0") + line("M92 27v14M85 34h14M87 29l10 10M97 29l-10 10", "#e6cf3a", 1.6))
svg("naranja", o(R(34, 22, 60, 92, 10), "#ff8a2a") + o(E(64, 22, 30, 7), "#d9d9d9") + fill(E(64, 21, 22, 4), "#b9c0c6") + o(R(58, 14, 14, 6, 3), "#c9ced3")
    + o(P("M34 100Q64 112 94 100V104Q94 114 84 114H44Q34 114 34 104Z"), "#d9d9d9")
    + fill(P("M34 60Q50 48 64 60T94 58V74Q78 64 64 74T34 74Z"), "#fff3d6") + o(C(64, 84, 12), "#ffb347") + line("M64 72v24M52 84h24M56 76l16 16M72 76l-16 16", "#ff8a2a", 2)
    + fill(R(78, 26, 12, 74, 6), "#000", .1) + shine("M42 30V96", 4, .5))
svg("cerveza", o(P("M28 40H84V104Q84 114 74 114H38Q28 114 28 104Z"), "#f4b63a") + o(P("M84 54Q106 54 106 74Q106 94 84 94"), "none") + line("M84 54Q106 54 106 74Q106 94 84 94", INK, 4)
    + fill(R(70, 44, 12, 68, 6), "#d9922a", .8) + "".join(f'<circle cx="{x}" cy="{y}" r="{r}" fill="none" stroke="#fff3c4" stroke-width="1.8" opacity=".8"/>' for x, y, r in [(42, 90, 2), (50, 76, 1.6), (58, 98, 2.2), (46, 104, 1.4), (64, 84, 1.8)])
    + blob([C(32, 38, 10), C(48, 32, 12), C(64, 34, 11), C(80, 38, 10), R(26, 36, 60, 10, 4)], "#fffaf0") + fill(C(40, 46, 3), "#fffaf0") + shine("M36 54V100", 4, .5))
svg("vino", line("M64 78V110", INK, 8) + line("M64 78V110", "#e6f2f6", 4) + o(E(64, 112, 22, 5), "#e6f2f6")
    + fill(P("M36 18H92Q94 56 76 72Q64 80 52 72Q34 56 36 18Z"), "#d9eef5", .3) + fill(P("M37 40H91Q90 60 76 70Q64 78 52 70Q38 60 37 40Z"), "#8e1f3a")
    + fill(P("M37 40H91V44H37Z"), "#b3304f") + line("M46 26Q44 46 52 60", "#fff", 4, .55) + t(P("M36 18H92Q94 56 76 72Q64 80 52 72Q34 56 36 18Z"), "none", 4), (64, 118, 26))
svg("chocolate-caliente", o(P("M24 46H90V92Q90 112 70 112H44Q24 112 24 92Z"), "#e9f0f2") + line("M90 58Q110 58 110 74Q110 90 90 90", INK, 4) + line("M90 58Q106 58 106 74Q106 88 90 88", "#e9f0f2", 4)
    + o(E(57, 46, 33, 9), "#d6dde0") + fill(E(57, 47, 28, 6), CHOC) + fill(R(76, 52, 12, 52, 6), "#000", .06)
    + line("M44 36Q38 28 46 20T44 6M60 34Q54 26 62 18T60 4M76 36Q70 28 78 20", "#f5f1e4", 3.5, .55) + o(C(46, 74, 8), "#d64a6a") + line("M30 54V96", "#fff", 4, .5))


# ---------------------------------------------------------------- De temporada
wrap = lambda x, y, c: (f'<g transform="translate({x} {y})">' + o(P("M-30 -4L-42 -14L-40 12L-30 4Z"), WHITE) + o(P("M30 -4L42 -14L40 12L30 4Z"), WHITE)
                        + o(E(0, 0, 30, 15), WHITE) + line("M-16 -6q8 8 0 14M0 -10q8 10 0 20M16 -6q8 8 0 14", c, 3) + "</g>")
svg("polvorones", wrap(50, 86, "#3a7bd5") + o(E(80, 64, 26, 14), "#e9cd94") + o(P("M54 64Q54 80 80 80Q106 80 106 64V60Q106 76 80 76Q54 76 54 60Z"), "#d9b06a")
    + "".join(fill(C(x, y, 1.7), "#fffaf0") for x, y in [(66, 60), (76, 56), (88, 58), (96, 64), (80, 66), (70, 68), (90, 70)]) + shine("M62 58Q68 52 78 52", 3, .7, "#fff8e8"), (64, 112, 48))
svg("panettone", o(P("M24 66V104Q24 112 64 112Q104 112 104 104V66Z"), "#f6f0e2") + line("M30 74V106M42 72V110M54 72V112M66 72V112M78 72V112M90 72V110M100 74V106", "#c9a24a", 2, .5)
    + o(P("M24 66Q22 26 64 22Q106 26 104 66Q104 74 64 74Q24 74 24 66Z"), "#c97a2c") + fill(P("M84 30Q104 42 104 66Q100 70 92 71Q98 48 84 30Z"), "#a95f1c", .7)
    + line("M44 40L84 56M84 40L44 56", "#8a4a16", 3) + "".join(fill(C(x, y, r), c) for x, y, r, c in [(40, 62, 2.6, "#5a2a3a"), (56, 66, 2.4, "#e0384a"), (74, 64, 2.6, "#5a2a3a"), (90, 60, 2.2, "#7fd36b"), (64, 52, 2, "#f8a531")])
    + shine("M34 44Q40 30 56 28", 4, .5, "#f2b06a"))
tor = lambda x, y, a: f'<g transform="rotate({a} {x} {y})">' + o(R(x - 26, y - 14, 52, 28, 8), "#d9922f") + fill(R(x - 22, y - 10, 44, 20, 6), "#f0c06a") + "".join(fill(C(x + dx, y + dy, 1.5), "#fffaf0") for dx, dy in [(-12, -4), (-2, 2), (8, -5), (14, 4), (-16, 5)]) + line(f"M{x - 18} {y - 8}q10 4 20 0", "#9a5a1f", 2.5, .7) + "</g>"
svg("torrijas", plate(64, 96, 52, 14) + tor(50, 78, -10) + tor(78, 66, 12), (64, 116, 46))
svg("mona", o(E(64, 82, 48, 24), "#e6a24e") + fill(E(64, 88, 44, 16), "#c98a3c", .45) + o(P("M18 78Q20 52 64 50Q108 52 110 78Q100 70 64 70Q28 70 18 78Z"), "#eeb05a")
    + sprinkles([(30, 76, 20), (42, 66, -30), (86, 66, 30), (98, 76, -20), (50, 90, 10), (78, 90, -10), (64, 94, 40), (36, 88, -40), (92, 88, 40)])
    + o(E(64, 50, 16, 21), CHOC) + line("M52 48Q64 40 76 48M52 56Q64 50 76 56", "#f5e0a0", 3) + shine("M56 36Q58 32 62 32", 2.5, .6), (64, 110, 50))
svg("bunuelos", plate(64, 98, 52, 14) + blob([C(44, 82, 13), C(68, 84, 14), C(88, 80, 12), C(56, 66, 13), C(78, 64, 12)], "#e3a24c")
    + "".join(fill(C(x, y, 9), "#f0bc66", .9) for x, y in [(42, 79), (66, 81), (86, 77), (54, 63), (76, 61)])
    + "".join(fill(C(x, y, 1.6), "#fffaf0") for x, y in [(40, 76), (48, 82), (64, 78), (72, 86), (86, 76), (92, 82), (52, 62), (60, 68), (76, 58), (82, 66)]), (64, 116, 46))
hue = lambda x, y, a: f'<g transform="rotate({a} {x} {y})">' + o(R(x - 26, y - 9, 52, 18, 9), "#fbf3e4") + o(E(x - 24, y, 4, 7), "#f8cc4a") + o(E(x + 24, y, 4, 7), "#f8cc4a") + line(f"M{x - 16} {y - 4}h28", "#e9dcc4", 2.5) + "</g>"
svg("huesos-santo", plate(64, 96, 52, 14) + hue(54, 84, -8) + hue(76, 74, 10) + hue(56, 62, -4), (64, 116, 46))
crystals = blob([C(42, 46, 10), C(56, 38, 12), C(72, 38, 12), C(86, 46, 10), R(34, 42, 60, 14, 6)], "#fff6a8") + "".join(fill(R(x, y, 5, 5, 1), "#fffde4") for x, y in [(46, 40), (60, 34), (74, 36), (82, 44), (52, 48), (68, 46)])
svg("granizado", line("M76 50L88 12L100 8", INK, 10) + line("M76 50L88 12L100 8", "#5fae4e", 5) + o(P("M32 50H96L88 112H40Z"), "#fff6a8") + fill(P("M80 52H96L88 112H78Z"), "#f0e27a", .8)
    + crystals + line("M40 60L46 106", "#fff", 4, .55) + o(C(94, 50, 11), "#f2e35a") + fill(C(94, 50, 7), "#f8f1a0") + line("M94 43v14M87 50h14M89 45l10 10M99 45l-10 10", "#e6cf3a", 1.6))
svg("horchata", fill(P("M36 32L84 32L78 114H42Z"), "#d9eef5", .3) + line("M64 60L74 14L88 10", INK, 10) + line("M64 60L74 14L88 10", "#f8cc4a", 5)
    + fill(P("M38 52H82L77 112H43Z"), "#f6efe0") + fill(P("M70 54H82L77 112H68Z"), "#e6dcc6") + fill(P("M38 52Q60 46 82 52V56Q60 50 38 56Z"), "#fffaf0")
    + line("M44 40L50 106", "#fff", 4, .55) + t(P("M36 32L84 32L78 114H42Z"), "none", 4)
    + f'<g transform="rotate(-20 100 90)">' + o(R(88, 58, 16, 58, 8), "#e9b062") + fill(R(90, 60, 12, 54, 6), "#f3cf86") + line("M92 66l8 4M92 78l8 4M92 90l8 4M92 102l8 4", "#fffaf0", 2.5) + "</g>")

missing = [i for i in __import__("json").load(open(sys.argv[2], encoding="utf-8")) if i["id"] not in W]
if missing:
    print("FALTAN:", [i["id"] for i in missing])
os.makedirs(OUT, exist_ok=True)
for k, v in W.items():
    open(os.path.join(OUT, k + ".svg"), "w", encoding="utf-8").write(v)
print(len(W), "dibujos")
