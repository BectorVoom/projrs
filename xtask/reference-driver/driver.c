/* Evaluates PROJ operations for `cargo xtask gen-reference`.
 *
 * Input, one command per line:
 *   V                      print build information
 *   F <definition>         use <definition> in the forward direction
 *   I <definition>         use <definition> in the inverse direction
 *   P <x> <y>              transform a point with z = 0 and t = 0
 *   Q <x> <y> <z> <t>      transform a point in four dimensions
 * Output for P: <x> <y> <errno>, and for Q: <x> <y> <z> <t> <errno>.
 * Coordinates are the 16 hexadecimal digits of the IEEE 754 bits, so no
 * precision is lost.
 */
#include <gnu/libc-version.h>
#include <inttypes.h>
#include <stdio.h>
#include <string.h>

#include "proj.h"

static double from_bits(uint64_t bits) {
    double value;
    memcpy(&value, &bits, sizeof value);
    return value;
}

static uint64_t to_bits(double value) {
    uint64_t bits;
    /* One spelling for NaN: its sign and payload carry no meaning. */
    if (value != value)
        return UINT64_C(0x7ff8000000000000);
    memcpy(&bits, &value, sizeof bits);
    return bits;
}

int main(void) {
    char line[4096];
    PJ_CONTEXT *ctx = proj_context_create();
    PJ *op = NULL;
    PJ_DIRECTION direction = PJ_FWD;

    proj_log_level(ctx, PJ_LOG_NONE);
    while (fgets(line, sizeof line, stdin)) {
        line[strcspn(line, "\n")] = '\0';
        if (line[0] == 'V') {
            printf("proj %s; gcc %s; glibc %s\n", proj_info().release,
                   __VERSION__, gnu_get_libc_version());
        } else if (line[0] == 'F' || line[0] == 'I') {
            direction = line[0] == 'F' ? PJ_FWD : PJ_INV;
            proj_destroy(op);
            op = proj_create(ctx, line + 2);
            if (!op) {
                fprintf(stderr, "cannot create `%s`: errno %d\n", line + 2,
                        proj_context_errno(ctx));
                return 1;
            }
        } else if (line[0] == 'P' && op) {
            uint64_t x, y;
            if (sscanf(line + 2, "%" SCNx64 " %" SCNx64, &x, &y) != 2) {
                fprintf(stderr, "bad point `%s`\n", line);
                return 1;
            }
            proj_errno_reset(op);
            PJ_COORD out = proj_trans(
                op, direction, proj_coord(from_bits(x), from_bits(y), 0, 0));
            printf("%016" PRIx64 " %016" PRIx64 " %d\n", to_bits(out.v[0]),
                   to_bits(out.v[1]), proj_errno(op));
        } else if (line[0] == 'Q' && op) {
            uint64_t in[4];
            if (sscanf(line + 2,
                       "%" SCNx64 " %" SCNx64 " %" SCNx64 " %" SCNx64, &in[0],
                       &in[1], &in[2], &in[3]) != 4) {
                fprintf(stderr, "bad point `%s`\n", line);
                return 1;
            }
            proj_errno_reset(op);
            PJ_COORD out = proj_trans(
                op, direction,
                proj_coord(from_bits(in[0]), from_bits(in[1]), from_bits(in[2]),
                           from_bits(in[3])));
            printf("%016" PRIx64 " %016" PRIx64 " %016" PRIx64 " %016" PRIx64
                   " %d\n",
                   to_bits(out.v[0]), to_bits(out.v[1]), to_bits(out.v[2]),
                   to_bits(out.v[3]), proj_errno(op));
        } else {
            fprintf(stderr, "bad command `%s`\n", line);
            return 1;
        }
    }
    proj_destroy(op);
    proj_context_destroy(ctx);
    return 0;
}
