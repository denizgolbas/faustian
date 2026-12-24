/* C ABI of faustian-net (S17 spike). See src/ffi.rs. */
#ifndef FNET_H
#define FNET_H
#include <stdbool.h>

/* Dial a probe listener, stream for `secs`, return a JSON report.
   Blocks the calling thread. Free the result with fnet_string_free. */
char *fnet_probe_dial(const char *endpoint_id, double secs, bool relay_only);
void fnet_string_free(char *s);

#endif
