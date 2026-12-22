// Built only into the private test image. Pause generation 1 at a known
// point, until a newer request or shutdown invalidates it. A deadline
// turns a missing cancellation into a test failure instead of a hung build.
#include <poll.h>
#include <stdatomic.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

static void checkpoint(const char *stage, uint64_t generation, _Atomic uint64_t *latest) {
    static int paused;
    const char *mode = getenv("PAGED_PROBE");
    if (generation != 1 || !mode || strcmp(stage, mode) || paused) return;
    paused = 1;
    fprintf(stderr, "paused %s\n", stage);
    if (getenv("PAGED_RELEASE_ON_INPUT")) {
        struct pollfd fd = { .fd = STDIN_FILENO, .events = POLLIN };
        if (poll(&fd, 1, 10000) != 1 || getchar() != 'r') exit(3);
        fprintf(stderr, "released %s\n", stage);
        return;
    }
    for (int i = 0; i < 10000; ++i) {
        if (atomic_load(latest) != generation) {
            fprintf(stderr, "released %s\n", stage);
            return;
        }
        usleep(1000);
    }
    exit(3);
}

#define PAGED_PROBE
#include "../../runtime/rattle/paging/progress.c"
#include "test_journal.h"

// Linker interposition is confined to this test host. The Rattle object is
// identical. Stop immediately before SQLite attempts the first COMMIT.
int __real_sqlite3_step(sqlite3_stmt *statement);
int __wrap_sqlite3_step(sqlite3_stmt *statement) {
    static _Thread_local int configured;
    const char *sql = sqlite3_sql(statement);
    if (!configured && sql && !strcmp(sql, "BEGIN IMMEDIATE") && getenv("PAGED_TEST_JOURNAL")) {
        check_journal(sqlite3_db_handle(statement));
        configured = 1;
    }
    if (sql && !strcmp(sql, "COMMIT")) checkpoint("commit", 1, &latest);
    return __real_sqlite3_step(statement);
}

// Faults apply only to app-defined wakeups in the isolated test image.
#include <SDL3/SDL.h>
bool __real_SDL_PushEvent(SDL_Event *event);
bool __wrap_SDL_PushEvent(SDL_Event *event) {
    const char *fault = getenv("PAGED_WAKE_FAULT");
    if (event->type >= SDL_EVENT_USER && fault) {
        if (!strcmp(fault, "lost")) return false;
        if (!strcmp(fault, "duplicate")) {
            SDL_Event copy = *event;
            if (!__real_SDL_PushEvent(&copy)) exit(4);
        }
    }
    return __real_SDL_PushEvent(event);
}
