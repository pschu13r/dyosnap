// Draws a large test picture with a headline (about 100 px high), small text, a paragraph and
// a simple face, for the blur cases. Run with: osascript -l JavaScript picture.js FILE
ObjC.import('AppKit')

function run(argv) {
  const W = 2600, H = 1600
  const rep = $.NSBitmapImageRep.alloc.initWithBitmapDataPlanesPixelsWidePixelsHighBitsPerSampleSamplesPerPixelHasAlphaIsPlanarColorSpaceNameBytesPerRowBitsPerPixel(
    $(), W, H, 8, 4, true, false, $.NSDeviceRGBColorSpace, 0, 0)
  $.NSGraphicsContext.saveGraphicsState
  $.NSGraphicsContext.setCurrentContext($.NSGraphicsContext.graphicsContextWithBitmapImageRep(rep))
  const rgb = (r, g, b) => $.NSColor.colorWithDeviceRedGreenBlueAlpha(r / 255, g / 255, b / 255, 1)
  const fill = (x, y, w, h, color) => { color.set; $.NSRectFill($.NSMakeRect(x, H - y - h, w, h)) }
  const oval = (x, y, w, h, color) => { color.set; $.NSBezierPath.bezierPathWithOvalInRect($.NSMakeRect(x, H - y - h, w, h)).fill }
  const text = (s, x, y, size) => {
    // The AppKit constants for the attribute names are not bridged: their values.
    const attrs = $.NSMutableDictionary.dictionary
    attrs.setObjectForKey($.NSFont.boldSystemFontOfSize(size), 'NSFont')
    attrs.setObjectForKey(rgb(20, 20, 20), 'NSColor')
    $(s).drawAtPointWithAttributes($.NSMakePoint(x, H - y - size * 1.25), attrs)
  }
  fill(0, 0, W, H, rgb(232, 217, 176))
  text('Quarterly Harbor Report 2047', 200, 120, 110)
  text('falcon', 200, 380, 24)
  const words = ['amber', 'copper', 'lantern', 'meadow', 'orchid', 'pepper', 'quartz', 'river', 'saddle', 'timber']
  for (let i = 0; i < 8; i++) {
    let line = ''
    for (let j = 0; j < 9; j++) line += words[(i * 3 + j * 7) % words.length] + ' '
    text(line, 200, 560 + i * 50, 30)
  }
  oval(1900, 300, 400, 500, rgb(224, 172, 130))
  oval(1980, 450, 70, 40, rgb(40, 30, 30))
  oval(2150, 450, 70, 40, rgb(40, 30, 30))
  fill(2085, 500, 30, 110, rgb(180, 120, 90))
  oval(2010, 660, 180, 50, rgb(150, 40, 50))
  $.NSGraphicsContext.restoreGraphicsState
  const png = rep.representationUsingTypeProperties($.NSBitmapImageFileTypePNG, $.NSDictionary.dictionary)
  png.writeToFileAtomically(argv[0], true)
  return 'written'
}
