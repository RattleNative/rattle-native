// Test-only clocks for one search per producer. Print only after the span ends.
#define _GNU_SOURCE
#include "cache_pressure.c"

enum { PHASES = 9 };
static struct {
    uint64_t calls, wall, cpu, longest, start;
} phase[PHASES];
static unsigned active = PHASES;
static uint64_t previous, previous_cpu;

void cold_register(void) {
    fprintf(stderr, "cold tid %ld %ld\n", (long)getpid(), (long)gettid());
}

void cold_phase(uint64_t next) {
    uint64_t now = nanos(CLOCK_MONOTONIC);
    uint64_t used = nanos(CLOCK_THREAD_CPUTIME_ID);
    if (next > PHASES || (active == PHASES && next != 0)) abort();
    if (active < PHASES) {
        uint64_t elapsed = now - previous;
        phase[active].calls++;
        phase[active].wall += elapsed;
        phase[active].cpu += used - previous_cpu;
        if (elapsed > phase[active].longest) {
            phase[active].longest = elapsed;
            phase[active].start = previous;
        }
    }
    previous = now;
    previous_cpu = used;
    active = next;
}

void cold_report(void) {
    if (active != PHASES) abort();
    for (unsigned i = 0; i < PHASES; ++i) {
        fprintf(stderr, "cold phase %u %lu %lu %lu %lu %lu\n", i,
                (unsigned long)phase[i].calls, (unsigned long)phase[i].wall,
                (unsigned long)phase[i].cpu, (unsigned long)phase[i].start,
                (unsigned long)phase[i].longest);
    }
}
