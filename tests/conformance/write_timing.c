// Test host only. Keep the application's event dispatch, transaction, and
// presentation paths unchanged. No sleeps or file output inside timed groups.
#define _GNU_SOURCE
#include <SDL3/SDL.h>
#include <sqlite3.h>
#include <inttypes.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <unistd.h>
#include "../../runtime/rattle/paging/progress.c"
#include "test_journal.h"

#ifdef PAGED_RECLAIM
enum { CYCLES = 250 };
#elif defined(PAGED_SOAK)
enum { CYCLES = 2500 };
#else
enum { CYCLES = 29 };
#endif
enum { KEYS = 4, WARMUP = 4, GROUPS = CYCLES - WARMUP, N = KEYS * CYCLES };
static const SDL_Keycode keys[KEYS] = {SDLK_V, SDLK_Z, SDLK_Y, SDLK_Z};
static uint64_t pushed[N], received[N], rows[N], feedback[N], render[N];
static _Atomic uint64_t begin[N], committed[N];
static _Atomic int writer;
#ifdef PAGED_PASSIVE
static _Atomic int maintenance;
#endif
static int sent, dispatched, displayed, width, running;
#ifdef PAGED_PASSIVE
static int gaps, paused_at;
#endif
static int transactions; // Only one connection performs writes.

static void require(int condition, const char *reason) {
    if (!condition) {
        fprintf(stderr, "timing error %s\n", reason);
        exit(3);
    }
}

static uint64_t now(void) {
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (uint64_t)ts.tv_sec * 1000000000 + ts.tv_nsec;
}

#ifdef PAGED_COMMIT_IO
#ifdef PAGED_RECOVERY
// Only the recovery image can terminate the synthetic editor mid-commit.
static int recovery_target;
static const char *fault;

static void interrupt_at(const char *point, int status) {
    if (transactions + 1 == recovery_target && !strcmp(fault, point)) {
        fprintf(stderr, "interrupt %s %d\n", point, recovery_target);
        _Exit(status);
    }
}
#endif
#include "commit_io.h"
#endif

struct sample {
    uint64_t wall, ui_wait, writer_wait;
    uint64_t maintenance_wait;
    long rss, peak;
};
static struct sample start, end;

static uint64_t wait_ns(int tid) {
    char path[96];
    snprintf(path, sizeof path, "/proc/self/task/%d/schedstat", tid);
    FILE *f = fopen(path, "r");
    uint64_t cpu, wait;
    require(f && fscanf(f, "%" SCNu64 " %" SCNu64, &cpu, &wait) == 2, "schedstat");
    fclose(f);
    return wait;
}

static struct sample sample(void) {
    struct sample s = { .wall = now(), .ui_wait = wait_ns(gettid()) };
    int tid = atomic_load(&writer);
    if (tid != gettid()) s.writer_wait = wait_ns(tid);
#ifdef PAGED_PASSIVE
    int worker = atomic_load(&maintenance);
    if (worker) s.maintenance_wait = wait_ns(worker);
#endif
    FILE *f = fopen("/proc/self/status", "r");
    require(f != NULL, "process status");
    char line[256];
    while (fgets(line, sizeof line, f)) {
        if (sscanf(line, "VmRSS: %ld", &s.rss) == 1) continue;
        if (sscanf(line, "VmHWM: %ld", &s.peak) == 1) continue;
    }
    fclose(f);
    require(s.rss > 0 && s.peak > 0, "resident memory");
    return s;
}

// This fixture has one unfiltered writer. Measure disjoint intervals on its
// thread only. Publish the breakdown with the existing atomic COMMIT stamp.
struct phases {
    uint64_t begin, prepare, update, fts, page, commit;
    int updates, postings, markers, prepares;
};
static struct phases phases[N];
static _Thread_local struct phases *active;
static _Thread_local uint64_t page_start;

