"""VID: the video window."""
import hashlib
import os
import re
import shutil
import time

import images
import ui
from backend import run
from common import (clip_path, close_others, moves, open_video, others, picture_of, record,
                    settings_window, video_window, videos)
from framework import Stop, W, case

# Rows of the "…" menu of a video (content y), unsaved and saved.
MENU = {"player": 77, "close": 105}
SAVED = {"files": 77, "path": 105, "player": 133}


def sha(path):
    with open(path, "rb") as f:
        return hashlib.sha1(f.read()).hexdigest()


def rename(c, v, name):
    v.click("name")
    time.sleep(0.5)
    c.be.key("Control", "a")
    c.be.type(name)
    c.be.key("Return")
    time.sleep(0.8)


def shot(c, v, label):
    v.park()
    time.sleep(0.5)
    return c.shot(label)


def saved_file(c, ext=".mp4", count=1, timeout=30):
    """Wait for the video in the movie folder and its end."""
    c.wait("a %s file" % ext, lambda: len(videos(c, ext)) >= count, timeout)
    time.sleep(1)
    names = videos(c, ext)
    return os.path.join(c.env.movies, names[-1])


def menu(c, v, row, rows):
    c.act(lambda: v.click("more"), 0.8, v.win)
    c.be.click(v.win["x"] + v.win["w"] - 200, v.win["y"] + ui.TITLE[c.be.name] + rows[row])


def clip_uri(c):
    if "text/uri-list" not in c.be.clip_types():
        return ""
    return c.be.clip_get("text/uri-list").decode(errors="replace").strip()


def opened_clip(c, settings=None):
    c.open(settings)
    return open_video(c, clip_path(c))


def recorded(c, seconds=4, settings=None):
    c.open(settings)
    return record(c, seconds)


@case("VID-01")
def vid01(c):
    v = recorded(c, 10)
    shot(c, v, "video window")
    c.ok("dark window", c.is_video_window(v.win))
    info = c.video(c.recorded_file())
    c.ok("about 10 s", 9 <= info["duration"] <= 12.5, "%.1f s" % info["duration"])
    c.ok("playhead at the start", (v.playhead(c.screen()) or 0) < 0.03)
    c.eyes("camera, name 'Snap …' with chip MP4, 'Save as MP4', blue 'Copy', '…', play button, "
           "8 small pictures, '00:00 / 00:10', first frame")


@case("VID-02")
def vid02(c):
    v = opened_clip(c)
    v.click("play")
    v.park()
    time.sleep(1)
    c.ok("picture advances", moves(c, v))
    time.sleep(1.5)
    v.click("play")
    v.park()
    time.sleep(1)
    c.ok("pause stops the picture", not moves(c, v))
    img = shot(c, v, "paused")
    at_pause = v.playhead(img)
    v.click("play")
    v.park()
    time.sleep(0.3)
    c.ok("moves at once after the pause", moves(c, v, 1.0))
    later = v.playhead(c.screen())
    c.ok("playhead runs on", later and at_pause and later > at_pause + 0.05,
         "%.2f -> %.2f" % (at_pause or -1, later or -1))
    time.sleep(8)
    end = v.playhead(shot(c, v, "at the end"))
    c.ok("runs to the end", end is not None and end > 0.93, "%.2f" % (end or -1))
    c.be.key("space")
    time.sleep(1.5)
    c.ok("Space plays", moves(c, v))
    c.be.key("space")
    time.sleep(1)
    c.ok("Space pauses", not moves(c, v))
    c.be.move(*v.pos("play"))
    time.sleep(1.5)
    c.shot("tooltip")
    c.eyes("sound (not checked), time matches the picture, the last picture is the last frame, "
           "tooltip 'Play (Space)'")


@case("VID-03")
def vid03(c):
    v = opened_clip(c)
    v.click("play")
    v.park()
    time.sleep(12.5)
    end = v.playhead(c.screen())
    c.ok("stops at the end", end is not None and end > 0.93 and not moves(c, v), "%.2f" % (end or -1))
    v.click("play")
    v.park()
    time.sleep(1.5)
    again = v.playhead(c.screen())
    c.ok("next play starts at the beginning", again is not None and again < 0.4, "%.2f" % (again or -1))


