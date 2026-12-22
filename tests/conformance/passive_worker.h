// Test host only. A single pending flag coalesces threshold crossings.
// The worker owns a separate SQLite connection until join. No SQL in the hook.
#include <pthread.h>
#include <poll.h>
#include <errno.h>

enum { IDLE_MS = 50, HIGH_FRAMES = 1500, RETRY_FRAMES = 1000 };

static struct {
    sqlite3 *db;
    pthread_t thread;
    pthread_mutex_t mutex;
    pthread_cond_t wake;
    pthread_cond_t finished;
    int pending, stopping, requests, attempts, partial, busy, threshold;
    int previous, requested_at; // accessed only by the writer's WAL hook
    int hybrid, observe, urgent, foreground, blocked, largest;
    int background_only, high_pending, high_requests, high_runs, high_blocked, high_overlap;
    int writer_tid;
    int budget_ms, next_ticket, completed_ticket;
    int adaptive, stalled, completed_full, pause_ticket;
    uint64_t deadline, foreground_ns;
    uint64_t elapsed;
    const char *scenario;
} bg = { .mutex = PTHREAD_MUTEX_INITIALIZER, .wake = PTHREAD_COND_INITIALIZER,
         .finished = PTHREAD_COND_INITIALIZER };

// Only the writer touches these records until the test host joins it.
static struct wait_sample {
    int ticket, timeout;
    uint64_t ns;
} waits[N];

// Save the observations for an independent replay after shutdown. Index i
// describes commit i+1, which can arm a wait before transaction i+2.
static struct decision {
    int pages, completed, full, high, armed;
} decisions[N];

// Consume each high-water request once, before taking SQLite's write lock.
// Even a partial or busy PASSIVE attempt releases the waiter. No retry loop
// on a held reader, and no new deadline on a spurious wakeup.
static void before_write(sqlite3 *db) {
    if (!bg.next_ticket) return;
    require(db == copy_writer && sqlite3_get_autocommit(db) &&
            sqlite3_txn_state(db, "main") == SQLITE_TXN_NONE, "wait inside transaction");
    require(bg.requests < N, "unexpected write after replay");
    struct wait_sample *w = &waits[bg.requests];
    w->ticket = bg.next_ticket;
    bg.next_ticket = 0;
    uint64_t start = now();
    uint64_t limit = start + bg.budget_ms * UINT64_C(1000000);
    struct timespec until = { .tv_sec = limit / 1000000000, .tv_nsec = limit % 1000000000 };
    pthread_mutex_lock(&bg.mutex);
    if (bg.completed_ticket < w->ticket) {
        while (bg.completed_ticket < w->ticket) {
            int rc = pthread_cond_clockwait(&bg.finished, &bg.mutex, CLOCK_MONOTONIC, &until);
            if (rc == ETIMEDOUT) {
                w->timeout = 1;
                break;
            }
            require(!rc, "backpressure wait");
        }
        w->ns = now() - start;
    }
    pthread_mutex_unlock(&bg.mutex);
}

static void gate(const char *name, char expected) {
    struct pollfd fd = { .fd = STDIN_FILENO, .events = POLLIN };
    char value;
    fprintf(stderr, "paused %s\n", name);
    require(poll(&fd, 1, 15000) == 1 && read(STDIN_FILENO, &value, 1) == 1 &&
            value == expected, "test gate");
}

static int passive_request(void *data, sqlite3 *db, const char *schema, int pages) {
    (void)data;
    require(db == copy_writer && !strcmp(schema, "main"), "unexpected WAL");
    // The frame count can stay high while the next writer races a checkpoint.
    // Count new frames since the last request, resetting on observed WAL reuse.
    if (pages < bg.previous) bg.requested_at = 0;
    int continued = bg.requested_at != 0;
    bg.previous = pages;
    if (pages > bg.largest) bg.largest = pages;
    // The gated close/retry tests force a high-water request on the first
    // successful commit and pause the worker until all queued edits finish.
    int high = bg.budget_ms && bg.scenario && !bg.requests;
    if (bg.hybrid && !bg.scenario) {
        // An old snapshot may prevent reuse. Avoid retrying on every write.
        if (pages >= HIGH_FRAMES && (!bg.requested_at || pages - bg.requested_at >= RETRY_FRAMES)) {
            high = 1;
            if (!bg.background_only) bg.urgent = 1;
            bg.requested_at = pages;
        }
    }
    if (bg.hybrid || bg.scenario || pages - bg.requested_at >= bg.threshold) {
        if (!bg.hybrid) bg.requested_at = pages;
        pthread_mutex_lock(&bg.mutex);
        if (bg.hybrid) bg.deadline = now() + IDLE_MS * 1000000ULL;
        if (bg.background_only) {
            if (!bg.writer_tid) bg.writer_tid = gettid();
            // Never wait at the first crossing after WAL reuse. Further
            // growth is actionable only if the last attempt copied all frames.
            int arm = high && bg.budget_ms && (!bg.adaptive ||
                (continued && bg.completed_ticket == bg.high_requests && bg.completed_full));
            if (bg.adaptive) {
                require(bg.requests < N, "adaptive trace capacity");
                decisions[bg.requests] = (struct decision){
                    pages, bg.completed_ticket, bg.completed_full, high, arm
                };
            }
            if (high) {
                bg.high_pending = 1;
                ++bg.high_requests;
                if (arm) {
                    bg.next_ticket = bg.high_requests;
                    if (bg.stalled && !bg.pause_ticket) bg.pause_ticket = bg.high_requests;
                }
            }
        }
        ++bg.requests;
        bg.pending = 1;
        pthread_cond_signal(&bg.wake);
        pthread_mutex_unlock(&bg.mutex);
    }
    return SQLITE_OK;
}

