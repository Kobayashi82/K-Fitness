"""Uso: python scripts/avatares.py ui/public/avatares

Los avatares de K-Fitness (ui/public/avatares/<id>.svg), con el mismo estilo que los premios."""
import os, sys

OUT = sys.argv[1]
INK = "#1d2a2b"
STYLE = ('<style>.o{stroke:#1d2a2b;stroke-width:4;stroke-linejoin:round;stroke-linecap:round}'
         '.t{stroke:#1d2a2b;stroke-width:3;stroke-linejoin:round;stroke-linecap:round}'
         '.p{stroke:#1d2a2b;stroke-width:8;stroke-linejoin:round}</style>')
W = {}


def svg(name, bg, body):
    W[name] = (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 128 128">{STYLE}'
               f'<defs><clipPath id="c-{name}"><circle cx="64" cy="64" r="60"/></clipPath></defs>'
               f'<circle cx="64" cy="64" r="60" fill="{bg}"/><g clip-path="url(#c-{name})">{body}</g></svg>')


def o(shape, fill):
    return shape.replace("/>", f' class="o" fill="{fill}"/>', 1)


def t(shape, fill="none", w=None):
    sw = f' stroke-width="{w}"' if w else ""
    return shape.replace("/>", f' class="t" fill="{fill}"{sw}/>', 1)


def f(shape, color, op=1):
    op = f' opacity="{op}"' if op != 1 else ""
    return shape.replace("/>", f' fill="{color}"{op}/>', 1)


def blob(shapes, fill):
    s = "".join(shapes)
    return f'<g class="p" fill="{INK}">{s}</g><g fill="{fill}">{s}</g>'


def line(d, color, w=2.5, op=1):
    return f'<path d="{d}" stroke="{color}" stroke-width="{w}" fill="none" stroke-linecap="round" stroke-linejoin="round" opacity="{op}"/>'


P = lambda d: f'<path d="{d}"/>'
C = lambda x, y, r: f'<circle cx="{x}" cy="{y}" r="{r}"/>'
E = lambda x, y, rx, ry, rot=0: f'<ellipse cx="{x}" cy="{y}" rx="{rx}" ry="{ry}"' + (f' transform="rotate({rot} {x} {y})"' if rot else "") + "/>"
R = lambda x, y, w, h, r=0: f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{r}"/>'

YEL, ORA, CORAL, BLUE, GREEN, SAGE, TEAL, LILA, PINK = "#f8cc4a", "#ff8350", "#ff8350", "#a6daf5", "#a5dc79", "#b4cdc9", "#2e8b84", "#c9a5ff", "#f6b3c8"


def eyes(y=64, closed=False, dx=9):
    if closed:
        return line(f"M{64 - dx - 4} {y}q4 3 8 0M{64 + dx - 4} {y}q4 3 8 0", INK, 3)
    return (f(C(64 - dx, y, 3.2), INK) + f(C(64 + dx, y, 3.2), INK)
            + f(C(64 - dx + 1.1, y - 1.1, 1.1), "#fff") + f(C(64 + dx + 1.1, y - 1.1, 1.1), "#fff"))


def blush(y=71, c="#e8746a"):
    return f(E(46, y, 4, 2.4), c, .55) + f(E(82, y, 4, 2.4), c, .55)


def person(name, bg, skin, skin_d, top, hair=None, style="short", hat=None, extra="", mouth="smile", closed=False, beard=None, neckline=True):
    s = ""
    # El pelo largo va detrás de la cabeza.
    if style == "long":
        s += o(P("M38 58Q34 28 64 28Q94 28 90 58L92 96Q80 100 76 90L64 80L52 90Q48 100 36 96Z"), hair)
    if style == "ponytail":
        s += o(P("M84 44Q104 46 102 76Q100 92 92 96Q94 78 86 62Z"), hair)
    s += o(P("M54 78V104Q64 110 74 104V78Z"), skin)
    s += o(P("M20 130Q24 102 46 98Q64 112 82 98Q104 102 108 130Z" if neckline else "M20 130Q24 100 64 98Q104 100 108 130Z"), top)
    s += line("M34 130Q36 112 46 104", "#fff", 4, .4)
    s += o(C(40, 64, 6.5), skin) + o(C(88, 64, 6.5), skin)
    s += o(E(64, 62, 24, 27), skin)
    s += f(P("M42 72Q48 88 64 89Q80 88 86 72Q80 84 64 85Q48 84 42 72Z"), skin_d)
    if beard:
        s += o(P("M42 66Q42 92 64 94Q86 92 86 66Q82 80 74 78Q64 74 54 78Q46 80 42 66Z"), beard)
    hair_front = {
        "short": "M40 58Q37 31 64 31Q91 31 88 58Q82 45 64 44Q48 44 40 58Z",
        "ponytail": "M40 60Q37 31 64 31Q91 31 88 60Q86 48 72 42Q58 50 40 60Z",
        "long": "M40 62Q38 31 64 31Q90 31 88 62Q84 46 70 42Q56 50 40 62Z",
        "bun": "M40 58Q37 33 64 33Q91 33 88 58Q82 46 64 46Q48 46 40 58Z",
        "bald": None,
    }[style]
    if style == "bun":
        s += o(C(64, 26, 10), hair)
    if hair and hair_front:
        s += o(P(hair_front), hair)
    s += eyes(closed=closed)
    if not closed:
        s += line("M50 57l9 1M78 57l-9 1", INK, 3) if mouth != "calm" else ""
    s += {"smile": t(P("M56 75Q64 84 72 75Z"), "#fff"), "calm": line("M58 77Q64 81 70 77", INK, 3), "grin": t(P("M54 74Q64 86 74 74Z"), "#fff")}[mouth]
    s += blush()
    s += hat or ""
    s += extra
    return svg(name, bg, s)