@case("VID-04")
def vid04(c):
    v = opened_clip(c)
    first = picture_of(c, v)
    c.be.click(v.line_x(0.5), v.line_y())
    c.until(lambda: abs((v.playhead(c.screen()) or -1) - 0.5) < 0.04
            and images.differing(first, picture_of(c, v)) > 300, 1.5)
    img = shot(c, v, "clicked in the middle")
    mid = v.playhead(img)
    c.ok("playhead in the middle", mid is not None and abs(mid - 0.5) < 0.04, "%.2f" % (mid or -1))
    c.ok("frame follows", images.differing(first, img.crop(v.picture())) > 300)
    before = picture_of(c, v)
    c.be.drag(v.line_x(0.5), v.line_y(), v.line_x(0.8), v.line_y())
    c.until(lambda: abs((v.playhead(c.screen()) or -1) - 0.8) < 0.04
            and images.differing(before, picture_of(c, v)) > 300, 1.5)
    img = shot(c, v, "playhead dragged")
    at = v.playhead(img)
    c.ok("playhead follows the drag", at is not None and abs(at - 0.8) < 0.04, "%.2f" % (at or -1))
    c.ok("frame follows the drag", images.differing(before, img.crop(v.picture())) > 300)
    c.eyes("the time follows; the trim handles did not move")


def trim(c, v, start, end):
    """Drag the handles to the shares of the video."""
    x0, x1 = v.span()
    y = v.line_y()
    if start is not None:
        c.be.drag(x0 - 7, y, v.line_x(start) - 7, y)
        time.sleep(0.8)
    if end is not None:
        c.be.drag(x1 + 6, y, v.line_x(end) + 6, y)
        time.sleep(0.8)


@case("VID-05")
def vid05(c):
    v = opened_clip(c)
    trim(c, v, 0.2, 0.5)
    shot(c, v, "trimmed 2 s to 5 s")
    v.click("play")
    v.park()
    time.sleep(0.5)
    c.ok("picture moves from the start", moves(c, v, 1.0))
    seen = v.playhead(c.screen())
    c.ok("plays inside the range", seen is not None and 0.2 <= seen <= 0.52, "%.2f" % (seen or -1))
    time.sleep(4)
    end = v.playhead(c.screen())
    c.ok("stops at 5 s", not moves(c, v) and end is not None and 0.17 <= end <= 0.53, "%.2f" % (end or -1))
    c.eyes("outside parts dimmed, time '/ 00:03'")


@case("VID-06")
def vid06(c):
    v = recorded(c, 6)
    x0, x1 = v.span()
    c.be.drag(x0 - 7, v.line_y(), x1 + 20, v.line_y())
    time.sleep(1)
    shot(c, v, "left handle dragged past the right one")
    v.click("save")
    c.no_window(20)
    info = c.video(saved_file(c))
    c.ok("at least 0.2 s stay", 0.15 <= info["duration"] <= 1.5, "%.2f s" % info["duration"])
    c.eyes("the handles do not cross or overlap")


def save_trimmed(c, share_from, share_to, seconds=8):
    v = recorded(c, seconds)
    total = c.video(c.recorded_file())["duration"]
    trim(c, v, share_from and share_from / total, share_to and share_to / total)
    return v


@case("VID-07")
def vid07(c):
    v = save_trimmed(c, 2, 5)
    c.watch_notifications()
    v.click("save")
    c.shot("right after Save")
    c.no_window(30)
    path = saved_file(c)
    info = c.video(path)
    c.ok("about 3 s", 2.5 <= info["duration"] <= 3.6, "%.1f s" % info["duration"])
    c.saved_notification(path)
    c.eyes("the button reads 'Saving…' and is greyed in the first picture (if it was quick enough)")


@case("VID-08")
def vid08(c):
    v = recorded(c, 5)
    length = c.video(c.recorded_file())["duration"]
    c.be.key("Control", "s")
    c.no_window(30)
    c.wait("saved file", lambda: videos(c))
    time.sleep(1)
    names = videos(c)
    c.ok("one new .mp4", len(names) == 1, ", ".join(names))
    info = c.video(os.path.join(c.env.movies, names[0]))
    c.ok("full length", abs(info["duration"] - length) < 0.4, "%.1f s of %.1f s" % (info["duration"], length))