// Keep the checkpoint in the measured writer interval. A partial checkpoint
// cannot turn an already committed edit into a failed edit.
static int step_with_pressure(sqlite3_stmt *stmt) {
    int code = __real_sqlite3_step(stmt);
    if (code == SQLITE_DONE && sqlite3_db_handle(stmt) == copy_writer && bg.urgent) {
        bg.urgent = 0;
        int frames, copied;
        uint64_t start = now();
        int rc = sqlite3_wal_checkpoint_v2(copy_writer, "main", SQLITE_CHECKPOINT_PASSIVE, &frames, &copied);
        bg.foreground_ns += now() - start;
        ++bg.foreground;
        require(rc == SQLITE_BUSY || (rc == SQLITE_OK && frames >= copied && copied >= 0), "writer PASSIVE");
        if (rc == SQLITE_BUSY || frames > copied) ++bg.blocked;
    }
    return code;
}

static void *passive_run(void *unused) {
    (void)unused;
    atomic_store(&maintenance, gettid());
    for (;;) {
        pthread_mutex_lock(&bg.mutex);
        while (!bg.pending && !bg.stopping) pthread_cond_wait(&bg.wake, &bg.mutex);
        while (bg.hybrid && !bg.scenario && !bg.high_pending && !bg.stopping && now() < bg.deadline) {
            struct timespec until = { .tv_sec = bg.deadline / 1000000000,
                                      .tv_nsec = bg.deadline % 1000000000 };
            int rc = pthread_cond_clockwait(&bg.wake, &bg.mutex, CLOCK_MONOTONIC, &until);
            require(!rc || rc == ETIMEDOUT, "idle wait");
        }
        int pending = bg.pending;
        int high = bg.high_pending;
        int ticket = bg.high_requests;
        int stall = high && bg.stalled && bg.pause_ticket == ticket;
        bg.high_pending = 0;
        if (pending && bg.background_only) require(bg.writer_tid != gettid(), "checkpoint on writer");
        // The final TRUNCATE also checkpoints. Do not wait for the idle timer on close.
        if (bg.hybrid && !bg.scenario && bg.stopping && !high) pending = 0;
        // An immediate attempt may race new frames. Keep the idle deadline
        // armed independently, and never hold the queue mutex across SQLite.
        bg.pending = high;
        int sequence = bg.requests;
        uint64_t deadline = bg.deadline;
        pthread_mutex_unlock(&bg.mutex);
        if (!pending) return NULL;
        if (stall) gate("adaptive", 'a');
        if (bg.scenario && !bg.attempts) gate("passive", 'p');
        int frames, copied;
        uint64_t start = now();
        int rc = sqlite3_wal_checkpoint_v2(bg.db, "main", SQLITE_CHECKPOINT_PASSIVE, &frames, &copied);
        bg.elapsed += now() - start;
        ++bg.attempts;
        if (rc == SQLITE_BUSY) ++bg.busy;
        else {
            require(rc == SQLITE_OK && frames >= copied && copied >= 0, "PASSIVE");
            if (frames > copied) ++bg.partial;
        }
#ifdef PAGED_RECOVERY
        if (!high && sequence >= recovery_target - 2) {
            require(rc == SQLITE_OK && start >= deadline, "recovery idle checkpoint");
            fprintf(stderr, "checkpoint %d %d %d\n", sequence, frames, copied);
        }
#endif
        if (high) {
            ++bg.high_runs;
            if (rc == SQLITE_BUSY || frames > copied) ++bg.high_blocked;
            pthread_mutex_lock(&bg.mutex);
            if (sequence != bg.requests) ++bg.high_overlap;
            if (bg.budget_ms) {
                bg.completed_ticket = ticket;
                bg.completed_full = rc == SQLITE_OK && frames > 0 && frames == copied;
                pthread_cond_signal(&bg.finished);
            }
            pthread_mutex_unlock(&bg.mutex);
        } else if (bg.observe) {
            require(start >= deadline && rc == SQLITE_OK, "early idle checkpoint");
            fprintf(stderr, "idle %d %d %d %" PRIu64 "\n", sequence, frames, copied,
                    start - deadline + IDLE_MS * UINT64_C(1000000));
        }
    }
}