SK, SK_D = "#eeb085", "#dc9a70"
SK2, SK2_D = "#c98a5e", "#b07548"
SK3, SK3_D = "#f6cfaa", "#e9b48c"
SK4, SK4_D = "#8d5a3b", "#774a2f"

band = lambda c: o(P("M40 50Q64 38 88 50L88 58Q64 46 40 58Z"), c)
person("corredor", YEL, SK, SK_D, CORAL, "#4a3226", hat=band(TEAL),
       extra=t(R(54, 112, 20, 14, 2), "#f5f1e4") + line("M61 116h5l-3 7", INK, 2.5) + t(P("M96 34q-5 7 0 9q5-2 0-9Z"), BLUE))
person("corredora", "#9fd9cf", SK3, SK3_D, "#7b6fd6", "#7a4a2a", "ponytail", hat=band(CORAL), mouth="grin",
       extra=t(R(54, 112, 20, 14, 2), "#f5f1e4") + line("M60 116h7l-6 7h6", INK, 2.5))
cap = lambda c, c2: o(P("M38 52Q38 26 64 26Q90 26 90 52Z"), c) + o(P("M60 50Q86 44 108 52Q104 58 88 56Q74 54 62 56Z"), c2) + f(C(64, 27, 3), c2)
straps = line("M38 102L44 130M90 102L84 130", INK, 9) + line("M38 102L44 130M90 102L84 130", "#5a4a3a", 5)
person("caminante", "#f2a65a", SK2, SK2_D, GREEN, "#2a2220", hat=cap(TEAL, "#256f69"), extra=straps)
hat = o(P("M28 54Q64 40 100 54Q96 60 64 54Q32 60 28 54Z"), "#e9d3a6") + o(P("M42 50Q42 24 64 24Q86 24 86 50Q64 44 42 50Z"), "#e9d3a6") + f(P("M42 48Q64 42 86 48L86 44Q64 38 42 44Z"), CORAL)
person("caminante-mujer", "#c2e5f5", SK3, SK3_D, CORAL, "#c98a4a", "long", hat=hat, extra=straps)
helmet = (o(P("M34 56Q32 26 64 24Q98 26 96 56Q88 50 80 52L74 44L64 50L54 44L48 52Q40 50 34 56Z"), "#ffcf3a")
          + line("M48 32L52 42M64 28V40M80 32L76 42", INK, 3) + line("M38 58L46 82M90 58L82 82", INK, 2.5)
          + o(P("M38 60H90Q90 72 78 72Q70 72 66 64H62Q58 72 50 72Q38 72 38 60Z"), "#24343a") + line("M44 63l8 0", "#7fd3e0", 3, .8))
person("ciclista", "#a5dc79", SK, SK_D, "#ffcf3a", None, "bald", hat=helmet, mouth="grin", neckline=False,
       extra=line("M34 120L94 106", TEAL, 7) + line("M30 112L98 100", TEAL, 3, .6))
swimcap = (o(P("M38 62Q34 26 64 26Q94 26 90 62Q84 46 64 44Q44 46 38 62Z"), "#e0384a") + f(C(52, 34, 3), "#fff", .5)
           + line("M40 50Q64 40 88 50", INK, 4) + o(E(53, 48, 8, 6), "#7fd3e0") + o(E(75, 48, 8, 6), "#7fd3e0") + line("M61 48h6", INK, 3))
