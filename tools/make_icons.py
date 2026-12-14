#!/usr/bin/env python3
"""Draws the plugin's icons (SolidCraft's icon SVG subset and palette roles) into icons/.
usage: make_icons.py [out dir]

- cabinet-door.svg: the ribbon button, a raised-panel cabinet door standing up.
- fluting-*.svg, scribe-*.svg: the Fluting and Scribe lines choices' pictures, a door's front.
- style-*.svg: the Door style choices' pictures, a door's front with its panel's frame and raised
  field, shaped as src/shape.rs shapes them.
"""
import math, os, sys

# Palette roles (crates/color/inputs/palette.toml, the `source` values).
INK, P1, P2, P3 = "#34465b", "#e2e8ef", "#b8c3cf", "#8e9faf"
A1, A2, A3 = "#b9ddf8", "#328bd3", "#236ead"
O1, O2 = "#f1d2af", "#c06f00"
SW = 2.55
C30, S30 = math.cos(math.radians(30)), 0.5


def f(x):
    s = f"{x:.2f}".rstrip("0").rstrip(".")
    return "0" if s in ("-0", "") else s


def path(pts, close=True):
    return "M" + "L".join(f"{f(x)} {f(y)}" for x, y in pts) + ("Z" if close else "")


class Icon:
    def __init__(self, title):
        self.title, self.parts = title, []

    def fill(self, pts, color):
        self.parts.append(f'<path d="{path(pts)}" fill="{color}"/>')

    def line(self, pts, color=INK, w=SW, close=False):
        self.parts.append(f'<path d="{path(pts, close)}" fill="none" stroke="{color}" stroke-width="{f(w)}" stroke-linejoin="round" stroke-linecap="round"/>')

    def circle(self, cx, cy, r, fill, stroke=INK, w=1.8):
        self.parts.append(f'<circle cx="{f(cx)}" cy="{f(cy)}" r="{f(r)}" fill="{fill}" stroke="{stroke}" stroke-width="{f(w)}"/>')

    def svg(self):
        body = "\n  ".join(self.parts)
        return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">\n  <title>{self.title}</title>\n  {body}\n</svg>\n'


# ---- the ribbon icon: a door standing up, seen from the front left ----

class Upright:
    """A door standing up: u across its face (0..1), h up it (0..1), d through it (1: the face)."""

    def __init__(self, w=38.0, h=46.0, t=6.0):
        self.w, self.h, self.t = w, h, t
        xs = [-C30 * t, C30 * w]
        ys = [-h, S30 * w + S30 * t]
        self.ox = 32 - (xs[0] + xs[1]) / 2
        self.oy = 32 - (ys[0] + ys[1]) / 2

    def p(self, u, h, d=1.0):
        return (self.ox + C30 * self.w * u - C30 * self.t * d, self.oy + S30 * self.w * u - self.h * h + S30 * self.t * d)

    def rect(self, u0, u1, h0, h1):
        return [self.p(u0, h0), self.p(u1, h0), self.p(u1, h1), self.p(u0, h1)]


