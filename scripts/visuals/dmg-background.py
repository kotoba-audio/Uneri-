"""Finit le fond du DMG : nom, lueur du voyant, plaques assombries.

Usage (macOS, Pillow) : SCENES=dmg bash scripts/studio-render.sh
                        python3 scripts/visuals/dmg-background.py app/ui/studio/dmg.webp
"""
import sys
from PIL import Image, ImageChops, ImageDraw, ImageFilter, ImageFont

im = Image.open(sys.argv[1]).convert("RGB")

# Plaques en teinte moyenne : macOS écrit les noms en noir ou en blanc selon le mode.
shade = Image.new("RGB", im.size, "white")
d = ImageDraw.Draw(shade)
for x in (330, 990):
    d.rounded_rectangle((x - 156, 586, x + 156, 654), 6, fill=(172, 150, 120))
im = ImageChops.multiply(im, shade)

# Lueur du voyant.
glow = Image.new("RGB", im.size)
ImageDraw.Draw(glow).ellipse((1060, 94, 1180, 214), fill=(230, 60, 20))
im = ImageChops.screen(im, glow.filter(ImageFilter.GaussianBlur(32)))

# Nom gravé : encre sombre et filet clair dessous.
font = ImageFont.truetype("/System/Library/Fonts/Supplemental/Georgia Bold Italic.ttf", 76)
d = ImageDraw.Draw(im)
for dy, c in ((2, (255, 255, 255)), (0, (28, 26, 22))):
    d.text((150, 152 + dy), "OpenRagnarock", font=font, fill=c, anchor="lm")
im.save("assets/dmg-background@2x.jpg", quality=92)
