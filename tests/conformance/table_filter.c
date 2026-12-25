// Test-only timing around the existing SQLite progress handler. Take two
// samples per request so row callbacks do not skew comparisons of scans.
#include <stdio.h>
#include <time.h>
#define paged_watch start_progress
#define paged_unwatch stop_progress
#include "../../runtime/rattle/paging/progress.c"
#undef paged_watch
#undef paged_unwatch

static uint64_t start;

static uint64_t cpu_time(void) {
    struct timespec t;
    if (clock_gettime(CLOCK_THREAD_CPUTIME_ID, &t) != 0) abort();
    return (uint64_t)t.tv_sec * 1000000000 + t.tv_nsec;
}

void paged_watch(sqlite3 *db, uint64_t generation) {
    start_progress(db, generation);
    start = cpu_time();
}

void paged_unwatch(sqlite3 *db, uint64_t generation) {
    uint64_t elapsed = cpu_time() - start;
    stop_progress(db, generation);
    fprintf(stderr, "worker ns %llu %llu\n", (unsigned long long)generation, (unsigned long long)elapsed);
}
