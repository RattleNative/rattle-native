// Linked only into the benchmark. Use the same monotonic clock for SDL
// event ingestion, submission and the compositor's presentation feedback.
#include <SDL3/SDL.h>
#include <assert.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <time.h>
#include "presentation.h"

static struct wp_presentation *presentation;
static struct wl_surface *surface;
static unsigned serial;
static int monotonic;

static uint64_t now(void) {
    struct timespec t;
    assert(clock_gettime(CLOCK_MONOTONIC, &t) == 0);
    return (uint64_t)t.tv_sec * 1000000000 + t.tv_nsec;
}

static bool watch(void *data, SDL_Event *event) {
    if (event->type == SDL_EVENT_KEY_DOWN || event->type == SDL_EVENT_MOUSE_WHEEL)
        fprintf(stderr, "input %s %lu\n", event->type == SDL_EVENT_KEY_DOWN ? "key" : "wheel", now());
    return true;
}

static void clock_id(void *data, struct wp_presentation *p, uint32_t id) {
    monotonic = id == CLOCK_MONOTONIC;
}

static void global(void *data, struct wl_registry *registry, uint32_t name,
                   const char *interface, uint32_t version) {
    if (!strcmp(interface, wp_presentation_interface.name)) {
        static const struct wp_presentation_listener listener = {clock_id};
        presentation = wl_registry_bind(registry, name, &wp_presentation_interface, 1);
        wp_presentation_add_listener(presentation, &listener, NULL);
    }
}

static void removed(void *data, struct wl_registry *registry, uint32_t name) {}
static void sync_output(void *data, struct wp_presentation_feedback *f, struct wl_output *out) {}

static void presented(void *data, struct wp_presentation_feedback *f, uint32_t hi, uint32_t lo,
                      uint32_t ns, uint32_t refresh, uint32_t seq_hi, uint32_t seq_lo, uint32_t flags) {
    uint64_t stamp = (((uint64_t)hi << 32) | lo) * 1000000000 + ns;
    fprintf(stderr, "presented %lu %lu %u\n", (uintptr_t)data, stamp, flags);
    wp_presentation_feedback_destroy(f);
}

static void discarded(void *data, struct wp_presentation_feedback *f) {
    fprintf(stderr, "discarded %lu\n", (uintptr_t)data);
    wp_presentation_feedback_destroy(f);
}

static void observe(SDL_Window *window) {
    if (!surface) {
        SDL_PropertiesID props = SDL_GetWindowProperties(window);
        struct wl_display *display = SDL_GetPointerProperty(props, SDL_PROP_WINDOW_WAYLAND_DISPLAY_POINTER, NULL);
        surface = SDL_GetPointerProperty(props, SDL_PROP_WINDOW_WAYLAND_SURFACE_POINTER, NULL);
        assert(display && surface);
        struct wl_registry *registry = wl_display_get_registry(display);
        static const struct wl_registry_listener listener = {global, removed};
        wl_registry_add_listener(registry, &listener, NULL);
        assert(wl_display_roundtrip(display) >= 0 && wl_display_roundtrip(display) >= 0);
        wl_registry_destroy(registry);
        assert(presentation && monotonic);
        assert(SDL_AddEventWatch(watch, NULL));
    }
    static const struct wp_presentation_feedback_listener feedback = {sync_output, presented, discarded};
    struct wp_presentation_feedback *f = wp_presentation_feedback(presentation, surface);
    wp_presentation_feedback_add_listener(f, &feedback, (void *)(uintptr_t)++serial);
}

bool __real_SDL_UpdateWindowSurface(SDL_Window *);
bool __real_SDL_UpdateWindowSurfaceRects(SDL_Window *, const SDL_Rect *, int);

bool __wrap_SDL_UpdateWindowSurface(SDL_Window *window) {
    observe(window);
    bool ok = __real_SDL_UpdateWindowSurface(window);
    fprintf(stderr, "submitted %u %lu\n", serial, now());
    return ok;
}

bool __wrap_SDL_UpdateWindowSurfaceRects(SDL_Window *window, const SDL_Rect *rects, int count) {
    observe(window);
    bool ok = __real_SDL_UpdateWindowSurfaceRects(window, rects, count);
    fprintf(stderr, "submitted %u %lu\n", serial, now());
    return ok;
}
