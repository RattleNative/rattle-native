// Test-only, Linux SQLite unix VFS. Observe just the copy writer's COMMIT
// calls. Keep the source, search reader and default VFS untouched.
struct file_io {
    uint64_t sync_ns, write_ns, bytes;
    unsigned syncs;
};
struct commit_io {
    struct file_io db, journal;
    uint64_t delete_ns, truncate_ns;
    unsigned deletes, truncates;
#ifdef PAGED_SOAK
    sqlite3_int64 truncate_to;
#endif
};
static struct commit_io commit_io[N];
static _Thread_local struct commit_io *measuring_io;
static sqlite3_vfs *unix_vfs;

// Retain the unix file and its original methods, including locking and mmap.
// Each open handle gets its own method table until the matching xClose.
struct observed_methods {
    sqlite3_io_methods methods;
    const sqlite3_io_methods *original;
    int journal;
};

static const struct observed_methods *observed(sqlite3_file *file) {
    return (const struct observed_methods *)file->pMethods;
}

static int observed_close(sqlite3_file *file) {
    const struct observed_methods *m = observed(file);
    file->pMethods = m->original;
    sqlite3_free((void *)m);
    return file->pMethods->xClose(file);
}

static int observed_sync(sqlite3_file *file, int flags) {
    const struct observed_methods *m = observed(file);
    if (!measuring_io) return m->original->xSync(file, flags);
    struct file_io *io = m->journal ? &measuring_io->journal : &measuring_io->db;
    uint64_t start = now();
    int rc = m->original->xSync(file, flags);
    io->sync_ns += now() - start;
    ++io->syncs;
    return rc;
}

static int observed_write(sqlite3_file *file, const void *data, int count, sqlite3_int64 offset) {
    const struct observed_methods *m = observed(file);
    if (!measuring_io) return m->original->xWrite(file, data, count, offset);
    struct file_io *io = m->journal ? &measuring_io->journal : &measuring_io->db;
    uint64_t start = now();
    int rc = m->original->xWrite(file, data, count, offset);
    io->write_ns += now() - start;
    if (rc == SQLITE_OK) io->bytes += count;
#ifdef PAGED_RECOVERY
    if (m->journal && rc == SQLITE_OK && offset == 32)
        interrupt_at("first-frame", 82);
#endif
    return rc;
}

static int observed_truncate(sqlite3_file *file, sqlite3_int64 size) {
    const struct observed_methods *m = observed(file);
    if (!measuring_io || !m->journal) return m->original->xTruncate(file, size);
#ifdef PAGED_RECOVERY
    require(transactions + 1 == recovery_target && size == 33554432, "unexpected recovery target");
    fprintf(stderr, "truncating %d %lld %" PRIu64 " %u\n", recovery_target, (long long)size,
            measuring_io->journal.bytes, measuring_io->journal.syncs);
    interrupt_at("before-truncate", 83);
#endif
    uint64_t start = now();
    int rc = m->original->xTruncate(file, size);
#ifdef PAGED_RECOVERY
    require(rc == SQLITE_OK, "failed recovery truncate");
    fprintf(stderr, "truncated %d\n", recovery_target);
    interrupt_at("after-truncate", 84);
#endif
    measuring_io->truncate_ns += now() - start;
#ifdef PAGED_SOAK
    require(rc == SQLITE_OK && !measuring_io->truncates, "unexpected WAL truncation");
    measuring_io->truncate_to = size;
#endif
    ++measuring_io->truncates;
    return rc;
}

static int observed_open(sqlite3_vfs *vfs, const char *name, sqlite3_file *file, int flags, int *out) {
    (void)vfs;
    int rc = unix_vfs->xOpen(unix_vfs, name, file, flags, out);
    if (rc != SQLITE_OK || !(flags & (SQLITE_OPEN_MAIN_DB | SQLITE_OPEN_MAIN_JOURNAL | SQLITE_OPEN_WAL))) return rc;
    require(file->pMethods && file->pMethods->iVersion == 3, "expected unix v3 file methods");
    struct observed_methods *m = sqlite3_malloc(sizeof(*m));
    require(m != NULL, "allocating test file methods");
    m->original = file->pMethods;
    m->methods = *m->original;
    // The active journal is either the rollback journal or the WAL.
    m->journal = !!(flags & (SQLITE_OPEN_MAIN_JOURNAL | SQLITE_OPEN_WAL));
    m->methods.xSync = observed_sync;
    m->methods.xWrite = observed_write;
    m->methods.xTruncate = observed_truncate;
    m->methods.xClose = observed_close;
    file->pMethods = &m->methods;
    return rc;
}

static int observed_delete(sqlite3_vfs *vfs, const char *name, int sync_dir) {
    (void)vfs;
    size_t n = strlen(name);
    if (!measuring_io || n < 8 || strcmp(name + n - 8, "-journal"))
        return unix_vfs->xDelete(unix_vfs, name, sync_dir);
    uint64_t start = now();
    int rc = unix_vfs->xDelete(unix_vfs, name, sync_dir);
    measuring_io->delete_ns += now() - start;
    ++measuring_io->deletes;
    return rc;
}

int __real_sqlite3_open_v2(const char *, sqlite3 **, int, const char *);
int __wrap_sqlite3_open_v2(const char *path, sqlite3 **db, int flags, const char *vfs) {
    if (!(flags & SQLITE_OPEN_READWRITE)) return __real_sqlite3_open_v2(path, db, flags, vfs);
    require(!vfs && !unix_vfs && (flags & SQLITE_OPEN_CREATE), "expected one test copy writer");
    unix_vfs = sqlite3_vfs_find(NULL);
    require(unix_vfs && !strcmp(unix_vfs->zName, "unix"), "expected SQLite unix VFS");
    static sqlite3_vfs probe;
    probe = *unix_vfs;
    probe.zName = "paged-commit-io";
    probe.pNext = NULL;
    probe.xOpen = observed_open;
    probe.xDelete = observed_delete;
    require(sqlite3_vfs_register(&probe, 0) == SQLITE_OK && sqlite3_vfs_find(NULL) == unix_vfs,
            "registering non-default test VFS");
    return __real_sqlite3_open_v2(path, db, flags, probe.zName);
}

static void report_io(int i) {
    const struct commit_io *m = &commit_io[i];
#ifdef PAGED_SOAK
    if (m->truncates)
        fprintf(stderr, "truncate_to %d %lld\n", i + 1, (long long)m->truncate_to);
#endif
    fprintf(stderr, "io %d %" PRIu64 " %" PRIu64 " %" PRIu64 " %" PRIu64 " %" PRIu64 " %" PRIu64
            " %u %u %" PRIu64 " %" PRIu64 " %u %u\n", i,
            m->db.sync_ns, m->journal.sync_ns, m->db.write_ns, m->journal.write_ns,
            m->delete_ns, m->truncate_ns, m->db.syncs, m->journal.syncs,
            m->db.bytes, m->journal.bytes, m->deletes, m->truncates);
}