int __real_sqlite3_prepare_v2(sqlite3 *, const char *, int, sqlite3_stmt **, const char **);
int __wrap_sqlite3_prepare_v2(sqlite3 *db, const char *sql, int n, sqlite3_stmt **stmt, const char **tail) {
    // SQL passed to prepare_v2 is length-delimited, not necessarily NUL-terminated.
    const uint64_t t = active ? now() : 0;
    if (active && n >= 6 && !memcmp(sql, "SELECT", 6) && !page_start) page_start = t;
    if (active && n == 6 && !memcmp(sql, "COMMIT", 6)) {
        require(page_start != 0, "missing page refresh");
        active->page = t - page_start;
        page_start = 0;
    }
    int code = __real_sqlite3_prepare_v2(db, sql, n, stmt, tail);
    if (active && !page_start) {
        active->prepare += now() - t;
        ++active->prepares;
    }
    return code;
}

#define PREFIX(s, prefix) (!strncmp(s, prefix, sizeof(prefix) - 1))
int __real_sqlite3_step(sqlite3_stmt *);
#ifdef PAGED_PASSIVE
#include "passive_worker.h"
#ifdef PAGED_SOAK
// Fault in the recorder before warmup so filling the trace doesn't mimic
// heap growth in the window. No writer has received a key yet.
static void prepare_recorder(void) {
#ifdef PAGED_RECOVERY
    const char *action = getenv("PAGED_RECOVERY_ACTION");
    fault = getenv("PAGED_RECOVERY_POINT");
    require(action && fault && (!strcmp(action, "paste") || !strcmp(action, "undo")) &&
            bg.adaptive && gaps && width == 1, "invalid recovery setup");
    recovery_target = !strcmp(action, "paste") ? 401 : 402;
    fprintf(stderr, "target %s %d\n", action, recovery_target);
#endif
    memset(pushed, 0, sizeof pushed);
    memset(received, 0, sizeof received);
    memset(rows, 0, sizeof rows);
    memset(feedback, 0, sizeof feedback);
    memset(render, 0, sizeof render);
    memset(phases, 0, sizeof phases);
    memset(commit_io, 0, sizeof commit_io);
    memset(waits, 0, sizeof waits);
    memset(decisions, 0, sizeof decisions);
    for (int i = 0; i < N; ++i) {
        atomic_store(&begin[i], 0);
        atomic_store(&committed[i], 0);
    }
}

static void boundary(const char *name, struct sample s) {
    fprintf(stderr, "%s %d %d %" PRIu64 " %" PRIu64 " %ld\n", name, sent, bg.previous,
            s.wall, s.ui_wait + s.writer_wait + s.maintenance_wait, s.rss);
}

static int pause_due(void) {
#ifdef PAGED_RECOVERY
    return sent >= recovery_target - 2;
#elif defined(PAGED_RECLAIM)
    return sent % 100 == 0;
#else
    // One uninterrupted 600-edit run and four 100-edit runs per cycle.
    return sent % 1000 == 0 || (sent % 1000 >= 600 && sent % 100 == 0);
#endif
}
#else
static int pause_due(void) { return sent % 16 == 0; }
#endif
#endif
int __wrap_sqlite3_step(sqlite3_stmt *stmt) {
    const char *sql = sqlite3_sql(stmt);
#ifdef PAGED_PASSIVE
    if (bg.scenario || bg.observe) return scenario_step(stmt, sql);
#endif
    const int opening = sql && !strcmp(sql, "BEGIN IMMEDIATE");
    if (opening) {
        require(transactions < N && !active, "extra transaction");
        if (transactions == 0) check_journal(sqlite3_db_handle(stmt));
        atomic_store(&writer, gettid());
        active = &phases[transactions];
    }
    if (!active || page_start) return __real_sqlite3_step(stmt);
#ifdef PAGED_COMMIT_IO
    if (!strcmp(sql, "COMMIT")) {
        measuring_io = &commit_io[transactions];
#ifdef PAGED_RECOVERY
        interrupt_at("before-commit", 81);
#endif
    }
#endif
    uint64_t t = now();
    if (opening) atomic_store(&begin[transactions], t);
#ifdef PAGED_PASSIVE
    if (opening) before_write(sqlite3_db_handle(stmt));
    int code = bg.hybrid && !bg.background_only ? step_with_pressure(stmt) : __real_sqlite3_step(stmt);
#else
    int code = __real_sqlite3_step(stmt);
#endif
    const uint64_t finish = now(), duration = finish - t;
    if (opening) {
        active->begin = duration;
    } else if (PREFIX(sql, "UPDATE records ")) {
        active->update += duration;
        ++active->updates;
    } else if (PREFIX(sql, "INSERT INTO rsh_fts_records")) {
        active->fts += duration;
        ++active->postings;
    } else if (PREFIX(sql, "INSERT OR REPLACE INTO rsh_fts_ready")) {
        active->fts += duration;
        ++active->markers;
    } else if (!strcmp(sql, "COMMIT")) {
#ifdef PAGED_COMMIT_IO
        measuring_io = NULL;
#endif
        require(code == SQLITE_DONE && transactions < N, "commit");
#ifdef PAGED_RECOVERY
        if (transactions + 1 == recovery_target) {
            require(commit_io[transactions].truncate_to == 33554432, "missing 32 MiB reclaim");
            interrupt_at("after-commit", 85);
        }
#endif
        active->commit = duration;
        active = NULL;
        atomic_store(&committed[transactions], finish);
        ++transactions;
    }
    return code;
}

