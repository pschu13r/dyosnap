"""VID: the video window. Opened test videos are 10 s (clip10.mp4, made here)."""
import os
import re
import subprocess
import time

import images
import ui
from cases_rec import movie_files, record
from framework import MOVIES, SNAP_NAME, case
from not_scripted import REASONS

REASONS.update({"VID-%02d" % n: "not yet" for n in
                (3, 6, 10, 13, 14, 20, 21, 22, 23, 24, 25, 27, 28, 29, 30, 31)})

CLIP10 = "$HOME/dyosnap-e2e/files/clip10.mp4"
PLACEHOLDER = (29, 33, 41)  # a timeline picture that is not there yet


# --- the window ------------------------------------------------------------------------
def track(win):
    """Left and right end and middle height of the timeline."""
    return win["x"] + 77, win["x"] + win["w"] - 145, win["y"] + win["h"] - 39


def x_of(win, share):
    x0, x1, _ = track(win)
    return int(x0 + (x1 - x0) * share)


def playhead(c, win, img=None):
    """Where the red playhead is, as a share of the timeline, or None."""
    x0, x1, cy = track(win)
    n, box = images.find(img or c.screen(), images.is_red, (x0 - 6, cy - 28, x1 + 6, cy - 27))
    return ((box[0] + box[2]) / 2 - x0) / (x1 - x0) if n else None


def film(win):
    x0, x1, cy = track(win)
    return (x0 + 14, cy - 22, x1 - 14, cy + 22)


def wait_thumbnails(c, win):
    c.wait("timeline pictures", lambda: images.share(c.screen(), PLACEHOLDER, film(win), tol=3) < 0.2, 40)


def snap(c, win):
    """Playhead and picture."""
    img = c.screen()
    return playhead(c, win, img), img.crop(ui.Video(c, win).picture())


def advances(c, win):
    """Playhead and picture move on. A tooltip of the play button may hide the playhead at
    the start of the timeline for a moment, so a picture without it is taken again."""
    first, seen = None, []
    end = time.time() + 6
    while time.time() < end:
        at, picture = snap(c, win)
        seen.append(at)
        if at is not None:
            if first is None:
                first = (at, picture)
            elif at > first[0] + 0.02 and images.differing(first[1], picture) > 200:
                c.env.log("  note: playhead %s" % seen)
                return True
        time.sleep(1)
    c.env.log("  note: playhead %s" % seen)
    return False


def stands(c, win):
    a, pa = snap(c, win)
    time.sleep(1.5)
    b, pb = snap(c, win)
    c.env.log("  note: playhead %s -> %s" % (a, b))
    return a is not None and b is not None and abs(a - b) < 0.005 and images.differing(pa, pb) < 200


def park(c):
    c.vm.input("move", 20, 620)


def open_clip(c):
    local = os.path.join(c.env.tmp, "clip10.mp4")
    if not os.path.exists(local):
        subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "lavfi", "-i", "testsrc=size=1280x720:rate=30",
                        "-f", "lavfi", "-i", "sine", "-t", "10", "-pix_fmt", "yuv420p", local],
                       check=True, stdin=subprocess.DEVNULL, timeout=120)
    with open(local, "rb") as f:
        c.vm.put(f.read(), CLIP10)
    c.open()
    c.open_file(CLIP10)
    win = c.wait_window("video window", 30)
    c.wait("play button", lambda: c.is_video_window(c.app_window()), 20)
    wait_thumbnails(c, win)
    return c.app_window()


def recorded(c, seconds=4, settings=None):
    c.open(settings)
    c.moving()
    record(c, seconds)
    win = c.app_window()
    c.ok("video window", c.is_video_window(win))
    wait_thumbnails(c, win)
    return win


def trim(c, win, start, end):
    """Drag the handles to these shares of the video."""
    x0, x1, cy = track(win)
    c.drag(x0 + 6, cy, x_of(win, start) + 6, cy)
    time.sleep(1.5)
    c.drag(x1 - 6, cy, x_of(win, end) - 6, cy)
    time.sleep(1.5)


def saved(c, ext="mp4", timeout=120):
    """The window has closed; the one new file in Movies."""
    c.no_window(timeout)
    path = c.wait_file(MOVIES, SNAP_NAME + r"\." + ext, 30)
    c.eq("new videos", len(movie_files(c)), 1)
    return path


def click_save(c, win):
    ui.Video(c, win).click("save")


def length(c, path, low, high):
    got = c.video(path)["duration"]
    return c.ok("length", low <= got <= high, "%.1f s" % got)


