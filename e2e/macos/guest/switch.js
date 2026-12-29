// Waits until DyoSnap is the front app, then switches to TextEdit at once, as a quick person
// would. Run with: osascript -l JavaScript switch.js
ObjC.import('AppKit')

function front() {
  // Without a turn of the run loop NSWorkspace keeps its first answer.
  $.NSRunLoop.currentRunLoop.runUntilDate($.NSDate.dateWithTimeIntervalSinceNow(0.005))
  return $.NSWorkspace.sharedWorkspace.frontmostApplication.localizedName.js
}

function run() {
  const end = Date.now() + 40000
  while (front() !== 'DyoSnap') {
    if (Date.now() > end) return 'DyoSnap never in front'
  }
  const open = $.NSTask.alloc.init
  open.launchPath = '/usr/bin/open'
  open.arguments = ['-a', 'TextEdit']
  open.launch
  return 'switched'
}