bool __real_SDL_UpdateWindowSurfaceRects(SDL_Window *, const SDL_Rect *, int);
bool __wrap_SDL_UpdateWindowSurfaceRects(SDL_Window *window, const SDL_Rect *rects, int n) {
    uint64_t t = now();
    bool ok = __real_SDL_UpdateWindowSurfaceRects(window, rects, n);
    uint64_t finish = now();
    if (!running || !ok) return ok;
    // Only the changed rows and the status band qualify. Expose/resize
    // updates cover the full surface and do not imply a committed change.
    int changed = 0, footer = 0;
    for (int i = 0; i < n; ++i) {
        if (rects[i].y >= 176 && rects[i].y < 544) ++changed;
        if (rects[i].y == 544) footer = 1;
    }
    if (!changed && !footer) return ok;
    if (displayed < sent && !feedback[sent - width]) feedback[sent - width] = finish;
    if (changed) {
        require(changed == 8 && displayed < dispatched, "unexpected data frame");
        require(atomic_load(&committed[displayed]) != 0, "frame before commit");
        render[displayed] = finish - t;
        rows[displayed++] = finish;
    }
    return ok;
}

static void report(void) {
    require(dispatched == N, "missing event");
    end = sample();
#ifdef PAGED_SOAK
    boundary("gap", end);
#endif
#ifdef PAGED_PASSIVE
    fprintf(stderr, "maintenance_wait %" PRIu64 "\n", end.maintenance_wait - start.maintenance_wait);
#endif
    fprintf(stderr, "sample %d %d %d %d %" PRIu64 " %" PRIu64 " %" PRIu64 " %ld %ld %ld\n",
            width, WARMUP, GROUPS, atomic_load(&writer) != gettid(), end.wall - start.wall,
            end.ui_wait - start.ui_wait, end.writer_wait - start.writer_wait, start.rss, end.rss, end.peak);
    for (int i = 0; i < N; ++i)
        fprintf(stderr, "key %d %" PRIu64 " %" PRIu64 " %" PRIu64 " %" PRIu64 " %" PRIu64 " %" PRIu64 " %" PRIu64 "\n",
                i, pushed[i], received[i], atomic_load(&begin[i]), atomic_load(&committed[i]),
                rows[i], feedback[i], render[i]);
    for (int i = 0; i < N; ++i) {
        const struct phases *p = &phases[i];
        fprintf(stderr, "phases %d %" PRIu64 " %" PRIu64 " %" PRIu64 " %" PRIu64 " %" PRIu64 " %" PRIu64 " %d %d %d %d\n",
                i, p->begin, p->prepare, p->update, p->fts, p->page, p->commit,
                p->updates, p->postings, p->markers, p->prepares);
#ifdef PAGED_COMMIT_IO
        report_io(i);
#endif
    }
    fprintf(stderr, "timing complete\n");
    fflush(stderr);
}

