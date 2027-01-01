"""Why a case has no script. Any other ID without a script prints "no script yet".
When you script a case, remove it here."""

SCREENS = "needs two screens"
AUDIO = "needs an audio device"

REASONS = {
    "CAP-25": "needs an audio output to listen to",
    "CAP-30": SCREENS,
    "CAP-31": SCREENS,
    "REC-06": "placement of the pill, panel and hint is covered by the unit tests in overlay.rs and recbar.rs",
    "SYS-18": "needs a real Mac (the VM has software OpenGL)",
    "REC-11": "needs a microphone (the VM has no audio device)",
    "REC-12": "needs a removable microphone",
    "REC-14": "click marks in a video are not judged",
    "REC-24": "needs more than one hour",
    "REC-25": SCREENS,
    "REC-29": "needs a test copy without ffmpeg and a new Screen Recording permission",
    "REC-31": "needs a virtual display with a width that is not a multiple of 4",
    "EDIT-17": "the custom colour picker is not scripted",
    "EDIT-28": "the Cancel and Crop buttons are not scripted",
    "FILE-25": "drag and drop from Finder is not scripted",
    "FILE-26": "drag and drop from Finder is not scripted",
    "INS-01": "needs a clean VM, a download from GitHub and the Gatekeeper dialog",
    "INS-15": "needs the official signed zips of two releases",
    "INS-02": "needs a fresh download from GitHub",
    "INS-16": "needs a logout",
    "PREF-50": "needs a microphone (the VM has no audio device)",
    "PREF-59": "needs a screen less than 680 points high",
}

# Full-run (F) cases that are still to be scripted.
REASONS.update(dict.fromkeys((
    "INS-09 INS-10 INS-11 INS-19 HOME-02 HOME-09 HOME-10 HOME-11 HOME-12 HOME-16 HOME-17 HOME-18 "
    "HOME-19 HOME-20 HOME-21 PREF-02 PREF-03 PREF-04 PREF-08 PREF-09 PREF-14 PREF-19 PREF-20 PREF-21 "
    "PREF-22 PREF-23 PREF-24 PREF-25 PREF-27 PREF-28 PREF-29 PREF-32 PREF-33 PREF-35 PREF-43 PREF-44 "
    "PREF-45 PREF-52 PREF-53 PREF-54 PREF-55 PREF-56 PREF-57 PREF-58 ABOUT-02 ABOUT-03 ABOUT-05 "
).split(), "not yet"))
