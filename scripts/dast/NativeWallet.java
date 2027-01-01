// Host-JVM fixture for every JNI export of the app. No Android SDK mocks.
package com.ravenridge.voyager;

public final class NativeWallet {
    private native boolean startSession();
    private native String demo(String chain);
    private native boolean validateSnapshot(String payload);
    private native String sampleAccounts();
    private native String inspectAddress(String text);
    private native String normalizeAddress(String chain, String text);
    private native int compareAddresses(String chain, String first, String second);
    private native String previews(String addresses);
    private native String preview(String chain, String symbol, String amount);
    private native String review(String chain, String account, String to, String symbol, String amount);
    private native String most(String chain, String symbol);
    private native String fee(String chain, String symbol);
    private native long sampleCents(String symbol, String amount);
    private native String sum(String amounts);
    private native String grouped(String amount);
    private native String qr(String text);
    private native float[] planet(String chain, float radius, float spin, float known,
            boolean dark, int hand);

    private static final String[] SAMPLES =
        {"ethereum", "base", "bitcoin", "solana", "near", "monero"};
    private static final String[] CHAINS = {"ethereum", "base", "arbitrum", "optimism", "polygon",
        "bitcoin", "solana", "near", "monero"};
    private static final String EVM = "0x5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAed";
    // Missing, empty, wrong case, oversized, outside the basic plane, and half of a surrogate pair.
    private static final String[] BAD =
        {null, "", "Base", "x".repeat(100_000), "\u20ac\u0000\ud83e\ude90", "\ud83e"};

    private static void check(boolean condition, String message) {
        if (!condition) throw new AssertionError(message);
    }

    private static void same(String actual, String expected, String message) {
        check(expected.equals(actual), message);
    }

    public static void main(String[] args) {
        System.loadLibrary("voyager_android");
        NativeWallet wallet = new NativeWallet();
        check(wallet.startSession(), "OS randomness unavailable");
        wallet.imports();
        wallet.addresses();
        wallet.sampleWallet();
        wallet.drawings();
        for (String bad : BAD) wallet.badInput(bad);
    }

    private void imports() {
        String demo = demo("bitcoin");
        String imported = demo.replace("\"observed_at\":0", "\"observed_at\":1700000000");
        check(!validateSnapshot(demo) && validateSnapshot(imported), "Demo and import boundaries");
        check(!validateSnapshot(imported + " ".repeat(4096)), "Snapshot size limit");
        same(demo("unknown"), "", "Unsupported demo network");
    }

    private void addresses() {
        String found = inspectAddress("  " + EVM + "\n");
        check(found.contains("[\"ethereum\",\"base\",\"arbitrum\",\"optimism\",\"polygon\"]")
              && found.contains("\"problem\":null"), "EVM address");
        check(inspectAddress(EVM.replace("5aA", "5aa")).contains("\"checksum\""), "EVM checksum");
        check(inspectAddress("a b c d e f g h i j k l").contains("\"secret\":true"), "Phrase check");
        same(normalizeAddress("base", " " + EVM + " "), EVM, "Trimmed address");
        same(normalizeAddress("bitcoin", EVM), "", "Address on another network");
        check(compareAddresses("base", EVM, EVM.toLowerCase()) == 1, "Same address");
        check(compareAddresses("base", EVM, "0x5aa" + "0".repeat(33) + "aaed") == 0, "Other address");
        check(compareAddresses("base", EVM, "0x5aa" + "0".repeat(33) + "eaed") == 2, "Lookalike");
        same(previews(EVM + " sample.near"), "0x5aAe\u2026eAed sample.near", "Short addresses");
    }

    private void sampleWallet() {
        String accounts = sampleAccounts();
        for (String chain : SAMPLES)
            check(accounts.contains("\"chain\":\"" + chain + "\""), "Sample account on " + chain);
        for (String chain : CHAINS) check(!demo(chain).isEmpty(), "Sample balance on " + chain);
        check(review("ethereum", "main", EVM, "USDC", "10.25").contains("1.24374"), "Fee reserve");
        same(review("base", "main", EVM, "ETH", "0.00001"), "", "Wrong sender");
        String result = preview("ethereum", "USDC", "10.25");
        check(result.contains("\"remaining\":\"1230.5\"") && result.contains("\"fee_symbol\":\"ETH\""),
              "Fee preview");
        check(preview("base", "USDC", "1").contains("0.00004 more ETH"), "Missing fee");
        same(most("monero", "XMR"), "2.49997", "Send all");
        same(fee("base", "USDC"), "0.00008", "Fee the account cannot pay");
        check(sampleCents("ETH", "1.245") == 373_500, "Sample value");
        same(sum("0.1 0.2 1240.75"), "1241.05", "Exact sum");
        same(grouped("1240.75"), "1,240.75", "Grouped amount");
    }

    private void drawings() {
        String modules = qr(EVM);
        check(modules.length() == 29 * 29 && modules.matches("[01]+"), "QR code");
        for (String chain : CHAINS) {
            float[] shapes = planet(chain, 60, 1, .5f, true, -1);
            int next = 0;
            while (next < shapes.length) next += 4 + 2 * (int) shapes[next + 3];
            check(shapes.length > 0 && next == shapes.length, "Planet layout");
            for (float odd : new float[] {Float.NaN, Float.POSITIVE_INFINITY, -Float.MAX_VALUE})
                for (float value : planet(chain, odd, odd, odd, false, Integer.MIN_VALUE))
                    check(Float.isFinite(value), "Planet numbers");
        }
    }

    private void badInput(String bad) {
        same(demo(bad), "", "Bad demo network");
        check(!validateSnapshot(bad), "Bad snapshot");
        String found = inspectAddress(bad);
        check(found.contains("\"secret\":false") && found.contains("\"chains\":[]"), "Bad address");
        for (String chain : CHAINS) {
            same(normalizeAddress(chain, bad), "", "Bad address on " + chain);
            check(preview(chain, "ETH", bad).contains("\"error\""), "Bad amount");
            check(preview(chain, bad, "1").contains("\"error\""), "Bad coin");
            same(most(chain, bad), "", "Bad coin");
            same(fee(chain, bad), "", "Bad coin");
            check(compareAddresses(chain, EVM, bad) == 0, "Bad comparison");
            check(compareAddresses(chain, bad, EVM) == 0, "Bad comparison");
        }
        same(normalizeAddress(bad, EVM), "", "Bad address network");
        check(compareAddresses(bad, EVM, EVM) == 0, "Bad comparison network");
        check(preview(bad, "ETH", "1").contains("\"error\""), "Bad preview network");
        same(most(bad, "ETH"), "", "Bad network");
        same(fee(bad, "ETH"), "", "Bad network");
        check(sampleCents(bad, "1") == -1 && sampleCents("ETH", bad) == -1, "Bad sample value");
        if (bad == null || !bad.isEmpty()) {
            same(sum(bad), "", "Bad sum");
            check(bad == null || bad.length() > 106 ? qr(bad).isEmpty() : !qr(bad).isEmpty(), "QR limit");
        }
        check(grouped(bad) != null, "Bad grouping");
        same(review("ethereum", "main", bad, "ETH", "1"), "", "Invalid recipient");
        check(previews(bad) != null, "Bad short addresses");
        check(planet(bad, 60, 1, 1, false, 0).length == 0, "Bad planet");
    }
}