person("nadadora", "#5fb7e8", SK3, SK3_D, "#2a4c8a", None, "bald", hat=swimcap,
       extra=line("M30 122q8-6 16 0t16 0t16 0t16 0t16 0", "#fff", 4, .8))
beanie = (o(P("M38 54Q36 22 64 22Q92 22 90 54Z"), "#e0384a") + o(R(36, 46, 56, 12, 6), "#c02a3a")
          + line("M46 30v14M56 26v18M66 25v19M76 27v17M84 32v12", "#c02a3a", 2.5) + o(C(64, 18, 7), "#f5f1e4"))
person("montanero", "#b4cdc9", SK, SK_D, "#3a6ea5", "#6b4226", "bald", hat=beanie, beard="#6b4226", neckline=False,
       extra=o(P("M44 98L64 116L84 98L80 92L64 106L48 92Z"), "#2c5788") + line("M64 106V130", INK, 3))
person("pesas", "#ff9e7a", SK4, SK4_D, "#24343a", "#1d1d1d", "short", mouth="grin",
       extra=o(P("M18 130Q18 104 40 100L46 130Z"), SK4) + o(P("M110 130Q110 104 88 100L82 130Z"), SK4) + o(R(14, 112, 10, 8, 3), "#f8cc4a") + o(R(104, 112, 10, 8, 3), "#f8cc4a"))
person("yoga", "#d7c4f5", SK2, SK2_D, "#58b39a", "#2a2220", "bun", mouth="calm", closed=True,
       extra=f(C(64, 50, 2.4), CORAL) + line("M20 30q4-4 8 0M100 26q4-4 8 0M106 40q3-3 6 0", "#fff", 2.5, .8))
glasses = t(C(55, 64, 8), "none", 3) + t(C(73, 64, 8), "none", 3) + line("M63 63h2M47 62l-7-2M81 62l7-2", INK, 3)
person("veterano", "#f8cc4a", SK3, SK3_D, "#a5673f", "#d9d9d9", "short", hat=cap("#3a6ea5", "#2c5788") + glasses,
       extra=line("M50 80q4-2 6 0", INK, 2) + o(P("M50 98L64 112L78 98"), "#f5f1e4"))

# ---------------------------------------------------------------- Animales
M = [C(64, 64, 36), C(98, 64, 16), C(91.5, 84, 16), C(74.5, 96, 16), C(53.5, 96, 16), C(36.5, 84, 16), C(30, 64, 16), C(36.5, 44, 16), C(53.5, 32, 16), C(74.5, 32, 16), C(91.5, 44, 16)]
svg("leon", "#a6daf5", o(P("M22 130Q28 100 64 100Q100 100 106 130Z"), "#f7c45e") + blob(M, "#e58a2e") + f(C(64, 70, 31), "#c96f1e")
    + o(C(44, 45, 8), "#f7c45e") + f(C(44, 45, 3.5), "#d99a3c") + o(C(84, 45, 8), "#f7c45e") + f(C(84, 45, 3.5), "#d99a3c")
    + o(C(64, 67, 26), "#f7c45e") + f(P("M44 80Q64 96 84 80Q80 92 64 93Q48 92 44 80Z"), "#e3a943")
    + f(E(57, 77, 9, 7), "#fde9b8") + f(E(71, 77, 9, 7), "#fde9b8") + t(P("M58 70Q64 67 70 70Q64 77 58 70Z"), "#6b3a2c")
    + line("M64 75v3M58 81Q64 85 70 81", INK, 3) + eyes(61, dx=10) + line("M49 54q5-3 9 0M70 54q5-3 9 0", INK, 3) + blush(71, "#f2967a"))
svg("panda", "#a5dc79", o(P("M20 130Q26 98 64 98Q102 98 108 130Z"), "#2c3236") + f(P("M44 130Q46 106 64 106Q82 106 84 130Z"), "#f7f4ea")
    + o(C(38, 37, 12), "#2c3236") + o(C(90, 37, 12), "#2c3236") + f(C(38, 37, 5), "#4a5258") + f(C(90, 37, 5), "#4a5258")
    + o(E(64, 64, 34, 31), "#f7f4ea") + f(P("M33 72Q40 94 64 95Q88 94 95 72Q88 88 64 89Q40 88 33 72Z"), "#ddd8ca")
    + f(E(50, 63, 9, 12.5, 35), "#2c3236") + f(E(78, 63, 9, 12.5, -35), "#2c3236")
    + f(C(51, 61, 4.4), "#fff") + f(C(77, 61, 4.4), "#fff") + f(C(52, 61.5, 2.5), INK) + f(C(76, 61.5, 2.5), INK)
    + f(E(64, 74, 5.5, 3.6), "#2c3236") + line("M64 77v3M59 82Q64 85 69 82", INK, 3) + blush(76, "#f2a0a0") + line("M42 46Q50 38 60 37", "#fff", 3.5, .9))