@case("VID-09")
def vid09(c):
    v = recorded(c)
    c.set_marker()
    v.click("copy")
    c.no_window(30)
    path = saved_file(c)
    c.wait("file on the clipboard", lambda: clip_uri(c), 8)
    c.ok("saved and window closed", len(videos(c)) == 1, os.path.basename(path))
    c.ok("clipboard holds the file", clip_uri(c).endswith(os.path.basename(path).replace(" ", "%20")))
    c.eyes("pasting in Files was not done: only the file on the clipboard was checked")


@case("VID-10")
def vid10(c):
    v = recorded(c, 4, {"autosave_movies": True})
    path = saved_file(c)
    c.eq("files right after recording", len(videos(c)), 1)
    c.set_marker()
    v.click("copy")
    c.no_window(30)
    c.wait("file on the clipboard", lambda: clip_uri(c), 8)
    c.eq("files after Copy", len(videos(c)), 1)
    c.ok("clipboard holds that file", clip_uri(c).endswith(os.path.basename(path).replace(" ", "%20")))


@case("VID-11")
def vid11(c):
    v = recorded(c, 4, {"video_format": "Mov"})
    shot(c, v, "MOV window")
    v.click("save")
    c.no_window(30)
    path = saved_file(c, ".mov")
    info = c.video(path)
    c.ok("ffprobe reads the .mov", info["codec"] == "h264" and info["duration"] > 3,
         "%s %.1f s" % (info["codec"], info["duration"]))
    c.eyes("button 'Save as MOV', chip MOV")


def looping(path):
    with open(path, "rb") as f:
        return b"NETSCAPE2.0" in f.read(2000)


def save_gif(c, v, count=1):
    v.click("save")
    c.no_window(90)
    return saved_file(c, ".gif", count, 90)


@case("VID-12", timeout=220)
def vid12(c):
    v = recorded(c, 5, {"video_format": "Gif"})
    shot(c, v, "GIF window")
    path = save_gif(c, v)
    info = c.video(path)
    c.ok("about 5 s", 4 <= info["duration"] <= 7, "%.1f s" % info["duration"])
    c.ok("loops, no sound", looping(path) and info["audio"] is None)
    c.eyes("the button reads 'Save as GIF'")


@case("VID-13", timeout=220)
def vid13(c):
    v = recorded(c, 5, {"video_format": "Gif", "gif_fps": 5, "gif_size": 50})
    source = c.video(c.recorded_file())
    info = c.video(save_gif(c, v))
    c.eq("frame rate", info["fps"], 5.0)
    c.ok("half size", abs(info["w"] - source["w"] / 2) <= 2 and abs(info["h"] - source["h"] / 2) <= 2,
         "%dx%d of %dx%d" % (info["w"], info["h"], source["w"], source["h"]))


@case("VID-14", timeout=300)
def vid14(c):
    sizes = {}
    for quality in ("High", "Low"):
        v = opened_clip(c, {"video_format": "Gif", "gif_palette": quality})
        sizes[quality] = os.path.getsize(save_gif(c, v))
    c.ok("Low is smaller than High", sizes["Low"] < sizes["High"], "%d vs %d bytes" % (sizes["Low"], sizes["High"]))


@case("VID-15")
def vid15(c):
    v = opened_clip(c, {"video_format": "Mov"})
    source = c.video(clip_path(c))
    start = time.time()
    v.click("save")
    path = saved_file(c, ".mov")
    took = time.time() - start
    info = c.video(path)
    c.ok("same length and codec", info["codec"] == source["codec"] and abs(info["duration"] - source["duration"]) < 0.3,
         "%s %.1f s" % (info["codec"], info["duration"]))
    c.ok("no long encoding", took < 8, "%.1f s" % took)


@case("VID-16")
def vid16(c):
    v = opened_clip(c)
    c.watch_notifications()
    v.click("save")
    c.no_window(20)
    time.sleep(1)
    c.eq("new files", videos(c), [])
    c.saved_notification(clip_path(c))


