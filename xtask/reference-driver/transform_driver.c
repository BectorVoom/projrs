/* Transforms points between pairs of CRSs for `cargo xtask gen-reference`.
 *
 * Input: one pair per line, `source<tab>target`.
 * Output: for each pair the line `# source<tab>target<tab>count`, and then
 * `count` lines with the coordinates in the source CRS, the name of the
 * operation, its result, and the result of going back from there. Coordinates
 * are the bits of three numbers, or `-` after a failure. The time is always
 * 2010.5. The count is `-` if there is no transformation. No grids are there.
 */
#include <inttypes.h>
#include <math.h>
#include <stdio.h>
#include <string.h>

#include "proj.h"

#define POINTS 4

struct area {
    double west, south, east, north;
};

static struct area area_of(PJ_CONTEXT *ctx, PJ *crs) {
    struct area area = {-180, -90, 180, 90};
    double w, s, e, n;
    if (proj_get_area_of_use(ctx, crs, &w, &s, &e, &n, NULL) && w > -1000 &&
        w < e) {
        area = (struct area){w, s, e, n};
    }
    return area;
}

static void print(PJ_COORD c) {
    if (c.xyzt.x == HUGE_VAL) {
        printf("-");
        return;
    }
    for (int i = 0; i < 3; i++) {
        uint64_t bits;
        memcpy(&bits, &c.v[i], sizeof bits);
        printf(i ? " %016" PRIx64 : "%016" PRIx64, bits);
    }
}

int main(void) {
    PJ_CONTEXT *ctx = proj_context_create();
    proj_log_level(ctx, PJ_LOG_NONE);
    char line[512];
    while (fgets(line, sizeof line, stdin)) {
        line[strcspn(line, "\n")] = '\0';
        char *target_id = strchr(line, '\t');
        if (!target_id) {
            fprintf(stderr, "not a pair: %s\n", line);
            return 1;
        }
        *target_id++ = '\0';
        PJ *source = proj_create(ctx, line);
        PJ *target = proj_create(ctx, target_id);
        if (!source || !target) {
            fprintf(stderr, "unknown CRS: %s or %s\n", line, target_id);
            return 1;
        }
        struct area a = area_of(ctx, source);
        struct area b = area_of(ctx, target);
        struct area both = {fmax(a.west, b.west), fmax(a.south, b.south),
                            fmin(a.east, b.east), fmin(a.north, b.north)};
        if (both.west < both.east && both.south < both.north) {
            a = both;
        }
        PJ *start = proj_create_crs_to_crs(ctx, "OGC:CRS84", line, NULL);
        PJ *P = proj_create_crs_to_crs(ctx, line, target_id, NULL);
        /* Three points inside the area, and one that is west of it. */
        const double places[POINTS][2] = {
            {0.5, 0.5}, {0.1, 0.2}, {0.9, 0.7}, {-0.6, 0.4}};
        PJ_COORD points[POINTS];
        int count = 0;
        for (int i = 0; P && start && i < POINTS; i++) {
            double x = a.west + places[i][0] * (a.east - a.west);
            double y = a.south + places[i][1] * (a.north - a.south);
            PJ_COORD c =
                proj_trans(start, PJ_FWD, proj_coord(x, y, 50, 2010.5));
            if (isfinite(c.xyzt.x) && isfinite(c.xyzt.y) &&
                isfinite(c.xyzt.z)) {
                points[count++] = c;
            }
        }
        if (P) {
            printf("# %s\t%s\t%d\n", line, target_id, count);
        } else {
            printf("# %s\t%s\t-\n", line, target_id);
        }
        for (int i = 0; i < count; i++) {
            PJ_COORD c = points[i];
            c.xyzt.t = 2010.5;
            print(c);
            c = proj_trans(P, PJ_FWD, c);
            PJ *used = proj_trans_get_last_used_operation(P);
            const char *name = used ? proj_get_name(used) : NULL;
            printf("\t%s\t", name ? name : "-");
            proj_destroy(used);
            print(c);
            printf("\t");
            if (c.xyzt.x != HUGE_VAL) {
                c.xyzt.t = 2010.5;
                c = proj_trans(P, PJ_INV, c);
            }
            print(c);
            printf("\n");
        }
        proj_destroy(start);
        proj_destroy(P);
        proj_destroy(source);
        proj_destroy(target);
    }
    proj_context_destroy(ctx);
    return 0;
}