svg("buho", "#b4cdc9", o(P("M28 130Q20 72 40 48L35 26L53 39Q64 35 75 39L93 26L88 48Q108 72 100 130Z"), "#8a5a3c")
    + f(P("M88 50Q104 76 98 130H90Q98 84 84 56Z"), "#744a30") + f(E(64, 106, 23, 27), "#e8c79a")
    + line("M53 96q3 3 6 0M65 96q3 3 6 0M59 106q3 3 6 0M47 106q3 3 6 0M71 106q3 3 6 0M53 116q3 3 6 0M65 116q3 3 6 0", "#b78a5c", 2.5)
    + o(P("M30 82Q20 102 30 124Q40 104 37 84Z"), "#6e4530") + o(P("M98 82Q108 102 98 124Q88 104 91 84Z"), "#6e4530")
    + o(C(50, 62, 15), "#f5f1e4") + o(C(78, 62, 15), "#f5f1e4") + f(C(51, 63, 8.5), "#f8a531") + f(C(77, 63, 8.5), "#f8a531")
    + f(C(52, 63, 4.8), INK) + f(C(76, 63, 4.8), INK) + f(C(53.6, 61.2, 1.7), "#fff") + f(C(77.6, 61.2, 1.7), "#fff")
    + line("M33 47Q47 40 62 50M95 47Q81 40 66 50", INK, 4) + t(P("M59 72H69L64 82Z"), "#f8a531"))
svg("tortuga", "#f8cc4a", o(P("M22 130Q26 104 64 102Q102 104 106 130Z"), "#5fae4e")
    + blob([E(64, 120, 46, 22)], "#3f8a3c") + "".join(o(P(d), "#5a9e3e") for d in ["M50 110l14-8l14 8l-4 14H54Z", "M28 118l12-10l10 4l2 14H30Z", "M100 118l-12-10l-10 4l-2 14H98Z"])
    + o(P("M54 80V104H74V80Z"), "#86c95e") + o(E(64, 62, 26, 24), "#86c95e") + f(P("M40 70Q46 86 64 86Q82 86 88 70Q82 80 64 81Q46 80 40 70Z"), "#6bb24c")
    + f(C(52, 50, 3), "#6bb24c") + f(C(78, 46, 2.5), "#6bb24c") + eyes(60, dx=10) + t(P("M54 72Q64 80 74 72Z"), "#fff") + blush(68, "#e8746a")
    + o(P("M40 46Q64 34 88 46L88 52Q64 42 40 52Z"), CORAL))
svg("liebre", "#c2e5f5", o(P("M22 130Q26 100 64 98Q102 100 106 130Z"), "#d9c3a5")
    + o(E(48, 26, 9, 26, -12), "#d9c3a5") + f(E(48, 28, 4.5, 19, -12), "#f2b8b8") + o(E(80, 26, 9, 26, 12), "#d9c3a5") + f(E(80, 28, 4.5, 19, 12), "#f2b8b8")
    + o(E(64, 70, 28, 26), "#e6d4b8") + f(E(64, 80, 14, 10), "#fff6e6") + eyes(64, dx=11)
    + t(P("M60 74Q64 71 68 74Q64 79 60 74Z"), "#e57d9c") + line("M64 78v4M58 84Q61 87 64 84Q67 87 70 84", INK, 2.5)
    + line("M44 76l-12-2M44 80l-12 2M84 76l12-2M84 80l12 2", INK, 2) + blush(74, "#f2a0a0"))
spots = "".join(f(E(x, y, 2.4, 1.8), "#7a4a1f") for x, y in [(46, 50), (54, 44), (74, 44), (82, 50), (44, 62), (86, 62), (60, 40), (70, 39)])
svg("guepardo", "#ff9e7a", o(P("M22 130Q26 100 64 98Q102 100 106 130Z"), "#f2be5a")
    + o(C(42, 42, 9), "#f2be5a") + f(C(42, 42, 4), "#d9963a") + o(C(86, 42, 9), "#f2be5a") + f(C(86, 42, 4), "#d9963a")
    + o(E(64, 66, 28, 27), "#f2be5a") + spots + f(E(64, 80, 13, 10), "#fff2d6") + line("M52 66Q50 76 56 84M76 66Q78 76 72 84", INK, 3)
    + eyes(62, dx=10) + t(P("M59 74Q64 71 69 74Q64 79 59 74Z"), INK) + line("M64 78v3M58 83Q64 87 70 83", INK, 3))