def door_icon():
    ic, g = Icon("Cabinet Door"), Upright()
    # The door's top and its right end, then its face.
    ic.fill([g.p(0, 1, 0), g.p(1, 1, 0), g.p(1, 1, 1), g.p(0, 1, 1)], P2)
    ic.fill([g.p(1, 0, 0), g.p(1, 1, 0), g.p(1, 1, 1), g.p(1, 0, 1)], P3)
    ic.fill(g.rect(0, 1, 0, 1), P1)
    # The raised panel: a bevel ring cut round the field, lit from the top left.
    su, sh = 0.17, 0.13  # the frame: stiles and rails
    bu, bh = 0.13, 0.1  # the bevel's width
    o = (su, 1 - su, sh, 1 - sh)
    i = (su + bu, 1 - su - bu, sh + bh, 1 - sh - bh)
    P = lambda u, h: g.p(u, h)
    ic.fill([P(o[0], o[3]), P(o[1], o[3]), P(i[1], i[3]), P(i[0], i[3])], A1)  # top
    ic.fill([P(o[0], o[2]), P(o[0], o[3]), P(i[0], i[3]), P(i[0], i[2])], A2)  # left
    ic.fill([P(o[1], o[2]), P(o[1], o[3]), P(i[1], i[3]), P(i[1], i[2])], A3)  # right
    ic.fill([P(o[0], o[2]), P(o[1], o[2]), P(i[1], i[2]), P(i[0], i[2])], A3)  # bottom
    ic.fill(g.rect(i[0], i[1], i[2], i[3]), P1)
    for a, b in [((o[0], o[2]), (i[0], i[2])), ((o[1], o[2]), (i[1], i[2])), ((o[1], o[3]), (i[1], i[3])), ((o[0], o[3]), (i[0], i[3]))]:
        ic.line([P(*a), P(*b)], INK, 1.4)
    ic.line(g.rect(*i), INK, 1.8, close=True)
    ic.line(g.rect(*o), INK, 2.2, close=True)
    # A knob on the stile away from the hinges.
    kx, ky = g.p(0.9, 0.5)
    ic.circle(kx, ky, 2.4, O2, INK, 1.6)
    # The outline: face, top, end.
    ic.line([g.p(0, 0), g.p(1, 0), g.p(1, 0, 0), g.p(1, 1, 0), g.p(0, 1, 0), g.p(0, 1), g.p(0, 0)], close=True)
    ic.line([g.p(0, 1), g.p(1, 1), g.p(1, 0)])
    ic.line([g.p(1, 1), g.p(1, 1, 0)])
    return ic


# ---- the choices' pictures: a door's front, flat on ----

X0, X1, Y0, Y1 = 17.0, 47.0, 5.0, 59.0  # the door
FR = 6.0  # the frame
PX0, PX1, PY0, PY1 = X0 + FR, X1 - FR, Y0 + FR, Y1 - FR  # the panel


def front(title, panel=P2):
    ic = Icon(title)
    ic.fill([(X0, Y0), (X1, Y0), (X1, Y1), (X0, Y1)], P1)
    ic.fill([(PX0, PY0), (PX1, PY0), (PX1, PY1), (PX0, PY1)], panel)
    return ic


def finish(ic):
    ic.line([(PX0, PY0), (PX1, PY0), (PX1, PY1), (PX0, PY1)], INK, 1.8, close=True)
    ic.line([(X0, Y0), (X1, Y0), (X1, Y1), (X0, Y1)], INK, SW, close=True)
    return ic


def groove(ic, a, b):
    """A flute: a blue groove with a dark bottom line."""
    ic.line([a, b], A2, 3.2)
    ic.line([a, b], A3, 1.2)


def fluting(kind):
    ic = front(f"Fluting: {kind}")
    m = 2.5  # the flutes stop short of the frame
    if kind in ("Vertical", "Crossing"):
        for x in (27.0, 32.0, 37.0):
            groove(ic, (x, PY0 + m), (x, PY1 - m))
    if kind in ("Horizontal", "Crossing"):
        for y in (21.0, 28.0, 36.0, 43.0):
            groove(ic, (PX0 + m, y), (PX1 - m, y))
    return finish(ic)


def scribe(kind):
    ic = front(f"Scribe lines: {kind}")
    for x in (PX0, PX1):
        if kind == "Full":
            groove(ic, (x, Y0 - 1.5), (x, Y1 + 1.5))
        elif kind == "Segmented":
            groove(ic, (x, Y0 - 1.5), (x, PY0))
            groove(ic, (x, PY1), (x, Y1 + 1.5))
    finish(ic)
    if kind != "None":  # the grooves cross the door's ends: draw them over its outline
        for x in (PX0, PX1):
            for a, b in ((Y0 - 1.5, Y0 + 1.5), (Y1 - 1.5, Y1 + 1.5)):
                groove(ic, (x, a), (x, b))
    return ic


def arc_pts(c, r, a0, a1, n=24):
    return [(c[0] + r * math.cos(a0 + (a1 - a0) * i / n), c[1] + r * math.sin(a0 + (a1 - a0) * i / n)) for i in range(n + 1)]