@case("VID-17")
def vid17(c):
    before = None
    v = opened_clip(c)
    before = sha(clip_path(c))
    trim(c, v, 0.2, 0.5)
    v.click("save")
    c.no_window(30)
    path = saved_file(c)
    c.eq("files", videos(c), ["clip.mp4"])
    c.ok("trimmed copy", c.video(path)["duration"] < 4, "%.1f s" % c.video(path)["duration"])
    c.ok("original unchanged", sha(clip_path(c)) == before)


def save_as(c, v, name):
    rename(c, v, name)
    c.ok("Enter only ends the field", len(c.windows()) == 1)
    v.click("save")
    c.no_window(30)


@case("VID-18")
def vid18(c):
    v = recorded(c)
    save_as(c, v, "demo")
    saved_file(c)
    c.eq("files", videos(c), ["demo.mp4"])


@case("VID-19")
def vid19(c):
    v = recorded(c, 4, {"autosave_movies": True})
    saved_file(c)
    c.watch_notifications()
    save_as(c, v, "demo2")
    time.sleep(1.5)
    names = videos(c)
    c.ok("demo2.mp4 next to the autosaved one", "demo2.mp4" in names and len(names) == 2, ", ".join(names))
    c.saved_notification(os.path.join(c.env.movies, "demo2.mp4"))


@case("VID-20", timeout=200)
def vid20(c):
    v = recorded(c, 3)
    save_as(c, v, "demo")
    saved_file(c)
    v = record(c, 3)
    save_as(c, v, "demo")
    saved_file(c, count=2)
    c.eq("files", videos(c), ["demo (2).mp4", "demo.mp4"])


@case("VID-21")
def vid21(c):
    v = recorded(c)
    c.be.key("Control", "w")
    c.no_window(8)
    time.sleep(1)
    c.eq("video folder", c.files(c.env.movies), [])
    c.home()
    time.sleep(1)
    c.be.move(20, 620)
    c.shot("Recent")
    c.eyes("Recent does not list the recording")


@case("VID-22")
def vid22(c):
    v = recorded(c)
    c.act(lambda: v.click("more"), 1, v.win)
    c.shot("unsaved")
    c.be.key("Escape")
    v = opened_clip(c, {"autosave_movies": True})
    c.be.key("Control", "w")
    c.no_window()
    v = record(c, 3)
    saved_file(c)
    c.act(lambda: v.click("more"), 1, v.win)
    c.shot("saved")
    c.eyes("unsaved: Open in Video Player, Close (Ctrl+W), Open Picture…, Open Saved Snaps Folder, Settings…, "
           "Quit DyoSnap; saved: also Show in Files and Copy File Path")


@case("VID-23", timeout=200)
def vid23(c):
    c.cleanup(lambda: close_others(c))
    v = recorded(c, 3, {"autosave_movies": True})
    path = saved_file(c)
    c.set_marker()
    menu(c, v, "path", SAVED)
    c.wait("path on the clipboard", lambda: c.be.clip_text() not in ("", c.marker), 6)
    c.eq("copied path", c.be.clip_text(), path)
    time.sleep(4)
    menu(c, v, "files", SAVED)
    c.wait("file manager window", lambda: others(c), 15)
    time.sleep(2)
    c.shot("Show in Files")
    close_others(c)
    menu(c, v, "player", SAVED)
    time.sleep(4)
    c.shot("Open in Video Player")
    c.eyes("the file is selected in the file manager; what the default player opened (the VM has no video "
           "player: video/mp4 goes to DyoSnap itself)")


@case("VID-24")
def vid24(c):
    ro = os.path.join(c.env.files, "readonly")
    c.clear_folder(ro)
    os.chmod(ro, 0o500)
    c.cleanup(lambda: os.chmod(ro, 0o755))
    v = recorded(c, 3, {"video_dir": ro})
    v.click("save")
    time.sleep(2.5)
    c.shot("save into a read only folder")
    c.ok("window stays open", len(c.windows()) == 1)
    c.eq("files left", c.files(ro), [])
    c.eyes("message 'Could not save the video: …'")


