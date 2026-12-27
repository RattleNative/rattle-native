// Test-only accounting. No allocation, I/O or SQLite calls in the ledger.
#include "../../runtime/rattle/paging/progress.c"
#include <fcntl.h>
#include <malloc.h>
#include <stdio.h>
#include <string.h>
#include <unistd.h>

static _Atomic size_t live, peak, created, freed;

// Both exact and over use 126,952-byte block capacities. Count successful
// requests and releases of this size separately from total requested bytes.
void ledger(size_t old, size_t next) {
    if (old == 126952) atomic_fetch_add(&freed, 1);
    if (next == 126952) atomic_fetch_add(&created, 1);
    size_t prior = atomic_fetch_add(&live, next - old);
    if (prior < old) abort();
    size_t now = prior - old + next;
    size_t high = atomic_load(&peak);
    while (high < now && !atomic_compare_exchange_weak(&peak, &high, now)) {}
}

static long private_kib(void) {
    char buf[4096];
    int fd = open("/proc/self/smaps_rollup", O_RDONLY);
    if (fd < 0) abort();
    ssize_t n = read(fd, buf, sizeof buf - 1);
    if (close(fd) || n <= 0) abort();
    buf[n] = 0;
    const char *clean = strstr(buf, "Private_Clean:");
    const char *dirty = strstr(buf, "Private_Dirty:");
    if (!clean || !dirty) abort();
    return strtol(clean + strlen("Private_Clean:"), NULL, 10)
         + strtol(dirty + strlen("Private_Dirty:"), NULL, 10);
}

// On the reader thread, after prepare and before publishing the result.
// Step 32 is the only intervention. Step 33 checks reuse after release.
int allocation_sample(sqlite3 *db, int after) {
    static int step;
    if (!after) ++step;
    if (after == 2) malloc_trim(0);
    int pages, unused;
    if (sqlite3_db_status(db, SQLITE_DBSTATUS_CACHE_USED, &pages, &unused, 0) != SQLITE_OK)
        abort();
    struct mallinfo2 mi = mallinfo2();
    fprintf(stderr, "allocation %d %d %zu %zu %zu %zu %lld %d %zu %zu %zu %ld\n",
            step, after, atomic_load(&live), atomic_load(&peak),
            atomic_load(&created), atomic_load(&freed), (long long)sqlite3_memory_used(),
            pages, mi.uordblks, mi.fordblks, mi.hblkhd, private_kib());
    if (step != 32 || after) return 0;
    const char *mode = getenv("RTN_TEST_RELEASE");
    if (mode && !strcmp(mode, "rattle")) return 1;
    if (mode && !strcmp(mode, "glibc")) return 2;
    return 3;  // Paired no-op to control for reading the counters twice.
}
