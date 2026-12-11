import sys
from PIL import Image, ImageDraw
out = sys.argv[1]
S = 64
PURPLE = (190, 40, 170, 255)
GREEN = (40, 190, 0, 255)
BLUE = (30, 110, 240, 255)
RED = (225, 50, 50, 255)
BLACK = (20, 20, 20, 255)
WHITE = (255, 255, 255, 255)

def base():
    im = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    return im, ImageDraw.Draw(im)

def controls(d):
    d.ellipse((2, 2, 22, 22), outline=PURPLE, width=5)
    d.ellipse((42, 42, 62, 62), outline=PURPLE, width=5)

def save(im, name):
    im.resize((16, 16), Image.LANCZOS).save(f"{out}/{name}")

# Draw a route choice: two routes and a plus sign.
im, d = base()
controls(d)
d.line([(12, 22), (14, 44), (42, 52)], fill=BLUE, width=6, joint="curve")
d.line([(22, 12), (46, 16), (52, 42)], fill=GREEN, width=6, joint="curve")
d.rectangle((30, 26, 36, 46), fill=BLACK)
d.rectangle((23, 33, 43, 39), fill=BLACK)
save(im, "routeChoiceDraw.png")

# Select a route choice line: a route with vertex squares and an arrow.
im, d = base()
controls(d)
d.line([(22, 12), (46, 16), (52, 42)], fill=GREEN, width=6, joint="curve")
d.rectangle((40, 10, 52, 22), fill=BLACK)
d.polygon([(8, 28), (8, 60), (16, 52), (22, 63), (28, 60), (22, 49), (33, 49)], fill=BLACK, outline=WHITE)
save(im, "routeChoiceSelect.png")

# Show the route choices: three routes, green, red and blue.
im, d = base()
controls(d)
d.line([(12, 22), (14, 44), (42, 52)], fill=BLUE, width=6, joint="curve")
d.line([(22, 12), (46, 16), (52, 42)], fill=GREEN, width=6, joint="curve")
d.line([(19, 19), (45, 45)], fill=RED, width=6)
save(im, "routeChoiceShow.png")
