#!/usr/bin/env python3
"""The test picture: a maximized window with known colours and text.

Four flat quadrants (BLUE top left, GREEN top right, SAND bottom left, GREY bottom right)
with two text lines near the top of each half.
  --moving   a yellow square and a frame counter run across the middle
  --swap     blue and green change places (to see that a second capture is new)
  --menu     a button at the top right that opens a menu
"""
import sys

import gi

gi.require_version("Gtk", "4.0")
gi.require_version("Gdk", "4.0")
gi.require_version("Graphene", "1.0")
from gi.repository import Gdk, GLib, Graphene, Gtk, Pango  # noqa: E402

MOVING = "--moving" in sys.argv
COLOURS = [(0x3A, 0x7B, 0xD5), (0x2E, 0x8B, 0x57), (0xE8, 0xD9, 0xB0), (0x6E, 0x6E, 0x6E)]
if "--swap" in sys.argv:
    COLOURS[0], COLOURS[1] = COLOURS[1], COLOURS[0]
LINES = ["DyoSnap E2E test picture", "The quick brown fox jumps over the lazy dog 0123456789"]
frame = 0


def rgba(r, g, b):
    c = Gdk.RGBA()
    c.red, c.green, c.blue, c.alpha = r / 255, g / 255, b / 255, 1.0
    return c


class Picture(Gtk.Widget):
    """Drawn with GtkSnapshot, so that no cairo bindings are needed."""

    def do_snapshot(self, snap):
        w, h = self.get_width(), self.get_height()

        def box(colour, x, y, bw, bh):
            snap.append_color(rgba(*colour), Graphene.Rect().init(x, y, bw, bh))

        def text(words, size, x, y):
            layout = self.create_pango_layout(words)
            font = Pango.FontDescription("Sans")
            font.set_absolute_size(size * Pango.SCALE)
            layout.set_font_description(font)
            snap.save()
            snap.translate(Graphene.Point().init(x, y))
            snap.append_layout(layout, rgba(0, 0, 0))
            snap.restore()

        for i, colour in enumerate(COLOURS):
            box(colour, (i % 2) * w / 2, (i // 2) * h / 2, w / 2, h / 2)
        for row, y in enumerate((h * 0.04, h * 0.56)):
            for i, line in enumerate(LINES):
                text(line, 34 if i == 0 else 20, 60 + row * w / 2, y + i * 40)
        if MOVING:
            box((255, 255, 0), (frame * 8) % max(1, w - 120), h / 2 - 60, 120, 120)
            text("%05d" % frame, 48, w / 2 - 80, h / 2 + 80)


def activate(app):
    win = Gtk.ApplicationWindow(application=app, title="E2E scene")
    area = Picture()
    area.set_hexpand(True)
    area.set_vexpand(True)
    if "--menu" in sys.argv:
        over = Gtk.Overlay()
        over.set_child(area)
        box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=6)
        for i in range(8):
            box.append(Gtk.Button(label="Menu entry number %d" % (i + 1)))
        pop = Gtk.Popover()
        pop.set_child(box)
        pop.set_autohide(False)
        button = Gtk.MenuButton(label="Menu", popover=pop)
        button.set_halign(Gtk.Align.END)
        button.set_valign(Gtk.Align.START)
        button.set_margin_end(300)
        button.set_margin_top(20)
        button.set_size_request(100, 40)
        over.add_overlay(button)
        win.set_child(over)
        GLib.timeout_add(700, lambda: pop.popup())
    else:
        win.set_child(area)
    win.set_default_size(1600, 900)
    win.maximize()
    win.present()

    def tick():
        global frame
        frame += 1
        area.queue_draw()
        return True

    if MOVING:
        GLib.timeout_add(100, tick)


app = Gtk.Application(application_id="e2e.scene")
app.connect("activate", activate)
app.run([])
