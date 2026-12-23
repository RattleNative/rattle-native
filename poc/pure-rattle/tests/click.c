// Test client only. Send a real press and release through the private compositor.
#include "pointer.h"
#include <assert.h>
#include <linux/input-event-codes.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

static struct zwlr_virtual_pointer_manager_v1 *manager;

static void global(void *data, struct wl_registry *registry, uint32_t id,
                   const char *interface, uint32_t version) {
    if (!strcmp(interface, zwlr_virtual_pointer_manager_v1_interface.name))
        manager = wl_registry_bind(registry, id, &zwlr_virtual_pointer_manager_v1_interface, 1);
}

static void removed(void *data, struct wl_registry *registry, uint32_t id) {}

int main(int argc, char **argv) {
    assert(argc == 3 || argc == 4 || argc == 5);
    struct wl_display *display = wl_display_connect(NULL);
    assert(display);
    struct wl_registry *registry = wl_display_get_registry(display);
    const struct wl_registry_listener listener = {global, removed};
    wl_registry_add_listener(registry, &listener, NULL);
    wl_display_roundtrip(display);
    assert(manager);
    struct zwlr_virtual_pointer_v1 *pointer =
        zwlr_virtual_pointer_manager_v1_create_virtual_pointer(manager, NULL);
    wl_display_roundtrip(display);
    usleep(100000);
    zwlr_virtual_pointer_v1_motion_absolute(pointer, 100, atoi(argv[1]), atoi(argv[2]), 600, 420);
    zwlr_virtual_pointer_v1_frame(pointer);
    wl_display_roundtrip(display);
    if (argc == 4 && (!strcmp(argv[3], "move") || !strcmp(argv[3], "park"))) {
        // Keep a pointer on the private seat between short-lived gestures.
        if (!strcmp(argv[3], "park")) {
            char byte;
            if (read(STDIN_FILENO, &byte, 1) < 0) return 2;
        }
        wl_display_disconnect(display);
        return 0;
    }
    int hold = argc == 4 && !strcmp(argv[3], "hold");
    int repeat = argc == 5 && !strcmp(argv[3], "wheel");
    if ((argc == 4 && !hold) || repeat) {
        usleep(40000);
        int count = repeat ? atoi(argv[4]) : 1;
        assert(count > 0 && count <= 128);
        for (int i = 0; i < count; ++i) {
            zwlr_virtual_pointer_v1_axis(pointer, 140 + i, WL_POINTER_AXIS_VERTICAL_SCROLL,
                                        wl_fixed_from_int(repeat ? 1200 : atoi(argv[3])));
            zwlr_virtual_pointer_v1_frame(pointer);
            wl_display_roundtrip(display);
        }
        wl_display_disconnect(display);
        return 0;
    }
    for (int down = 1; down >= 0; --down) {
        usleep(40000);
        if (!down && hold) {
            // The test releases us by closing stdin after replacing the visible rows.
            char byte;
            if (read(STDIN_FILENO, &byte, 1) < 0) return 2;
        }
        if (!down && argc == 5) {
            zwlr_virtual_pointer_v1_motion_absolute(pointer, 160, atoi(argv[3]), atoi(argv[4]), 600, 420);
            zwlr_virtual_pointer_v1_frame(pointer);
            wl_display_roundtrip(display);
            usleep(40000);
        }
        zwlr_virtual_pointer_v1_button(pointer, 180 - down * 40, BTN_LEFT, down);
        zwlr_virtual_pointer_v1_frame(pointer);
        wl_display_roundtrip(display);
    }
    wl_display_disconnect(display);
}