svg("cabra", "#b4cdc9", o(P("M22 130Q26 100 64 98Q102 100 106 130Z"), "#e9e2d2")
    + o(P("M46 44Q30 30 30 10Q40 26 54 38Z"), "#9a8466") + o(P("M82 44Q98 30 98 10Q88 26 74 38Z"), "#9a8466")
    + o(E(36, 56, 12, 6, -20), "#e9e2d2") + o(E(92, 56, 12, 6, 20), "#e9e2d2")
    + o(P("M42 52Q42 36 64 36Q86 36 86 52Q86 78 74 92Q64 98 54 92Q42 78 42 52Z"), "#f5f0e4")
    + o(P("M56 92Q58 110 64 112Q70 110 72 92Q64 96 56 92Z"), "#d9cfb8") + eyes(58, dx=10)
    + t(P("M58 80Q64 77 70 80Q64 85 58 80Z"), "#c9a29a") + line("M50 50q4-3 8 0M70 50q4-3 8 0", INK, 2.5) + blush(68, "#f2a0a0"))
svg("oso", "#a5dc79", o(P("M20 130Q26 98 64 98Q102 98 108 130Z"), "#8a5a3c")
    + o(C(38, 38, 12), "#8a5a3c") + f(C(38, 38, 5.5), "#c99a74") + o(C(90, 38, 12), "#8a5a3c") + f(C(90, 38, 5.5), "#c99a74")
    + o(E(64, 64, 32, 30), "#9c6a46") + f(P("M34 72Q40 92 64 94Q88 92 94 72Q88 88 64 89Q40 88 34 72Z"), "#835735")
    + o(E(64, 76, 15, 11), "#e0c09a") + f(E(64, 71, 6, 4), INK) + line("M64 75v4M58 82Q64 86 70 82", INK, 3) + eyes(60, dx=11) + blush(70, "#e8746a"))
svg("zorro", "#c2e5f5", o(P("M22 130Q26 100 64 98Q102 100 106 130Z"), "#f08a3c") + f(P("M50 130Q52 106 64 104Q76 106 78 130Z"), "#fff6e6")
    + o(P("M36 56L34 22L56 42Z"), "#f08a3c") + f(P("M39 48L38 30L50 42Z"), "#3a2a22") + o(P("M92 56L94 22L72 42Z"), "#f08a3c") + f(P("M89 48L90 30L78 42Z"), "#3a2a22")
    + o(P("M34 56Q36 38 64 38Q92 38 94 56Q94 72 80 84L64 96L48 84Q34 72 34 56Z"), "#f08a3c")
    + f(P("M36 62Q50 64 58 76Q62 88 64 96L48 84Q38 74 36 62ZM92 62Q78 64 70 76Q66 88 64 96L80 84Q90 74 92 62Z"), "#fff6e6")
    + t(P("M60 90Q64 86 68 90Q64 96 60 90Z"), INK) + eyes(62, dx=11) + line("M48 56q5-3 9 0M71 56q5-3 9 0", INK, 2.5))
svg("perro", "#f8cc4a", o(P("M22 130Q26 100 64 98Q102 100 106 130Z"), "#c98a4a")
    + o(R(44, 96, 40, 10, 5), CORAL) + o(C(64, 108, 5), YEL)
    + o(E(64, 62, 28, 28), "#e3b27a") + o(P("M38 40Q22 44 24 70Q28 84 38 78Q42 60 40 42Z"), "#8a5a3c") + o(P("M90 40Q106 44 104 70Q100 84 90 78Q86 60 88 42Z"), "#8a5a3c")
    + f(E(76, 52, 10, 9), "#c98a4a") + o(E(64, 76, 14, 10), "#f5e6cc") + f(E(64, 71, 6, 4.2), INK) + f(C(62, 70, 1.4), "#fff", .8)
    + line("M64 75v3M58 80Q64 84 70 80", INK, 3) + t(P("M61 82Q64 92 67 82Z"), "#f2768a", 2.5) + eyes(60, dx=10) + blush(70, "#e8746a"))

os.makedirs(OUT, exist_ok=True)
for k, v in W.items():
    open(os.path.join(OUT, k + ".svg"), "w", encoding="utf-8").write(v)
print(len(W), "avatares")
