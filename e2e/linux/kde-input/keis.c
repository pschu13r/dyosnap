// keis FD: keeps an EIS (libei) pointer device connected to KWin, forever.
// The virtual backend has no real mouse and the fake input device does not count as one,
// so KWin would hide the cursor. FD comes from KWin's connectToEIS (see kcursor.py).
#include <poll.h>
#include <stdio.h>
#include <stdlib.h>
#include <libei.h>

int main(int argc, char **argv) {
    if (argc < 2) { fprintf(stderr, "usage: keis FD\n"); return 1; }
    struct ei *ei = ei_new_sender(NULL);
    ei_configure_name(ei, "kcursor");
    if (ei_setup_backend_fd(ei, atoi(argv[1])) < 0) { fprintf(stderr, "keis: bad fd\n"); return 1; }
    struct pollfd p = { .fd = ei_get_fd(ei), .events = POLLIN };
    while (poll(&p, 1, -1) >= 0) {
        ei_dispatch(ei);
        struct ei_event *e;
        while ((e = ei_get_event(ei))) {
            switch (ei_event_get_type(e)) {
            case EI_EVENT_SEAT_ADDED:
                ei_seat_bind_capabilities(ei_event_get_seat(e), EI_DEVICE_CAP_POINTER,
                                          EI_DEVICE_CAP_POINTER_ABSOLUTE, EI_DEVICE_CAP_BUTTON,
                                          EI_DEVICE_CAP_SCROLL, NULL);
                break;
            case EI_EVENT_DEVICE_ADDED:
                ei_device_ref(ei_event_get_device(e));
                break;
            case EI_EVENT_DISCONNECT:
                return 1;
            default: break;
            }
            ei_event_unref(e);
        }
    }
    return 0;
}
