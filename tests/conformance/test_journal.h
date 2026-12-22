// Only the synthetic write probes include this file. The generated Book
// copy already exists when its writer reaches the first BEGIN IMMEDIATE.
#include <sqlite3.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static int journal_value(void *context, int count, char **cells, char **columns) {
    (void)columns;
    if (count != 1 || !cells[0]) return 1;
    snprintf(context, 24, "%s", cells[0]);
    return 0;
}

#ifdef PAGED_WAL
// Switch only a completed, fresh backup, before Books samples data_version
// or opens its search connection. The source is always read-only.
static sqlite3 *copy_writer;
static int wal_pages;
#ifdef PAGED_PASSIVE
static void start_passive(sqlite3 *writer);
#endif
sqlite3_backup *__real_sqlite3_backup_init(sqlite3 *, const char *, sqlite3 *, const char *);
sqlite3_backup *__wrap_sqlite3_backup_init(sqlite3 *to, const char *dest, sqlite3 *from, const char *src) {
    if (copy_writer || sqlite3_db_readonly(from, src) != 1 || sqlite3_db_readonly(to, dest) != 0) exit(3);
    copy_writer = to;
    return __real_sqlite3_backup_init(to, dest, from, src);
}

int __real_sqlite3_backup_finish(sqlite3_backup *);
int __wrap_sqlite3_backup_finish(sqlite3_backup *backup) {
    int rc = __real_sqlite3_backup_finish(backup);
    if (rc != SQLITE_OK) return rc;
    const char *mode = getenv("PAGED_TEST_JOURNAL");
    if (!mode || !copy_writer) exit(3);
    if (!strcmp(mode, "delete")) return rc;
    if (!strcmp(mode, "wal1000")) wal_pages = 1000;
#ifdef PAGED_PASSIVE
    else if (!strcmp(mode, "walbg") || !strcmp(mode, "walhybrid") || !strcmp(mode, "walasync") ||
             !strcmp(mode, "walwait4") || !strcmp(mode, "walwait10") || !strcmp(mode, "waladaptive")) wal_pages = 0;
#endif
    else if (!strcmp(mode, "wal100")) wal_pages = 100;
    else exit(3);
    if (sqlite3_exec(copy_writer, "PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL",
                     NULL, NULL, NULL) != SQLITE_OK ||
        sqlite3_wal_autocheckpoint(copy_writer, wal_pages) != SQLITE_OK) {
        fprintf(stderr, "WAL setup failed: %s\n", sqlite3_errmsg(copy_writer));
        exit(3);
    }
#ifdef PAGED_SOAK
#ifdef PAGED_RECLAIM
    const char *policy = getenv("PAGED_RECLAIM_POLICY");
    if (!policy || (strcmp(policy, "retain") && strcmp(policy, "idle") && strcmp(policy, "limit"))) exit(3);
    int mib = !strcmp(policy, "limit") ? 32 : -1;
    if (sqlite3_busy_timeout(copy_writer, 0) != SQLITE_OK) exit(3);
#else
    const char *policy = getenv("PAGED_LIMIT_MIB");
    int mib = -1;
    if (policy) {
        if (!strcmp(policy, "16")) mib = 16;
        else if (!strcmp(policy, "32")) mib = 32;
        else if (!strcmp(policy, "64")) mib = 64;
        else if (strcmp(policy, "retain")) exit(3);
    }
#endif
    if (policy) {
        char sql[64], bytes[24] = "";
        snprintf(sql, sizeof sql, "PRAGMA journal_size_limit=%d", mib < 0 ? -1 : mib * 1024 * 1024);
        if (sqlite3_exec(copy_writer, sql, journal_value, bytes, NULL) != SQLITE_OK || !*bytes) exit(3);
        fprintf(stderr, "retention %s %s\n", policy, bytes);
    }
#endif
#ifdef PAGED_PASSIVE
    if (!wal_pages) start_passive(copy_writer);
#endif
    return rc;
}
#endif

static void check_journal(sqlite3 *db) {
    const char *mode = getenv("PAGED_TEST_JOURNAL");
    const char *sql = "PRAGMA journal_mode";
#ifdef PAGED_WAL
    if (db != copy_writer) exit(3);
    if (mode && !strncmp(mode, "wal", 3)) mode = "wal"; // exact modes validated at backup
#else
    if (mode) {
        if (!strcmp(mode, "persist")) sql = "PRAGMA journal_mode=PERSIST";
        else if (!strcmp(mode, "truncate")) sql = "PRAGMA journal_mode=TRUNCATE";
        else if (strcmp(mode, "delete")) exit(3);
    }
#endif
    char actual[24] = "", sync[24] = "";
    if (!sqlite3_get_autocommit(db) || sqlite3_db_readonly(db, "main") != 0 ||
        sqlite3_exec(db, sql, journal_value, actual, NULL) != SQLITE_OK ||
        sqlite3_exec(db, "PRAGMA synchronous", journal_value, sync, NULL) != SQLITE_OK ||
        (mode && strcmp(mode, actual)) || !sync[0]) {
        fprintf(stderr, "unexpected SQLite journal settings\n");
        exit(3);
    }
    fprintf(stderr, "journal %s synchronous %s\n", actual, sync);
#ifdef PAGED_WAL
    if (strcmp(sync, "2")) exit(3);
    if (!strcmp(actual, "wal")) {
        char pages[24] = "";
        if (sqlite3_exec(db, "PRAGMA wal_autocheckpoint", journal_value, pages, NULL) != SQLITE_OK ||
            atoi(pages) != wal_pages) exit(3);
        fprintf(stderr, "wal_autocheckpoint %d\n", wal_pages);
    }
#endif
}
