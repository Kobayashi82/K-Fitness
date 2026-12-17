"""El icono de K-Fitness: «KF» en trazos redondos, pensado para leerse también a 16 px.

Genera app/icons (32, 128, 512 y el .ico con todos los tamaños) y ui/public/icon.png (la web y la cabecera).
Uso: python scripts/icono.py
"""

from pathlib import Path

from PIL import Image, ImageDraw

S = 1024
AZUL = (14, 31, 61)
BLANCO = (240, 246, 255)
CORAL = (255, 125, 107)
RAIZ = Path(__file__).resolve().parent.parent


def trazo(d, a, b, w, c):
    d.line([a, b], fill=c, width=w)
    for x, y in (a, b):
        d.ellipse([x - w // 2, y - w // 2, x + w // 2, y + w // 2], fill=c)


def icono():
    im = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    d.rounded_rectangle([20, 20, S - 20, S - 20], radius=230, fill=AZUL)
    w, arriba, abajo = 124, 300, 724
    # K
    trazo(d, (205, arriba), (205, abajo), w, BLANCO)
    trazo(d, (235, 535), (420, arriba), w, BLANCO)
    trazo(d, (275, 500), (430, abajo), w, BLANCO)
    # F
    trazo(d, (625, arriba), (625, abajo), w, CORAL)
    trazo(d, (625, arriba), (825, arriba), w, CORAL)
    trazo(d, (625, 515), (785, 515), w, CORAL)
    return im


def main():
    im = icono()
    dest = RAIZ / "app" / "icons"
    for n, z in (("32x32.png", 32), ("128x128.png", 128), ("icon.png", 512)):
        im.resize((z, z), Image.LANCZOS).save(dest / n)
    im.save(dest / "icon.ico", sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (256, 256)])
    im.resize((192, 192), Image.LANCZOS).save(RAIZ / "ui" / "public" / "icon.png")


if __name__ == "__main__":
    main()
