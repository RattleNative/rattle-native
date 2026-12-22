// Linked exclusively into the headless retry experiment.
#include <sqlite3.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <errno.h>
#include <poll.h>
#include <unistd.h>

// A byte releases one preloaded request. EOF asks the worker to drain.
int retry_next(int timeout_ms) {
    struct pollfd input = {STDIN_FILENO, POLLIN, 0};
    int rc;
    do {
        rc = poll(&input, 1, timeout_ms);
    } while (rc < 0 && errno == EINTR);
    if (rc <= 0) return rc;
    char c;
    ssize_t size = read(STDIN_FILENO, &c, 1);
    if (!size) return 2;
    return size == 1 && c == '+' ? 1 : -1;
}

long long retry_clock(void) {
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return ts.tv_sec * 1000000000LL + ts.tv_nsec;
}

long long retry_scheduler(void) {
    FILE *f = fopen("/proc/self/schedstat", "r");
    long long cpu, wait;
    if (!f || fscanf(f, "%lld %lld", &cpu, &wait) != 2) exit(3);
    fclose(f);
    return wait;
}

static int veto(void *unused) {
    (void)unused;
    return 1;
}

int __real_sqlite3_step(sqlite3_stmt *);
int __wrap_sqlite3_step(sqlite3_stmt *stmt) {
    sqlite3 *db = sqlite3_db_handle(stmt);
    const char *sql = sqlite3_sql(stmt);
    // Admission already owns BEGIN IMMEDIATE. The editor's COMMIT still
    // commits the entire transaction before publishing the page and cursor.
    if (!strcmp(sql, "BEGIN IMMEDIATE") && !sqlite3_get_autocommit(db)) {
        if (sqlite3_txn_state(db, "main") != SQLITE_TXN_WRITE) exit(3);
        int rc = sqlite3_exec(db, "SAVEPOINT retry_edit", NULL, NULL, NULL);
        return rc == SQLITE_OK ? SQLITE_DONE : rc;
    }
    if (strcmp(sql, "COMMIT")) return __real_sqlite3_step(stmt);
    static int count;
    const char *at = getenv("RETRY_AT");
    const char *fault = getenv("RETRY_FAULT");
    if (!fault || !at || ++count != atoi(at)) return __real_sqlite3_step(stmt);
    fprintf(stderr, "fault %s %d\n", fault, count);
    if (!strcmp(fault, "hold")) {
        // Consume only the release byte. A foreground request may already
        // be queued behind it on the same pipe.
        if (retry_next(-1) != 1) exit(3);
        return __real_sqlite3_step(stmt);
    }
    if (!strcmp(fault, "before")) _Exit(91);
    if (!strcmp(fault, "after")) {
        if (__real_sqlite3_step(stmt) != SQLITE_DONE) exit(3);
        _Exit(92);
    }
    if (strcmp(fault, "veto")) exit(3);
    sqlite3_commit_hook(db, veto, NULL);
    int rc = __real_sqlite3_step(stmt);
    sqlite3_commit_hook(db, NULL, NULL);
    if (rc != SQLITE_CONSTRAINT || !sqlite3_get_autocommit(db)) exit(3);
    return rc;
}
