/* Writes crates/projrs-core/tests/geodesic_points.txt with upstream's own
 * geodesic.c. Compile this file together with PROJ/src/geodesic.c and -lm.
 *
 * I ellipsoid lat1 lon1 lat2 lon2 | arc s12 azi1 azi2 m12 M12 M21 S12
 * D ellipsoid mode lat1 lon1 azi1 s12_a12 | lat2 lon2 azi2 s12 m12 M12 M21 S12 a12
 * Mode: 1 takes an arc length, 2 leaves the longitude unrolled. */
#include "geodesic.h"
#include <math.h>
#include <stdint.h>
#include <stdio.h>

static uint64_t state = 88172645463325252ULL;

static double next(void) {
    state ^= state << 13;
    state ^= state >> 7;
    state ^= state << 17;
    return (double)(state >> 11) / 9007199254740992.0;
}

static void show(const double *values, int count) {
    for (int i = 0; i < count; i++)
        printf(" %.17g", values[i]);
}

int main(void) {
    const double shapes[][2] = {{6378137, 1 / 298.257223563}, {6371000, 0},
                                {6.4e6, -1 / 150.0},          {6.4e6, 0.1},
                                {6.4e6, -0.01}};
    const double latitudes[] = {0, 90, -90, 30, 1e-10, 91};
    for (int e = 0; e < 5; e++) {
        struct geod_geodesic g;
        geod_init(&g, shapes[e][0], shapes[e][1]);
        for (int i = 0; i < 60; i++) {
            double in[4] = {180 * next() - 90, 360 * next() - 180,
                            180 * next() - 90, 360 * next() - 180};
            double out[9];
            if (i % 5 == 0)
                in[0] = latitudes[i / 5 % 6];
            if (i % 2 == 0) { /* nearly antipodal */
                in[2] = -in[0] + (next() - .5) * 1e-2;
                in[3] = in[1] + 180 + (next() - .5) * 1.5;
            }
            out[0] = geod_geninverse(&g, in[0], in[1], in[2], in[3], out + 1,
                                     out + 2, out + 3, out + 4, out + 5,
                                     out + 6, out + 7);
            printf("I %d", e);
            show(in, 4);
            printf(" |");
            show(out, 8);
            puts("");
            int mode = i % 4;
            in[2] = 360 * next() - 180;
            in[3] = mode & 1 ? 800 * (next() - .5) : 4e7 * (next() - .5);
            out[8] = geod_gendirect(
                &g, in[0], in[1], in[2],
                (mode & 1 ? GEOD_ARCMODE : 0) | (mode & 2 ? GEOD_LONG_UNROLL : 0),
                in[3], out, out + 1, out + 2, out + 3, out + 4, out + 5,
                out + 6, out + 7);
            printf("D %d %d", e, mode);
            show(in, 4);
            printf(" |");
            show(out, 9);
            puts("");
        }
    }
    return 0;
}