#ifdef PAGED_RECLAIM
// After the last frame and queue drain, the window owns the connection again.
// A checkpoint from another connection can change the writer's data_version.
static int data_version(void) {
    char value[24] = "";
    require(sqlite3_exec(copy_writer, "PRAGMA data_version", journal_value, value, NULL) == SQLITE_OK
            && *value, "read writer data_version");
    return atoi(value);
}

static void reclaim_idle(void) {
    static int last;
    require(sent > last && displayed == sent && !running && (paused_at == sent || sent == N) &&
            now() - atomic_load(&committed[sent - 1]) >= 150000000 &&
            sqlite3_get_autocommit(copy_writer) && sqlite3_txn_state(copy_writer, "main") == SQLITE_TXN_NONE,
            "reclaim before drained idle");
    last = sent;
    int before = data_version(), frames = -1, copied = -1, rc = -1;
    uint64_t duration = 0;
    if (!strcmp(getenv("PAGED_RECLAIM_POLICY"), "idle")) {
        uint64_t t = now();
        rc = sqlite3_wal_checkpoint_v2(copy_writer, "main", SQLITE_CHECKPOINT_TRUNCATE, &frames, &copied);
        duration = now() - t;
        require(rc == SQLITE_BUSY || (rc == SQLITE_OK && !frames && !copied), "idle TRUNCATE");
    }
    int after = data_version();
    fprintf(stderr, "reclaim %d %d %d %d %d %d %" PRIu64 "\n",
            sent, before, after, rc, frames, copied, duration);
    require(before == after, "idle checkpoint changed writer data_version");
}
#endif

bool __real_SDL_WaitEvent(SDL_Event *);
bool __wrap_SDL_WaitEvent(SDL_Event *event) {
    if (running && displayed == sent) {
        if (sent == N) {
            running = 0;
            report();
#ifdef PAGED_PASSIVE
        } else if (gaps && sent && pause_due() && sent != paused_at) {
            // Untimed control only. Stop injecting keys and leave SDL responsive
            // until the driver sends F9 again. The last row frame is complete.
            paused_at = sent;
            running = 0;
#ifdef PAGED_SOAK
            boundary("gap", sample());
#else
            fprintf(stderr, "gap %d %d\n", sent, bg.previous);
#endif
#endif
        } else {
            if (sent == KEYS * WARMUP) start = sample();
#ifdef PAGED_SOAK
            if (!sent) prepare_recorder();
            else if (sent == KEYS * WARMUP) boundary("span", start);
            else if (sent == paused_at) boundary("span", sample());
#endif
            for (int j = 0; j < width; ++j) {
                SDL_Event key;
                SDL_zero(key);
                key.type = SDL_EVENT_KEY_DOWN;
                key.key.key = keys[sent % KEYS];
                key.key.down = true;
                key.key.repeat = false;
                key.key.mod = SDL_KMOD_LCTRL;
                pushed[sent++] = now();
                require(SDL_PushEvent(&key), "SDL_PushEvent");
            }
        }
    }
    bool ok = __real_SDL_WaitEvent(event);
    if (ok && event->type == SDL_EVENT_KEY_DOWN) {
        uint64_t t = now();
        int resume = 0;
#ifdef PAGED_PASSIVE
        if (!sent) gaps = getenv("PAGED_INPUT_GAPS") != NULL;
        resume = gaps && paused_at == sent;
#endif
#ifdef PAGED_RECLAIM
        if (event->key.key == SDLK_F8) reclaim_idle();
#endif
        if (!running && (!sent || resume) && event->key.key == SDLK_F9) {
            width = getenv("RSH_BENCH_BURST") ? KEYS : 1;
            running = 1;
        } else if (running) {
            require(!event->key.repeat && dispatched < sent && event->key.key == keys[dispatched % KEYS], "unexpected key");
            received[dispatched++] = t;
        }
    }
    return ok;
}
