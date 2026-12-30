package com.ravenridge.voyager

import org.junit.Assert.assertEquals
import org.junit.rules.ExternalResource
import java.net.Socket
import java.net.SocketException
import java.net.SocketImpl
import java.net.SocketImplFactory

/** Nothing gets out while a test runs. If something tries, the test fails, even if the app ignores that it didn't work. */
class Offline : ExternalResource() {
    override fun before() = tries.clear()
    override fun after() = assertEquals("Something wanted to use the network", emptyList<String>(), tries.toList())

    private companion object : SocketImplFactory {
        val tries = java.util.concurrent.CopyOnWriteArrayList<String>()

        init {
            @Suppress("DEPRECATION")
            Socket.setSocketImplFactory(this)
        }

        override fun createSocketImpl(): SocketImpl {
            tries += Throwable().stackTraceToString()
            throw SocketException("Tests have no network")
        }
    }
}
