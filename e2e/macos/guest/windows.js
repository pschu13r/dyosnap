// Two titled windows for window capture: a magenta one, partly covered by a cyan one.
// Positions are points from the top left. Run with: osascript -l JavaScript windows.js
ObjC.import('AppKit')

const app = $.NSApplication.sharedApplication
app.setActivationPolicy($.NSApplicationActivationPolicyAccessory)
const H = $.NSScreen.mainScreen.frame.size.height
function open(title, x, y, w, h, r, g, b) {
  const win = $.NSWindow.alloc.initWithContentRectStyleMaskBackingDefer(
    $.NSMakeRect(x, H - y - h, w, h), $.NSWindowStyleMaskTitled, $.NSBackingStoreBuffered, false)
  win.setTitle(title)
  win.setBackgroundColor($.NSColor.colorWithSRGBRedGreenBlueAlpha(r / 255, g / 255, b / 255, 1))
  win.orderFrontRegardless
  return win
}
const under = open('DyoE2E below', 300, 250, 500, 350, 200, 30, 200)
const above = open('DyoE2E above', 620, 450, 400, 300, 20, 180, 200)
app.activateIgnoringOtherApps(true)
app.run