# --- cases ------------------------------------------------------------------------------
@case("VID-01", timeout=300)
def vid01(c):
    win = recorded(c, 10)
    park(c)
    time.sleep(1)
    img = c.shot("video window")
    top = images.brightness(img, (win["x"] + 232, win["y"] + 6, win["x"] + 252, win["y"] + 52))
    c.ok("dark window", top < 80, "top bar brightness %.0f" % top)
    at = playhead(c, win, img)
    c.ok("playhead at the start", at is not None and at < 0.03, at)
    length(c, c.recorded_file(), 9, 16)
    c.eyes("camera button, name 'Snap YYYY-MM-DD HH-MM-SS', chip MP4, 'Save as MP4', blue 'Copy', '…', play "
           "button, 8 small pictures, '00:00 / 00:10', the first frame is shown")


@case("VID-02", timeout=300)
def vid02(c):
    win = open_clip(c)
    video = ui.Video(c, win)
    x0, _, cy = track(win)

    def at_start():
        at = playhead(c, win)
        return at is not None and at < 0.03

    def rewind():  # the clip is short and this VM slow
        c.ok("rewound", c.act_until(lambda: c.click(x0 + 20, cy), at_start))

    def hover():
        x, y = video.pos("play")
        c.input("move", x - 3, y, "wait", 1, "move", x, y)
        time.sleep(2)

    video.click("play")
    park(c)
    c.ok("play: picture and playhead advance", advances(c, win))
    c.ok("pause stops both", c.act_until(lambda: (video.click("play"), park(c)), lambda: stands(c, win), 6))
    rewind()
    c.ok("Space plays", c.act_until(lambda: c.key("space"), lambda: advances(c, win), 0))
    c.ok("Space pauses", c.act_until(lambda: c.key("space"), lambda: stands(c, win), 5))
    rewind()
    hover()
    c.shot("tooltip while paused")
    video.click("play")
    hover()
    c.shot("tooltip while playing")
    c.eyes("sound is heard (the VM has no audio device), the time advances, tooltips 'Play (Space)' and "
           "'Pause (Space)'")


@case("VID-04")
def vid04(c):
    win = open_clip(c)
    x0, x1, cy = track(win)
    _, first = snap(c, win)
    c.click(x_of(win, 0.5), cy)
    park(c)
    time.sleep(2)
    img = c.shot("clicked in the middle")
    at = playhead(c, win, img)
    middle = img.crop(ui.Video(c, win).picture())
    c.ok("click in the middle", at is not None and abs(at - 0.5) < 0.03, at)
    c.ok("the frame follows", images.differing(first, middle) > 200)
    c.drag(x_of(win, 0.5), cy, x_of(win, 0.8), cy)
    park(c)
    time.sleep(2)
    img = c.shot("playhead dragged")
    at = playhead(c, win, img)
    c.ok("the playhead follows the drag", at is not None and abs(at - 0.8) < 0.03, at)
    c.ok("the frame follows the drag", images.differing(middle, img.crop(ui.Video(c, win).picture())) > 200)
    handles = [img.pixel(x0 + 2, cy - 15), img.pixel(x1 - 3, cy - 15)]
    c.ok("trim handles did not move", all(min(p) > 220 for p in handles), str(handles))
    c.eyes("the time follows")


@case("VID-05", timeout=300)
def vid05(c):
    win = open_clip(c)
    x0, x1, cy = track(win)
    parts = ((x0 + 14, cy - 22, x_of(win, 0.2) - 6, cy + 22), (x_of(win, 0.5) + 8, cy - 22, x1 - 14, cy + 22))
    before = [images.brightness(c.screen(), p) for p in parts]
    trim(c, win, 0.2, 0.5)
    park(c)
    time.sleep(1)
    img = c.shot("trimmed to 2 s - 5 s")
    after = [images.brightness(img, p) for p in parts]
    c.ok("outside parts are dimmed", all(a < 0.65 * b for a, b in zip(after, before)),
         "brightness %.0f/%.0f -> %.0f/%.0f" % (*before, *after))
    ui.Video(c, win).click("play")
    args = c.vm.sh("for i in $(seq 1 30); do ps -axo args= | grep '[C]ontents/MacOS/ffmpeg ' | grep -- ' -t ' "
                   "&& break; sleep 0.1; done; true")
    park(c)
    found = re.search(r"-ss ([\d.]+) -t ([\d.]+)", args)
    seen = []
    begin = time.time()
    while time.time() < begin + 25:
        seen.append(playhead(c, win))
        ran = found or any(s is not None and s < 0.45 for s in seen) or time.time() > begin + 10
        if ran and len(seen) > 2 and seen[-1] and seen[-2] and abs(seen[-1] - seen[-2]) < 0.002 and seen[-1] > 0.45:
            break
        time.sleep(0.5)
    text = " ".join("%.2f" % s if s is not None else "none" for s in seen)
    c.ok("Play starts again at the 2 s handle", bool(found) or any(s is not None and s < 0.45 for s in seen), text)
    c.ok("plays only inside 2 s - 5 s", all(s is not None and 0.17 <= s <= 0.53 for s in seen), text)
    c.ok("stops at 5 s", bool(seen[-1]) and abs(seen[-1] - 0.5) < 0.03, seen[-1])
    if found:
        start, secs = float(found.group(1)), float(found.group(2))
        c.ok("the player gets that range", abs(start - 2) < 0.3 and abs(secs - 3) < 0.4,
             "-ss %.2f -t %.2f" % (start, secs))
    c.eyes("the time shows '/ 00:03'")


