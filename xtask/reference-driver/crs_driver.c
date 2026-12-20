/* Writes every current CRS of one authority for `cargo xtask gen-reference`.
 *
 * Usage: crs_driver <proj.db> <authority>
 * Output: for each CRS, the code, the WKT2:2019 text, and the PROJJSON text,
 * each followed by a zero byte. A missing text is empty.
 */
#include <stdio.h>

#include "proj.h"

static void write_field(const char *text) {
    if (text)
        fputs(text, stdout);
    fputc('\0', stdout);
}

int main(int argc, char **argv) {
    if (argc != 3) {
        fprintf(stderr, "usage: crs_driver <proj.db> <authority>\n");
        return 1;
    }
    PJ_CONTEXT *ctx = proj_context_create();
    if (!proj_context_set_database_path(ctx, argv[1], NULL, NULL)) {
        fprintf(stderr, "cannot open %s\n", argv[1]);
        return 1;
    }
    int count = 0;
    /* Without parameters, deprecated entries are left out. */
    PROJ_CRS_INFO **list =
        proj_get_crs_info_list_from_database(ctx, argv[2], NULL, &count);
    if (!list || count == 0) {
        fprintf(stderr, "no CRS for %s\n", argv[2]);
        return 1;
    }
    for (int i = 0; i < count; i++) {
        PJ *crs = proj_create_from_database(ctx, argv[2], list[i]->code,
                                            PJ_CATEGORY_CRS, 0, NULL);
        if (!crs) {
            fprintf(stderr, "cannot create %s:%s\n", argv[2], list[i]->code);
            return 1;
        }
        write_field(list[i]->code);
        write_field(proj_as_wkt(ctx, crs, PJ_WKT2_2019, NULL));
        write_field(proj_as_projjson(ctx, crs, NULL));
        proj_destroy(crs);
    }
    proj_crs_info_list_destroy(list);
    proj_context_destroy(ctx);
    return 0;
}
