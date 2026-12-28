"""Picture checks without extra Python packages: ffmpeg decodes, the rest is done here.
A rect is (left, top, right, bottom)."""
import hashlib
import subprocess


class Image:
    def __init__(self, width, height, data):
        self.width = width
        self.height = height
        self.data = data  # RGB, 3 bytes per pixel

    @property
    def size(self):
        return (self.width, self.height)

    def _rect(self, rect):
        if not rect:
            return (0, 0, self.width, self.height)
        x0, y0, x1, y1 = (int(v) for v in rect)
        x0, y0 = max(0, x0), max(0, y0)
        return (x0, y0, max(x0, min(self.width, x1)), max(y0, min(self.height, y1)))

    def rows(self, rect=None):
        x0, y0, x1, y1 = self._rect(rect)
        for y in range(y0, y1):
            start = (y * self.width + x0) * 3
            yield y, self.data[start:start + (x1 - x0) * 3]

    def pixel(self, x, y):
        i = (int(y) * self.width + int(x)) * 3
        return tuple(self.data[i:i + 3])

    def crop(self, rect):
        x0, y0, x1, y1 = self._rect(rect)
        return Image(x1 - x0, y1 - y0, b"".join(row for _, row in self.rows(rect)))

    def hash(self, rect=None):
        h = hashlib.sha1()
        for _, row in self.rows(rect):
            h.update(row)
        return h.hexdigest()[:10]


def load(source, half=False):
    """RGB picture from a path or from bytes, None if it is no picture. `half` shrinks a
    Retina screenshot to points."""
    data = source if isinstance(source, bytes) else None
    args = ["ffmpeg", "-v", "error", "-i", "pipe:0" if data is not None else str(source)]
    if half:
        args += ["-vf", "scale=iw/2:ih/2:flags=neighbor"]
    args += ["-frames:v", "1", "-pix_fmt", "rgb24", "-f", "image2pipe", "-vcodec", "ppm", "pipe:1"]
    p = subprocess.run(args, input=data, capture_output=True, timeout=60)
    if p.returncode or not p.stdout.startswith(b"P6"):
        return None
    _, width, height, _, body = p.stdout.split(maxsplit=4)
    width, height = int(width), int(height)
    return Image(width, height, p.stdout[-width * height * 3:])


def near(a, b, tol):
    return all(abs(a[i] - b[i]) <= tol for i in range(3))


def find(img, test, rect=None):
    """(number of pixels that pass `test(r, g, b)`, their bounding box in img or None)."""
    x0, y0, x1, y1 = img._rect(rect)
    n, box = 0, None
    cache = {}
    for y, row in img.rows(rect):
        first = last = None
        it = iter(row)
        for i, rgb in enumerate(zip(it, it, it)):
            good = cache.get(rgb)
            if good is None:
                good = cache[rgb] = bool(test(*rgb))
            if good:
                n += 1
                last = i
                if first is None:
                    first = i
        if first is not None:
            if box is None:
                box = [x0 + first, y, x0 + last + 1, y + 1]
            else:
                box = [min(box[0], x0 + first), box[1], max(box[2], x0 + last + 1), y + 1]
    return n, tuple(box) if box else None


def _like(colour, tol):
    return lambda r, g, b: near((r, g, b), colour, tol)


def count(img, colour, rect=None, tol=6):
    return find(img, _like(colour, tol), rect)[0]


def share(img, colour, rect=None, tol=6):
    x0, y0, x1, y1 = img._rect(rect)
    return count(img, colour, rect, tol) / max(1, (x1 - x0) * (y1 - y0))


def bbox(img, colour, rect=None, tol=6):
    return find(img, _like(colour, tol), rect)[1]


def is_red(r, g, b):
    """(About) the editor's default annotation red and the record frame."""
    return r > 190 and g < 100 and b < 100


def red(img, rect=None):
    return find(img, is_red, rect)[0]


def red_bbox(img, rect=None):
    return find(img, is_red, rect)[1]


def differing(a, b, rect=None, tol=12):
    """Number of pixels that differ by more than `tol`; every pixel if the sizes differ."""
    if a.size != b.size:
        return a.width * a.height
    n = 0
    for (_, ra), (_, rb) in zip(a.rows(rect), b.rows(rect)):
        if ra == rb:
            continue
        for i in range(0, len(ra), 3):
            if (abs(ra[i] - rb[i]) > tol or abs(ra[i + 1] - rb[i + 1]) > tol
                    or abs(ra[i + 2] - rb[i + 2]) > tol):
                n += 1
    return n


def brightness(img, rect=None):
    total = n = 0
    for _, row in img.rows(rect):
        total += sum(row)
        n += len(row)
    return total / max(1, n)


def hexa(colour):
    return "#%02X%02X%02X" % tuple(colour[:3])
