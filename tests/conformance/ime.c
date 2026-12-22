// A deterministic input method for the private Wayland seat only. The compositor
// forwards preedit and committed strings through SDL's normal text input path.
#include "ime.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static struct zwp_input_method_manager_v2 *manager;
static struct wl_seat *seat;
static unsigned serial;
static int active;

static void global(void *data, struct wl_registry *reg, uint32_t id,
                   const char *name, uint32_t version) {
    if (!strcmp(name, zwp_input_method_manager_v2_interface.name))
        manager = wl_registry_bind(reg, id, &zwp_input_method_manager_v2_interface, 1);
    if (!strcmp(name, wl_seat_interface.name))
        seat = wl_registry_bind(reg, id, &wl_seat_interface, 1);
}
static void removed(void *data, struct wl_registry *reg, uint32_t id) {}

typedef struct zwp_input_method_v2 Method;
static void activate(void *d, Method *m) { active = 1; }
static void deactivate(void *d, Method *m) { active = 0; }
static void surrounding(void *d, Method *m, const char *s, unsigned x, unsigned y) {}
static void cause(void *d, Method *m, unsigned c) {}
static void content(void *d, Method *m, unsigned h, unsigned p) {}
static void done(void *d, Method *m) { ++serial; }
static void unavailable(void *d, Method *m) { exit(2); }

int main(int argc, char **argv) {
    if (argc != 2 || !getenv("XDG_RUNTIME_DIR") || strcmp(argv[1], getenv("XDG_RUNTIME_DIR"))
        || !getenv("WAYLAND_DISPLAY") || strcmp(getenv("WAYLAND_DISPLAY"), "wayland-1")) return 2;
    struct wl_display *display = wl_display_connect(NULL);
    if (!display) return 2;
    struct wl_registry *reg = wl_display_get_registry(display);
    const struct wl_registry_listener registry = {global, removed};
    wl_registry_add_listener(reg, &registry, NULL);
    if (wl_display_roundtrip(display) < 0 || !manager || !seat) return 2;
    Method *ime = zwp_input_method_manager_v2_get_input_method(manager, seat);
    const struct zwp_input_method_v2_listener listener = {
        activate, deactivate, surrounding, cause, content, done, unavailable
    };
    zwp_input_method_v2_add_listener(ime, &listener, NULL);
    if (wl_display_roundtrip(display) < 0) return 2;
    puts("ready");
    fflush(stdout);
    char line[2048];
    while (fgets(line, sizeof(line), stdin)) {
        if (wl_display_roundtrip(display) < 0 || !active) return 3;
        line[strcspn(line, "\n")] = 0;
        const char *text = line + 1;
        int end = (int)strlen(text);
        if (*line == 'p') zwp_input_method_v2_set_preedit_string(ime, text, end, end);
        else if (*line == 'c') zwp_input_method_v2_commit_string(ime, text);
        else return 4;
        zwp_input_method_v2_commit(ime, serial);
        if (wl_display_roundtrip(display) < 0) return 5;
    }
    wl_display_disconnect(display);
}
