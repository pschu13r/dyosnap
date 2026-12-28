// Reads facts in the guest: windows, clipboard. Run with: osascript -l JavaScript probe.js <command>
//   windows            front to back: owner|title|layer|x y w h   (normal and overlay windows)
//   clip               one line per clipboard item type with its size; pixel size of a PNG; text
//   clip-png FILE      write the PNG on the clipboard to FILE (prints "none" without one)
//   clip-image FILE    put the picture of FILE on the clipboard
//   front              name of the app in front
ObjC.import('CoreGraphics')
ObjC.import('AppKit')
ObjC.bindFunction('CFMakeCollectable', ['id', ['void *']])

function windows() {
  const ref = $.CGWindowListCopyWindowInfo($.kCGWindowListOptionOnScreenOnly | $.kCGWindowListExcludeDesktopElements, 0)
  const list = ObjC.deepUnwrap($.CFMakeCollectable(ref))
  const skip = ['Window Server', 'Dock', 'Control Center', 'SystemUIServer', 'Spotlight', 'TextInputMenuAgent']
  return list.filter(w => skip.indexOf(w.kCGWindowOwnerName) < 0).map(w => {
    const b = w.kCGWindowBounds
    return [w.kCGWindowOwnerName, w.kCGWindowName || '', w.kCGWindowLayer, [b.X, b.Y, b.Width, b.Height].join(' ')].join('|')
  }).join('\n')
}
function clip() {
  const pb = $.NSPasteboard.generalPasteboard
  const types = ObjC.deepUnwrap(pb.types) || []
  if (!types.length) return 'empty'
  const out = types.filter(t => t.indexOf('public.') === 0 || t.indexOf('org.') === 0).map(t => {
    const d = pb.dataForType(t)
    return t + ' ' + (d.isNil() ? 0 : Number(d.length)) + ' bytes'
  })
  const png = pb.dataForType('public.png')
  if (!png.isNil()) {
    const rep = $.NSBitmapImageRep.imageRepWithData(png)
    out.push('png pixels ' + rep.pixelsWide + 'x' + rep.pixelsHigh)
  }
  const s = pb.stringForType('public.utf8-plain-text')
  if (!s.isNil()) out.push('text "' + s.js.slice(0, 120) + '"')
  return out.join('\n')
}
function run(argv) {
  if (argv[0] === 'windows') return windows()
  if (argv[0] === 'clip') return clip()
  if (argv[0] === 'clip-png') {
    const d = $.NSPasteboard.generalPasteboard.dataForType('public.png')
    if (d.isNil()) return 'none'
    d.writeToFileAtomically(argv[1], true)
    return 'written'
  }
  if (argv[0] === 'clip-image') {
    const pb = $.NSPasteboard.generalPasteboard
    const image = $.NSImage.alloc.initWithContentsOfFile(argv[1])
    if (image.isNil()) throw new Error('no picture in ' + argv[1])
    pb.clearContents
    pb.writeObjects($.NSArray.arrayWithObject(image))
    return 'written'
  }
  if (argv[0] === 'front') return $.NSWorkspace.sharedWorkspace.frontmostApplication.localizedName.js
  throw new Error('unknown command ' + argv[0])
}