def top_pts(top, b, d):
    """The panel's top, moved d in, from the right side to the left (y up), as src/shape.rs."""
    x0, y0, x1, y1 = b
    xr, xl, cx = x1 - d, x0 + d, (x0 + x1) / 2
    if top[0] == "flat":
        return [(xr, y1 - d), (xl, y1 - d)]
    if top[0] == "arch":
        rise, sh = top[1], top[2]
        chord = (x1 - x0) - 2 * sh
        big = (chord * chord / 4 + rise * rise) / (2 * rise)
        oy, r = y1 - big, big - d
        ledge = y1 - rise - d
        dy = ledge - oy
        if sh > 0 and r > abs(dy) and cx + math.sqrt(r * r - dy * dy) < xr:
            xa = cx + math.sqrt(r * r - dy * dy)
            a0 = math.atan2(dy, xa - cx)
            return [(xr, ledge)] + arc_pts((cx, oy), r, a0, math.pi - a0) + [(xl, ledge)]
        y = oy + math.sqrt(r * r - (xr - cx) ** 2)
        a0 = math.atan2(y - oy, xr - cx)
        return arc_pts((cx, oy), r, a0, math.pi - a0)
    rad = top[1]  # a notch round each corner
    s_ = math.sqrt((rad + d) ** 2 - d * d)
    a0, a1 = math.atan2(-s_, -d), math.atan2(-d, -s_)
    right = arc_pts((x1, y1), rad + d, a0, a1 - math.tau if a1 > a0 else a1)  # clockwise round the corner
    left = arc_pts((x0, y1), rad + d, math.atan2(-d, s_), math.atan2(-s_, d))
    return right + left


def outline_pts(style, b, d):
    x0, y0, x1, y1 = b
    if style == "Oval":
        cx, cy, a, e = (x0 + x1) / 2, (y0 + y1) / 2, (x1 - x0) / 2 - d, (y1 - y0) / 2 - d
        return [(cx + a * math.cos(t * math.tau / 72), cy + e * math.sin(t * math.tau / 72)) for t in range(72)]
    rise, sh, rad = 5.0, 3.0, 5.0
    tops = {"Shaker": (("flat",), ("flat",)), "Cathedral": (("arch", rise, sh), ("flat",)),
            "Double Cathedral": (("arch", rise, sh), ("arch", rise, sh)), "Arched": (("arch", rise, 0), ("flat",)),
            "Double Arched": (("arch", rise, 0), ("arch", rise, 0)), "Corner Radius": (("notch", rad), ("notch", rad))}
    top, bottom = tops[style]
    yc = (y0 + y1) / 2
    down = [(x, 2 * yc - y) for x, y in reversed(top_pts(bottom, b, d))]
    return down + top_pts(top, b, d)


def style(name):
    ic = Icon(f"Door style: {name}")
    ic.fill([(X0, Y0), (X1, Y0), (X1, Y1), (X0, Y1)], P1)
    flip = lambda pts: [(x, Y0 + Y1 - y) for x, y in pts]  # y up to the icon's y down
    b = (PX0 - 1, PY0, PX1 + 1, PY1)
    frame, field = flip(outline_pts(name, b, 0)), flip(outline_pts(name, b, 4.0))
    ic.fill(frame, P3)
    ic.fill(field, P2)
    ic.line(field, INK, 1.4, close=True)
    ic.line(frame, INK, 1.8, close=True)
    ic.line([(X0, Y0), (X1, Y0), (X1, Y1), (X0, Y1)], INK, SW, close=True)
    return ic


STYLES = ["Shaker", "Cathedral", "Double Cathedral", "Oval", "Arched", "Double Arched", "Corner Radius"]

ICONS = {"cabinet-door": door_icon()}
for k in STYLES:
    ICONS[f"style-{k.lower().replace(' ', '-')}"] = style(k)
for k in ("None", "Vertical", "Horizontal", "Crossing"):
    ICONS[f"fluting-{k.lower()}"] = fluting(k)
for k in ("None", "Full", "Segmented"):
    ICONS[f"scribe-{k.lower()}"] = scribe(k)

if __name__ == "__main__":
    out = sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(__file__), "..", "icons")
    os.makedirs(out, exist_ok=True)
    for name, ic in ICONS.items():
        with open(os.path.join(out, f"{name}.svg"), "w") as fh:
            fh.write(ic.svg())
    print(f"{len(ICONS)} icons in {os.path.normpath(out)}")
