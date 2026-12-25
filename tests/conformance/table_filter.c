// Test-only reader CPU timing. By default take just two samples per request.
#include <stdio.h>
#include <string.h>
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

// Optional statement breakdown. Ignore nested FTS5 shadow-table reads.
// No per-row callbacks, and no search text or bound values in the trace.
static sqlite3_stmt *active;
static uint64_t began;
static int trace(unsigned event, void *data, void *p, void *extra) {
    (void)data;
    (void)extra;
    sqlite3_stmt *stmt = p;
    const char *sql = sqlite3_sql(stmt);
    if (event == SQLITE_TRACE_STMT && !active && sql && !strncmp(sql, "SELECT ", 7)) {
        active = stmt;
        began = cpu_time();
    } else if (event == SQLITE_TRACE_PROFILE && active == stmt) {
        uint64_t elapsed = cpu_time() - began;
        fprintf(stderr, "statement %s %d %llu %d\n",
                !strncmp(sql, "SELECT count(", 13) ? "count" :
                !strncmp(sql, "SELECT rowid ", 13) ? "matches" :
                !strncmp(sql, "SELECT id ", 10) ? "prefix" : "rows",
                strstr(sql, " MATCH ") != NULL, (unsigned long long)elapsed,
                sqlite3_stmt_status(stmt, SQLITE_STMTSTATUS_VM_STEP, 0));
        active = NULL;
    }
    return 0;
}

void paged_watch(sqlite3 *db, uint64_t generation) {
    start_progress(db, generation);
    if (getenv("PAGED_TRACE_QUERY"))
        sqlite3_trace_v2(db, SQLITE_TRACE_STMT | SQLITE_TRACE_PROFILE, trace, NULL);
    start = cpu_time();
}

void paged_unwatch(sqlite3 *db, uint64_t generation) {
    uint64_t elapsed = cpu_time() - start;
    if (getenv("PAGED_TRACE_QUERY"))
        sqlite3_trace_v2(db, 0, NULL, NULL);
    stop_progress(db, generation);
    fprintf(stderr, "worker ns %llu %llu\n", (unsigned long long)generation, (unsigned long long)elapsed);
}
