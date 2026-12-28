// Polls the window list for DyoSnap's normal windows, to catch one that shows only briefly.
// Run with: osascript -l JavaScript watch.js FOLDER
// Creates FOLDER/watch.ready once it polls, stops when FOLDER/watch.stop exists (after a minute
// at the latest) and prints "<polls> <ms per poll> <width>x<height> ..." with every size seen.
ObjC.import('CoreGraphics')
ObjC.import('Foundation')
ObjC.bindFunction('CFMakeCollectable', ['id', ['void *']])

function run(argv) {
  const files = $.NSFileManager.defaultManager
  const stop = argv[0] + '/watch.stop'
  const seen = {}
  let polls = 0
  const start = Date.now()
  while (Date.now() - start < 60000 && !files.fileExistsAtPath(stop)) {
    const ref = $.CGWindowListCopyWindowInfo($.kCGWindowListOptionOnScreenOnly | $.kCGWindowListExcludeDesktopElements, 0)
    for (const w of ObjC.deepUnwrap($.CFMakeCollectable(ref))) {
      const b = w.kCGWindowBounds
      if (w.kCGWindowOwnerName === 'DyoSnap' && w.kCGWindowLayer === 0 && b.Height > 0) seen[b.Width + 'x' + b.Height] = 1
    }
    polls += 1
    if (polls === 1) files.createFileAtPathContentsAttributes(argv[0] + '/watch.ready', $(), $())
    delay(0.005)
  }
  return [polls, Math.round((Date.now() - start) / Math.max(1, polls))].concat(Object.keys(seen)).join(' ')
}
