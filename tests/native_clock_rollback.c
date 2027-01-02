// Explicit CMake target clock_rollback_probe. No game or fixture required.
// Compile the bridge into this test alone to replace a core callback locally.
#include "../native/bridge.c"
#include <stdio.h>

#define CHECK(ok) do { if (!(ok)) { fprintf(stderr, "Clock rollback check failed at line %d\n", __LINE__); return 1; } } while (0)

static bool (*restore)(struct mCore*, const void*, size_t, bool);
static size_t (*clone_save)(struct mCore*, void**);
static unsigned attempts;
static int bad_readback;

/* Fail after the core has taken the incoming state and SRAM. On the second
 * attempt let it roll back. Optionally lie about a successful write by
 * returning mismatched SRAM on the subsequent verification read. */
static bool cut_after_write(struct mCore* core, const void* save, size_t n, bool writeback) {
    ++attempts;
    return restore(core, save, n, writeback) && attempts > 1;
}

static size_t read_back(struct mCore* core, void** out) {
    size_t n = clone_save(core, out);
    if (bad_readback && attempts == 2 && n && *out) ((unsigned char*)*out)[0] ^= 1;
    return n;
}

int main(void) {
    /* Our own two-byte loop, CGB MBC3 + RTC + 32 KiB SRAM. */
    static unsigned char rom[0x200000], save[0x8000], state[0x11800], before[0x11800];
    static unsigned char current[0x11800], checked[0x8000];
    static uint16_t keys[120];
    unsigned char meta[CLOCK_BYTES], prior[CLOCK_BYTES], after[CLOCK_BYTES];
    rom[0x100] = 0x18;
    rom[0x101] = 0xfe;
    memcpy(rom + 0x134, "CLOCKPROBE", 10);
    rom[0x143] = 0x80;
    rom[0x147] = 0x10;
    rom[0x148] = 6;
    rom[0x149] = 3;
    for (size_t i = 0x134; i < 0x14d; ++i) rom[0x14d] -= rom[i] + 1;
    struct pb_runtime* r = pb_clock_open_v1(rom, sizeof(rom), save, sizeof(save),
                                             PB_HEADLESS, NULL, 0, 0);
    CHECK(r && pb_run(r, keys, 120, NULL, 0));
    CHECK(pb_clock_capture_v1(r, state, sizeof(state), meta, sizeof(meta)));
    CHECK(pb_save(r, save, sizeof(save)));
    pb_destroy(r);

    /* The target has origin 0, the current state has origin 120. */
    r = pb_clock_open_v1(rom, sizeof(rom), save, sizeof(save),
                         PB_HEADLESS, meta, sizeof(meta), 120);
    CHECK(r && pb_run(r, keys, 90, NULL, 0));
    CHECK(pb_clock_capture_v1(r, before, sizeof(before), prior, sizeof(prior)));
    CHECK(read_le32(prior + 4) == 210);
    /* A successful rollback must replace the target SRAM as well. */
    static unsigned char incoming[sizeof(save)];
    memcpy(incoming, save, sizeof(save));
    incoming[0] ^= 0x55;
    restore = r->core->savedataRestore;
    clone_save = r->core->savedataClone;
    r->core->savedataRestore = cut_after_write;
    r->core->savedataClone = read_back;
    CHECK(!pb_clock_load_v1(r, state, sizeof(state), incoming, sizeof(incoming), meta, sizeof(meta), 120));
    CHECK(attempts == 2);
    CHECK(pb_clock_capture_v1(r, current, sizeof(current), after, sizeof(after)));
    CHECK(!memcmp(prior, after, sizeof(prior)) && !memcmp(before, current, sizeof(before)));
    CHECK(pb_save(r, checked, sizeof(checked)) && !memcmp(checked, save, sizeof(save)));
    CHECK(pb_run(r, keys, 1, NULL, 0));

    attempts = 0;
    bad_readback = 1;
    CHECK(!pb_clock_load_v1(r, state, sizeof(state), incoming, sizeof(incoming), meta, sizeof(meta), 120));
    CHECK(attempts == 2);
    CHECK(!pb_save(r, checked, sizeof(checked)) && !pb_run(r, keys, 1, NULL, 0));
    CHECK(!pb_read_memory(r, current, PB_WRAM_BYTES + PB_HRAM_BYTES));
    CHECK(!pb_clock_capture_v1(r, current, sizeof(current), after, sizeof(after)));
    CHECK(!pb_clock_load_v1(r, state, sizeof(state), incoming, sizeof(incoming), meta, sizeof(meta), 120));
    pb_destroy(r);
    puts("Verified clock rollback and refusal after failed readback");
    return 0;
}
