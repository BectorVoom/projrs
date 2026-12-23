/* Writes GeoTIFF grids with libtiff, for the tests of the reader in projrs-grids.
 *
 * The name of a file says how its values are stored:
 * <type>-<compression>-<predictor>-<s: strips, t: tiles><c: contiguous, p: planar>-<l, b>
 * for little or big endian. All have 40 x 30 nodes and 3 samples, or 20 samples if the
 * name ends in -many. The value in column x, row y (from the north), and sample s is
 * 1000 s + 40 y + x, plus 0.25 for floating-point types.
 *
 * In scaled.tif, 5 stands for no data, and the metadata have an offset of 100 and a scale
 * of 0.5 for the first sample.
 */
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include <tiffio.h>

enum { WIDTH = 40, HEIGHT = 30, TILE = 16, ROWS = 7 };

static const TIFFFieldInfo geo_tags[] = {
    {33550, -1, -1, TIFF_DOUBLE, FIELD_CUSTOM, 1, 1, (char *)"GeoPixelScale"},
    {33922, -1, -1, TIFF_DOUBLE, FIELD_CUSTOM, 1, 1, (char *)"GeoTiePoints"},
    {42112, -1, -1, TIFF_ASCII, FIELD_CUSTOM, 1, 0, (char *)"GDALMetadata"},
    {42113, -1, -1, TIFF_ASCII, FIELD_CUSTOM, 1, 0, (char *)"GDALNoData"},
};

static void check(int is_good, const char *what) {
    if (!is_good) {
        fprintf(stderr, "cannot write %s\n", what);
        exit(1);
    }
}

static size_t put(unsigned char *target, const char *type, double value) {
    if (!strcmp(type, "f32")) {
        float number = (float)value;
        memcpy(target, &number, 4);
        return 4;
    }
    if (!strcmp(type, "f64")) {
        memcpy(target, &value, 8);
        return 8;
    }
    if (!strcmp(type, "i32")) {
        int32_t number = (int32_t)value;
        memcpy(target, &number, 4);
        return 4;
    }
    int16_t number = (int16_t)value;
    memcpy(target, &number, 2);
    return 2;
}