static void start_passive(sqlite3 *writer_db) {
    bg.scenario = getenv("PAGED_PASSIVE_CASE");
    const char *mode = getenv("PAGED_TEST_JOURNAL");
    bg.adaptive = !strcmp(mode, "waladaptive");
    bg.stalled = bg.adaptive && !bg.scenario && getenv("PAGED_STALL_ADAPTIVE");
    bg.budget_ms = !strcmp(mode, "walwait4") ? 4 : (bg.adaptive || !strcmp(mode, "walwait10")) ? 10 : 0;
    bg.background_only = bg.budget_ms || !strcmp(mode, "walasync");
    bg.hybrid = bg.background_only || !strcmp(mode, "walhybrid");
    bg.observe = bg.hybrid && !bg.scenario && getenv("PAGED_IDLE_TRACE");
    bg.threshold = bg.scenario ? 1 : (bg.hybrid ? HIGH_FRAMES : 1000);
    const char *path = sqlite3_db_filename(writer_db, "main");
    require(path && *path && __real_sqlite3_open_v2(path, &bg.db, SQLITE_OPEN_READWRITE, NULL) == SQLITE_OK,
            "maintenance connection");
    char sync[24] = "";
    require(sqlite3_exec(bg.db, "PRAGMA synchronous=FULL; SELECT singleton FROM metadata",
                         NULL, NULL, NULL) == SQLITE_OK &&
            sqlite3_exec(bg.db, "PRAGMA synchronous", journal_value, sync, NULL) == SQLITE_OK &&
            !strcmp(sync, "2"), "maintenance FULL");
    require(!pthread_create(&bg.thread, NULL, passive_run, NULL), "maintenance thread");
    sqlite3_wal_hook(writer_db, passive_request, NULL);
}

int __real_sqlite3_close(sqlite3 *);
int __wrap_sqlite3_close(sqlite3 *db) {
    if (db != copy_writer || !bg.db) return __real_sqlite3_close(db);
    // Rattle has already joined its writer and filter threads at this point.
    pthread_mutex_lock(&bg.mutex);
    bg.stopping = 1;
    pthread_cond_signal(&bg.wake);
    pthread_mutex_unlock(&bg.mutex);
    if (bg.scenario) fprintf(stderr, "joining passive\n");
    require(!pthread_join(bg.thread, NULL), "join maintenance");
    require(__real_sqlite3_close(db) == SQLITE_OK, "close writer");
    int frames, copied;
    int rc = sqlite3_wal_checkpoint_v2(bg.db, "main", SQLITE_CHECKPOINT_TRUNCATE, &frames, &copied);
    require(rc == SQLITE_BUSY || (rc == SQLITE_OK && !frames && !copied), "final TRUNCATE");
    fprintf(stderr, "passive %d %d %d %d %d %" PRIu64 " %d\n",
            bg.threshold, bg.requests, bg.attempts, bg.partial, bg.busy, bg.elapsed, rc);
    if (bg.hybrid)
        fprintf(stderr, "hybrid %d %d %d %d %" PRIu64 "\n", IDLE_MS, bg.largest,
                bg.foreground, bg.blocked, bg.foreground_ns);
    if (bg.background_only)
        fprintf(stderr, "pressure %d %d %d %d\n", bg.high_requests, bg.high_runs,
                bg.high_blocked, bg.high_overlap);
    if (bg.budget_ms) {
        fprintf(stderr, "budget %d\n", bg.budget_ms);
        for (int i = 0; i < N; ++i)
            if (waits[i].ticket)
                fprintf(stderr, "backpressure %d %d %d %" PRIu64 "\n",
                        i, waits[i].ticket, waits[i].timeout, waits[i].ns);
    }
    if (bg.adaptive) {
        for (int i = 0; i < bg.requests; ++i) {
            const struct decision *d = &decisions[i];
            fprintf(stderr, "decision %d %d %d %d %d %d\n", i + 1, d->pages, d->completed,
                    d->full, d->high, d->armed);
        }
    }
    require(__real_sqlite3_close(bg.db) == SQLITE_OK, "close maintenance");
    bg.db = NULL;
    return SQLITE_OK;
}

static int veto_commit(void *unused) {
    (void)unused;
    return 1;
}

// Drive the ordinary window shortcuts without F9 timing instrumentation.
static int scenario_step(sqlite3_stmt *stmt, const char *sql) {
    static int checked, gated;
    if (sql && !strcmp(sql, "BEGIN IMMEDIATE")) {
        if (!checked) check_journal(sqlite3_db_handle(stmt));
        checked = 1;
        before_write(sqlite3_db_handle(stmt));
    }
    if (bg.scenario && sql && !gated && !strcmp(sql, "COMMIT")) {
        gated = 1;
        gate("commit", 'c');
        if (!strcmp(bg.scenario, "veto")) {
            sqlite3_commit_hook(copy_writer, veto_commit, NULL);
            int rc = __real_sqlite3_step(stmt);
            sqlite3_commit_hook(copy_writer, NULL, NULL);
            require(rc == SQLITE_CONSTRAINT && sqlite3_get_autocommit(copy_writer), "commit veto");
            return rc;
        }
    }
    return bg.background_only ? __real_sqlite3_step(stmt) : step_with_pressure(stmt);
}
