// kfake: tiny Wayland client for KWin's org_kde_kwin_fake_input.
// Reads one command per line from stdin and answers "ok":
//   abs X Y        pointer to an absolute logical position
//   btn CODE 0|1   pointer button (evdev code, 272 = left), 1 = pressed
//   axis A V       scroll (A: 0 vertical, 1 horizontal; V in pixels, positive = down/right)
//   sym KEYSYM 0|1 key by X keysym, 1 = pressed
// Needs KWIN_WAYLAND_NO_PERMISSION_CHECKS=1 in KWin, else the global is hidden.
#include <stdio.h>
#include <string.h>
#include <wayland-client.h>
#include "fake-input-client.h"

static struct org_kde_kwin_fake_input *fi;

static void global(void *d, struct wl_registry *r, uint32_t name, const char *iface, uint32_t ver) {
    if (!strcmp(iface, org_kde_kwin_fake_input_interface.name))
        fi = wl_registry_bind(r, name, &org_kde_kwin_fake_input_interface, ver < 6 ? ver : 6);
}
static void global_remove(void *d, struct wl_registry *r, uint32_t name) {}
static const struct wl_registry_listener reg_l = { global, global_remove };

int main(void) {
    struct wl_display *dpy = wl_display_connect(NULL);
    if (!dpy) { fprintf(stderr, "kfake: cannot connect to $WAYLAND_DISPLAY\n"); return 1; }
    wl_registry_add_listener(wl_display_get_registry(dpy), &reg_l, NULL);
    wl_display_roundtrip(dpy);
    if (!fi) { fprintf(stderr, "kfake: fake input not offered by the compositor\n"); return 1; }
    org_kde_kwin_fake_input_authenticate(fi, "kfake", "test automation");

    char line[256], cmd[16];
    double a, b;
    while (fgets(line, sizeof line, stdin)) {
        if (sscanf(line, "%15s %lf %lf", cmd, &a, &b) < 3) continue;
        if (!strcmp(cmd, "abs"))
            org_kde_kwin_fake_input_pointer_motion_absolute(fi, wl_fixed_from_double(a), wl_fixed_from_double(b));
        else if (!strcmp(cmd, "btn"))
            org_kde_kwin_fake_input_button(fi, (uint32_t)a, (uint32_t)b);
        else if (!strcmp(cmd, "axis"))
            org_kde_kwin_fake_input_axis(fi, (uint32_t)a, wl_fixed_from_double(b));
        else if (!strcmp(cmd, "sym"))
            org_kde_kwin_fake_input_keyboard_keysym(fi, (uint32_t)a, (uint32_t)b);
        else continue;
        wl_display_roundtrip(dpy);
        printf("ok\n");
        fflush(stdout);
    }
    org_kde_kwin_fake_input_destroy(fi);
    wl_display_roundtrip(dpy);
    wl_display_disconnect(dpy);
    return 0;
}
