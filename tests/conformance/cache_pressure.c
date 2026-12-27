// Test-only barrier. Each SDL window has a separate producer and worker.
#include <stdio.h>
#include <time.h>
#include <unistd.h>
#define paged_watch start_progress
#define paged_unwatch stop_progress
#include "../../runtime/rattle/paging/progress.c"
#undef paged_watch
#undef paged_unwatch

static uint64_t began, cpu;
static unsigned step;

static uint64_t nanos(clockid_t clock) {
    struct timespec t;
    if (clock_gettime(clock, &t)) abort();
    return (uint64_t)t.tv_sec * 1000000000 + t.tv_nsec;
}

void paged_watch(sqlite3 *db, uint64_t generation) {
    char gate[4096];
    const char *dir = getenv("RTN_TEST_GATES");
    if (!dir || snprintf(gate, sizeof gate, "%s/go-%u", dir, ++step) >= (int)sizeof gate) abort();
    fprintf(stderr, "barrier %u %lu\n", step, (unsigned long)generation);
    uint64_t deadline = nanos(CLOCK_MONOTONIC) + 30000000000ULL;
    while (access(gate, F_OK)) {
        if (paged_cancelled(generation)) break;
        if (nanos(CLOCK_MONOTONIC) >= deadline) abort();
        usleep(500);
    }
    start_progress(db, generation);
    began = nanos(CLOCK_MONOTONIC);
    cpu = nanos(CLOCK_THREAD_CPUTIME_ID);
}

void paged_unwatch(sqlite3 *db, uint64_t generation) {
    uint64_t used = nanos(CLOCK_THREAD_CPUTIME_ID) - cpu;
    uint64_t end = nanos(CLOCK_MONOTONIC);
    stop_progress(db, generation);
    fprintf(stderr, "span %u %lu %lu %lu %lu\n", step, (unsigned long)generation,
            (unsigned long)began, (unsigned long)end, (unsigned long)used);
}
