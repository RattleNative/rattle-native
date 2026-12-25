// Built only into the private test image. Pause a request at a known
// point, until a newer request or shutdown invalidates it. A deadline
// turns a missing cancellation into a test failure instead of a hung build.
#include <poll.h>
#include <stdatomic.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

static void checkpoint(const char *stage, uint64_t generation, _Atomic uint64_t *latest) {
    static int paused;
    const char *mode = getenv("PAGED_PROBE");
    // Keep the worker on the first scan while the UI confirms a queued
    // replacement. The next cancellation releases both generations.
    int hold = mode && !strcmp(mode, "queued");
    // Warm text scans need one completed request to populate the cache.
    uint64_t target = !strcmp(stage, "text") ? 2 : 1;
    if (generation != target || !mode || strcmp(stage, hold ? "scan" : mode) || paused) return;
    paused = 1;
    fprintf(stderr, "paused %s\n", stage);
    if (getenv("PAGED_RELEASE_ON_INPUT")) {
        struct pollfd fd = { .fd = STDIN_FILENO, .events = POLLIN };
        if (poll(&fd, 1, 10000) != 1 || getchar() != 'r') exit(3);
        fprintf(stderr, "released %s\n", stage);
        return;
    }
    for (int i = 0; i < 10000; ++i) {
        uint64_t current = atomic_load(latest);
        if (current != generation && !(hold && current == 2)) {
            fprintf(stderr, "released %s\n", stage);
            return;
        }
        usleep(1000);
    }
    exit(3);
}

#define PAGED_PROBE
#include "../../runtime/rattle/paging/progress.c"
