// Only linked to the headless test copy. Never change the application binary.
#include "test_journal.h"
#include <unistd.h>

// Experimental reader on the synthetic copy only. Keep the real writer's
// data_version checks intact, including when another commit wins the gap.
static sqlite3 *reader;

static void pin_snapshot(void) {
    const char *mode = getenv("PAGED_WAL_PIN");
    if (!mode) return;
    if (!reader && !strcmp(mode, "late")) {
        // Let the peer act after the first successful commit, before BEGIN.
        char resume;
        fprintf(stderr, "before pin\npaused\n");
        if (read(STDIN_FILENO, &resume, 1) != 1 || resume != '+') exit(3);
    }
    if (!reader && sqlite3_open_v2(sqlite3_db_filename(copy_writer, "main"), &reader,
                                  SQLITE_OPEN_READONLY, NULL) != SQLITE_OK) exit(3);
    if (sqlite3_exec(reader, "BEGIN; SELECT singleton FROM metadata", NULL, NULL, NULL) != SQLITE_OK ||
        sqlite3_txn_state(reader, "main") != SQLITE_TXN_READ) exit(3);
    fprintf(stderr, "snapshot pinned\n");
}

int __real_sqlite3_close(sqlite3 *);
int __wrap_sqlite3_close(sqlite3 *db) {
    if (db == copy_writer && reader) {
        if (__real_sqlite3_close(reader) != SQLITE_OK) exit(3);
        reader = NULL;
        fprintf(stderr, "snapshot closed\n");
    }
    return __real_sqlite3_close(db);
}

static int reject_commit(void *unused) {
    (void)unused;
    return 1;
}

int __real_sqlite3_step(sqlite3_stmt *);
int __wrap_sqlite3_step(sqlite3_stmt *stmt) {
    static int checked, commits;
    const char *sql = sqlite3_sql(stmt);
    if (sql && !strcmp(sql, "PRAGMA data_version") && sqlite3_db_handle(stmt) == copy_writer) {
        int rc = __real_sqlite3_step(stmt);
        if (rc == SQLITE_ROW) fprintf(stderr, "data_version %lld\n", sqlite3_column_int64(stmt, 0));
        return rc;
    }
    if (sql && !strcmp(sql, "BEGIN IMMEDIATE")) {
        if (!checked) check_journal(sqlite3_db_handle(stmt));
        checked = 1;
        int rc = __real_sqlite3_step(stmt);
        // Release only after acquiring the write lock. A busy BEGIN must
        // leave the previous reader in place.
        if (rc == SQLITE_DONE && reader &&
            sqlite3_exec(reader, "ROLLBACK", NULL, NULL, NULL) != SQLITE_OK) exit(3);
        return rc;
    }
    if (sql && !strcmp(sql, "ROLLBACK") && sqlite3_db_handle(stmt) == copy_writer) {
        int rc = __real_sqlite3_step(stmt);
        if (rc == SQLITE_DONE) pin_snapshot();
        return rc;
    }
    if (!sql || strcmp(sql, "COMMIT")) return __real_sqlite3_step(stmt);
    if (!checked || !wal_pages || sqlite3_db_handle(stmt) != copy_writer) exit(3);
    ++commits;
    const char *fault = getenv("PAGED_WAL_FAULT");
    // Leave the first paste committed. Interrupt or veto its undo.
    if (!fault || commits != 2) {
        int rc = __real_sqlite3_step(stmt);
        if (rc == SQLITE_DONE) pin_snapshot();
        return rc;
    }
    if (!strcmp(fault, "before")) _Exit(71);
    if (!strcmp(fault, "after")) {
        if (__real_sqlite3_step(stmt) != SQLITE_DONE) exit(3);
        _Exit(72);
    }
    if (strcmp(fault, "veto")) exit(3);
    sqlite3_commit_hook(copy_writer, reject_commit, NULL);
    int rc = __real_sqlite3_step(stmt);
    sqlite3_commit_hook(copy_writer, NULL, NULL);
    if (rc != SQLITE_CONSTRAINT || !sqlite3_get_autocommit(copy_writer)) exit(3);
    fprintf(stderr, "commit veto rolled back\n");
    pin_snapshot();
    return rc;
}
