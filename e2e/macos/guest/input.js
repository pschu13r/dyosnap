// Sends mouse and keyboard input inside a macOS test VM (CGEvent). Never run it on your own Mac.
// Run in the guest: osascript -l JavaScript input.js <command> ... (commands can be chained)
// Coordinates are points = screenshot pixels / 2 on a Retina screen.
//   size                      print the screen size in points
//   move X Y | click X Y | dclick X Y | rclick X Y
//   drag X1 Y1 X2 Y2
//   press X Y | to X Y | release X Y     a drag in steps, for screenshots in between
//   scroll DY DX              pixels, negative DY scrolls down
//   key COMBO                 for example cmd+4, alt+cmd+6, escape, return
//   keydown MOD | keyup MOD   hold shift, cmd, alt or ctrl over the following commands
//   type TEXT                 one argument, layout independent
//   wait SECONDS
ObjC.import('CoreGraphics')
ObjC.import('AppKit')
ObjC.bindFunction('CGEventCreateScrollWheelEvent2', ['id', ['id', 'int', 'unsigned int', 'int', 'int', 'int']])

const TAP = $.kCGHIDEventTap
// Without a real event source, pressure and a second move, DyoSnap's selection overlay
// gets no clicks and drags.
const SRC = $.CGEventSourceCreate($.kCGEventSourceStateHIDSystemState)
const KEYS = {a:0,s:1,d:2,f:3,h:4,g:5,z:6,x:7,c:8,v:9,b:11,q:12,w:13,e:14,r:15,y:16,t:17,
  '1':18,'2':19,'3':20,'4':21,'6':22,'5':23,'=':24,'9':25,'7':26,'-':27,'8':28,'0':29,
  ']':30,o:31,u:32,'[':33,i:34,p:35,return:36,l:37,j:38,k:40,';':41,'\\':42,',':43,'/':44,n:45,m:46,'.':47,
  tab:48,space:49,delete:51,fwddelete:117,escape:53,left:123,right:124,down:125,up:126,f6:97}
const MODS = {cmd:[55, $.kCGEventFlagMaskCommand], shift:[56, $.kCGEventFlagMaskShift],
  alt:[58, $.kCGEventFlagMaskAlternate], ctrl:[59, $.kCGEventFlagMaskControl]}
let held = 0 // modifier flags of keydown

function mouse(type, x, y, button, clicks) {
  const e = $.CGEventCreateMouseEvent(SRC, type, {x: x, y: y}, button || 0)
  $.CGEventSetIntegerValueField(e, $.kCGMouseEventClickState, clicks || 1)
  if (type !== $.kCGEventMouseMoved) {
    const up = type === $.kCGEventLeftMouseUp || type === $.kCGEventRightMouseUp
    $.CGEventSetDoubleValueField(e, $.kCGMouseEventPressure, up ? 0 : 1)
  }
  if (held) $.CGEventSetFlags(e, held)
  $.CGEventPost(TAP, e)
  delay(0.08)
}
function move(x, y) {
  mouse($.kCGEventMouseMoved, x - 1, y - 1)
  delay(0.4)
  mouse($.kCGEventMouseMoved, x, y)
}
function click(x, y, clicks) {
  move(x, y)
  delay(0.2)
  for (let i = 1; i <= (clicks || 1); i++) {
    mouse($.kCGEventLeftMouseDown, x, y, 0, i)
    mouse($.kCGEventLeftMouseUp, x, y, 0, i)
  }
}
function rclick(x, y) {
  move(x, y)
  mouse($.kCGEventRightMouseDown, x, y, 1)
  mouse($.kCGEventRightMouseUp, x, y, 1)
}
let from = null // where the button went down, for `to`
function press(x, y) {
  move(x, y)
  mouse($.kCGEventLeftMouseDown, x, y)
  from = [x, y]
  // The VM renders in software and DyoSnap's full screen overlay needs about a second per
  // frame: a shorter press is taken for a click.
  delay(1.2)
}
function to(x, y) {
  const a = from || [x, y]
  for (let i = 1; i <= 10; i++) mouse($.kCGEventLeftMouseDragged, a[0] + (x - a[0]) * i / 10, a[1] + (y - a[1]) * i / 10)
  from = [x, y]
  // The app takes the end point from its last drag frame.
  delay(0.6)
  mouse($.kCGEventLeftMouseDragged, x, y)
  delay(0.6)
}
function release(x, y) {
  mouse($.kCGEventLeftMouseUp, x, y)
  from = null
}
function post(code, down, flags) {
  const e = $.CGEventCreateKeyboardEvent($(), code, down)
  $.CGEventSetFlags(e, flags)
  $.CGEventPost(TAP, e)
  delay(0.05)
}
function mod(name, down) {
  if (!MODS[name]) throw new Error('unknown modifier ' + name)
  const bit = Number(MODS[name][1])
  held = down ? held | bit : held & ~bit
  post(MODS[name][0], down, held)
}
function key(combo) {
  const parts = combo.toLowerCase().split('+')
  const name = parts.pop()
  if (!(name in KEYS)) throw new Error('unknown key ' + name)
  parts.forEach(m => mod(m, true))
  post(KEYS[name], true, held)
  delay(0.05)
  post(KEYS[name], false, held)
  parts.slice().reverse().forEach(m => mod(m, false))
  delay(0.2)
}
function type(text) {
  for (const ch of text) {
    for (const down of [true, false]) {
      const e = $.CGEventCreateKeyboardEvent($(), 0, down)
      const buf = Ref('unsigned short')
      buf[0] = ch.charCodeAt(0)
      $.CGEventKeyboardSetUnicodeString(e, 1, buf)
      $.CGEventSetFlags(e, 0)
      $.CGEventPost(TAP, e)
      delay(0.04)
    }
  }
  delay(0.2)
}
function scroll(dy, dx) {
  const e = $.CGEventCreateScrollWheelEvent2($(), $.kCGScrollEventUnitPixel, 2, dy, dx, 0)
  if (held) $.CGEventSetFlags(e, held)
  $.CGEventPost(TAP, e)
  delay(0.1)
}

function run(argv) {
  const a = argv.slice()
  const num = () => { const v = Number(a.shift()); if (isNaN(v)) throw new Error('number expected'); return v }
  while (a.length) {
    const c = a.shift()
    if (c === 'size') { const f = $.NSScreen.mainScreen.frame; return f.size.width + ' ' + f.size.height }
    else if (c === 'move') move(num(), num())
    else if (c === 'click') click(num(), num())
    else if (c === 'dclick') click(num(), num(), 2)
    else if (c === 'rclick') rclick(num(), num())
    else if (c === 'drag') { const x = num(), y = num(), x2 = num(), y2 = num(); press(x, y); to(x2, y2); release(x2, y2) }
    else if (c === 'press') press(num(), num())
    else if (c === 'to') to(num(), num())
    else if (c === 'release') release(num(), num())
    else if (c === 'scroll') scroll(num(), num())
    else if (c === 'key') key(a.shift())
    else if (c === 'keydown') mod(a.shift(), true)
    else if (c === 'keyup') mod(a.shift(), false)
    else if (c === 'type') type(a.shift())
    else if (c === 'wait') delay(num())
    else throw new Error('unknown command ' + c)
  }
  return 'ok'
}