@case("VID-25")
def vid25(c):
    c.open()
    bad = os.path.join(c.env.files, "bad.mp4")
    with open(bad, "w") as f:
        f.write("this is a text file\n")
    v = open_video(c, bad)
    shot(c, v, "bad.mp4")
    c.ok("no crash", c.running())
    c.ok("no timeline", v.playhead(c.screen()) is None)
    c.eyes("text 'Preview and trimming need ffmpeg …' and a greyed play button")


@case("VID-27")
def vid27(c):
    v = recorded(c, 3)
    c.act(lambda: v.click("camera"), 1, v.win)
    c.shot("new capture menu")
    c.be.click(v.win["x"] + 170, v.win["y"] + ui.TITLE[c.be.name] + ui.CAMERA["area"])
    c.wait("overlay", c.overlay)
    c.ok("Capture Area closes the video and starts a capture", c.overlay() is not None)
    c.be.key("Escape")
    time.sleep(1.5)
    c.ok("video window gone", not c.windows())
    c.eyes("the menu is the same as the editor's New capture menu")


def resize(c, win, dw, dh):
    """Drag the bottom right resize border of a window."""
    x, y = win["x"] + win["w"] + 2, win["y"] + win["h"] + 2
    c.act(lambda: c.be.drag(x, y, x + dw, y + dh), 1.5)
    return c.app_window()


@case("VID-28")
def vid28(c):
    v = opened_clip(c)
    before = (v.win["w"], v.win["h"])
    bigger = resize(c, v.win, 150, 60)
    v = ui.Video(c, bigger)
    c.ok("corner drag resizes", bigger["w"] > before[0] + 100, "%dx%d -> %dx%d" % (*before, bigger["w"], bigger["h"]))
    shot(c, v, "larger")
    small = resize(c, bigger, -1000, -700)
    v = ui.Video(c, small)
    shot(c, v, "smallest")
    c.note("smallest %dx%d" % (small["w"], small["h"]))
    c.eyes("the video stays centred with its proportions; controls usable at the smallest size")


@case("VID-29")
def vid29(c):
    v = opened_clip(c)
    v.click("play")
    time.sleep(2)
    c.be.key("Control", "w")
    c.no_window()
    time.sleep(1)
    c.eq("ffmpeg processes after closing", c.ffmpeg_count(), 0)
    c.eyes("sound stops at once (not heard: only the player processes were checked)")


@case("VID-30")
def vid30(c):
    v = recorded(c, 2)
    shot(c, v, "2 s video")
    v.click("play")
    v.park()
    time.sleep(0.7)
    c.ok("plays", (v.playhead(c.screen()) or 0) > 0.1)
    time.sleep(3)
    trim(c, v, 0.3, None)
    shot(c, v, "trimmed")
    c.eyes("the timeline shows pictures; the left handle moved")


@case("VID-32")
def vid32(c):
    v = opened_clip(c)
    before = sha(clip_path(c))
    c.watch_notifications()
    rename(c, v, "copy1")
    v.click("save")
    c.no_window(30)
    saved_file(c)
    c.eq("files", videos(c), ["copy1.mp4"])
    c.ok("original unchanged", sha(clip_path(c)) == before)
    c.saved_notification(os.path.join(c.env.movies, "copy1.mp4"))


@case("VID-31")
def vid31(c):
    c.cleanup(lambda: close_others(c))
    c.open({"autosave_movies": True})
    c.start_recording()
    time.sleep(3)
    c.be.key("Super", "Shift", "v")
    win = c.wait("video window", lambda: not c.overlay() and c.app_window(), 25)
    time.sleep(0.6)
    win = c.app_window() or win
    v = ui.Video(c, win)
    spot = (win["x"] + win["w"] // 2, win["y"] + win["h"] - 105)  # the toast stays 4 s
    c.be.move(*spot)
    time.sleep(0.9)
    c.shot("toast, hovered")
    c.be.down()
    c.be.up()
    c.wait("file manager window", lambda: others(c), 15)
    time.sleep(2)
    c.shot("after the click")
    close_others(c)
    v.park()
    time.sleep(6)
    c.shot("some seconds later")
    c.eyes("toast 'Saved to …', tooltip 'Show in Files', the file is selected, the toast is gone later")