@case("VID-07", timeout=420)
def vid07(c):
    win = recorded(c, 8)
    total = c.video(c.recorded_file())["duration"]
    trim(c, win, 2 / total, 5 / total)
    c.shot("trimmed")
    click_save(c, win)
    c.shot("right after Save")
    path = saved(c)
    length(c, path, 2.5, 3.6)
    c.eyes("the button reads 'Saving…' and is disabled (second picture, if it was quick enough); a notification "
           "'Saved'")


@case("VID-08", timeout=360)
def vid08(c):
    recorded(c, 5)
    total = c.video(c.recorded_file())["duration"]
    c.key("cmd+s")
    path = saved(c)
    c.ok("the window closes", True)
    length(c, path, total - 0.4, total + 0.4)


@case("VID-09", timeout=360)
def vid09(c):
    win = recorded(c, 4)
    c.set_marker()
    ui.Video(c, win).click("copy")
    path = saved(c)
    c.ok("saved and the window closes", True, path.rsplit("/", 1)[-1])
    c.wait("file on the clipboard", lambda: "public.file-url " in c.clip_info(), 15)
    c.vm.sh('rm -rf "$G/files/paste"; mkdir -p "$G/files/paste"; open "$G/files/paste"')
    c.cleanup(lambda: c.vm.sh('killall Finder; rm -rf "$G/files/paste"; true'))
    c.wait("Finder window", lambda: any(w["owner"] == "Finder" and w["layer"] == 0 and w["w"] > 300
                                        for w in c.vm.windows()), 20)
    time.sleep(3)
    c.key("cmd+v")
    copy = c.wait_file("$HOME/dyosnap-e2e/files/paste", SNAP_NAME + r"\.mp4", 30)
    c.shot("pasted in Finder")
    c.eq("Paste in Finder makes a copy", c.checksum(copy), c.checksum(path))


@case("VID-11", timeout=360)
def vid11(c):
    win = recorded(c, 4, {"video_format": "Mov"})
    c.shot("MOV window")
    click_save(c, win)
    info = c.video(saved(c, "mov"))
    c.ok("ffmpeg reads the .mov", info["codec"] == "h264" and info["duration"] > 3,
         "%s %.1f s" % (info["codec"], info["duration"]))
    c.eyes("the button reads 'Save as MOV', the chip MOV")


@case("VID-12", timeout=420)
def vid12(c):
    win = recorded(c, 5, {"video_format": "Gif"})
    source = c.video(c.recorded_file())["duration"]
    c.shot("GIF window")
    click_save(c, win)
    path = saved(c, "gif", 180)
    info = c.video(path)
    c.ok("about 5 s", 4 <= info["duration"] <= 9 and abs(info["duration"] - source) < 0.8,
         "%.1f s of %.1f s" % (info["duration"], source))
    loops = c.vm.sh('head -c 4000 "%s" | grep -a -c NETSCAPE2.0; true' % path)
    c.ok("loops, no sound", loops != "0" and info["audio"] is None, "audio %s" % info["audio"])
    local = c.fetch_video(path)
    moved = images.differing(c.frame(local, 0.5, "gif-a"), c.frame(local, 3.5, "gif-b"))
    c.ok("it animates", moved > 100, "%d pixels differ between two frames" % moved)
    c.eyes("the button reads 'Save as GIF'")


@case("VID-18", timeout=360)
def vid18(c):
    win = recorded(c, 4)
    video = ui.Video(c, win)
    video.click("name")
    time.sleep(1.5)
    c.input("key", "cmd+a", "type", "demo", "wait", 0.5, "key", "return")
    time.sleep(2)
    c.shot("renamed")
    c.ok("Enter only ends the name field", c.app_window() is not None and movie_files(c) == [])
    video.click("save")
    c.no_window(120)
    c.wait_file(MOVIES, r"demo\.mp4", 30)
    c.eq("videos", movie_files(c), ["demo.mp4"])


@case("VID-19", timeout=360)
def vid19(c):
    win = recorded(c, 4, {"autosave_movies": True})
    first = c.wait_file(MOVIES, SNAP_NAME + r"\.mp4", 40).rsplit("/", 1)[-1]
    video = ui.Video(c, win)
    video.click("name")
    time.sleep(1.5)
    c.input("key", "cmd+a", "type", "demo2", "wait", 0.5, "key", "return")
    time.sleep(1)
    video.click("save")
    c.no_window(120)
    c.wait_file(MOVIES, r"demo2\.mp4", 30)
    c.eq("videos", sorted(movie_files(c)), sorted([first, "demo2.mp4"]))
