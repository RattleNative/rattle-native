// One viewer and one search worker per test process. Only the worker
// touches its SQLite connection. The UI publishes a cancellation generation.
#include <sqlite3.h>
#include <stdatomic.h>
#include <stdint.h>
#include <stddef.h>
#include <stdlib.h>
#include <limits.h>
#include <sys/socket.h>

// The software producer sets this once, before spawning the reader.
// A missing or congested socket must never delay a reply or send SIGPIPE.
static int wake_fd = -1;

void paged_enable_wake(void) {
    const char *raw = getenv("RTN_QUERY_FD");
    if (!raw || *raw < '0' || *raw > '9') return;
    char *end;
    long fd = strtol(raw, &end, 10);
    if (*end || fd < 3 || fd > INT_MAX) return;
    if (send((int)fd, "!", 1, MSG_DONTWAIT | MSG_NOSIGNAL) == 1)
        wake_fd = (int)fd;
}

void paged_wake(void) {
    if (wake_fd >= 0)
        (void)send(wake_fd, "+", 1, MSG_DONTWAIT | MSG_NOSIGNAL);
}

static _Atomic uint64_t latest;

void paged_invalidate(uint64_t generation) {
    atomic_store(&latest, generation);
}

// A warm text scan can run entirely outside SQLite's progress handler.
int paged_cancelled(uint64_t generation) {
#ifdef PAGED_PROBE
    checkpoint("text", generation, &latest);
#endif
    return atomic_load(&latest) != generation;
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
