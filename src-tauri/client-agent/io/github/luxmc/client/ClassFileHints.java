package io.github.luxmc.client;

public final class ClassFileHints {
    public static final class Hint {
        private final byte[] value;
        private final int[] skips = new int[256];
        public Hint(String text) {
            value = text.getBytes(java.nio.charset.StandardCharsets.US_ASCII);
            if (value.length == 0) throw new IllegalArgumentException("Empty hint");
            java.util.Arrays.fill(skips, value.length);
            for (int index = 0; index < value.length - 1; index++) skips[value[index] & 255] = value.length - index - 1;
        }
    }

    // Every marker any transformer gates on, as bits of one mask. The first
    // transformer to see a class computes the mask in a single constant-pool
    // walk; the others reuse it through the identity cache in mask(), instead
    // of each re-walking the whole pool per marker (previously up to four
    // walks per class: one for P2P, three for LAN discovery).
    public static final int KEY_PAIR = 1;
    public static final int PROFILE = 2;
    public static final int SERVING = 4;
    public static final int PUBLISHED = 8;
    public static final int STARTED = 16;
    public static final int ZIP = 32;
    public static final int P2P = KEY_PAIR | PROFILE;
    public static final int LAN = SERVING | PUBLISHED | STARTED;
    private static final int ALL = P2P | LAN | ZIP;
    private static final String[] MARKERS = {
        "java/security/KeyPair", "com/mojang/authlib/GameProfile",
        "Started serving on", "Published LAN server on port", "Started on ",
        "java/util/zip/ZipFile"
    };
    private static final int[] BITS = { KEY_PAIR, PROFILE, SERVING, PUBLISHED, STARTED, ZIP };
    // Boyer-Moore-Horspool generalized to the marker set, with the window
    // sized by the shortest marker: at each alignment only the byte at the
    // window end is read. CANDIDATE[byte] is the mask of markers that could
    // start at this alignment (their byte at window-end position matches);
    // SHIFT[byte] is how far the window may advance without skipping an
    // occurrence, from the rightmost occurrence of the byte before the
    // window-end position in any marker. Most alignments just shift.
    private static final byte[][] MARKER_BYTES = new byte[MARKERS.length][];
    private static final int[] CANDIDATE = new int[256];
    private static final int[] SHIFT = new int[256];
    private static final int WINDOW;
    static {
        int window = Integer.MAX_VALUE;
        for (int m = 0; m < MARKERS.length; m++) {
            MARKER_BYTES[m] = MARKERS[m].getBytes(java.nio.charset.StandardCharsets.US_ASCII);
            window = Math.min(window, MARKER_BYTES[m].length);
        }
        WINDOW = window;
        java.util.Arrays.fill(SHIFT, window);
        for (int m = 0; m < MARKERS.length; m++) {
            byte[] marker = MARKER_BYTES[m];
            CANDIDATE[marker[window - 1] & 255] |= BITS[m];
            for (int i = 0; i < window - 1; i++) {
                int c = marker[i] & 255;
                SHIFT[c] = Math.min(SHIFT[c], window - 1 - i);
            }
        }
    }

    private static final class Cached {
        java.lang.ref.WeakReference<byte[]> bytes;
        int mask;
    }
    private static final ThreadLocal<Cached> LAST = new ThreadLocal<Cached>() {
        protected Cached initialValue() { return new Cached(); }
    };

    // Transformers for one class run sequentially on the class-loading thread
    // with the same byte[] (a transformer that rewrites returns a new array,
    // which simply misses the cache), so remembering the last array by
    // identity is exact. The weak reference retains nothing after loading.
    public static int mask(byte[] bytes) {
        if (bytes == null) return 0;
        Cached cached = LAST.get();
        java.lang.ref.WeakReference<byte[]> seen = cached.bytes;
        if (seen != null && seen.get() == bytes) return cached.mask;
        int mask = scan(bytes);
        cached.bytes = new java.lang.ref.WeakReference<byte[]>(bytes);
        cached.mask = mask;
        return mask;
    }

    // Same walk and same malformed-input semantics as contains() below: a
    // marker counts only inside a single Utf8 entry reached before any
    // truncation or unknown tag, and the scan stops as soon as every marker
    // has been found.
    private static int scan(byte[] bytes) {
        if (bytes.length < 10 || bytes[0] != (byte)0xca || bytes[1] != (byte)0xfe || bytes[2] != (byte)0xba || bytes[3] != (byte)0xbe) return 0;
        int count = ((bytes[8] & 255) << 8) | (bytes[9] & 255);
        int offset = 10;
        int found = 0;
        for (int index = 1; index < count; index++) {
            if (offset >= bytes.length) return found;
            int tag = bytes[offset++] & 255;
            int length;
            switch (tag) {
                case 1:
                    if (offset + 2 > bytes.length) return found;
                    length = ((bytes[offset] & 255) << 8) | (bytes[offset + 1] & 255);
                    offset += 2;
                    if (offset + length > bytes.length) return found;
                    if (length >= WINDOW) {
                        int end = offset + length;
                        int lastStart = end - WINDOW;
                        for (int i = offset; i <= lastStart;) {
                            int c = bytes[i + WINDOW - 1] & 255;
                            int candidates = CANDIDATE[c] & ~found;
                            if (candidates != 0) {
                                for (int m = 0; m < MARKERS.length; m++) {
                                    if ((candidates & BITS[m]) == 0) continue;
                                    byte[] marker = MARKER_BYTES[m];
                                    if (i + marker.length > end) continue;
                                    int j = 0;
                                    while (j < marker.length && bytes[i + j] == marker[j]) j++;
                                    if (j == marker.length) {
                                        found |= BITS[m];
                                        if (found == ALL) return found;
                                    }
                                }
                            }
                            i += SHIFT[c];
                        }
                    }
                    break;
                case 3: case 4: case 9: case 10: case 11: case 12: case 17: case 18: length = 4; break;
                case 5: case 6: length = 8; index++; break;
                case 7: case 8: case 16: case 19: case 20: length = 2; break;
                case 15: length = 3; break;
                default: return found;
            }
            offset += length;
            if (offset > bytes.length) return found;
        }
        return found;
    }

    public static boolean contains(byte[] bytes, Hint hint) {
        if (bytes == null || bytes.length < 10 || bytes[0] != (byte)0xca || bytes[1] != (byte)0xfe || bytes[2] != (byte)0xba || bytes[3] != (byte)0xbe) return false;
        byte[] needle = hint.value;
        int count = ((bytes[8] & 255) << 8) | (bytes[9] & 255);
        int offset = 10;
        for (int index = 1; index < count; index++) {
            if (offset >= bytes.length) return false;
            int tag = bytes[offset++] & 255;
            int length;
            switch (tag) {
                case 1:
                    if (offset + 2 > bytes.length) return false;
                    length = ((bytes[offset] & 255) << 8) | (bytes[offset + 1] & 255);
                    offset += 2;
                    if (offset + length > bytes.length) return false;
                    for (int start = offset; start <= offset + length - needle.length;) {
                        int match = needle.length - 1;
                        while (match >= 0 && bytes[start + match] == needle[match]) match--;
                        if (match < 0) return true;
                        start += hint.skips[bytes[start + needle.length - 1] & 255];
                    }
                    break;
                case 3: case 4: case 9: case 10: case 11: case 12: case 17: case 18: length = 4; break;
                case 5: case 6: length = 8; index++; break;
                case 7: case 8: case 16: case 19: case 20: length = 2; break;
                case 15: length = 3; break;
                default: return false;
            }
            offset += length;
            if (offset > bytes.length) return false;
        }
        return false;
    }
}
