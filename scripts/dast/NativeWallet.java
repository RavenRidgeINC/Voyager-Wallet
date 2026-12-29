// Host-JVM fixture for the app's three real JNI exports. No Android SDK mocks.
package com.ravenridge.voyager;

public final class NativeWallet {
    private native boolean startSession();
    private native String demo(String chain);
    private native boolean validateSnapshot(String payload);

    public static void main(String[] args) {
        System.loadLibrary("voyager_android");
        NativeWallet wallet = new NativeWallet();
        if (!wallet.startSession()) throw new AssertionError("OS randomness unavailable");
        String demo = wallet.demo("bitcoin");
        String imported = demo.replace("\"observed_at\":0", "\"observed_at\":1700000000");
        if (wallet.validateSnapshot(demo) || !wallet.validateSnapshot(imported))
            throw new AssertionError("Demo and import boundaries");
        if (wallet.validateSnapshot(imported + " ".repeat(4096)))
            throw new AssertionError("Snapshot size limit");
        if (!wallet.demo("unknown").isEmpty())
            throw new AssertionError("Unsupported demo network");
    }
}
