// Pause inside the full scan, after the prediction and before the first
// sorted result. Only the untimed protocol checks use this observer.
#define paged_watch start_watch
#include "query_probe.c"
#undef paged_watch

static unsigned remaining;

static int statement(unsigned event, void *context, void *stmt, void *sql) {
    (void)event;
    (void)context;
    (void)sql;
    const char *text = sqlite3_sql(stmt);
    remaining = 0;
    const char *suffix = text ? strstr(text, " FROM records") : NULL;
    if (suffix && (!strcmp(suffix, " FROM records ORDER BY position") ||
                   !strcmp(suffix, " FROM records NOT INDEXED ORDER BY position"))) {
        fprintf(stderr, "full scan %s\n", text);
        remaining = 64;
    }
    return 0;
}

static int progress(void *request) {
    if (remaining && --remaining == 0)
        checkpoint("short", (uintptr_t)request, &latest);
    return obsolete(request);
}

void paged_watch(sqlite3 *db, uint64_t generation) {
    if (sqlite3_trace_v2(db, SQLITE_TRACE_STMT, statement, NULL) != SQLITE_OK) abort();
    sqlite3_progress_handler(db, 256, progress, (void *)(uintptr_t)generation);
}
