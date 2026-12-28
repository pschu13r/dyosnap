"""Picture checks with Pillow. A rect is (left, top, right, bottom)."""
import io

from PIL import Image, ImageChops, ImageStat


def load(source):
    """RGB picture from a path or from bytes, None if it is no picture."""
    try:
        img = Image.open(io.BytesIO(source) if isinstance(source, bytes) else source)
        img.load()
    except Exception:
        return None
    return img.convert("RGB")


def _cut(img, rect):
    return img.crop(tuple(int(v) for v in rect)) if rect else img


def _max_band(img):
    r, g, b = img.split()
    return ImageChops.lighter(ImageChops.lighter(r, g), b)


def mask(img, color, tol=6):
    diff = _max_band(ImageChops.difference(img, Image.new("RGB", img.size, color)))
    return diff.point(lambda v: 255 if v <= tol else 0)


def count(img, color, rect=None, tol=6):
    return mask(_cut(img, rect), color, tol).histogram()[255]


def share(img, color, rect=None, tol=6):
    part = _cut(img, rect)
    return count(part, color, None, tol) / max(1, part.width * part.height)


def bbox(img, color, rect=None, tol=6):
    """Bounding box of a colour, in the coordinates of img."""
    box = mask(_cut(img, rect), color, tol).getbbox()
    if not box:
        return None
    dx, dy = (rect[0], rect[1]) if rect else (0, 0)
    return (int(box[0] + dx), int(box[1] + dy), int(box[2] + dx), int(box[3] + dy))


def red_mask(img):
    """Pixels in (about) the editor's default annotation red."""
    r, g, b = img.split()
    hi = r.point(lambda v: 255 if v > 190 else 0)
    lo_g = g.point(lambda v: 255 if v < 100 else 0)
    lo_b = b.point(lambda v: 255 if v < 100 else 0)
    return ImageChops.darker(ImageChops.darker(hi, lo_g), lo_b)


def red(img, rect=None):
    return red_mask(_cut(img, rect)).histogram()[255]


def red_bbox(img, rect=None):
    box = red_mask(_cut(img, rect)).getbbox()
    if not box:
        return None
    dx, dy = (rect[0], rect[1]) if rect else (0, 0)
    return (int(box[0] + dx), int(box[1] + dy), int(box[2] + dx), int(box[3] + dy))


def differing(a, b, rect=None, tol=16):
    """Number of pixels that differ by more than tol; None if the sizes differ."""
    a, b = _cut(a, rect), _cut(b, rect)
    if a.size != b.size:
        return None
    return _max_band(ImageChops.difference(a, b)).point(lambda v: 255 if v > tol else 0).histogram()[255]


def kept(a, b, color, tol_a, tol_b):
    """Share of a's pixels of a colour that still have (about) that colour in b."""
    was = mask(a, color, tol_a)
    both = ImageChops.darker(was, mask(b, color, tol_b))
    return both.histogram()[255] / max(1, was.histogram()[255])


def changed_box(a, b):
    """Bounding box of everything that differs between two pictures of one size."""
    return ImageChops.difference(a, b).getbbox()


def brightness(img, rect=None):
    return ImageStat.Stat(_cut(img, rect).convert("L")).mean[0]


def contrast(img, rect=None):
    """Spread between darkest and brightest pixel: low for a greyed out icon."""
    lo, hi = _cut(img, rect).convert("L").getextrema()
    return hi - lo


def pixel(img, x, y):
    return img.getpixel((int(x), int(y)))


def hexa(c):
    return "#%02x%02x%02x" % tuple(c[:3])
