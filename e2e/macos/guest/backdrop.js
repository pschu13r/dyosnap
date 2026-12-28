// A known full-screen picture behind DyoSnap, so that captures and videos can be judged:
// colour patches at fixed places, and a counter and a square that move while the file
// ../moving exists (for recordings and the frozen screen).
// Run with: osascript -l JavaScript backdrop.js   (runs until it is killed)
ObjC.import('AppKit')

const app = $.NSApplication.sharedApplication
app.setActivationPolicy($.NSApplicationActivationPolicyAccessory)
const screen = $.NSScreen.mainScreen.frame
const W = screen.size.width, H = screen.size.height
const win = $.NSWindow.alloc.initWithContentRectStyleMaskBackingDefer(
  screen, $.NSWindowStyleMaskBorderless, $.NSBackingStoreBuffered, false)
win.setTitle('DyoE2E backdrop')
function rgb(r, g, b) { return $.NSColor.colorWithSRGBRedGreenBlueAlpha(r / 255, g / 255, b / 255, 1) }
win.setBackgroundColor(rgb(232, 232, 228))
const view = win.contentView
// x, y are points from the top left, as in input.js and in screenshots / 2.
function box(x, y, w, h, color) {
  const b = $.NSBox.alloc.initWithFrame($.NSMakeRect(x, H - y - h, w, h))
  b.setBoxType($.NSBoxCustom); b.setBorderWidth(0); b.setFillColor(color); b.setTitle('')
  view.addSubview(b)
  return b
}
function label(x, y, w, h, text, size) {
  const l = $.NSTextField.labelWithString(text)
  l.setFont($.NSFont.boldSystemFontOfSize(size)); l.setTextColor(rgb(20, 20, 20))
  l.setFrame($.NSMakeRect(x, H - y - h, w, h))
  view.addSubview(l)
  return l
}
box(240, 240, 200, 120, rgb(220, 40, 40)); label(240, 368, 220, 30, 'red #DC2828', 20)
box(480, 240, 200, 120, rgb(30, 150, 60)); label(480, 368, 220, 30, 'green #1E963C', 20)
box(720, 240, 200, 120, rgb(40, 90, 210)); label(720, 368, 220, 30, 'blue #285AD2', 20)
box(240, 520, 600, 320, rgb(232, 217, 176))
label(240, 440, 760, 60, 'DyoSnap E2E backdrop 0123456789', 40)
label(1500, 100, 320, 40, 'top right marker', 28)
label(100, 1000, 320, 40, 'bottom left marker', 28)
const counter = label(1200, 440, 400, 80, 'tick 0', 56)
const mover = box(1100, 620, 80, 80, rgb(240, 160, 0))
// Below every normal window, so that a click on it never covers a window of the app under test.
win.level = -1
win.orderFrontRegardless
app.activateIgnoringOtherApps(true)

const flag = $.NSString.stringWithString('~/dyosnap-e2e/moving').stringByExpandingTildeInPath
let n = 0
while (true) {
  if ($.NSFileManager.defaultManager.fileExistsAtPath(flag)) {
    n += 1
    counter.setStringValue('tick ' + n)
    mover.setFrameOrigin($.NSMakePoint(1100 + (n % 20) * 25, H - 700))
  }
  // Handle events too: without this the window counts as not responding.
  const until = $.NSDate.dateWithTimeIntervalSinceNow(0.25)
  while (true) {
    const e = app.nextEventMatchingMaskUntilDateInModeDequeue($.NSEventMaskAny, until, $.NSDefaultRunLoopMode, true)
    if (e.isNil()) break
    app.sendEvent(e)
  }
}