static void write_file(const char *folder, const char *type, const char *compression,
                       int predictor, int is_tiled, int is_planar, char order, int samples) {
    char path[512];
    snprintf(path, sizeof path, "%s/%s-%s-%d-%c%c-%c%s.tif", folder, type, compression,
             predictor, is_tiled ? 't' : 's', is_planar ? 'p' : 'c', order,
             samples > 3 ? "-many" : "");
    int is_scaled = samples == 1;
    if (is_scaled)
        snprintf(path, sizeof path, "%s/scaled.tif", folder);
    const char mode[] = {'w', order, 0};
    TIFF *tiff = TIFFOpen(path, mode);
    check(tiff != NULL, path);
    TIFFMergeFieldInfo(tiff, geo_tags, 4);
    int is_float = type[0] == 'f';
    int bits = atoi(type + 1);
    TIFFSetField(tiff, TIFFTAG_IMAGEWIDTH, WIDTH);
    TIFFSetField(tiff, TIFFTAG_IMAGELENGTH, HEIGHT);
    TIFFSetField(tiff, TIFFTAG_SAMPLESPERPIXEL, samples);
    TIFFSetField(tiff, TIFFTAG_BITSPERSAMPLE, bits);
    TIFFSetField(tiff, TIFFTAG_SAMPLEFORMAT, is_float ? SAMPLEFORMAT_IEEEFP : SAMPLEFORMAT_INT);
    TIFFSetField(tiff, TIFFTAG_PHOTOMETRIC, PHOTOMETRIC_MINISBLACK);
    TIFFSetField(tiff, TIFFTAG_PLANARCONFIG,
                 is_planar ? PLANARCONFIG_SEPARATE : PLANARCONFIG_CONTIG);
    int method = !strcmp(compression, "lzw")       ? COMPRESSION_LZW
                 : !strcmp(compression, "deflate") ? COMPRESSION_ADOBE_DEFLATE
                                                   : COMPRESSION_NONE;
    TIFFSetField(tiff, TIFFTAG_COMPRESSION, method);
    if (method != COMPRESSION_NONE)
        TIFFSetField(tiff, TIFFTAG_PREDICTOR, predictor);
    const double scale[] = {1, 1, 0};
    const double point[] = {0, 0, 0, 0, HEIGHT - 1, 0};
    TIFFSetField(tiff, 33550, 3, scale);
    TIFFSetField(tiff, 33922, 6, point);
    if (is_scaled) {
        TIFFSetField(tiff, 42112,
                     "<GDALMetadata><Item name=\"OFFSET\" sample=\"0\" role=\"offset\">100</Item>"
                     "<Item name=\"SCALE\" sample=\"0\" role=\"scale\">0.5</Item></GDALMetadata>");
        TIFFSetField(tiff, 42113, "5");
    }
    if (is_tiled) {
        TIFFSetField(tiff, TIFFTAG_TILEWIDTH, TILE);
        TIFFSetField(tiff, TIFFTAG_TILELENGTH, TILE);
    } else {
        TIFFSetField(tiff, TIFFTAG_ROWSPERSTRIP, ROWS);
    }

    int block_width = is_tiled ? TILE : WIDTH, block_height = is_tiled ? TILE : ROWS;
    int in_block = is_planar ? 1 : samples;
    unsigned char *buffer = malloc((size_t)block_width * block_height * in_block * 8);
    check(buffer != NULL, "a block");
    int block = 0;
    for (int plane = 0; plane < (is_planar ? samples : 1); plane++) {
        for (int top = 0; top < HEIGHT; top += block_height) {
            for (int left = 0; left < WIDTH; left += block_width) {
                int rows = block_height;
                if (!is_tiled && top + rows > HEIGHT)
                    rows = HEIGHT - top;
                size_t size = 0;
                for (int y = top; y < top + rows; y++)
                    for (int x = left; x < left + block_width; x++)
                        for (int s = plane; s < plane + in_block; s++)
                            size += put(buffer + size, type,
                                        1000 * s + 40 * y + x + (is_float ? 0.25 : 0));
                /* For this predictor, libtiff 4.7.0 swaps the bytes of big-endian files when
                 * it writes, but not when it reads. So swap them here once more. */
                if (method != COMPRESSION_NONE && predictor == 3 && order == 'b') {
                    if (bits == 64)
                        TIFFSwabArrayOfDouble((double *)buffer, size / 8);
                    else
                        TIFFSwabArrayOfFloat((float *)buffer, size / 4);
                }
                tmsize_t written = is_tiled
                                       ? TIFFWriteEncodedTile(tiff, block, buffer, size)
                                       : TIFFWriteEncodedStrip(tiff, block, buffer, size);
                check(written >= 0, path);
                block++;
            }
        }
    }
    TIFFClose(tiff);

    /* The first value, as libtiff reads it. */
    tiff = TIFFOpen(path, "r");
    check(tiff != NULL, path);
    size_t whole = (size_t)block_width * block_height * in_block * (bits / 8);
    tmsize_t read = is_tiled ? TIFFReadEncodedTile(tiff, 0, buffer, whole)
                             : TIFFReadEncodedStrip(tiff, 0, buffer, whole);
    unsigned char first[8];
    size_t bytes = put(first, type, is_float ? 0.25 : 0);
    check(read > 0 && !memcmp(first, buffer, bytes), path);
    free(buffer);
    TIFFClose(tiff);
}

int main(int count, char **arguments) {
    check(count == 2, "without a folder");
    const char *folder = arguments[1];
    for (int kind = 0; kind < 8; kind++) {
        int is_tiled = kind & 1, is_planar = (kind >> 1) & 1;
        char order = kind & 4 ? 'b' : 'l';
        write_file(folder, "f32", "lzw", 3, is_tiled, is_planar, order, 3);
        write_file(folder, "f32", "deflate", 2, is_tiled, is_planar, order, 3);
    }
    for (int kind = 0; kind < 2; kind++) {
        char order = kind ? 'b' : 'l';
        write_file(folder, "f32", "none", 1, 1, 1, order, 3);
        write_file(folder, "f64", "deflate", 3, 1, 0, order, 3);
        write_file(folder, "f64", "lzw", 2, 0, 0, order, 3);
        write_file(folder, "i16", "lzw", 2, 1, 0, order, 3);
        write_file(folder, "i16", "deflate", 1, 0, 1, order, 3);
        write_file(folder, "i32", "lzw", 1, 0, 0, order, 3);
        write_file(folder, "i32", "deflate", 2, 1, 1, order, 3);
        write_file(folder, "f32", "deflate", 3, 0, 0, order, 20);
    }
    write_file(folder, "i16", "none", 1, 0, 0, 'l', 1);
    return 0;
}
