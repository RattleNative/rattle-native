// One viewer and one search worker per test process. Only the worker
// touches its SQLite connection. The UI publishes a cancellation generation.
#include <sqlite3.h>
#include <stdatomic.h>
#include <stdint.h>
#include <stddef.h>

static _Atomic uint64_t latest;

void paged_invalidate(uint64_t generation) {
    atomic_store(&latest, generation);
}

static int obsolete(void *request) {
#ifdef PAGED_PROBE
    checkpoint("scan", (uintptr_t)request, &latest);
#endif
    return atomic_load(&latest) != (uintptr_t)request;
}

void paged_watch(sqlite3 *db, uint64_t generation) {
    sqlite3_progress_handler(db, 256, obsolete, (void *)(uintptr_t)generation);
}

void paged_unwatch(sqlite3 *db, uint64_t generation) {
    sqlite3_progress_handler(db, 0, NULL, NULL);
#ifdef PAGED_PROBE
    checkpoint("reply", generation, &latest);
#else
    (void)generation;
#endif
}
