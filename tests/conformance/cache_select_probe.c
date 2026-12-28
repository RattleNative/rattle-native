// Only the protocol build pauses between ranges. The timed build uses
// cache_pressure.c, just like both control readers.
#include "cache_scan_probe.c"

void select_checkpoint(void) {
    checkpoint("sample", current, &latest);
}
