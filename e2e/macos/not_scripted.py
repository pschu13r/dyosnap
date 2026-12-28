"""Why a case has no script. Any other ID without a script prints "no script yet".
When you script a case, remove it here."""

SCREENS = "needs two screens"
AUDIO = "needs an audio device"

REASONS = {
    "CAP-25": "needs an audio output to listen to",
    "CAP-29": "the keys and errors of an extra folder are not scripted",
    "CAP-30": SCREENS,
    "CAP-31": SCREENS,
    "REC-08": "the recording options menus are not scripted",
    "REC-09": "choosing in the recording options is not scripted",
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
}
