/* Writes the operations between pairs of CRSs for `cargo xtask gen-reference`.
 *
 * Input: one pair per line, `source<tab>target`.
 * Output: for each pair the line `# source<tab>target<tab>count`, and then a
 * line `name<tab>PROJ string` for each operation, in the order of upstream.
 * Grids are used as if all were available.
 */
#include <stdio.h>
#include <string.h>

#include "proj.h"

int main(void) {
    PJ_CONTEXT *ctx = proj_context_create();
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
        PJ_OPERATION_FACTORY_CONTEXT *options =
            proj_create_operation_factory_context(ctx, NULL);
        proj_operation_factory_context_set_spatial_criterion(
            ctx, options, PROJ_SPATIAL_CRITERION_PARTIAL_INTERSECTION);
        proj_operation_factory_context_set_grid_availability_use(
            ctx, options, PROJ_GRID_AVAILABILITY_IGNORED);
        PJ_OBJ_LIST *list =
            proj_create_operations(ctx, source, target, options);
        int count = list ? proj_list_get_count(list) : -1;
        if (count < 0) {
            fprintf(stderr, "no operations: %s to %s\n", line, target_id);
            return 1;
        }
        printf("# %s\t%s\t%d\n", line, target_id, count);
        for (int i = 0; i < count; i++) {
            PJ *operation = proj_list_get(ctx, list, i);
            const char *text =
                proj_as_proj_string(ctx, operation, PJ_PROJ_5, NULL);
            printf("%s\t%s\n", proj_get_name(operation), text ? text : "-");
            proj_destroy(operation);
        }
        proj_list_destroy(list);
        proj_operation_factory_context_destroy(options);
        proj_destroy(source);
        proj_destroy(target);
    }
    proj_context_destroy(ctx);
    return 0;
}
