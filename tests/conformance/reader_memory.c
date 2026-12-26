// Test-only link wrappers. The fixture copy runs on the UI thread and the
// reader runs on the worker. Sample each handle only on its owning thread.
#include "table_filter.c"

int __real_sqlite3_open_v2(const char *, sqlite3 **, int, const char *);
int __real_sqlite3_close(sqlite3 *);

static _Thread_local sqlite3 *readers[2];
static _Thread_local int live;

static void sample(const char *event) {
    int bytes = 0;
    for (int i = 0; i < live; ++i) {
        int used, unused;
        if (sqlite3_db_status(readers[i], SQLITE_DBSTATUS_CACHE_USED, &used, &unused, 0) != SQLITE_OK)
            abort();
        bytes += used;
    }
    fprintf(stderr, "reader %s %d %d %lld %lld\n", event, live, bytes,
            (long long)sqlite3_memory_used(), (long long)sqlite3_memory_highwater(0));
}

int __wrap_sqlite3_open_v2(const char *path, sqlite3 **db, int flags, const char *vfs) {
    int rc = __real_sqlite3_open_v2(path, db, flags, vfs);
    if (rc == SQLITE_OK && (flags & SQLITE_OPEN_READONLY)) {
        if (live == 2) abort();
        readers[live++] = *db;
        sample("open");
    }
    return rc;
}

int __wrap_sqlite3_close(sqlite3 *db) {
    for (int i = 0; i < live; ++i) {
        if (readers[i] != db) continue;
        sample("closing");
        int rc = __real_sqlite3_close(db);
        if (rc != SQLITE_OK) abort();
        readers[i] = readers[--live];
        sample("closed");
        return rc;
    }
    return __real_sqlite3_close(db);
}
