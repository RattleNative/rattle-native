// Test-only observer for the software table's single SQLite query worker.
// The progress handler and Rattle object are identical to a normal build.
#include <stdio.h>
#include <string.h>
#include <time.h>
#define paged_watch start_progress
#define paged_unwatch stop_progress
#include "../../runtime/rattle/paging/progress.c"
#undef paged_watch
#undef paged_unwatch

static struct {
    sqlite3_stmt *statement;
    uint64_t generation, start, first, cpu_start, cpu_first;
    unsigned rows;
} sample;

static uint64_t now(clockid_t clock) {
    struct timespec t;
    if (clock_gettime(clock, &t) != 0) abort();
    return (uint64_t)t.tv_sec * 1000000000 + t.tv_nsec;
}

static int trace(unsigned event, void *data, void *p, void *extra) {
    (void)data;
    (void)extra;
    sqlite3_stmt *stmt = p;
    if (event == SQLITE_TRACE_STMT && !sample.statement) {
        const char *sql = sqlite3_sql(stmt);
        if (sql && !strncmp(sql, "SELECT id,", 10)) {
            sample.statement = stmt;
            sample.rows = 0;
            sample.first = 0;
            sample.cpu_start = now(CLOCK_THREAD_CPUTIME_ID);
            sample.start = now(CLOCK_MONOTONIC);
        }
    } else if (sample.statement == stmt) {
        if (event == SQLITE_TRACE_ROW) {
            if (!sample.rows++) {
                sample.first = now(CLOCK_MONOTONIC);
                sample.cpu_first = now(CLOCK_THREAD_CPUTIME_ID);
            }
        } else if (event == SQLITE_TRACE_PROFILE) {
            uint64_t end = now(CLOCK_MONOTONIC);
            uint64_t cpu_end = now(CLOCK_THREAD_CPUTIME_ID);
            const char *sql = sqlite3_sql(stmt);
            if (sample.rows)
                fprintf(stderr, "sql %llu %u %llu %llu %llu %llu %d %d %d\n",
                        (unsigned long long)sample.generation, sample.rows,
                        (unsigned long long)(sample.first - sample.start),
                        (unsigned long long)(end - sample.first),
                        (unsigned long long)(sample.cpu_first - sample.cpu_start),
                        (unsigned long long)(cpu_end - sample.cpu_first),
                        sqlite3_stmt_status(stmt, SQLITE_STMTSTATUS_SORT, 0),
                        sqlite3_stmt_status(stmt, SQLITE_STMTSTATUS_VM_STEP, 0),
                        strstr(sql, " LIMIT ") != NULL);
            sample.statement = NULL;
        }
    }
    return 0;
}

void paged_watch(sqlite3 *db, uint64_t generation) {
    start_progress(db, generation);
    sample.generation = generation;
    sqlite3_trace_v2(db, SQLITE_TRACE_STMT | SQLITE_TRACE_ROW | SQLITE_TRACE_PROFILE, trace, NULL);
}

void paged_unwatch(sqlite3 *db, uint64_t generation) {
    sqlite3_trace_v2(db, 0, NULL, NULL);
    stop_progress(db, generation);
}
