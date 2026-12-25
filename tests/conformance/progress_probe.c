#include "query_probe.c"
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
